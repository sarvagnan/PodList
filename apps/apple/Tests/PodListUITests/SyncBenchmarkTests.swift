import CryptoKit
import Foundation
@testable import PodListData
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
    var checkpointWait = 0.0
    var plannerMaintenance = 0.0
    var writer: [String: Double] = [:]

    mutating func add(_ other: Self) {
        request += other.request
        decode += other.decode
        filter += other.filter
        upsert += other.upsert
        callback += other.callback
        actorHandoff += other.actorHandoff
        checkpointWait += other.checkpointWait
        plannerMaintenance += other.plannerMaintenance
        for (phase, duration) in other.writer {
            if phase == "longestBatch" { writer[phase] = max(writer[phase, default: 0], duration) }
            else { writer[phase, default: 0] += duration }
        }
    }
}

private struct PositionMeasurements: Codable {
    let samples: Int
    let medianSeconds: Double?
    let p95Seconds: Double?
    let maximumSeconds: Double?

    init(_ values: [Double]) {
        let sorted = values.sorted()
        samples = sorted.count
        medianSeconds = sorted.isEmpty ? nil : sorted[(sorted.count - 1) / 2]
        p95Seconds = sorted.isEmpty ? nil : sorted[Int(ceil(Double(sorted.count) * 0.95)) - 1]
        maximumSeconds = sorted.last
    }
}

private struct StoreMeasurements: Codable {
    let firstViewScreenSeconds: Double
    let firstSearchScreenSeconds: Double
    let fullViewOrderSeconds: Double
    let fullSearchOrderSeconds: Double
    let countsSeconds: Double
    let editToVisibleSeconds: Double?
    let editWriteReturnedSeconds: Double?
    let editToOrderPublicationSeconds: Double?
    let viewRows: Int
    let searchRows: Int
    let searchText: String
    let positionIdle: PositionMeasurements
    let positionDuringSearch: PositionMeasurements
}

private struct SyncReport: Encodable {
    struct QueryPlanner: Codable {
        let statistics: [String: String]
        let viewOrderPlan: [String]
        let searchOrderPlan: [String]
    }

    struct Page: Codable {
        let since: Int64
        let cursor: Int64
        let episodesReceived: Int
        let episodesUpserted: Int
        let paced: Bool
        let writerHoldSeconds: Double
        let seconds: PhaseSeconds
    }

    let version: Int
    let mode: String
    let pages: Int
    let pacedPages: Int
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
    let store: StoreMeasurements
    let positionDuringSync: PositionMeasurements
    let longestMainThreadStallSeconds: Double
    let peakRSSBytes: Int
    let memory: [SyncBenchmarkMemory.Sample]
    let queryPlanner: QueryPlanner?
}

private func seconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
}

/// Runs the State publication and targeted playback read performed after page commits.
@MainActor
private final class PagePublication {
    private let db: LocalDatabase
    private let library: LibraryModel
    private(set) var error: (any Error)?
    private(set) var publishedPages = 0
    private(set) var playbackReads = 0
    private(set) var phases: [String: Double] = [:]

    init(db: LocalDatabase, snapshot: LibrarySnapshot, deviceID: String) {
        self.db = db
        library = LibraryModel(snapshot: snapshot, deviceID: deviceID)
    }

    func publish() async {
        do {
            let started = ContinuousClock.now
            let snapshot = try await db.readLibraryMetadata()
            let read = ContinuousClock.now
            phases["read", default: 0] += seconds(started.duration(to: read))
            library.applyLocalState(snapshot)
            let published = ContinuousClock.now
            phases["model", default: 0] += seconds(read.duration(to: published))
            publishedPages += 1
            _ = try await db.readPlayback()
            phases["playback", default: 0] += seconds(published.duration(to: .now))
            playbackReads += 1
        } catch {
            if self.error == nil { self.error = error }
        }
    }
}

private func positionSample(_ db: LocalDatabase, episodeID: String) async throws -> Double {
    let now = Int64(Date().timeIntervalSince1970 * 1000)
    let start = ContinuousClock.now
    try await db.recordPlaybackReport([.reportPosition(playlistId: defaultPlaylistId, episodeId: episodeID,
        position: Double(now % 60_000) / 1000, listenedAt: now)], at: now, isPlaying: true)
    return seconds(start.duration(to: .now))
}

