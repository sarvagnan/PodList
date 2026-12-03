import Foundation
import PodListData
import PodListDomain
import Synchronization
import Testing
@testable import PodListUI

private enum BenchmarkMode: String, CaseIterable, Sendable {
    case ingest
    case appLike = "app-like"
}

private struct PhaseSeconds: Codable {
    var request = 0.0
    var decode = 0.0
    var filter = 0.0
    var upsert = 0.0
    var callback = 0.0

    mutating func add(_ other: Self) {
        request += other.request
        decode += other.decode
        filter += other.filter
        upsert += other.upsert
        callback += other.callback
    }
}

private struct SyncReport: Codable {
    struct Page: Codable {
        let since: Int64
        let cursor: Int64
        let episodesReceived: Int
        let episodesUpserted: Int
        let seconds: PhaseSeconds
    }

    let version: Int
    let mode: String
    let pages: Int
    let episodes: Int64
    let wallSeconds: Double
    let registrationSeconds: Double
    let stateSeconds: Double
    let catalogueSeconds: PhaseSeconds
    let pageTimings: [Page]
    let publishedPages: Int
    let lastListRows: Int
    let playbackReads: Int
}

private func seconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
}

/// Simulates publication to one window on Library Search, with a blank query.
@MainActor
private final class PagePublication {
    private let db: LocalDatabase
    private let deviceID: String
    private let window = WindowModel()
    private var library: LibraryModel?
    private var playbackSnapshot: LibrarySnapshot?
    private(set) var error: (any Error)?
    private(set) var publishedPages = 0
    private(set) var lastListRows = 0
    private(set) var playbackReads = 0

    init(db: LocalDatabase, snapshot: LibrarySnapshot, deviceID: String) {
        self.db = db
        self.deviceID = deviceID
        library = LibraryModel(snapshot: snapshot, deviceID: deviceID)
        window.navigate(to: .search)
    }

    func publish() async {
        do {
            let snapshot = try await db.readLibrary()
            if library?.snapshot != snapshot {
                let fresh = LibraryModel(snapshot: snapshot, deviceID: deviceID)
                library = fresh
                _ = fresh.sidebar
                lastListRows = window.episodeList(in: fresh).rows.count
                publishedPages += 1
            }
            // Charge the queued playback refresh's second full read to this page.
            playbackSnapshot = try await db.readLibrary()
            playbackReads += 1
        } catch {
            if self.error == nil { self.error = error }
        }
    }
}

private func runBenchmark(_ mode: BenchmarkMode, transport: any SyncTransport) async throws -> SyncReport {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-sync-\(UUID())")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path)
    try await db.ensureState()
    let device = try await db.installation()
    let callback: @Sendable () async -> Void
    let publication: PagePublication?
    switch mode {
    case .ingest:
        publication = nil
        callback = {}
    case .appLike:
        let snapshot = try await db.readLibrary()
        let model = await PagePublication(db: db, snapshot: snapshot, deviceID: device.id)
        publication = model
        callback = { await model.publish() }
    }

    let measurements = Mutex<[SyncMeasurement]>([])
    let client = SyncClient(db: db, transport: transport, onLibraryPage: callback)
    await client.observeMeasurements { sample in measurements.withLock { $0.append(sample) } }
    let start = ContinuousClock.now
    try await client.sync()
    let wallSeconds = seconds(start.duration(to: ContinuousClock.now))
    if let error = await publication?.error { throw error }
    let episodes = try #require(try await db.query("SELECT count(*) AS total FROM episode").first?["total"]?.int)
    var registrationSeconds = 0.0
    var stateSeconds = 0.0
    var catalogueSeconds = PhaseSeconds()
    var pages: [SyncReport.Page] = []
    for sample in measurements.withLock({ $0 }) {
        switch sample {
        case let .registration(duration):
            registrationSeconds = seconds(duration)
        case let .state(duration):
            stateSeconds = seconds(duration)
        case let .page(page):
            let timing = PhaseSeconds(request: seconds(page.request), decode: seconds(page.decode),
                filter: seconds(page.filter), upsert: seconds(page.upsert), callback: seconds(page.callback))
            catalogueSeconds.add(timing)
            pages.append(.init(since: page.since, cursor: page.cursor, episodesReceived: page.episodesReceived,
                episodesUpserted: page.episodesUpserted, seconds: timing))
        }
    }
    return await SyncReport(version: 1, mode: mode.rawValue, pages: pages.count, episodes: episodes,
        wallSeconds: wallSeconds, registrationSeconds: registrationSeconds, stateSeconds: stateSeconds,
        catalogueSeconds: catalogueSeconds, pageTimings: pages, publishedPages: publication?.publishedPages ?? 0,
        lastListRows: publication?.lastListRows ?? 0, playbackReads: publication?.playbackReads ?? 0)
}

