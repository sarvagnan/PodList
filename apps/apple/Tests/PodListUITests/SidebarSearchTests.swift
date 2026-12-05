#if os(macOS)
import AppKit
@testable import PodListData
import PodListDomain
import SQLite3
import SwiftUI
import Synchronization
import Testing
@testable import PodListUI

@MainActor private func waitForStage4b(_ condition: () -> Bool, timeout: Duration = .seconds(5)) async throws {
    let deadline = ContinuousClock.now + timeout
    while !condition(), ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(2))
    }
    try #require(condition())
}

#if DEBUG
@MainActor
@Test func countObserverRetriesWhenAnArtworkOnlyPagePublishes() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let original = episode()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [original])
    let store = db.episodeStore
    let request = EpisodeCountRequest.view("starred", filter: .init(starred: true), limit: nil)
    var displayed: Int?
    var waiting: CheckedContinuation<Void, Never>?
    var rejected = false
    let task = Task {
        await observeEpisodeCounts(in: db) { minimum, opening in
            if opening != nil, !rejected {
                await withCheckedContinuation { waiting = $0 }
            }
            guard let result = try? await store.counts([request], now: 0, generation: 0),
                  result.revision >= minimum else { return nil }
            guard store.countResultIsPublished(result, opening: opening) else {
                rejected = true
                return nil
            }
            displayed = result.value[request.id]
            return (result.revision, nil)
        }
    }
    defer { task.cancel(); waiting?.resume() }
    try await waitForStage4b { displayed == 0 }
    try await db.record(.setStar(episodeId: original.id, starred: true), at: 1)
    try await waitForStage4b { waiting != nil }
    let published = store.publishedRevision
    var updated = original
    updated.artwork = .init(url: "https://example.test/art.png")
    try await db.upsertLibrary(subscriptions: [], episodes: [updated], cursor: 1)
    #expect(store.publishedRevision == published)
    waiting?.resume()
    waiting = nil
    try await waitForStage4b { rejected }
    #expect(displayed == 0)
    await db.finishCatalogueChanges()
    guard case let .changes(_, changes) = await db.libraryChanges(since: published) else {
        Issue.record("Expected the artwork-only change")
        return
    }
    #expect(changes.count == 1 && changes.allSatisfy { !$0.affectsEpisodeCounts })
    try await waitForStage4b({ displayed == 1 }, timeout: .seconds(1))
}

private final class CountTestClock: Sendable {
    let now: Mutex<Int64>
    let scheduled = Mutex<[Int64]>([])

    init(_ now: Int64) { self.now = Mutex(now) }

    var clock: EpisodeCountClock {
        EpisodeCountClock(now: { self.now.withLock { $0 } }, sleepUntil: { deadline in
            self.scheduled.withLock { $0.append(deadline) }
            while self.now.withLock({ $0 }) < deadline { try await Task.sleep(for: .milliseconds(1)) }
        })
    }

    func advance(to time: Int64) { now.withLock { $0 = time } }
}

@MainActor
@Test func relativeSidebarAndDraftCountsExpireWithoutADatabaseWrite() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let now: Int64 = 90_000_000
    let view = PodListDomain.View(id: "today", name: "Today",
        filter: .init(published: .lastDays(days: 1), text: "garden"), sort: .publishedDesc, limit: 1)
    var state = State.initial()
    state.views = [view]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [
        episode("unrelated", title: "Ocean", published: now - 86_400_000),
        episode("older", title: "Garden", published: now - 86_400_000 + 100),
        episode("newer", title: "Garden", published: now - 86_400_000 + 200)
    ])
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: now)
    let initialRevision = await db.libraryRevision()
    let sidebar = SidebarCounts()
    let input = SidebarCounts.Input(library: library, database: db)
    let clock = CountTestClock(now)
    var draft: Int?
    let sidebarTask = Task { await sidebar.run(input, library: library, clock: clock.clock) }
    let draftTask = Task {
        await observeDraftEpisodeCount(in: db, filter: view.filter, limit: view.limit, clock: clock.clock) { draft = $0 }
    }
    defer { sidebarTask.cancel(); draftTask.cancel() }

    try await waitForStage4b {
        sidebar.value(for: .view(view.id)).unobserved?.number == 1 && draft == 1 &&
            clock.scheduled.withLock { $0.count == 2 }
    }
    #expect(clock.scheduled.withLock { $0 } == [now + 201, now + 201])
    clock.advance(to: now + 200)
    #expect(sidebar.value(for: .view(view.id)).unobserved?.number == 1)
    #expect(draft == 1)
    clock.advance(to: now + 201)
    try await waitForStage4b { sidebar.value(for: .view(view.id)).unobserved?.number == 0 && draft == 0 }
    #expect(await db.libraryRevision() == initialRevision)
}