private func observePositions(_ db: LocalDatabase, into samples: borrowing Mutex<[Double]>) async {
    do {
        // The first catalogue page establishes a real target and the State pull has already finished.
        while !Task.isCancelled {
            if let id = try await db.episodeStore.firstScreen(.search(""), size: 1, generation: 0).value.first?.id {
                try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: id, placement: .last), at: 1)
                while !Task.isCancelled {
                    let began = SyncBenchmarkTrace.now
                    let sample = try await positionSample(db, episodeID: id)
                    SyncBenchmarkTrace.record("position\t\(began)\t\(SyncBenchmarkTrace.now)")
                    samples.withLock { $0.append(sample) }
                    try await Task.sleep(for: .milliseconds(100))
                }
                return
            }
            try await Task.sleep(for: .milliseconds(25))
        }
    } catch {
        if !Task.isCancelled { Issue.record("Position probe failed: \(error)") }
    }
}

private func measure<T>(_ work: () async throws -> T) async rethrows -> (T, Double) {
    let start = ContinuousClock.now
    let value = try await work()
    return (value, seconds(start.duration(to: .now)))
}

private func measureStore(_ db: LocalDatabase, search: String, path: String,
                          probePlayback: Bool,
                          memory: inout SyncBenchmarkMemory?) async throws -> StoreMeasurements {
    let store = db.episodeStore
    let now = Int64(Date().timeIntervalSince1970 * 1000)
    let view = PodListDomain.View(id: "bench", name: "Unplayed", filter: .init(played: .unplayed), sort: .publishedDesc, limit: nil)
    let list = EpisodeListQuery.view(view, now: now)
    let (screen, viewScreen) = try await measure { try await store.firstScreen(list, size: 40, generation: 0) }
    let (_, searchScreen) = try await measure { try await store.firstScreen(.search(search), size: 40, generation: 0) }
    try await memory?.sample("firstScreens", db: db, path: path)

    let id = screen.value.first?.id
    var idle: [Double] = []
    if probePlayback, let id {
        try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: id, placement: .last), at: now)
        for _ in 0..<20 { idle.append(try await positionSample(db, episodeID: id)) }
    }

    let (viewOrder, fullView) = try await measure { try await store.order(list, generation: 0) }
    try await memory?.sample("fullViewOrder", db: db, path: path, orderRows: viewOrder.value.count,
                             orderCapacity: viewOrder.value.capacity)

    let busy = Mutex<[Double]>([])
    let positionTask = Task {
        guard probePlayback, let id else { return }
        do {
            while !Task.isCancelled {
                let sample = try await positionSample(db, episodeID: id)
                busy.withLock { $0.append(sample) }
                try await Task.sleep(for: .milliseconds(5))
            }
        } catch {
            if !Task.isCancelled { Issue.record("Search position probe failed: \(error)") }
        }
    }
    defer { positionTask.cancel() }
    let (searchOrder, fullSearch) = try await measure { try await store.order(.search(search), generation: 0) }
    positionTask.cancel()
    await positionTask.value
    let viewRows = viewOrder.value.count
    let searchRows = searchOrder.value.count
    let totalCapacity = viewOrder.value.capacity + searchOrder.value.capacity
    try await memory?.sample("fullSearchOrder", db: db, path: path, orderRows: viewRows + searchRows,
                             orderCapacity: totalCapacity)
    let (_, counts) = try await measure { try await store.counts([EpisodeCountRequest(view)], now: now, generation: 0) }
    try await memory?.sample("counts", db: db, path: path, orderRows: viewRows + searchRows,
                             orderCapacity: totalCapacity)
    withExtendedLifetime((viewOrder, searchOrder)) {}

    var edit: (visibleAfterWrite: Double, writeReturned: Double, publication: Double)?
    if let id {
        let duration = try await measureVisibleEdit(db, list: list, id: id, expectedRows: viewRows, now: now)
        edit = duration
    }
    return StoreMeasurements(firstViewScreenSeconds: viewScreen, firstSearchScreenSeconds: searchScreen,
        fullViewOrderSeconds: fullView, fullSearchOrderSeconds: fullSearch, countsSeconds: counts,
        editToVisibleSeconds: edit?.visibleAfterWrite, editWriteReturnedSeconds: edit?.writeReturned,
        editToOrderPublicationSeconds: edit?.publication,
        viewRows: viewRows, searchRows: searchRows, searchText: search,
        positionIdle: PositionMeasurements(idle), positionDuringSearch: PositionMeasurements(busy.withLock { $0 }))
}

