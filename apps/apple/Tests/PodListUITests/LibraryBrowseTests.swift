import Foundation
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

/// The browse tree shared by the iPhone and iPad sidebar, tvOS and CarPlay.
@Test func browseSectionsFollowTheRequestedOrderAndTheLibrarysOwn() {
    var state = fixtureState()
    state.playlists.append(Playlist(id: "commute", name: "Commute", isDefault: false, clearOnPlayed: false,
                                    entries: [], cursor: nil, history: [], timeline: []))
    let subscriptions = [subscription("u", title: "universe"), subscription("s", title: "Science"),
                         subscription("removed", title: "Archive", removed: true), subscription("t", title: "Talk")]

    let carPlay = LibraryBrowse.sections([.playlists, .views], state: state, subscriptions: subscriptions)
    #expect(carPlay.map(\.kind) == [.playlists, .views])
    #expect(carPlay[0].items.map(\.destination) == [.playlist(state.activePlaylistId), .playlist("commute")])
    #expect(carPlay[0].items.map(\.active) == [true, false])
    #expect(carPlay[1].items.map(\.title) == ["All Episodes", "Unplayed"])
    #expect(carPlay[1].items.map(\.destination) == [.view("all"), .view("unplayed")])

    let phone = LibraryBrowse.sections([.views, .playlists, .subscriptions], state: state, subscriptions: subscriptions)
    #expect(phone.map(\.title) == ["Views", "Playlists", "Subscriptions"])
    // By title, ignoring case, without unsubscribed podcasts.
    #expect(phone[2].items.map(\.title) == ["Science", "Talk", "universe"])
    #expect(phone[2].items.matchingPodcasts("SCIÉ").map(\.destination) == [.subscription("s")])
    #expect(phone[2].items.matchingPodcasts("Archive").isEmpty)
    #expect(phone[2].items.map(\.destination) == [.subscription("s"), .subscription("t"), .subscription("u")])
}

@Test func onlyViewsPlaylistsAndSubscriptionsHaveEpisodeLists() {
    let state = fixtureState()
    let active = state.activePlaylistId
    #expect(LibraryBrowse.query(.view("unplayed"), state: state, now: 5) == .view(state.views[1], now: 5))
    #expect(LibraryBrowse.query(.playlist(active), state: state, now: 5) == .playlist(active))
    #expect(LibraryBrowse.query(.subscription("s"), state: state, now: 5) == .podcast("s"))
    for destination: Destination in [.view("gone"), .playlist("gone"), .views, .subscriptions, .search, .trash] {
        #expect(LibraryBrowse.query(destination, state: state, now: 5) == nil)
    }
}

#if os(macOS)
@Test func upNextLocatesTheLoadedEpisodeEvenWhenTheCursorHasMoved() throws {
    let state = fixtureState()
    let playlist = try #require(state.playlists.first { $0.id == state.activePlaylistId })
    let lookup = PlaylistEntryLookup(playlist)
    let loaded = PlaybackQueueTarget(playlistID: playlist.id, episodeID: "b")
    let summary = PlaybackQueueSummary(lookup, loaded: loaded)
    #expect(summary.currentID == "b")
    #expect(summary.countText == "Episode 1 of 3")
    #expect(PlaybackQueueSummary(lookup, loaded: nil).compactCountText == "2 of 3")
    for target in [PlaybackQueueTarget(playlistID: "other", episodeID: "a"),
                   PlaybackQueueTarget(playlistID: playlist.id, episodeID: "removed")] {
        let missing = PlaybackQueueSummary(lookup, loaded: target)
        #expect(missing.currentID == nil)
        #expect(missing.countText == "3 episodes")
    }
}
#endif