@MainActor
@Test func aStoreCountChangeReevaluatesOnlyItsSidebarRow() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.views = [
        .init(id: "all", name: "All episodes", filter: .init(), sort: .publishedDesc, limit: nil),
        .init(id: "progress", name: "In Progress", filter: .init(played: .inProgress), sort: .publishedDesc, limit: nil),
        .init(id: "starred", name: "Starred", filter: .init(starred: true), sort: .publishedDesc, limit: nil)
    ]
    state.playlists[0].entries = [.init(episodeId: "a", position: 0, positionAt: 0)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()

    var bodies = 0
    var rows: [Destination: Int] = [:]
    app.libraryWindowBodyEvaluated = { bodies += 1 }
    app.sidebarRowBodyEvaluated = { rows[$0, default: 0] += 1 }
    defer {
        app.libraryWindowBodyEvaluated = nil
        app.sidebarRowBodyEvaluated = nil
    }
    let controller = NSHostingController(rootView: PodListWindow(app: app, initialDestination: .views)
        .environment(\.scenePhase, .inactive))
    let host = NSWindow(contentViewController: controller)
    host.isReleasedWhenClosed = false
    host.setContentSize(NSSize(width: 1180, height: 760))
    defer { host.close() }
    func settle() async throws {
        for _ in 0..<8 {
            host.contentView?.superview?.layoutSubtreeIfNeeded()
            try await Task.sleep(for: .milliseconds(15))
        }
    }
    try await settle()
    try #require(rows[.view("all")] != nil && rows[.view("starred")] != nil && rows[.view("progress")] != nil)
    bodies = 0
    rows.removeAll()
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "a", position: 2, listenedAt: 1), at: 1)
    await app.reloadLocalState()
    try await settle()
    #expect(bodies == 0)
    #expect(Set(rows.keys) == [.view("progress")])
    #expect(!host.isVisible)
    await app.shutdownPlayback()
}
#endif

@MainActor
@Test func searchAndCountsOpenWhileTheLibraryWriterIsHeld() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    let db = try LocalDatabase(path: path, standalone: true)
    // Keep the write pending even when the full AppKit suite runs other work
    // on the main actor before this test gets a turn to release the lock.
    try await db.execute("PRAGMA busy_timeout = 60000")
    var state = State.initial()
    let view = PodListDomain.View(id: "garden", name: "Garden", filter: .init(text: "garden"), sort: .publishedDesc, limit: 1)
    state.views = [view]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode("a", title: "Garden Morning")])
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let input = SidebarCounts.Input(library: library, database: db)

    var writer: OpaquePointer?
    try #require(sqlite3_open_v2(path, &writer, SQLITE_OPEN_READWRITE, nil) == SQLITE_OK)
    defer { sqlite3_close(writer) }
    defer { sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) }
    try #require(sqlite3_exec(writer, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
    var writeFinished = false
    let write = Task {
        try await db.record(.setStar(episodeId: "a", starred: true), at: 1)
        writeFinished = true
    }
    defer { write.cancel() }
    // Give the writer actor the transaction before opening any reader.
    try await Task.sleep(for: .milliseconds(35))

    let sidebar = SidebarCounts()
    let sidebarTask = Task { await sidebar.run(input, library: library) }
    defer { sidebarTask.cancel() }
    let window = WindowModel()
    window.navigate(to: .search)
    window.search = "garden"
    let rows = StoreEpisodeRows()
    let searchTask = Task { await rows.run(.search("garden"), database: db, window: window) }
    defer { searchTask.cancel() }
    let draft = try await db.episodeStore.draftCount(filter: view.filter, limit: view.limit, now: 0, generation: 4)
    #expect(draft.value.count == 1 && draft.generation == 4)
    try await waitForStage4b({ sidebar.value(for: .view(view.id)).unobserved?.number == 1 && rows.id(at: 0) == "a" },
                            timeout: .seconds(10))
    #expect(!writeFinished)
    try #require(sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
    try await write.value
}

@MainActor
private final class MainQueueProbe {
    var phase = "sidebar opening"
    private(set) var samples = 0
    private(set) var largestDelay = Duration.zero
    private(set) var openingDelay = Duration.zero
    private(set) var slowestPhase = ""

