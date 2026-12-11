#if os(macOS)
import Foundation
@testable import PodListData
import PodListDomain
import SQLite3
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
final class CountTestClock: Sendable {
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
#endif