@MainActor
@Test func playlistEpisodesKeepEntryOrderAndPlayInTheirPlaylist() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let active = library.state.activePlaylistId
    let list = BrowseEpisodeList()

    await list.load(.playlist(active), state: library.state, now: library.now, store: db.episodeStore)
    #expect(list.episodes.map(\.id) == ["b", "a", "pending"])
    #expect(list.episodes.allSatisfy { $0.playlistID == active })
    #expect(list.episodes.map(\.isPlaceholder) == [false, false, true])
    #expect(list.episodes.map(\.played) == [true, false, false])
    #expect(list.episodes.map(\.starred) == [true, false, false])
    #expect(list.episodes[1].title == "Alpha")
    #expect(list.episodes[1].detail.hasPrefix("Science · "))
    #expect(list.episodes[1].detail.hasSuffix(" · 5:00"))
    #expect(!list.loading && !list.failed)

    let all = library.state.views[0]
    await list.load(.view(all.id), state: library.state, now: library.now, store: db.episodeStore)
    #expect(list.episodes.map(\.id) == library.viewEpisodes(all).map(\.id))
    #expect(!list.episodes.map(\.id).contains("orphan"))
    #expect(list.episodes.allSatisfy { $0.playlistID == nil })

    await list.load(.trash, state: library.state, now: library.now, store: db.episodeStore)
    #expect(list.episodes.isEmpty && !list.loading)
}

@Test func notesSupplyChaptersWithoutOverwritingPublisherData() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.saveState(fixtureState())
    var supplied = episode()
    supplied.description = "<p>00:00 Intro<br/>1:05 Questions</p>"
    var fallback = episode("b")
    fallback.description = supplied.description
    fallback.chapters = []
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [supplied, fallback])
    let a = try await db.episodeStore.detail("a").value
    let b = try await db.episodeStore.detail("b").value
    #expect(a?.episode.chapters == supplied.chapters)
    #expect(b?.episode.chapters.map(\.title) == ["Intro", "Questions"])
    #expect(b?.episode.chapters.map(\.start) == [0, 65])
    let stored = try await db.readCatalogueFixture()
    #expect(stored.episodes.first { $0.id == "b" }?.chapters.isEmpty == true)
}

@Test func episodeDetailsAreReadAsPlainTextWithTheirPodcast() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(snapshot: try await db.readLibraryMetadata(), deviceID: "this")
    let details = await BrowseEpisodeList.details("a", store: db.episodeStore, library: library)
    #expect(details?.title == "Alpha")
    #expect(details?.podcast == "Science")
    #expect(details?.notes == "Notes & details ©")
    #expect(details?.artworkURL == URL(string: "https://example.com/podcast.png"))
    #expect(await BrowseEpisodeList.details("missing", store: db.episodeStore, library: library) == nil)
    // An Episode from an unsubscribed podcast keeps its podcast and artwork.
    let orphan = await BrowseEpisodeList.details("orphan", store: db.episodeStore, library: library)
    #expect(orphan?.podcast == "Science")
    #expect(orphan?.artworkURL == URL(string: "https://example.com/podcast.png"))
}

@Test func selectionFollowsTheDestinationThroughARebuild() {
    var state = fixtureState()
    let id = state.activePlaylistId
    state.playlists.append(Playlist(id: "commute", name: "Commute", isDefault: false, clearOnPlayed: false,
                                    entries: [], cursor: nil, history: [], timeline: []))
    let before = LibraryBrowse.sections([.views, .playlists], state: state, subscriptions: [])
    let held = LibraryBrowse.item(.playlist("commute"), in: before)
    #expect(held?.active == false)

    // Playing an Entry makes its Playlist active; a sync can rename it.
    state.activePlaylistId = "commute"
    state.playlists[1].name = "Drive"
    let after = LibraryBrowse.sections([.views, .playlists], state: state, subscriptions: [])
    let rebuilt = LibraryBrowse.item(.playlist("commute"), in: after)
    #expect(rebuilt?.destination == .playlist("commute"))
    #expect(rebuilt?.title == "Drive")
    #expect(rebuilt?.active == true)
    #expect(LibraryBrowse.item(.playlist(id), in: after)?.active == false)
    #expect(LibraryBrowse.item(.playlist("gone"), in: after) == nil)
    #expect(LibraryBrowse.item(nil, in: after) == nil)
}

