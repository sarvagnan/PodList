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
    var actorHandoff = 0.0
    var writer: [String: Double] = [:]

    mutating func add(_ other: Self) {
        request += other.request
        decode += other.decode
        filter += other.filter
        upsert += other.upsert
        callback += other.callback
        actorHandoff += other.actorHandoff
        for (phase, duration) in other.writer { writer[phase, default: 0] += duration }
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
    let catalogueLoopOtherSeconds: Double
    let syncOtherSeconds: Double
    let callbackPhases: [String: Double]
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
    private let incrementalReads: Bool
    private var library: LibraryModel?
    private(set) var error: (any Error)?
    private(set) var publishedPages = 0
    private(set) var lastListRows = 0
    private(set) var playbackReads = 0
    private(set) var phases: [String: Double] = [:]

    private func measure(_ phase: String, since start: inout ContinuousClock.Instant) {
        let now = ContinuousClock.now
        phases[phase, default: 0] += seconds(start.duration(to: now))
        start = now
    }

    init(db: LocalDatabase, snapshot: LibrarySnapshot, deviceID: String, incrementalReads: Bool) {
        self.db = db
        self.deviceID = deviceID
        self.incrementalReads = incrementalReads
        library = LibraryModel(snapshot: snapshot, deviceID: deviceID)
        window.navigate(to: .search)
    }

    func publish() async {
        do {
            var elapsed = ContinuousClock.now
            let snapshot = try await db.readLibrary(reusing: incrementalReads ? library?.snapshot : nil)
            measure("read", since: &elapsed)
            if library?.snapshot != snapshot {
                measure("compare", since: &elapsed)
                let fresh = LibraryModel(snapshot: snapshot, deviceID: deviceID)
                library = fresh
                measure("model", since: &elapsed)
                _ = fresh.sidebar
                lastListRows = window.episodeList(in: fresh).rows.count
                measure("projections", since: &elapsed)
                publishedPages += 1
            } else { measure("compare", since: &elapsed) }
            // Charge the queued playback refresh's targeted read to this page.
            _ = try await db.readPlayback()
            measure("playback", since: &elapsed)
            playbackReads += 1
        } catch {
            if self.error == nil { self.error = error }
        }
    }
}

private func runBenchmark(_ mode: BenchmarkMode, transport: any SyncTransport, incrementalReads: Bool = true) async throws -> SyncReport {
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
        let model = await PagePublication(db: db, snapshot: snapshot, deviceID: device.id, incrementalReads: incrementalReads)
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
    var catalogueWall = 0.0
    var pages: [SyncReport.Page] = []
    for sample in measurements.withLock({ $0 }) {
        switch sample {
        case let .registration(duration):
            registrationSeconds = seconds(duration)
        case let .state(duration):
            stateSeconds = seconds(duration)
        case let .library(duration):
            catalogueWall = seconds(duration)
        case let .page(page):
            let timing = PhaseSeconds(request: seconds(page.request), decode: seconds(page.decode),
                filter: seconds(page.filter), upsert: seconds(page.upsert), callback: seconds(page.callback),
                actorHandoff: seconds(page.upsert - (page.writerPhases["writer"] ?? .zero)),
                writer: page.writerPhases.mapValues(seconds))
            catalogueSeconds.add(timing)
            pages.append(.init(since: page.since, cursor: page.cursor, episodesReceived: page.episodesReceived,
                episodesUpserted: page.episodesUpserted, seconds: timing))
        }
    }
    let measured = catalogueSeconds
    let pageWall = measured.request + measured.decode + measured.filter + measured.upsert + measured.callback
    return await SyncReport(version: 2, mode: mode.rawValue, pages: pages.count, episodes: episodes,
        wallSeconds: wallSeconds, registrationSeconds: registrationSeconds, stateSeconds: stateSeconds,
        catalogueSeconds: measured, catalogueLoopOtherSeconds: max(0, catalogueWall - pageWall),
        syncOtherSeconds: max(0, wallSeconds - catalogueWall - registrationSeconds - stateSeconds),
        callbackPhases: publication?.phases ?? [:], pageTimings: pages, publishedPages: publication?.publishedPages ?? 0,
        lastListRows: publication?.lastListRows ?? 0, playbackReads: publication?.playbackReads ?? 0)
}