@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_SYNC_BENCH_ORIGIN"] != nil))
func headlessSyncBenchmark() async throws {
    let environment = ProcessInfo.processInfo.environment
    let origin = try #require(environment["PODLIST_SYNC_BENCH_ORIGIN"])
    let output = try #require(environment["PODLIST_SYNC_BENCH_OUTPUT"], "Set PODLIST_SYNC_BENCH_OUTPUT to a JSON file path")
    let mode = try #require(BenchmarkMode(rawValue: environment["PODLIST_SYNC_BENCH_MODE"] ?? "app-like"),
                            "PODLIST_SYNC_BENCH_MODE must be ingest or app-like")
    let transport = HttpTransport(address: try ServerAddress(origin, allowInsecureLocalhost: true))
    let report = try await runBenchmark(mode, transport: transport)
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    try encoder.encode(report).write(to: URL(fileURLWithPath: output), options: .atomic)
}

private struct BenchmarkTransport: SyncTransport {
    func request(method: String, path: String, body: String?) async throws -> String {
        switch (method, path) {
        case ("POST", "/api/devices"):
            return try #require(body)
        case ("GET", "/api/sync/pull?since=0"):
            return try ProtocolJSON.encode(PullPage(cursor: 0, snapshot: nil, operations: []))
        case ("GET", "/api/library/changes?since=0"):
            return try ProtocolJSON.encode(LibraryPage(cursor: 1, subscriptions: [], episodes: [episode()], more: true))
        case ("GET", "/api/library/changes?since=1"):
            return try ProtocolJSON.encode(LibraryPage(cursor: 2, subscriptions: [subscription()],
                episodes: [episode("b")], more: false))
        default:
            throw SyncResponseFailure("Unexpected benchmark request: \(method) \(path)")
        }
    }
}

@Test(arguments: BenchmarkMode.allCases)
private func syncBenchmarkReportsLegacyWaitingEpisodes(mode: BenchmarkMode) async throws {
    let report = try await runBenchmark(mode, transport: BenchmarkTransport())
    #expect(report.pages == 2)
    #expect(report.episodes == 2)
    #expect(report.pageTimings.map(\.since) == [0, 1])
    #expect(report.pageTimings.map(\.cursor) == [1, 2])
    #expect(report.pageTimings.map(\.episodesReceived) == [1, 1])
    #expect(report.pageTimings.map(\.episodesUpserted) == [0, 2])
    #expect(report.catalogueSeconds.upsert == report.pageTimings.reduce(0) { $0 + $1.seconds.upsert })
    #expect(report.catalogueSeconds.request > 0)
    #expect(report.catalogueSeconds.decode > 0)
    #expect(report.wallSeconds >= report.catalogueSeconds.callback)
    #expect(report.publishedPages == (mode == .appLike ? 1 : 0))
    #expect(report.lastListRows == (mode == .appLike ? 2 : 0))
    #expect(report.playbackReads == (mode == .appLike ? 2 : 0))
}