@Test func carPlayItemLimitCoversEverySection() {
    var state = fixtureState()
    state.playlists += (0..<13).map {
        Playlist(id: "p\($0)", name: "P\($0)", isDefault: false, clearOnPlayed: false, entries: [], cursor: nil, history: [], timeline: [])
    }
    let sections = LibraryBrowse.sections([.playlists, .views], state: state, subscriptions: [])
    #expect(sections.map(\.items.count) == [14, 2])
    #expect(LibraryBrowse.capped(sections, total: 15).map(\.items.count) == [14, 1])
    #expect(LibraryBrowse.capped(sections, total: 12).map(\.kind) == [.playlists])
    #expect(LibraryBrowse.capped(sections, total: 12).flatMap(\.items).count == 12)
    #expect(LibraryBrowse.capped(sections, total: 100) == sections)
}

@Test func newEpisodesAndPlayedMarksReloadAnOpenList() async throws {
    let db = try await fixtureDatabase()
    let start = await db.libraryRevision()
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode("new", title: "New", published: 900)])
    let inserted = await db.libraryChanges(since: start, publishedOnly: true)
    #expect(LibraryBrowse.reloads(inserted, entries: false))

    let afterInsert = await db.libraryRevision()
    try await db.record(.markPlayed(episodeId: "a", source: .user), at: 1)
    let played = await db.libraryChanges(since: afterInsert, publishedOnly: true)
    #expect(LibraryBrowse.reloads(played, entries: false))
    #expect(LibraryBrowse.reloads(.reset(to: 0), entries: false))
    #expect(!LibraryBrowse.reloads(.changes(through: 0, []), entries: true))
}

@MainActor
@Test func anOpenListShowsNewEpisodesAndReversibleEdits() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(snapshot: try await db.readLibraryMetadata(), deviceID: "this")
    let all = library.state.views[0]
    let list = BrowseEpisodeList()
    let follow = Task { await list.follow(.view(all.id), state: library.state, now: library.now, database: db) }
    defer { follow.cancel() }
    #expect(try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2)) { list.episodes.contains { $0.id == "a" } })

    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode("new", title: "New", published: 900)])
    #expect(try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2)) { list.episodes.first?.id == "new" })
    let editing = PlaylistEditingModel(database: db, drafts: PlaylistDrafts(scope: UUID().uuidString))
    #expect(await editing.setStar(["a"], starred: true))
    #expect(editing.undoTitle == "Undo Star")
    #expect(try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2)) {
        list.episodes.first { $0.id == "a" }?.starred == true
    })
    #expect(await editing.markPlayed(["a"], played: true))
    #expect(editing.undoTitle == "Undo Mark Played")
    #expect(try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2)) {
        list.episodes.first { $0.id == "a" }?.played == true
    })
    #expect(try await db.outbox().map(\.change) == [
        .setStar(episodeId: "a", starred: true), .markPlayed(episodeId: "a", source: .user)
    ])

    await editing.reverse()
    await editing.reverse()
    #expect(editing.redoTitle == "Redo Star")
    #expect(try await waitForMainActor(budget: .seconds(30), poll: .milliseconds(2)) {
        guard let row = list.episodes.first(where: { $0.id == "a" }) else { return false }
        return !row.played && !row.starred
    })
}

@MainActor
@Test func rowsNeverOutliveASwitchToAnotherDestination() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(snapshot: try await db.readLibraryMetadata(), deviceID: "this")
    let list = BrowseEpisodeList()
    await list.load(.playlist(library.state.activePlaylistId), state: library.state, now: library.now, store: db.episodeStore)
    #expect(!list.episodes.isEmpty)
    await list.load(.view("gone"), state: library.state, now: library.now, store: db.episodeStore)
    #expect(list.destination == .view("gone"))
    #expect(list.episodes.isEmpty && !list.loading && !list.failed)
}

@MainActor @Test(arguments: [0, 200, 201, 511])
func phonePagesThroughTheCatalogueWithoutTruncation(count: Int) async throws {
    let db = try LocalDatabase(path: ":memory:")
    let rows = (0..<count).map { episode("e\($0)", title: "Match \($0)", published: Int64($0 + 1)) }
    var state = fixtureState()
    state.playlists[0].entries = rows.map { Entry(episodeId: $0.id, position: 0, positionAt: 0) }
    state.playlists[0].cursor = rows.first?.id
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: rows)
    let list = BrowseEpisodeList()
    for destination in [Destination.view("all"), .subscription("s"), .playlist(state.activePlaylistId), .search] {
        let text = destination == .search ? "Match" : ""
        await list.load(destination, state: state, now: 1, store: db.episodeStore, search: text)
        #expect(list.episodes.count == min(200, count))
        #expect(list.hasMore == (count > 200))
        for _ in 0..<3 where list.hasMore { await list.loadMore(store: db.episodeStore) }
        let ids = rows.map(\.id)
        #expect(list.episodes.map(\.id) == (destination == .playlist(state.activePlaylistId) ? ids : Array(ids.reversed())))
        #expect(!list.failed && !list.hasMore)
    }
}

