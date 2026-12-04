import Foundation
import PodListDomain
import Testing
@testable import PodListData

#if DEBUG
@Test func cachedEpisodeCountsTrackOnlyChangedDependencies() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let source = Subscription(id: "s", feedUrl: "https://example.test/feed", title: "Podcast",
                              author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    let other = Subscription(id: "t", feedUrl: "https://example.test/other", title: "Another Podcast",
                             author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    var episode = Episode(id: "e", subscriptionId: "s", guid: "guid", title: "Alpha", description: "", published: 100,
                          duration: 50, audioUrl: "https://example.test/audio", artwork: nil, chapters: [], audioUpdatedAt: nil)
    try await db.upsertLibrary(subscriptions: [source, other], episodes: [episode])
    try await db.recordAll([
        .createPlaylist(playlistId: "other", name: "Other", clearOnPlayed: false),
        .setClearOnPlayed(playlistId: defaultPlaylistId, clearOnPlayed: false)
    ], at: 0)

    let requests: [EpisodeCountRequest] = [
        .view("all", filter: .init(), limit: nil),
        .view("played", filter: .init(played: .played), limit: nil),
        .view("progress", filter: .init(played: .inProgress), limit: nil),
        .view("starred", filter: .init(starred: true), limit: nil),
        .view("outside", filter: .init(notInAnyPlaylist: true), limit: nil),
        .view("text", filter: .init(text: "garden"), limit: nil),
        .view("length", filter: .init(minDuration: 100), limit: nil),
        .view("relative", filter: .init(published: .lastDays(days: 1)), limit: nil),
        .view("other", filter: .init(podcasts: .init(mode: .include, subscriptionIds: ["t"])), limit: nil),
        .playlist(defaultPlaylistId), .playlist("other")
    ]
    let store = db.episodeStore
    var totals = try await store.counts(requests, now: 0, generation: 1).value
    var queries = try await store.countQueryExecutions()
    #expect(queries == requests.count)
    #expect(totals[.view("all")] == 1)
    func refresh(_ recomputed: Int, changing expected: [EpisodeCountID: Int] = [:], now: Int64 = 0,
                 at location: SourceLocation = #_sourceLocation) async throws {
        totals.merge(expected) { _, next in next }
        let result = try await store.counts(requests, now: now, generation: 1)
        #expect(result.value == totals, sourceLocation: location)
        queries += recomputed
        #expect(try await store.countQueryExecutions() == queries, sourceLocation: location)
    }

    try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "e", placement: .last), at: 1)
    try await refresh(2, changing: [.playlist(defaultPlaylistId): 1, .view("outside"): 0])
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e", position: 2, listenedAt: 2), at: 2)
    try await refresh(1, changing: [.view("progress"): 1])
    try await db.record(.reportPosition(playlistId: defaultPlaylistId, episodeId: "e", position: 3, listenedAt: 3), at: 3)
    try await refresh(0)
    try await db.record(.setStar(episodeId: "e", starred: true), at: 4)
    try await refresh(1, changing: [.view("starred"): 1])
    try await db.record(.markPlayed(episodeId: "e", source: .user), at: 5)
    try await refresh(2, changing: [.view("played"): 1, .view("progress"): 0])
    try await db.record(.renamePlaylist(playlistId: "other", name: "Renamed"), at: 6)
    try await refresh(0)

    episode.description = "The garden"
    try await db.upsertLibrary(subscriptions: [], episodes: [episode])
    try await refresh(1, changing: [.view("text"): 1])
    while try await db.indexPendingEpisodes() != 0 {}
    try await refresh(0)
    episode.duration = 100
    try await db.upsertLibrary(subscriptions: [], episodes: [episode])
    try await refresh(1, changing: [.view("length"): 1])
    episode.published = 200
    try await db.upsertLibrary(subscriptions: [], episodes: [episode])
    try await refresh(1)

    var added = episode
    added.id = "added"
    added.guid = "other"
    added.subscriptionId = "t"
    added.description = ""
    added.duration = 50
    try await db.upsertLibrary(subscriptions: [], episodes: [added])
    try await refresh(9, changing: [.view("all"): 2, .view("other"): 1, .view("outside"): 1, .view("relative"): 2])

    var renamed = source
    renamed.title = "Garden podcast"
    try await db.upsertLibrary(subscriptions: [renamed], episodes: [])
    try await refresh(1)
    renamed.unsubscribedAt = 3
    try await db.upsertLibrary(subscriptions: [renamed], episodes: [])
    try await refresh(8)
    try await db.record(.setStar(episodeId: "e", starred: false), at: 7)
    try await refresh(8, changing: [.view("starred"): 0])
    try await db.record(.removeEntry(playlistId: defaultPlaylistId, episodeId: "e"), at: 8)
    try await refresh(9, changing: [
        .view("all"): 1, .view("played"): 0, .view("text"): 0, .view("length"): 0,
        .view("relative"): 1, .playlist(defaultPlaylistId): 0
    ])
    renamed.unsubscribedAt = nil
    try await db.upsertLibrary(subscriptions: [renamed], episodes: [])
    try await refresh(8, changing: [
        .view("all"): 2, .view("played"): 1, .view("outside"): 2, .view("text"): 1,
        .view("length"): 1, .view("relative"): 2
    ])

    // Unknown raw writes and a lagging reader must still return correct counts.
    try await db.execute("DELETE FROM episode WHERE id = 'added'")
    try await refresh(9, changing: [.view("all"): 1, .view("other"): 0, .view("outside"): 1, .view("relative"): 1])
    for _ in 0..<65 { try await db.upsertLibrary(subscriptions: [], episodes: []) }
    try await refresh(requests.count)
    try await refresh(0, now: 86_400_200)
    try await refresh(1, changing: [.view("relative"): 0], now: 86_400_201)
    var revised = requests
    revised[0] = .view("all", filter: .init(), limit: 0)
    totals[.view("all")] = 0
    #expect(try await store.counts(revised, now: 86_400_201, generation: 2).value == totals)
    #expect(try await store.countQueryExecutions() == queries + 1)
}
#endif
