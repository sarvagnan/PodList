#if os(macOS)
import AppKit
import Foundation
import PodListData
import PodListDomain
import SQLite3
import Testing
@testable import PodListUI

private struct ActivityFixtureRandom {
    var seed: UInt64

    mutating func next(_ limit: Int) -> Int {
        seed = seed &* 6_364_136_223_846_793_005 &+ 1
        return Int((seed >> 32) % UInt64(limit))
    }
}

@MainActor
@Test(arguments: [UInt64(13), 31, 97])
func historyMatchesPlaylistRules(seed: UInt64) async throws {
    let now: Int64 = 10_000_000
    var random = ActivityFixtureRandom(seed: seed)
    let episodes = (0..<64).map { index in episode("e-\(index)", title: "Episode \(index)", published: Int64(index)) }
    let ids = (0..<70).map { "e-\($0)" }
    var state = State.initial()
    let id = state.activePlaylistId
    state.playlists[0].history = (0..<140).map {
        HistoryItem(episodeId: ids[random.next(ids.count)], finishedAt: now - 140 + Int64($0 / 2))
    }
    state.playlists[0].timeline = (0..<80).map {
        TimelinePoint(at: now - 200 + Int64($0), episodeId: ids[random.next(ids.count)], position: Double(random.next(400)))
    }
    state.playlists[0].entries = ids.prefix(28).map { Entry(episodeId: $0, position: 2, positionAt: now) }
    for episode in episodes where random.next(2) == 0 {
        state.episodeStates[episode.id] = .init(episodeId: episode.id,
            played: .init(at: now, source: random.next(2) == 0 ? .user : .playback(playlistId: id)), starred: false)
    }
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let store = db.episodeStore
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: now)
    let expected = Array(state.playlists[0].history.reversed())
    let query = EpisodeListQuery.history(id)
    let read = try await store.rows(query, range: 0..<500, generation: 1)
    #expect(read.value.map(\.id) == expected.map(\.episodeId))
    #expect(read.value.map(\.title) == expected.map { library.row($0.episodeId).title })
    #expect(read.value.map(\.finishedAt) == expected.map(\.finishedAt))
    #expect(try await store.count(query, generation: 1).value == 140)

    let window = WindowModel()
    window.navigate(to: .playlist(id))
    window.showPlaylistTab(.history)
    window.scrollAnchor = RowAnchor(id: expected[72].episodeId, index: 72)
    let source = StoreEpisodeRows()
    let task = Task { await source.run(query, database: db, window: window) }
    defer { task.cancel() }
    try await waitForStage4c { source.totalCount == 140 }
    source.selectAll()
    await source.waitForSelection()
    var seen = Set<String>()
    let unique = expected.map(\.episodeId).filter { seen.insert($0).inserted }
    #expect(source.selection.ids == unique)
    #expect(source.selectedIndexes.count == expected.count)
    #expect(window.scrollAnchor?.id == expected[72].episodeId)

}

@MainActor
@Test(arguments: [UInt64(13), 31, 97])
func timelineAndRewindMatchPlaylistRules(seed: UInt64) async throws {
    let now: Int64 = 10_000_000
    var random = ActivityFixtureRandom(seed: seed)
    var state = State.initial()
    let id = state.activePlaylistId
    let episodes = (0..<64).map { episode("e-\($0)", title: "Episode \($0)", published: Int64($0)) }
    let ids = (0..<70).map { "e-\($0)" }
    state.playlists[0].history = (0..<140).map {
        .init(episodeId: ids[random.next(ids.count)], finishedAt: now - 140 + Int64($0 / 2))
    }
    state.playlists[0].timeline = (0..<80).map {
        .init(at: now - 200 + Int64($0), episodeId: ids[random.next(ids.count)], position: Double(random.next(400)))
    }
    state.playlists[0].entries = ids.prefix(28).map { .init(episodeId: $0, position: 2, positionAt: now) }
    for episode in episodes where random.next(2) == 0 {
        state.episodeStates[episode.id] = .init(episodeId: episode.id,
            played: .init(at: now, source: random.next(2) == 0 ? .user : .playback(playlistId: id)), starred: false)
    }
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let store = db.episodeStore
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: now)
    let timeline = try await store.timeline(playlistID: id, trashed: false, now: now).value
    let playlist = state.playlists[0]
    let expected = TimelinePresentation.events(playlist, now: now)
    let rendered = PlaylistTimelineProjection(timeline)
    #expect(rendered.ids == expected.map(\.id))
    #expect(rendered.rows.map(\.title) == expected.map { library.row($0.episodeID).title })
    #expect(rendered.rows.map(\.canRewind) == expected.map { TimelineRules.pointAt(playlist, to: $0.moment) != nil })
    #expect(Set(rendered.rows.map(\.id)).count == expected.count)
    for event in timeline.events.prefix(20) {
        let result = try await store.rewind(playlistID: id, target: event.moment, now: now).value
        #expect(result?.preview == TimelinePresentation.preview(state, playlistID: id, to: event.moment, at: now))
        if let result {
            for (id, title) in result.titles {
                #expect(title == library.row(id).title)
            }
        }
    }
}