@MainActor @Test func phonePagingRebasesWhenANewEpisodeChangesOffsets() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let rows = (0..<240).map { episode("e\($0)", published: Int64($0 + 1)) }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: rows)
    let list = BrowseEpisodeList()
    await list.load(.subscription("s"), state: fixtureState(), now: 1, store: db.episodeStore)
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("new", published: 500)])
    await list.loadMore(store: db.episodeStore)
    #expect(list.episodes.map(\.id) == ["new"] + rows.reversed().map(\.id))
    let restored = BrowseEpisodeList()
    await restored.load(.subscription("s"), state: fixtureState(), now: 1, store: db.episodeStore, restoring: "e2")
    #expect(restored.episodes == list.episodes)
    await list.load(.search, state: fixtureState(), now: 1, store: db.episodeStore, search: "unmatched")
    #expect(list.episodes.isEmpty && !list.hasMore)
}

@Test func phoneTabsRestoreIndependentHistoriesAndRespectWidePaneChoices() throws {
    var navigation = PhoneNavigation()
    navigation[.views].open(.view("all"))
    navigation[.views].anchor = "a"
    navigation[.views].inspect("b")
    navigation[.search].search = "Science"
    navigation.showPlaylist("default")
    let data = try JSONEncoder().encode(navigation)
    var restored = try JSONDecoder().decode(PhoneNavigation.self, from: data)
    #expect(restored == navigation)
    #expect(restored.tab == .playlists)
    #expect(restored[.views].compactPath == [.list(.view("all")), .episode("b")])
    restored[.views].compactPath.removeLast()
    #expect(restored[.views].anchor == "a" && restored[.views].sidebarHidden)
    restored[.views].inspect("a")
    restored[.views].showSidebar()
    #expect(restored[.views].episodeID == nil && !restored[.views].sidebarHidden)
    restored[.playlists].open(.playlist("removed"))
    restored.reconcile(LibraryBrowse.sections([.views, .playlists], state: fixtureState(), subscriptions: []))
    #expect(restored[.playlists].compactPath.isEmpty)
    #expect(restored[.views].destination == .view("all") && restored[.search].search == "Science")
}

@Test func phoneKeepsAnOpenPodcastAfterUnsubscribeUntilBack() {
    var navigation = PhoneNavigation()
    navigation.tab = .library
    navigation[.library].open(.subscription("science"))
    navigation[.library].search = "stars"
    let sections = LibraryBrowse.sections([.subscriptions], state: fixtureState(), subscriptions: [])
    navigation.reconcile(sections) { $0 == "science" }
    #expect(navigation[.library].compactPath == [.list(.subscription("science"))])
    #expect(navigation[.library].search == "stars")
    navigation[.library].compactPath.removeLast()
    navigation.reconcile(sections) { $0 == "science" }
    #expect(navigation[.library].destination == nil)
    navigation[.library].open(.subscription("gone"))
    navigation.reconcile(sections) { $0 == "science" }
    #expect(navigation[.library].compactPath.isEmpty)
}

@MainActor @Test func phoneFailedAppendRetainsItsPageAndCanRetry() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let rows = (0..<201).map { episode("e\($0)", published: Int64($0 + 1)) }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: rows)
    let list = BrowseEpisodeList()
    await list.load(.subscription("s"), state: fixtureState(), now: 1, store: db.episodeStore)
    let firstPage = list.episodes
    // Temporarily shadow the in-memory table to force a SQL read failure.
    try await db.execute("CREATE TEMP VIEW episode AS SELECT * FROM unavailable_fixture")
    await list.loadMore(store: db.episodeStore)
    #expect(list.failed && !list.loading && list.hasMore)
    #expect(list.episodes == firstPage)
    try await db.execute("DROP VIEW temp.episode")
    await list.loadMore(store: db.episodeStore)
    #expect(!list.failed && !list.loading && !list.hasMore)
    #expect(list.episodes.map(\.id) == rows.reversed().map(\.id))
}

