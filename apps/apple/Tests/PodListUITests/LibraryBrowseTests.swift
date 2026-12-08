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

@Test func episodeDetailJoinsOnlyKnownParts() {
    #expect(LibraryBrowse.detail(podcast: "Science", published: nil, duration: 300) == "Science · 5:00")
    #expect(LibraryBrowse.detail(podcast: "", published: 0, duration: .infinity) == "")
    let published: Int64 = 1_765_000_000_000
    let date = Date(timeIntervalSince1970: Double(published) / 1000).formatted(date: .abbreviated, time: .omitted)
    #expect(LibraryBrowse.detail(podcast: nil, published: published, duration: 3_725) == "\(date) · 1:02:05")
}

@MainActor
@Test func playlistEpisodesKeepEntryOrderAndPlayInTheirPlaylist() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let active = library.state.activePlaylistId
    let list = BrowseEpisodeList()

    await list.load(.playlist(active), state: library.state, now: library.now, store: db.episodeStore)
    #expect(list.episodes.map(\.id) == ["b", "a", "pending"])
    #expect(list.episodes.allSatisfy { $0.playlistID == active })
    #expect(list.episodes.map(\.played) == [true, false, false])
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

@Test func episodeDetailsAreReadAsPlainTextWithTheirPodcast() async throws {
    let db = try await fixtureDatabase()
    let details = await BrowseEpisodeList.details("a", store: db.episodeStore, subscriptions: [subscription()])
    #expect(details?.title == "Alpha")
    #expect(details?.podcast == "Science")
    #expect(details?.notes == "Notes & details ©")
    #expect(details?.artworkURL == URL(string: "https://example.com/podcast.png"))
    #expect(await BrowseEpisodeList.details("missing", store: db.episodeStore, subscriptions: []) == nil)
}