@MainActor
@Test(arguments: [UInt64(11), 29, 71])
func podcastStoreMatchesCataloguePage(seed: UInt64) async throws {
    var random = ActivityFixtureRandom(seed: seed)
    let feeds = [subscription(), subscription("other", title: "Other")]
    let episodes = (0..<160).map { index in
        var item = episode("e-\(index)", subscriptionID: feeds[random.next(2)].id,
                           title: ["Ámber", "New report", "Spring", "👩🏽‍💻"][random.next(4)],
                           published: Int64(random.next(26)), duration: [nil, 30, 900][random.next(3)])
        item.description = ["Space notes", "Report", "Sea rings", "Escaped 50% _"][random.next(4)]
        return item
    }
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: feeds, episodes: episodes)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test", now: 0)
    let sub = feeds[0]
    let expected = PodcastPageModel().page(library: library, feedURL: sub.feedUrl, publisher: nil)
    for search in ["", "amber", "report notes", "50% _", "absent", "👩", "👩🏽‍💻"] {
        let query = EpisodeListQuery.podcast(sub.id, search: search)
        let wanted = expected.rows(search: search)
        let store = db.episodeStore
        let result = try await store.rows(query, range: 0..<500, generation: 1)
        #expect(result.value.map(\.id) == wanted.ids)
        #expect(result.value.map(\.title) == wanted.episodes.map(\.title))
        #expect(result.value.map(\.duration) == wanted.episodes.map(\.duration))
        #expect(try await store.count(query, generation: 1).value == wanted.episodes.count)

        let window = WindowModel()
        window.navigate(to: .subscription(sub.id))
        window.search = search
        let source = StoreEpisodeRows()
        let task = Task { await source.run(query, database: db, window: window) }
        defer { task.cancel() }
        try await waitForStage4c { source.totalCount == wanted.episodes.count }
        source.selectAll()
        await source.waitForSelection()
        #expect(source.selection.ids == wanted.ids)
    }
}

@MainActor
@Test func playlistStoreKeepsEntryIdentityAcrossReorderAndReadsTrashPlaceholders() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    let id = state.activePlaylistId
    let entries = ["a", "b", "pending"].map { Entry(episodeId: $0, position: 4, positionAt: 0) }
    state.playlists[0].entries = entries
    var trashed = state.playlists[0]
    trashed.id = "archived"
    trashed.cursor = "pending"
    state.trash = [.init(playlist: trashed, deletedAt: 1)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b")])
    let store = db.episodeStore
    let archived = try await store.firstScreen(.archivedPlaylist(trashed.id, search: "pending sync"), size: 40, generation: 0)
    #expect(archived.value.map(\.id) == ["pending"])
    #expect(archived.value.first?.isCursor == true)
    #expect(archived.value.first?.isPlaceholder == true)

    let window = WindowModel()
    window.navigate(to: .playlist(id))
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.playlist(id), database: db, window: window) }
    defer { task.cancel() }
    try await waitForStage4c { rows.totalCount == 3 }
    rows.select([2])
    let copy = rows.selectionSnapshot(in: [2])
    try await db.record(.moveEntry(playlistId: id, episodeId: "pending", after: nil), at: 2)
    try await waitForStage4c { rows.id(at: 0) == "pending" }
    await rows.waitForSelection()
    #expect(rows.selectedIndexes == [0])
    #expect(try await copy.resolve(using: store, generation: 0) == ["pending"])
    let reading = try #require(await rows.readingRows(0..<3))
    #expect(reading[0]?.id == "pending")
    #expect(reading[0]?.title == "Episode details pending sync")
    #expect(reading[0]?.ordinal == "1")
}