@MainActor
private func measureVisibleEdit(_ db: LocalDatabase, list: EpisodeListQuery, id: String,
                                expectedRows: Int, now: Int64) async throws
    -> (visibleAfterWrite: Double, writeReturned: Double, publication: Double) {
    let rows = StoreEpisodeRows()
    let window = WindowModel()
    window.navigate(to: .view("bench"))
    let run = Task { await rows.run(list, database: db, window: window) }
    defer { run.cancel() }
    try await waitForInitialStoreOrder(rows)
    try #require(rows.totalCount == expectedRows)
    let publication = StoreTestSignal()
    var visibleAt: ContinuousClock.Instant?
    let observer = rows.observe { update in
        if case .order = update, rows.count == expectedRows - 1, visibleAt == nil {
            visibleAt = .now
            publication.send()
        }
    }
    defer { rows.stopObserving(observer) }
    let start = ContinuousClock.now
    let edit = UUID()
    rows.begin(edit, edits: [id: .init(played: true)])
    try await db.record(.markPlayed(episodeId: id, source: .user), at: now)
    let writeReturned = ContinuousClock.now
    rows.finish(edit, receipt: await db.libraryRevision())
    if visibleAt == nil { try await publication.wait("the edited benchmark View") }
    return (seconds(start.duration(to: .now)), seconds(start.duration(to: writeReturned)),
            seconds(start.duration(to: try #require(visibleAt))))
}

private func runBenchmark(_ mode: BenchmarkMode, transport: any SyncTransport, search: String = "episode",
                          probePlayback: Bool = true,
                          reportQueryPlanner: Bool = false, reportMemory: Bool = false) async throws -> SyncReport {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-sync-\(UUID())")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    var memory = reportMemory ? SyncBenchmarkMemory() : nil
    try await memory?.sample("start", path: path)
    let db = try LocalDatabase(path: path)
    try await db.ensureState()
    let device = try await db.installation()
    let publication: PagePublication?
    switch mode {
    case .ingest:
        publication = nil
    case .appLike:
        let snapshot = try await db.readLibraryMetadata()
        publication = await PagePublication(db: db, snapshot: snapshot, deviceID: device.id)
    }

    let measurements = Mutex<[SyncMeasurement]>([])
    let positionSamples = Mutex<[Double]>([])
    let heartbeat = monitorSyncResponsiveness()
    let client = SyncClient(db: db, transport: transport, onLibraryPage: { await publication?.publish() })
    await client.observeMeasurements { sample in
        if case let .page(page) = sample {
            // Measurements arrive when the page's callback finishes.
            let phases = page.writerPhases.map { "\($0.key)=\(seconds($0.value))" }.sorted().joined(separator: ",")
            SyncBenchmarkTrace.record("page\t\(SyncBenchmarkTrace.now)\t\(page.since)\t\(seconds(page.upsert))\t" +
                "\(seconds(page.writerHold))\t\(seconds(page.callback))\t\(page.paced)\t\(phases)")
        }
        measurements.withLock { $0.append(sample) }
    }
    try await memory?.sample("beforeSync", db: db, path: path)
    let positions = probePlayback ? Task { await observePositions(db, into: positionSamples) } : nil
    defer { positions?.cancel(); heartbeat.cancel() }
    let start = ContinuousClock.now
    try await client.sync()
    let wallSeconds = seconds(start.duration(to: .now))
    positions?.cancel()
    heartbeat.cancel()
    await positions?.value
    let longestStall = await heartbeat.value
    if let error = await publication?.error { throw error }
    try await memory?.sample("afterSync", db: db, path: path)
    let reads = try await measureStore(db, search: search, path: path, probePlayback: probePlayback, memory: &memory)
    try await memory?.sample("afterStore", db: db, path: path)
    let peakRSS = peakRSSBytes()
    let queryPlanner = try await reportQueryPlanner ? readQueryPlanner(store: db.episodeStore, search: search) : nil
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
        case let .catalogueStatistics(checkpointWait, elapsed, writer):
            catalogueSeconds.checkpointWait += seconds(checkpointWait)
            catalogueSeconds.plannerMaintenance += seconds(elapsed)
            catalogueSeconds.writer["optimize", default: 0] += seconds(writer)
        case let .page(page):
            let timing = PhaseSeconds(request: seconds(page.request), decode: seconds(page.decode),
                filter: seconds(page.filter), upsert: seconds(page.upsert), callback: seconds(page.callback),
                actorHandoff: seconds(page.upsert - page.writerHold),
                checkpointWait: seconds(page.checkpointWait),
                writer: page.writerPhases.mapValues(seconds))
            catalogueSeconds.add(timing)
            pages.append(.init(since: page.since, cursor: page.cursor, episodesReceived: page.episodesReceived,
                episodesUpserted: page.episodesUpserted, paced: page.paced,
                writerHoldSeconds: seconds(page.writerHold), seconds: timing))
        }
    }
    let measured = catalogueSeconds
    let pageWall = measured.request + measured.decode + measured.filter + measured.upsert + measured.callback +
        measured.checkpointWait + measured.plannerMaintenance
    return await SyncReport(version: 7, mode: mode.rawValue, pages: pages.count,
        pacedPages: pages.count(where: \.paced), episodes: episodes,
        wallSeconds: wallSeconds, registrationSeconds: registrationSeconds, stateSeconds: stateSeconds,
        catalogueSeconds: measured, catalogueLoopOtherSeconds: max(0, catalogueWall - pageWall),
        syncOtherSeconds: max(0, wallSeconds - catalogueWall - registrationSeconds - stateSeconds),
        callbackPhases: publication?.phases ?? [:], pageTimings: pages, publishedPages: publication?.publishedPages ?? 0,
        lastListRows: mode == .appLike ? reads.viewRows : 0, playbackReads: publication?.playbackReads ?? 0,
        store: reads, positionDuringSync: PositionMeasurements(positionSamples.withLock { $0 }),
        longestMainThreadStallSeconds: longestStall, peakRSSBytes: peakRSS, memory: memory?.samples ?? [],
        queryPlanner: queryPlanner)
}

private func readQueryPlanner(store: EpisodeStore, search: String) async throws -> SyncReport.QueryPlanner {
    try await store.read { db in
        let hasStatistics = !(try db.query("SELECT 1 FROM sqlite_schema WHERE name = 'sqlite_stat1'")).isEmpty
        let statistics = try hasStatistics ? db.read("SELECT tbl, idx, stat FROM sqlite_stat1") {
            (($0.text(1) ?? $0.text(0)!), $0.text(2)!)
        } : []
        func plan(_ query: EpisodeListQuery) throws -> [String] {
            let compiled = query.ids
            return try db.read("EXPLAIN QUERY PLAN " + compiled.sql, compiled.params) { $0.text(3)! }
        }
        let view = PodListDomain.View(id: "bench", name: "Unplayed", filter: .init(played: .unplayed), sort: .publishedDesc, limit: nil)
        return .init(statistics: Dictionary(statistics, uniquingKeysWith: { _, latest in latest }),
                     viewOrderPlan: try plan(.view(view, now: 0)), searchOrderPlan: try plan(.search(search)))
    }
}

@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_SYNC_BENCH_ORIGIN"] != nil ||
                  ProcessInfo.processInfo.environment["PODLIST_SYNC_BENCH_SYNTHETIC_COUNT"] != nil))