@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_SYNC_BENCH_ORIGIN"] != nil ||
                  ProcessInfo.processInfo.environment["PODLIST_SYNC_BENCH_SYNTHETIC_COUNT"] != nil))
func headlessSyncBenchmark() async throws {
    let environment = ProcessInfo.processInfo.environment
    let output = try #require(environment["PODLIST_SYNC_BENCH_OUTPUT"], "Set PODLIST_SYNC_BENCH_OUTPUT to a JSON file path")
    let mode = try #require(BenchmarkMode(rawValue: environment["PODLIST_SYNC_BENCH_MODE"] ?? "app-like"),
                            "PODLIST_SYNC_BENCH_MODE must be ingest or app-like")
    let transport: any SyncTransport
    if let count = environment["PODLIST_SYNC_BENCH_SYNTHETIC_COUNT"].flatMap(Int.init), count > 0 {
        transport = try SyntheticCatalogueTransport(count: count)
    } else {
        let origin = try #require(environment["PODLIST_SYNC_BENCH_ORIGIN"])
        transport = HttpTransport(address: try ServerAddress(origin, allowInsecureLocalhost: true))
    }
    let report = try await runBenchmark(mode, transport: transport,
        incrementalReads: environment["PODLIST_SYNC_BENCH_FULL_READ"] != "1")
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    try encoder.encode(report).write(to: URL(fileURLWithPath: output), options: .atomic)
}

private struct SyntheticCatalogueTransport: SyncTransport {
    private let pages: [String: String]

    init(count: Int) throws {
        let notes = String(repeating: "An episode about archives, cities, stations and tides. ", count: 42)
        func podcast(_ id: Int) -> Subscription {
            Subscription(id: "feed-\(id)", feedUrl: "https://example.test/feed/\(id)", title: "Podcast \(id)",
                         author: nil, description: nil, artwork: nil, subscribedAt: 0,
                         unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
        }
        var result: [String: String] = [:]
        for start in stride(from: 0, to: count, by: 500) {
            let end = min(start + 500, count)
            let subscriptions = (start / 350...(end - 1) / 350).map(podcast)
            let episodes = (start..<end).map { i in
                Episode(id: "episode-\(i)", subscriptionId: "feed-\(i / 350)", guid: "episode-\(i)",
                    title: "Episode \(i)", description: notes, published: Int64(i), duration: Double(i % 3600),
                    audioUrl: "https://example.test/audio/\(i)", artwork: nil, chapters: [], audioUpdatedAt: nil)
            }
            result["/api/library/changes?since=\(start)"] = try ProtocolJSON.encode(LibraryPage(
                cursor: Int64(end), subscriptions: [], episodes: episodes, more: end < count, referencedSubscriptions: subscriptions))
        }
        pages = result
    }

    func request(method: String, path: String, body: String?) async throws -> String {
        if method == "POST", path == "/api/devices", let body { return body }
        if path == "/api/sync/pull?since=0" {
            return try ProtocolJSON.encode(PullPage(cursor: 0, snapshot: nil, operations: []))
        }
        guard let page = pages[path] else { throw SyncResponseFailure("Unexpected synthetic catalogue path") }
        return page
    }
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
    #expect(report.catalogueSeconds.writer["commit", default: 0] > 0)
    #expect(report.catalogueSeconds.writer["revision", default: 0] > 0)
    #expect(report.catalogueSeconds.writer["publish", default: 0] > 0)
    #expect(report.catalogueSeconds.actorHandoff >= 0)
    #expect(report.wallSeconds >= report.catalogueSeconds.callback)
    #expect(report.publishedPages == (mode == .appLike ? 1 : 0))
    #expect(report.lastListRows == (mode == .appLike ? 2 : 0))
    #expect(report.playbackReads == (mode == .appLike ? 2 : 0))
}
