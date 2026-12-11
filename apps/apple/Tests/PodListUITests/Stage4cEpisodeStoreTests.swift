#if os(macOS)
import Foundation
import PodListData
import PodListDomain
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

@MainActor @Test func reviewMoveResolvesBoundaryAgainstWriterState() async throws {
    let db = try await fixtureDatabase()
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    try await db.record(.addEntry(playlistId: "default", episodeId: "t1", placement: .last), at: 1)
    try await db.record(.moveEntry(playlistId: "default", episodeId: "a", after: nil), at: 2)
    // The shown order had b before a. The writer has since moved a to the top.
    await editor.move(["t1"], playlistID: "default", before: "a")
    let order = try await db.loadState().playlists.first { $0.id == "default" }?.entries.map(\.episodeId)
    #expect(order?.prefix(2) == ["t1", "a"])
}

@MainActor @Test func reviewRewindRejectsPreviewChangedWhileConfirmationWaitsForWriter() async throws {
    let db = try await fixtureDatabase()
    var state = try await db.loadState()
    let id = state.activePlaylistId
    state.playlists[0].timeline = [.init(at: 100, episodeId: "a", position: 20)]
    state.playlists[0].history = [.init(episodeId: "b", finishedAt: 200)]
    state.episodeStates["b"] = .init(episodeId: "b", played: .init(at: 200, source: .playback(playlistId: id)), starred: false)
    try await db.saveState(state)
    let preview = try #require(try await db.episodeStore.rewind(playlistID: id, target: 100, now: 300).value?.preview)
    #expect(preview.unplayed == ["b"])
    let editor = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    let held = DispatchSemaphore(value: 0)
    defer { held.signal() }
    let entered = AsyncStream<Void>.makeStream()
    let preceding = Task {
        try await db.reversibleEditWithRevision(at: 400) { _ in
            entered.continuation.yield(())
            _ = held.wait(timeout: .now() + 45)
            return [.markPlayed(episodeId: "b", source: .user)]
        }
    }
    var iterator = entered.stream.makeAsyncIterator()
    _ = await iterator.next()
    let pending = Task { await editor.rewind(id, to: 100, confirming: preview) }
    try await waitForStage4c { editor.busy }
    held.signal()
    _ = try await preceding.value
    let result = await pending.value
    guard case let .changed(revised?) = result else { Issue.record("Expected a fresh confirmation"); return }
    #expect(revised.unplayed.isEmpty)
    #expect(try await db.loadState().playlists[0].history.count == 1)
    #expect(await editor.rewind(id, to: 100, confirming: revised) == .committed)
    #expect(try await db.loadState().episodeStates["b"]?.played?.source == .user)
}

@MainActor private func waitForStage4c(_ predicate: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let reached = try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2), predicate)
    try #require(reached, sourceLocation: sourceLocation)
}

#endif