func headlessSyncBenchmark() async throws {
    let environment = ProcessInfo.processInfo.environment
    let output = try #require(environment["PODLIST_SYNC_BENCH_OUTPUT"], "Set PODLIST_SYNC_BENCH_OUTPUT to a JSON file path")
    let mode = try #require(BenchmarkMode(rawValue: environment["PODLIST_SYNC_BENCH_MODE"] ?? "app-like"),
                            "PODLIST_SYNC_BENCH_MODE must be ingest or app-like")
    try SyncBenchmarkMemory.enableSQLiteAccounting()
    let trace = environment["PODLIST_SYNC_BENCH_VFS_TRACE"]
    if trace != nil { try SyncBenchmarkTrace.start() }
    let transport: any SyncTransport
    if let count = environment["PODLIST_SYNC_BENCH_SYNTHETIC_COUNT"].flatMap(Int.init), count > 0 {
        transport = SyntheticCatalogueTransport(count: count,
            generatedIDs: environment["PODLIST_SYNC_BENCH_GENERATED_IDS"] == "1")
    } else {
        let origin = try #require(environment["PODLIST_SYNC_BENCH_ORIGIN"])
        transport = HttpTransport(address: try ServerAddress(origin, allowInsecureLocalhost: true))
    }
    let report = try await runBenchmark(mode, transport: transport,
        search: environment["PODLIST_SYNC_BENCH_SEARCH"] ?? "episode",
        probePlayback: environment["PODLIST_SYNC_BENCH_NO_PLAYBACK"] != "1",
        reportQueryPlanner: environment["PODLIST_SYNC_BENCH_QUERY_PLANNER"] == "1", reportMemory: true)
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    try encoder.encode(report).write(to: URL(fileURLWithPath: output), options: .atomic)
    if let trace { try SyncBenchmarkTrace.write(to: trace) }
}

private struct SyntheticCatalogueTransport: SyncTransport {
    private static let hexDigits = Array("0123456789abcdef".utf8)
    private let count: Int
    private let notes = String(repeating: "An episode about archives, cities, stations and tides. ", count: 42)
    private let generatedSubscriptionIDs: [String]?