    func record(_ posted: ContinuousClock.Instant) {
        samples += 1
        let delay = posted.duration(to: .now)
        if phase == "sidebar opening" { openingDelay = max(openingDelay, delay) }
        if delay > largestDelay {
            largestDelay = delay
            slowestPhase = phase
        }
    }
}

@MainActor
@Test func headlessSidebarAndSearchBenchmark() async throws {
    guard ProcessInfo.processInfo.environment["PODLIST_BENCH_EPISODE_LISTS"] == "1" else { return }
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)

    let now = EpisodeCountClock.system.now()
    var state = State.initial()
    for (id, filter) in [
        ("all", ViewFilter()), ("unplayed", .init(played: .unplayed)), ("progress", .init(played: .inProgress)),
        ("starred", .init(starred: true)), ("week", .init(published: .lastDays(days: 7))),
        ("text", .init(text: "garden")), ("short", .init(maxDuration: 900))
    ] {
        state.views.append(.init(id: id, name: id, filter: filter, sort: .publishedDesc, limit: nil))
    }
    state.playlists[0].entries = [.init(episodeId: "e89999", position: 0, positionAt: 0)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: (0..<300).map { subscription("s\($0)") }, episodes: [])
    for start in stride(from: 0, to: 90_000, by: 500) {
        let page = (start..<start + 500).map { id in
            var result = episode("e\(id)", subscriptionID: "s\(id % 300)", title: "Episode \(id)", published: now - 90_000 + Int64(id),
                                 duration: Double(id % 8_000))
            result.description = id % 337 == 0 ? "Seasonal garden report" : "Regular weekly discussion"
            return result
        }
        try await db.upsertLibrary(subscriptions: [], episodes: page)
    }
    while try await db.indexPendingEpisodes() != 0 {}
    try await db.upsertLibrary(subscriptions: [], episodes: [
        episode("pending", subscriptionID: "s0", title: "Garden pending", published: now)
    ])
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: now)
    let sidebar = SidebarCounts()
    let probe = MainQueueProbe()
    // Post from a background queue so timer wake-up jitter does not count as
    // time spent waiting for the main actor to service work.
    let heartbeat = DispatchSource.makeTimerSource(queue: .global(qos: .userInitiated))
    heartbeat.schedule(deadline: .now(), repeating: .milliseconds(1), leeway: .milliseconds(0))
    heartbeat.setEventHandler { @Sendable in
        let posted = ContinuousClock.now
        DispatchQueue.main.async { probe.record(posted) }
    }
    heartbeat.activate()
    defer { heartbeat.cancel() }
    let start = ContinuousClock.now
    let input = SidebarCounts.Input(library: library, database: db)
    let sidebarTask = Task { await sidebar.run(input, library: library) }
    defer { sidebarTask.cancel() }
    try await waitForStage4b { sidebar.value(for: .view("all")).unobserved?.number == 90_001 }
    let initialCounts = start.duration(to: .now)

    probe.phase = "sidebar refresh"
    let refresh = ContinuousClock.now
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e89999", position: 3, listenedAt: 1), at: 1)
    let commit = ContinuousClock.now
    try await waitForStage4b { sidebar.value(for: .view("progress")).unobserved?.number == 1 }
    print("Stage 4b sidebar, 7 Views + 1 Playlist: initial \(initialCounts), one-row refresh \(commit.duration(to: .now)) after a \(refresh.duration(to: commit)) write")

    for query in ["garden", "episode", "garden report", "ep"] {
        probe.phase = "Search \(query)"
        let window = WindowModel()
        window.navigate(to: .search)
        window.search = query
        let rows = StoreEpisodeRows()
        var first: Duration?
        let start = ContinuousClock.now
        let observer = rows.observe { update in
            if case .order = update, rows.count >= 40, first == nil { first = start.duration(to: .now) }
        }
        let searchTask = Task { await rows.run(.search(query), database: db, window: window) }
        defer { searchTask.cancel(); rows.stopObserving(observer) }
        try await waitForStage4b { first != nil && rows.totalCount != nil }
        let elapsed = try #require(first)
        print("Stage 4b Search '\(query)': first 40 \(elapsed), full \(rows.totalCount!) rows \(start.duration(to: .now))")
        #expect(elapsed < .milliseconds(100))
    }
    print("Stage 4b main-actor heartbeat, sidebar opening \(probe.openingDelay), maximum dispatch delay \(probe.largestDelay) during \(probe.slowestPhase), \(probe.samples) samples")
    #expect(probe.samples >= 10)
    #expect(probe.largestDelay < .milliseconds(16))
}
#endif