@MainActor
@Test func stage4cDestinationsReadWhileTheWriterIsHeld() async throws {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: url) }
    let path = url.appendingPathComponent("library.sqlite").path
    let db = try LocalDatabase(path: path, standalone: true)
    try await db.execute("PRAGMA busy_timeout = 30000")
    var state = State.initial()
    let id = state.activePlaylistId
    state.playlists[0].entries = [.init(episodeId: "a", position: 2, positionAt: 1)]
    state.playlists[0].history = [.init(episodeId: "a", finishedAt: 2)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let previousRevision = await db.libraryRevision()
    try await db.record(.setStar(episodeId: "a", starred: true), at: 2)
    var writer: OpaquePointer?
    try #require(sqlite3_open_v2(path, &writer, SQLITE_OPEN_READWRITE, nil) == SQLITE_OK)
    defer { sqlite3_close(writer) }
    try #require(sqlite3_exec(writer, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
    defer { sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) }
    var completed = false
    var holding = true
    let write = Task {
        // Keep the write pending until this test rolls back. Its busy timeout is wall-clock
        // time, which parallel window layout on the main actor can use up before these reads end.
        while true {
            do {
                try await db.record(.setStar(episodeId: "a", starred: false), at: 3)
                break
            } catch let failure as DatabaseFailure where holding && !Task.isCancelled &&
                failure.description == "database is locked" {}
        }
        completed = true
    }
    defer { write.cancel() }
    try await Task.sleep(for: .milliseconds(35))
    for query in [EpisodeListQuery.playlist(id), .history(id), .podcast(subscription().id)] {
        let source = StoreEpisodeRows()
        let window = WindowModel()
        let task = Task { await source.run(query, database: db, window: window) }
        defer { task.cancel() }
        try await waitForStage4c { source.totalCount == 1 }
        #expect(source.episode(at: 0).id == "a")
        #expect(await source.readingRows(0..<1)?[0]?.id == "a")
        #expect(!completed)
    }
    #expect(try await db.episodeStore.timeline(playlistID: id, trashed: false, now: 3).value.events.count == 1)
    var plannedSubscriptions: Set<String>?
    let plan = Task { plannedSubscriptions = try await db.downloadScope(since: previousRevision).subscriptions }
    defer { plan.cancel() }
    try await waitForStage4c { plannedSubscriptions != nil }
    try await plan.value
    #expect(plannedSubscriptions == [subscription().id])
    #expect(!completed)
    holding = false
    try #require(sqlite3_exec(writer, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
    try await write.value
}