    init(count: Int, generatedIDs: Bool) {
        self.count = count
        generatedSubscriptionIDs = if generatedIDs {
            (0...((count - 1) / 350)).map { _ in "sub_" + UUID().uuidString.lowercased() }
        } else {
            nil
        }
    }

    private func subscriptionID(for id: Int) -> String {
        generatedSubscriptionIDs?[id] ?? "feed-\(id)"
    }

    private static func generatedEpisodeID(subscriptionID: String, guid: String) -> String {
        let digest = SHA256.hash(data: Data("\(subscriptionID)\n\(guid)".utf8))
        var id = Array("ep_".utf8)
        id.reserveCapacity(27)
        for byte in digest.prefix(12) {
            id.append(hexDigits[Int(byte >> 4)])
            id.append(hexDigits[Int(byte & 15)])
        }
        return String(decoding: id, as: UTF8.self)
    }

    private func podcast(_ id: Int) -> Subscription {
        Subscription(id: subscriptionID(for: id), feedUrl: "https://example.test/feed/\(id)", title: "Podcast \(id)",
                     author: nil, description: nil, artwork: nil, subscribedAt: 0,
                     unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    }

    func request(method: String, path: String, body: String?) async throws -> String {
        if method == "POST", path == "/api/devices", let body { return body }
        if path == "/api/sync/pull?since=0" {
            return try ProtocolJSON.encode(PullPage(cursor: 0, snapshot: nil, operations: []))
        }
        let prefix = "/api/library/changes?since="
        let parameters = path.dropFirst(prefix.count).split(separator: "&", maxSplits: 1)
        guard path.hasPrefix(prefix), let cursor = parameters.first, let start = Int(cursor), (0..<count).contains(start) else {
            throw SyncResponseFailure("Unexpected synthetic catalogue path")
        }
        let limit: Int
        if parameters.count == 2 {
            guard parameters[1].hasPrefix("limit="), let requested = Int(parameters[1].dropFirst("limit=".count)), requested > 0 else {
                throw SyncResponseFailure("Invalid synthetic catalogue page size")
            }
            limit = requested
        } else {
            limit = 500
        }
        let end = min(start + limit, count)
        let subscriptions = (start / 350...(end - 1) / 350).map(podcast)
        let episodes = (start..<end).map { i in
            let subscriptionID = self.subscriptionID(for: i / 350)
            let guid = "episode-\(i)"
            let id = generatedSubscriptionIDs == nil ? guid : Self.generatedEpisodeID(subscriptionID: subscriptionID, guid: guid)
            return Episode(id: id, subscriptionId: subscriptionID, guid: guid,
                    title: "Episode \(i)", description: notes, published: Int64(i), duration: Double(i % 3600),
                    audioUrl: "https://example.test/audio/\(i)", artwork: nil, chapters: [], audioUpdatedAt: nil)
        }
        return try ProtocolJSON.encode(LibraryPage(cursor: Int64(end), subscriptions: [], episodes: episodes,
            more: end < count, referencedSubscriptions: subscriptions))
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

@Test(arguments: BenchmarkMode.allCases, [true, false])
private func syncBenchmarkReportsLegacyWaitingEpisodes(mode: BenchmarkMode, probePlayback: Bool) async throws {
    let report = try await runBenchmark(mode, transport: BenchmarkTransport(), probePlayback: probePlayback)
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
    #expect(report.version == 7)
    #expect(report.pageTimings.allSatisfy { $0.writerHoldSeconds > 0 })
    #expect(report.catalogueSeconds.checkpointWait >= report.pageTimings.reduce(0) { $0 + $1.seconds.checkpointWait })
    #expect(try #require(report.store.editToVisibleSeconds) >= #require(report.store.editToOrderPublicationSeconds))
    #expect(try #require(report.store.editToVisibleSeconds) >= #require(report.store.editWriteReturnedSeconds))
    #expect(report.wallSeconds >= report.catalogueSeconds.callback)
    #expect(report.publishedPages == (mode == .appLike ? 2 : 0))
    #expect(report.lastListRows == (mode == .appLike ? 2 : 0))
    #expect(report.playbackReads == (mode == .appLike ? 2 : 0))
    if !probePlayback {
        #expect(report.pacedPages == 0)
        #expect(report.catalogueSeconds.checkpointWait == 0)
        #expect(report.positionDuringSync.samples == 0)
        #expect(report.store.positionIdle.samples == 0)
        #expect(report.store.positionDuringSearch.samples == 0)
    }
}
