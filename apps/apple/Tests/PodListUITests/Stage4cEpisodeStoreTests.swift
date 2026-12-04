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
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: now)
    let expected = library.playlistHistory(id, isTrashed: false)
    let query = EpisodeListQuery.history(id)
    let read = try await store.rows(query, range: 0..<500, generation: 1)
    #expect(read.value.map(\.id) == expected.rows.map(\.episode.id))
    #expect(read.value.map(\.title) == expected.rows.map(\.episode.title))
    #expect(read.value.map(\.finishedAt) == expected.rows.map(\.item.finishedAt))
    #expect(try await store.count(query, generation: 1).value == 140)

    let window = WindowModel()
    window.navigate(to: .playlist(id))
    window.showPlaylistTab(.history)
    window.scrollAnchor = RowAnchor(id: expected.rows[72].episode.id, index: 72)
    let source = StoreEpisodeRows()
    let task = Task { await source.run(query, database: db, window: window) }
    defer { task.cancel() }
    try await waitForStage4c { source.totalCount == 140 }
    source.selectAll()
    await source.waitForSelection()
    #expect(source.selection.ids == expected.episodes.ids)
    #expect(source.selectedIndexes.count == expected.rows.count)
    #expect(window.scrollAnchor?.id == expected.rows[72].episode.id)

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
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: now)
    let timeline = try await store.timeline(playlistID: id, trashed: false, now: now).value
    let legacyTimeline = library.playlistTimeline(id, isTrashed: false, at: now)
    let rendered = PlaylistTimelineProjection(timeline, at: now)
    #expect(rendered.ids == legacyTimeline.ids)
    #expect(rendered.rows.map(\.title) == legacyTimeline.rows.map(\.title))
    #expect(rendered.rows.map(\.canRewind) == legacyTimeline.rows.map(\.canRewind))
    for event in timeline.events.prefix(20) {
        let result = try await store.rewind(playlistID: id, target: event.moment, now: now).value
        #expect(result?.preview == TimelinePresentation.preview(state, playlistID: id, to: event.moment, at: now))
        if let result {
            for (id, title) in result.titles {
                #expect(title == library.episodeTitle(id))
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
                           title: ["Ámber", "New report", "Spring"][random.next(3)],
                           published: Int64(random.next(26)), duration: [nil, 30, 900][random.next(3)])
        item.description = ["Space notes", "Report", "Sea rings", "Escaped 50% _"][random.next(4)]
        return item
    }
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: feeds, episodes: episodes)
    let library = LibraryModel(snapshot: try await db.readLibrary(), deviceID: "test", now: 0)
    let sub = feeds[0]
    let expected = PodcastPageModel().page(library: library, feedURL: sub.feedUrl, publisher: nil)
    for search in ["", "amber", "report notes", "50% _", "absent"] {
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

@MainActor private func waitForStage4c(_ predicate: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let deadline = ContinuousClock.now + .seconds(10)
    while !predicate(), .now < deadline { try await Task.sleep(for: .milliseconds(2)) }
    try #require(predicate(), sourceLocation: sourceLocation)
}
#endif