@MainActor
@Test(.enabled(if: ProcessInfo.processInfo.environment["PODLIST_STAGE4C_BENCH"] == "1"))
func stage4cSyntheticFirstScreenBenchmark() async throws {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: url) }
    let db = try LocalDatabase(path: url.appendingPathComponent("library.sqlite").path, standalone: true)
    var state = State.initial()
    let id = state.activePlaylistId
    state.playlists[0].entries = (0..<5_000).map { Entry(episodeId: "bench-\($0)", position: 0, positionAt: 0) }
    state.playlists[0].history = (0..<5_000).map { HistoryItem(episodeId: "bench-\($0)", finishedAt: Int64($0)) }
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription(), subscription("other", title: "Other")], episodes: [])
    for start in stride(from: 0, to: 90_000, by: 3_000) {
        let page = (start..<start + 3_000).map { index in
            episode("bench-\(index)", subscriptionID: index < 5_000 ? subscription().id : "other",
                    title: "Episode \(index)", published: Int64(index), duration: 200)
        }
        try await db.upsertLibrary(subscriptions: [], episodes: page)
    }
    for (name, query, destination, tab) in [
        ("Playlist", EpisodeListQuery.playlist(id), Destination.playlist(id), PlaylistTab.entries),
        ("History", .history(id), .playlist(id), .history),
        ("Podcast", .podcast(subscription().id), .subscription(subscription().id), .entries)
    ] {
        let window = WindowModel()
        window.navigate(to: destination)
        if tab == .history { window.showPlaylistTab(tab) }
        let rows = StoreEpisodeRows()
        let probe = FirstScreenMainQueueProbe()
        let timer = DispatchSource.makeTimerSource(queue: .global(qos: .userInitiated))
        timer.schedule(deadline: .now(), repeating: .milliseconds(1), leeway: .milliseconds(0))
        timer.setEventHandler { @Sendable in
            let posted = ContinuousClock.now
            DispatchQueue.main.async { probe.measure(posted) }
        }
        timer.activate()
        defer { timer.cancel() }
        let start = ContinuousClock.now
        var first: Duration?
        let observer = rows.observe { update in
            if case .order = update, rows.count >= 40, first == nil { first = start.duration(to: .now) }
        }
        defer { rows.stopObserving(observer) }
        let task = Task { await rows.run(query, database: db, window: window) }
        defer { task.cancel() }
        try await waitForStage4c { first != nil && rows.totalCount == 5_000 }
        let elapsed = try #require(first)
        print("Stage 4c \(name): first 40 \(elapsed), peak main queue delay \(probe.peak)")
        #expect(elapsed < .milliseconds(100))
        #expect(probe.peak < .milliseconds(16))
    }
}

@MainActor
private final class FirstScreenMainQueueProbe {
    private(set) var peak = Duration.zero

    func measure(_ posted: ContinuousClock.Instant) {
        peak = max(peak, posted.duration(to: .now))
    }
}

@MainActor private func waitForStage4c(_ predicate: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let reached = try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2), predicate)
    try #require(reached, sourceLocation: sourceLocation)
}
@MainActor @Test func reviewLocalPublisherSelectionSuppliesEpisodeMenuMetadata() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    var imported = episode()
    imported.websiteUrl = "https://example.test/publisher/alpha"
    let retained = subscription(removed: true)
    try await db.upsertLibrary(subscriptions: [retained], episodes: [imported])
    try await db.record(.addEntry(playlistId: "default", episodeId: imported.id, placement: .last), at: 1)
    let library = LibraryModel(snapshot: try await db.readLibraryMetadata(), deviceID: "test")
    let catalogue = try await db.episodeStore.podcastCatalogue(retained.id).value
    let list = await PodcastPageRows.publisherRows(nil, catalogue: catalogue, subscribed: false, search: "",
        header: .init(title: retained.title, artworkURL: nil, author: "", description: ""), library: library)
    let window = WindowModel()
    window.beginPodcastPage(retained.feedUrl)
    window.selection = [imported.id]
    let source = PodcastEpisodeSelectionSource()
    source.list = list
    source.selection = await PodcastPageSelection.prepare(list, ids: window.selection, library: library, store: db.episodeStore)
    let selected = LibraryEpisodeSelection(window: window, library: library, deletedPlaylist: nil,
                                           podcastEpisodes: source, stored: nil).resolve()
    #expect(selected.commandIDs == [imported.id])
    #expect(selected.commandMetadata?.shareURL?.absoluteString == imported.websiteUrl)
    #expect(selected.commandMetadata?.chapters.map(\.chapter) == imported.chapters)
    // The larger-text List's mouse-down bridge resolves the same local row.
    let hit = list.contextMenuEpisodes(at: 0, selected: [])
    #expect(hit.first?.localID == imported.id && hit.first?.hasChapters == true)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    let actions = EpisodeMenuActions(ids: selected.commandIDs, library: library, editing: nil, presentation: nil,
        app: app, origin: nil, commandMetadata: selected.commandMetadata)
    #expect(actions.items.contains { if case .submenu("Play Chapter", true, _) = $0 { true } else { false } })
    #expect(actions.items.contains { if case .button("Copy Link", true, _, _) = $0 { true } else { false } })
}

#endif