@MainActor @Test func phonePodcastSearchDoesNotMixShowsWithTheSameTitle() async throws {
    let db = try await fixtureDatabase()
    let list = BrowseEpisodeList()
    for (id, expected) in [("s", ["a"]), ("t", ["t1"])] {
        await list.load(.subscription(id), state: fixtureState(), now: 500, store: db.episodeStore, search: "Alpha")
        #expect(list.episodes.map(\.id) == expected)
        #expect(!list.failed)
    }
    await list.load(.subscription("s"), state: fixtureState(), now: 500, store: db.episodeStore, search: "Unmatched")
    #expect(list.episodes.isEmpty)
    #expect(!list.failed)
}

@Test func sharedEpisodeLookupRequiresAnExactUnambiguousLibraryURL() async throws {
    let db = try LocalDatabase(path: ":memory:")
    var a = episode("a"), b = episode("b")
    let shared = URL(string: "https://example.com/series")!
    a.websiteUrl = .some(shared.absoluteString)
    b.websiteUrl = .some(shared.absoluteString)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [a, b])
    let store = db.episodeStore
    #expect(try await store.sharedEpisodeIDs(url: shared).count == 2)
    #expect(try await store.sharedEpisodeIDs(url: URL(string: a.audioUrl)!) == ["a"])
    #expect(try await store.sharedEpisodeIDs(url: URL(string: a.audioUrl + "?other")!).isEmpty)
}

@Test func phoneFocusRestoresOriginalBrowseStateAcrossModeChangesAndDeletion() throws {
    let state = fixtureState()
    let sections = LibraryBrowse.sections([.views, .playlists], state: state, subscriptions: [])
    var history = PhoneFocusHistory()
    var navigation = PhoneNavigation()
    navigation.tab = .search
    navigation[.search].search = "Saturn"
    let original = navigation
    let focus = PhoneFocus(device: "d", link: PodListLink.view("all").url)
    history.apply(focus, device: "other", sections: sections, navigation: &navigation)
    #expect(navigation == original)
    history.apply(focus, device: "d", sections: sections, navigation: &navigation)
    #expect(navigation.tab == .views && navigation[.views].destination == .view("all"))
    navigation.tab = .library
    history.apply(focus, device: "d", sections: sections, navigation: &navigation)
    #expect(navigation.tab == .library)
    let second = PhoneFocus(device: "d", link: PodListLink.playlist(state.activePlaylistId).url)
    history.apply(second, device: "d", sections: sections, navigation: &navigation)
    #expect(navigation.tab == .playlists)
    history = try JSONDecoder().decode(PhoneFocusHistory.self, from: JSONEncoder().encode(history))
    history.apply(second, device: "d", sections: sections.filter { $0.kind != .playlists }, navigation: &navigation)
    #expect(navigation == original)
    history.apply(focus, device: "d", sections: sections, navigation: &navigation)
    history.apply(nil, device: "d", sections: sections, navigation: &navigation)
    #expect(navigation == original)
}

@Test func newEpisodeAlertRespectsViewBeforeConsideringInsertedRows() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let rows = [episode("a", title: "Mars", published: 1), episode("b", title: "Mars", published: 2),
                episode("c", title: "Pluto", published: 3)]
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: rows)
    let store = db.episodeStore
    let found = try await store.summaries(ids: ["a", "b", "c"], generation: 0).value
    let view = PodListDomain.View(id: "mars", name: "Mars", filter: .init(text: "Mars"), sort: .publishedDesc, limit: 1)
    let all = Set(found.map(\.rowID))
    #expect(try await store.newestAlert(in: view, inserted: all, now: 4)?.id == "b")
    let other = Set(found.filter { $0.id != "b" }.map(\.rowID))
    #expect(try await store.newestAlert(in: view, inserted: other, now: 4) == nil)
    #expect(try await store.newestAlert(in: view, inserted: [], now: 4) == nil)
}
