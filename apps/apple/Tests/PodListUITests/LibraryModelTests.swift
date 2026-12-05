import ProtocolTestSupport
import Foundation
import Observation
import Synchronization
import Testing
import PodListData
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListUI

func subscription(_ id: String = "s", title: String = "Science", removed: Bool = false) -> Subscription {
    Subscription(id: id, feedUrl: "https://example.com/\(id)", title: title, author: "Author", description: "Podcast description",
        artwork: Artwork(url: "https://example.com/podcast.png"), subscribedAt: 1, unsubscribedAt: removed ? 2 : nil,
        playedThreshold: 20, playbackSettings: .init(speed: 1.5))
}
func episode(_ id: String = "a", subscriptionID: String = "s", title: String = "Alpha", published: Int64 = 100, duration: Double? = 300) -> Episode {
    Episode(id: id, subscriptionId: subscriptionID, guid: "guid-\(id)", title: title,
        description: "<p>Notes &amp; details &#169;</p><script>bad()</script>", published: published, duration: duration,
        audioUrl: "https://example.com/\(id).mp3", artwork: nil,
        chapters: [Chapter(start: 0, title: "Start", artwork: Artwork(url: "https://example.com/chapter.png"), url: nil)], audioUpdatedAt: 9)
}
func fixtureState() -> State {
    var state = State.initial()
    state.views = [.init(id: "all", name: "All Episodes", filter: .init(), sort: .publishedDesc, limit: nil),
                   .init(id: "unplayed", name: "Unplayed", filter: .init(played: .unplayed), sort: .durationAsc, limit: 1)]
    state.playlists[0].entries = [Entry(episodeId: "b", position: 0, positionAt: 0), Entry(episodeId: "a", position: 65, positionAt: 1), Entry(episodeId: "pending", position: 8, positionAt: 2)]
    state.playlists[0].cursor = "a"
    state.episodeStates["b"] = EpisodeState(episodeId: "b", played: Played(at: 9, source: .user), starred: true)
    state.downloadRules = [DownloadRule(subscriptionId: "s", deviceId: "other", mode: .allNew, keepAtMost: nil),
                           DownloadRule(subscriptionId: "t", deviceId: "this", mode: .onEntry, keepAtMost: nil),
                           DownloadRule(subscriptionId: "u", deviceId: "this", mode: .allNew, keepAtMost: 2)]
    state.trash = [TrashedPlaylist(playlist: .init(id: "deleted", name: "Deleted", isDefault: false, clearOnPlayed: false, entries: [], cursor: nil, history: [], timeline: []), deletedAt: 500)]
    return state
}
func fixtureDatabase() async throws -> LocalDatabase {
    let db = try LocalDatabase(path: ":memory:")
    try await db.saveState(fixtureState())
    try await db.upsertLibrary(subscriptions: [subscription(), subscription("t", title: "Talk"), subscription("u", title: "Universe"), subscription("removed", removed: true)],
        episodes: [episode(), episode("b", title: "Beta", published: 200, duration: nil), episode("orphan", subscriptionID: "removed"), episode("t1", subscriptionID: "t")])
    return db
}
func pullPeerChanges(_ changes: [Change], into db: LocalDatabase) async throws {
    let sent = try await db.outbox()
    let at = Int64(Date().timeIntervalSince1970 * 1000)
    let peer = changes.enumerated().map { index, change in
        Operation(id: "peer-\(index)", deviceId: "peer", sequence: Int64(index), recordedAt: at, change: change)
    }
    let operations = sent + peer
    try await db.commitPull(PullPage(cursor: Int64(operations.count), snapshot: fixtureState(), operations: operations), sent: sent)
}
func fixtureModel() async throws -> LibraryModel {
    LibraryModel(fixture: try await fixtureDatabase().readCatalogueFixture(), deviceID: "this", now: 1_000)
}

@MainActor @Test func positionUpdatesKeepProjectionsAndRefreshOnlyTheirReaders() throws {
    var initial = fixtureState()
    initial.trash = nil
    initial.episodeStates["b"] = nil
    initial.views.append(.init(id: "progress", name: "In Progress", filter: .init(played: .inProgress), sort: .publishedDesc, limit: nil))
    let catalogue = [episode(), episode("b", title: "Beta", published: 200)]
    func snapshot(_ state: State) -> LibrarySnapshot {
        LibrarySnapshot(state: state, subscriptions: [subscription()])
    }
    let library = LibraryModel(fixture: .init(state: initial, subscriptions: [subscription()], episodes: catalogue), deviceID: "this", now: 1_000)
    let playlistWindow = WindowModel(), progressWindow = WindowModel()
    playlistWindow.navigate(to: .playlist(defaultPlaylistId))
    progressWindow.navigate(to: .view("progress"))
    let list = playlistWindow.episodeList(in: library)
    let progressList = progressWindow.episodeList(in: library)
    #expect(progressList.ids == ["a"])
    let identity = library.snapshotIdentity
    let entries = library.playlistEntries(defaultPlaylistId)
    let statsRevision = library.listeningStatsRevision
    let groups = library.subscriptionList(search: "")
    let podcast = PodcastPageModel().page(library: library, feedURL: subscription().feedUrl, publisher: nil)
    let podcastRows = podcast.rows(search: "")
    let unchanged = try #require(list.rows.first { $0.id == "a" })
    let reported = try #require(list.rows.first { $0.id == "b" })
    let quiet = Mutex(false), changed = Mutex(false), statsChanged = Mutex(false)
    withObservationTracking {
        _ = unchanged.position
        _ = unchanged.stateText
        _ = library.snapshotIdentity
    } onChange: { quiet.withLock { $0 = true } }
    withObservationTracking {
        _ = reported.position
    } onChange: { changed.withLock { $0 = true } }
    withObservationTracking {
        _ = library.listeningStatsRevision
    } onChange: { statsChanged.withLock { $0 = true } }
    let after = StateRules.apply(initial, change: .reportPosition(playlistId: defaultPlaylistId, episodeId: "b",
        position: 15, listenedAt: 16_000, listening: [.init(day: "1970-01-01", subscriptionId: "s", seconds: 15)]), at: 16_000)
    #expect(!library.applyLocalState(snapshot(after), at: 16_000))
    #expect(library.state == after)
    #expect(library.snapshotIdentity == identity)
    #expect(playlistWindow.episodeList(in: library) === list)
    #expect(progressWindow.episodeList(in: library).ids == ["b", "a"])
    #expect(library.playlistEntries(defaultPlaylistId) === entries)
    #expect(library.subscriptionList(search: "") === groups)
    #expect(podcast.rows(search: "") === podcastRows)
    #expect(podcastRows.episodes.first { $0.id == "b" }?.playbackMark == .inProgress)
    #expect(library.listeningStatsRevision != statsRevision)
    #expect(!quiet.withLock { $0 })
    #expect(changed.withLock { $0 } && statsChanged.withLock { $0 })
    #expect(reported.position == 15 && reported.playbackMark == .inProgress)
    #expect(unchanged.position == 65 && library.memberships("b").first?.position == 15)
}

@MainActor @Test func localEditsAndHistoryKeepLibraryIdentity() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    let library = try #require(app.library)
    let editor = try #require(app.libraryEditing)
    let original = library.snapshotIdentity
    let view = PodListDomain.View(id: "edited", name: "Edited", filter: .init(), sort: .publishedAsc, limit: nil)
    try await editor.saveView(view)
    #expect(app.library === library)
    #expect(library.snapshotIdentity != original && library.savedView(view.id) == view)
    await editor.undo()
    #expect(app.library === library && library.savedView(view.id) == nil)
    await editor.redo()
    #expect(app.library === library && library.savedView(view.id) == view)

    await app.record(.setSubscriptionOverrides(subscriptionId: "s", playbackSettings: .init(speed: 2), playedThreshold: 10))
    #expect(app.library === library && library.subscription("s")?.playbackSettings.speed == 2)
    #expect(library.snapshot == (try await db.readLibraryMetadata()))
    await app.shutdownPlayback()
}

@MainActor @Test func searchViewCreationDefersNavigationWhenTheDraftOrSearchChanges() async throws {
    let library = try await fixtureModel()
    let window = WindowModel()
    window.openLibrarySearch()
    window.search = "Alpha"
    let submitted = window.restorationOrigin

    window.search = "Beta"
    #expect(!window.finishSearchViewCreation("all", from: submitted, draftUnchanged: true))
    #expect(window.destination == .search && window.search == "Beta")
    #expect(window.createdView(in: library)?.id == "all")
    window.openCreatedView(in: library)
    #expect(window.destination == .view("all") && window.createdView(in: library) == nil)

    window.openLibrarySearch()
    window.search = "Alpha"
    let nextSubmission = window.restorationOrigin
    #expect(!window.finishSearchViewCreation("unplayed", from: nextSubmission, draftUnchanged: false))
    #expect(window.destination == .search && window.search == "Alpha")
    window.navigate(to: .subscriptions)
    #expect(!window.finishSearchViewCreation("unplayed", from: nextSubmission, draftUnchanged: true))
    #expect(window.destination == .subscriptions)

    window.openLibrarySearch()
    window.search = "Alpha"
    #expect(window.finishSearchViewCreation("unplayed", from: window.restorationOrigin, draftUnchanged: true))
    #expect(window.destination == .view("unplayed") && window.createdView(in: library) == nil)
}

@Test func typedLibraryReadRoundTripsAllMetadataAndState() async throws {
    let db = try await fixtureDatabase()
    let snapshot = try await db.readCatalogueFixture()
    #expect(snapshot.state == fixtureState())
    #expect(snapshot.subscriptions.first { $0.id == "s" } == subscription())
    #expect(snapshot.episodes.first { $0.id == "a" } == episode())
    #expect(snapshot.subscriptions.contains { $0.unsubscribedAt != nil })
    #expect(snapshot.episodes.contains { $0.id == "orphan" })
    #expect(try await db.outbox().isEmpty)
}

@Test func sidebarCountsAndDeviceDownloadRuleGroups() async throws {
    let model = try await fixtureModel()
    #expect(model.sidebar.map(\.name) == ["Views", "Playlists", "Library"])
    #expect(model.sidebar[0].items.first?.destination == .views)
    #expect(model.sidebar[0].items.map(\.count) == [2, 3, 1])
    #expect(model.sidebar[1].items.map(\.name) == ["Default", "Trash"])
    #expect(model.sidebar[1].items[0].active)
    #expect(model.sidebar[1].items[0].count == 3)
    #expect(model.sidebar[1].items[1].count == 1)
    #expect(model.sidebar[2].items[0].count == 3)
    #expect(model.subscriptionGroups().map(\.name) == ["Stream", "When Episodes become an Entry", "As Episodes are published"])
    #expect(model.subscriptionGroups().first?.subscriptions.map(\.id) == ["s"])
    #expect(model.subscriptionGroups(search: "uNivérse").map(\.mode) == [.allNew])
}

@Test func subscriptionListReusesGroupingAndKeyboardRowsForTheSameSearch() async throws {
    let library = try await fixtureModel()
    let all = library.subscriptionList(search: "")
    let filtered = library.subscriptionList(search: "uNivérse")
    #expect(filtered === library.subscriptionList(search: "uNivérse"))
    #expect(filtered.ids == ["u"])
    #expect(filtered.keyboardRows == [TypeSelectionRow(id: "u", title: "Universe")])
    #expect(filtered.physicalIDs == [nil, "u"])
    #expect(library.subscriptionList(search: "  ") === all)
    #expect(all.physicalIDs == [nil, "s", nil, "t", nil, "u"])
    #expect(library.downloadRule("s") == nil)
    #expect(library.downloadRule("t")?.mode == .onEntry)
    #expect(library.isSubscribed(to: subscription().feedUrl))
    #expect(!library.isSubscribed(to: subscription("removed").feedUrl))
    #expect(library.subscriptionForFeed(subscription("removed").feedUrl)?.unsubscribedAt != nil)
    let next = LibraryModel(snapshot: library.snapshot, deviceID: "other", now: library.now)
    #expect(next.subscriptionList(search: "") !== all)
    #expect(next.subscriptionGroups().last?.subscriptions.map(\.id) == ["s"])
}

@MainActor @Test func podcastProjectionKeepsMergedOrderAndInvalidatesForPublisherCatalogueAndSearch() throws {
    let parsed = try FeedParser.parse("""
        <rss version="2.0"><channel><title>Publisher</title><description><![CDATA[<p>Show &amp; tell</p>]]></description>
        <item><guid>guid-a</guid><title>Publisher title</title><enclosure url="https://example.com/a.mp3" type="audio/mpeg"/></item>
        <item><guid>only-remote</guid><title>Remote</title><description>Extra facts</description><enclosure url="https://example.com/r.mp3" type="audio/mpeg"/></item>
        </channel></rss>
        """)
    let publisher = PodcastPublisherFeed(parsed)
    let library = LibraryModel(fixture: .init(state: fixtureState(), subscriptions: [subscription()],
                                               episodes: [episode()]), deviceID: "this")
    let url = subscription().feedUrl
    let model = PodcastPageModel()
    let page = model.page(library: library, feedURL: url, publisher: publisher)
    #expect(page === model.page(library: library, feedURL: url, publisher: publisher))
    #expect(page.title == "Science")
    let unfiltered = page.rows(search: "")
    #expect(unfiltered === page.rows(search: ""))
    #expect(unfiltered.ids == ["a", "only-remote"])
    #expect(unfiltered.selectedEpisodes(["only-remote", "a"]).map(\.title) == ["Alpha", "Remote"])
    #expect(unfiltered.previews["only-remote"]?.podcast == "Science")
    let filtered = page.rows(search: "réMote facts")
    #expect(filtered.ids == ["only-remote"])
    #expect(filtered.physicalIDs == ["only-remote"])
    #expect(page.rows(search: "").ids == unfiltered.ids)
    let updated = LibraryModel(fixture: .init(state: fixtureState(), subscriptions: [subscription(removed: true)],
                                               episodes: [episode()]), deviceID: "this")
    let removed = model.page(library: updated, feedURL: url, publisher: publisher)
    #expect(removed !== page)
    #expect(removed.description == "Show & tell")
    #expect(removed.rows(search: "").episodes.first?.title == "Publisher title")
    #expect(model.page(library: updated, feedURL: url, publisher: nil) !== removed)
}

@Test func trashedPlaylistPreviewUsesStoredEntriesWithoutAddingALiveDestination() throws {
    var state = fixtureState()
    var playlist = try #require(state.trash?.first?.playlist)
    playlist.entries = state.playlists[0].entries
    playlist.cursor = state.playlists[0].cursor
    state.trash = [.init(playlist: playlist, deletedAt: 500)]
    let model = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()],
                                             episodes: [episode(), episode("b", title: "Beta")]),
                             deviceID: "this", now: 1_000)
    let archived = try #require(model.trash.first?.playlist)
    let rows = model.rows(forTrashedPlaylist: archived, search: "")
    #expect(rows.map(\.id) == ["b", "a", "pending"])
    #expect(rows.map(\.ordinal) == [1, 2, 3])
    #expect(rows.map(\.position) == [0, 65, 8])
    #expect(rows.first(where: { $0.id == "a" })?.isCursor == true)
    #expect(model.rows(forTrashedPlaylist: archived, search: "beta science").map(\.id) == ["b"])
    #expect(model.rows(for: .playlist(playlist.id)).isEmpty)
    #expect(!model.sidebar.flatMap(\.items).contains { $0.destination == .playlist(playlist.id) })
    #expect(WindowContext(destination: .playlist(playlist.id)).reconciled(in: model).destination == .subscriptions)
}

@Test func playlistEntryIndexRetainsOrderAndFollowsTheSnapshotCursor() throws {
    var state = fixtureState()
    let library = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()],
                                               episodes: [episode(), episode("b")]), deviceID: "this")
    let entries = try #require(library.playlistEntries("default"))
    #expect(entries === library.playlistEntries("default"))
    for ids: Set<String> in [[], ["a"], ["b", "a"], ["pending"], ["b", "pending"], ["missing"]] {
        for down in [false, true] {
            #expect(entries.canMove(ids, down: down) == EpisodeActions.canMove(ids, in: state.playlists[0], down: down))
        }
    }
    #expect(library.memberships("a").first?.position == 65)
    #expect(library.player?.entriesAfter == 1)
    state.playlists[0].cursor = "b"
    state.playlists[0].entries[1].position = 10
    let next = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()],
                                           episodes: [episode(), episode("b")]), deviceID: "this")
    #expect(next.playlistEntries("default") !== entries)
    #expect(next.memberships("a").first?.position == 10)
    #expect(next.player?.entriesAfter == 2)
}

@Test func listeningStatsProjectionTracksTheCalendarAndFutureFinishes() async throws {
    var state = fixtureState()
    let zone = try #require(TimeZone(secondsFromGMT: 0))
    let date = Date(timeIntervalSince1970: 86_400 * 3 + 10)
    let finish = date.addingTimeInterval(15)
    state.episodeStates["a"] = EpisodeState(episodeId: "a", played: Played(
        at: Int64(finish.timeIntervalSince1970 * 1000), source: .playback(playlistId: "default")), starred: false)
    state.listeningLog = ["1970-01-04": ["s": 25]]
    let db = try LocalDatabase(path: ":memory:")
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let data = try await db.listeningStatsData()
    let stats = ListeningStatsProjection(log: data.log, played: data.played, at: date, timeZone: zone)
    #expect(stats.refreshAt == finish)
    #expect(stats.stats.totals.last?.finished == 0)
    #expect(stats.hasDailyData && stats.usesSeconds && stats.chartMaximum == 25)
    let afterFinish = ListeningStatsProjection(log: data.log, played: data.played, at: finish, timeZone: zone)
    #expect(afterFinish.stats.totals.last?.finished == 1)
    #expect(afterFinish.refreshAt == Date(timeIntervalSince1970: 86_400 * 4))
    let tomorrow = ListeningStatsProjection(log: data.log, played: data.played, at: date.addingTimeInterval(86_400), timeZone: zone)
    #expect(tomorrow.stats.days.last?.seconds == 0)

}

@Test func viewDraftCountsFollowFilterLimitAndCatalogueChanges() async throws {
    let library = try await fixtureModel()
    var draft = try #require(library.savedView("all"))
    #expect(library.viewDraftCount(draft) == library.viewEpisodes(draft).count)
    draft.name = "Edited name"
    draft.sort = .durationAsc
    #expect(library.viewDraftCount(draft) == 3)
    draft.filter.text = "Béta science"
    #expect(library.viewDraftCount(draft) == 1)
    draft.limit = 0
    #expect(library.viewDraftCount(draft) == 0)
    draft.limit = -1
    #expect(library.viewDraftCount(draft) == library.viewEpisodes(draft).count)
    let updated = LibraryModel(fixture: .init(state: library.state, subscriptions: [subscription()],
                                               episodes: [episode()]), deviceID: "this")
    #expect(updated.viewDraftCount(draft) == 0)
}

@Test func chapterRowsKeepDistinctIdentitiesForRepeatedStartTimes() {
    var changed = episode()
    changed.chapters = [
        .init(start: 10, title: "Opening", artwork: nil, url: nil),
        .init(start: 10, title: "Alternate marker", artwork: nil, url: nil),
        .init(start: 30, title: "Later", artwork: nil, url: nil)
    ]
    let library = LibraryModel(fixture: .init(state: fixtureState(), subscriptions: [subscription()], episodes: [changed]), deviceID: "this")
    let rows = library.chapterRows(for: changed.id)
    #expect(Set(rows.map(\.id)).count == 3)
    #expect(rows.map(\.index) == [0, 1, 2])
    #expect(library.chapterRows(for: changed.id).map(\.id) == rows.map(\.id))
    changed.chapters.insert(.init(start: 0, title: "New introduction", artwork: nil, url: nil), at: 0)
    let next = LibraryModel(fixture: .init(state: fixtureState(), subscriptions: [subscription()], episodes: [changed]), deviceID: "this")
    #expect(next.chapterRows(for: changed.id).dropFirst().map(\.id) == rows.map(\.id))
}

@MainActor @Test func viewRowsUseSavedOrderAndWindowLocalFiltering() async throws {
    let library = try await fixtureModel()
    let first = WindowModel(), second = WindowModel()
    first.navigate(to: .view("all"))
    #expect(first.rows(in: library).map(\.id) == ["b", "a", "t1"])
    first.search = "béTA science"
    #expect(first.rows(in: library).map(\.id) == ["b"])
    first.selection = ["a", "b"]
    first.reconcile(in: library)
    #expect(first.selection == ["b"])
    #expect(second.destination == .subscriptions)
    #expect(second.search.isEmpty)
    first.navigate(to: .view("unplayed"))
    #expect(first.selection.isEmpty && first.search.isEmpty)
    #expect(first.rows(in: library).map(\.id) == ["a"])
    first.navigate(to: .view("missing"))
    first.reconcile(in: library)
    #expect(first.destination == .views)
}

@MainActor @Test func episodeListReusesRowsAndKeyboardMetadataUntilItsInputsChange() async throws {
    let library = try await fixtureModel()
    let window = WindowModel()
    window.navigate(to: .view("all"))

    let original = window.episodeList(in: library)
    window.selection = ["a", "b", "missing"]
    #expect(window.episodeList(in: library) === original)
    #expect(original.selectedRows(window.selection).map(\.id) == ["b", "a"])
    #expect(original.keyboardRows.map(\.id) == original.ids)
    #expect(original.physicalIDs == ["b", "a", "t1"])
    window.search = "beta"
    let filtered = window.episodeList(in: library)
    #expect(filtered.ids == ["b"])
    #expect(window.episodeList(in: library) === filtered)

    let replacement = LibraryModel(snapshot: library.snapshot, deviceID: library.deviceID, now: library.now)
    #expect(window.episodeList(in: replacement) !== filtered)
    window.navigate(to: .playlist("default"))
    let entries = window.episodeList(in: replacement)
    #expect(window.episodeList(in: replacement) === entries)
    #expect(entries.ids == ["b", "a", "pending"])
}

@MainActor @Test func playlistKeepsOrderCursorAndPerEntryPosition() async throws {
    let model = try await fixtureModel()
    let window = WindowModel()
    window.navigate(to: .playlist("default"))
    let rows = window.rows(in: model)
    #expect(rows.map(\.id) == ["b", "a", "pending"])
    #expect(rows.map(\.ordinal) == [1, 2, 3])
    #expect(rows.filter(\.isCursor).map(\.id) == ["a"])
    #expect(rows[1].position == 65)
    #expect(rows[1].stateText == "In progress")
    #expect(rows[1].playbackMark == .inProgress)
    #expect(rows[0].stateText == "Played · Starred")
    #expect(rows[0].playbackMark == .played)
    #expect(rows[2].title == "Episode details pending sync")
    #expect(model.memberships("a").first?.position == 65)
}

@MainActor @Test func listPositionsRememberSelectionAndAnchorWithoutKeepingSearch() {
    let window = WindowModel()
    let view = Destination.view("all")
    let playlist = Destination.playlist("default")
    let viewAnchor = RowAnchor(id: "b", index: 8)
    let entryAnchor = RowAnchor(id: "a", index: 3)
    let historyAnchor = RowAnchor(id: "old", index: 10)

    window.navigate(to: view)
    window.selection = ["b"]; window.scrollAnchor = viewAnchor
    window.search = "view filter"
    window.navigate(to: playlist)
    #expect(window.selection.isEmpty && window.scrollAnchor == nil && window.search.isEmpty)

    window.selection = ["a"]; window.scrollAnchor = entryAnchor
    window.showPlaylistTab(.history)
    #expect(window.selection.isEmpty && window.scrollAnchor == nil)
    window.selection = ["old"]; window.scrollAnchor = historyAnchor
    window.navigate(to: .search)
    window.search = "library filter"
    window.navigate(to: view)
    #expect(window.selection == ["b"] && window.scrollAnchor == viewAnchor && window.search.isEmpty)
    window.navigate(to: playlist)
    #expect(window.playlistTab == .history && window.selection == ["old"] && window.scrollAnchor == historyAnchor)
    window.showPlaylistTab(.entries)
    #expect(window.selection == ["a"] && window.scrollAnchor == entryAnchor)
    window.navigate(to: .search)
    #expect(window.search.isEmpty)

    window.clearListMemory()
    window.navigate(to: view)
    #expect(window.selection.isEmpty && window.scrollAnchor == nil)
}

@MainActor @Test func podcastPagesRememberSelectionAndPositionAcrossNavigation() {
    let window = WindowModel()
    let anchor = RowAnchor(id: "episode", index: 5)
    window.navigate(to: .subscription("s"))
    window.scrollAnchor = anchor; window.selection = ["episode"]
    window.search = "podcast filter"
    window.navigate(to: .view("all"))
    window.navigate(to: .subscription("s"))
    #expect(window.scrollAnchor == anchor && window.selection == ["episode"] && window.search.isEmpty)

    let feed = "https://example.com/discovery"
    window.beginPodcastPage(feed)
    window.scrollAnchor = anchor; window.selection = ["episode"]
    window.navigate(to: .subscriptions)
    window.beginPodcastPage(feed)
    #expect(window.scrollAnchor == anchor && window.selection == ["episode"] && window.search.isEmpty)
}

@Test func cachedEpisodeListsMatchUncachedListsAndSearch() async throws {
    let library = try await fixtureModel()
    let copy = library
    let snapshot = library.snapshot
    func evaluate(_ view: PodListDomain.View) -> [Episode] {
        ViewRules.evaluate(view, subscriptions: snapshot.subscriptions, episodes: library.fixtureEpisodes, state: snapshot.state, now: library.now)
    }
    let all = evaluate(.init(id: "library", name: "Library", filter: .init(), sort: .publishedDesc, limit: nil))
    var destinations: [(Destination, [String])] = [
        (.search, all.map(\.id)),
        (.subscription("s"), all.filter { $0.subscriptionId == "s" }.map(\.id)),
        (.playlist("default"), snapshot.state.playlists[0].entries.map(\.episodeId)),
    ]
    for view in snapshot.state.views {
        let expected = evaluate(view)
        #expect(library.sidebar[0].items.first { $0.destination == .view(view.id) }?.count == expected.count)
        #expect(copy.viewEpisodes(view) == expected)
        destinations.append((.view(view.id), expected.map(\.id)))
    }
    #expect(copy.libraryEpisodes == all)
    #expect(library.sidebar[2].items.first { $0.destination == .search }?.count == 0)

    for (destination, ids) in destinations {
        for search in ["", " \t\u{feff}", "béTA SCIENCE", "notes alpha", "pending sync", "no matches"] {
            let words = Mentions.words(search)
            let expected = ids.filter { id in
                let episode = library.fixtureEpisodes.first { $0.id == id }
                let podcast = snapshot.subscriptions.first { $0.id == episode?.subscriptionId }
                let fields = [episode?.title ?? "Episode details pending sync", podcast?.title ?? "Podcast details pending sync", episode?.description ?? ""].map(Mentions.fold)
                return words.allSatisfy { word in fields.contains { $0.contains(word) } }
            }
            #expect(library.rows(for: destination, search: search).map(\.id) == expected)
            #expect(copy.rows(for: destination, search: search).map(\.id) == expected)
        }
    }
}

@Test func positionCacheMatchesThePlaylistEntryScan() {
    var state = fixtureState()
    state.playlists.append(.init(id: "other", name: "Other", isDefault: false, clearOnPlayed: false, entries: [
        Entry(episodeId: "a", position: 90, positionAt: 0),
        Entry(episodeId: "pending", position: 7, positionAt: 8),
        Entry(episodeId: "negative", position: -1, positionAt: 0),
    ], cursor: nil, history: [], timeline: []))
    let library = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()], episodes: [episode()]), deviceID: "this")
    for id in ["a", "b", "pending", "negative", "missing"] {
        let expected = state.playlists.flatMap(\.entries).filter { $0.episodeId == id }.map(\.position).max()
        #expect(library.row(id).position == expected)
    }
    #expect(library.rows(for: .playlist("default")).map(\.position) == [0, 65, 8])
    #expect(library.rows(for: .playlist("other")).map(\.position) == [90, 7, -1])
}

@Test func aFreshSnapshotRebuildsCachesAndDraftsUseTheirOwnRules() {
    let recent = PodListDomain.View(id: "library", name: "Recent", filter: .init(published: .lastDays(days: 1)), sort: .publishedDesc, limit: 1)
    var state = fixtureState()
    state.views = [recent]
    let old = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()], episodes: [episode()]), deviceID: "this", now: 1_000)
    #expect(old.sidebar[0].items.map(\.count) == [1, 1])
    #expect(old.rows(for: .view(recent.id), search: "alpha").map(\.id) == ["a"])
    #expect(old.libraryEpisodes.map(\.id) == ["a"])
    #expect(old.row("a").position == 65)

    var draft = recent
    draft.filter.starred = true
    #expect(old.viewEpisodes(draft).isEmpty)
    #expect(old.viewEpisodes(recent).map(\.id) == ["a"])

    state.playlists[0].entries.removeAll { $0.episodeId == "a" }
    let fresh = LibraryModel(fixture: .init(state: state, subscriptions: [subscription()], episodes: [episode(title: "Gamma"), episode("new", title: "Delta", published: 200)]),
                             deviceID: "this", now: 86_401_000)
    #expect(fresh.sidebar[0].items.map(\.count) == [1, 0])
    #expect(fresh.rows(for: .view(recent.id)).isEmpty)
    #expect(fresh.libraryEpisodes.map(\.id) == ["new", "a"])
    #expect(fresh.rows(for: .search, search: "alpha").isEmpty)
    #expect(fresh.rows(for: .search, search: "gamma").map(\.id) == ["a"])
    #expect(fresh.row("a").position == nil)
    #expect(old.rows(for: .view(recent.id), search: "alpha").map(\.id) == ["a"])
}

@Test func playerUsesActivePlaylistCurrentEntryWithoutStartingPlayback() async throws {
    let model = try await fixtureModel()
    let player = try #require(model.player)
    #expect(player.row.title == "Alpha")
    #expect(player.row.podcast == "Science")
    #expect(player.headingLines == ["Alpha", "Science"])
    #expect(player.artworkURL?.absoluteString == "https://example.com/podcast.png")
    #expect(player.elapsed == "1:05")
    #expect(player.remaining == "−3:55")
    #expect(player.speed == 1.5)
    #expect(player.entriesAfter == 1)
    #expect(player.queueText == "Default · 1 Entry after current")
    var state = model.state
    state.playlists[0].cursor = nil
    let ended = LibraryModel(fixture: .init(state: state, subscriptions: model.snapshot.subscriptions, episodes: model.fixtureEpisodes), deviceID: "this")
    #expect(ended.player == nil)
    state.playlists[0].cursor = "pending"
    let pending = LibraryModel(fixture: .init(state: state, subscriptions: [], episodes: []), deviceID: "this")
    #expect(pending.player?.elapsed == "0:08")
    #expect(pending.player?.remaining == "—")
}

@Test func playerKeepsFullCentredHeadingsAndUsesPodcastArtworkOrInitials() throws {
    let title = "The long life of a shipping container, and why every box is the same size"
    var podcast = subscription(title: "Market Hours")
    var current = episode(title: title)
    current.artwork = Artwork(url: "https://example.com/episode.png")
    func player() throws -> PlayerPresentation {
        try #require(LibraryModel(fixture: .init(state: fixtureState(), subscriptions: [podcast], episodes: [current]), deviceID: "this").player)
    }
    let withArtwork = try player()
    // Each centred heading gets the entire middle width; only the view may truncate it.
    #expect(withArtwork.headingLines == [title, "Market Hours"])
    #expect(withArtwork.artworkURL?.absoluteString == "https://example.com/podcast.png")
    podcast.artwork = nil
    let placeholder = try player()
    #expect(placeholder.artworkURL == nil)
    #expect(Presentation.initials(placeholder.row.podcast) == "MH")
    #expect(Presentation.initials("  Deep\tField\nPodcast ") == "DF")
}

@Test func notesArePlainTextAndViewConditionsAreReadable() async throws {
    #expect(Presentation.plainShowNotes(episode().description) == "Notes & details ©")
    #expect(Presentation.plainShowNotes("&lt;b&gt;text&lt;/b&gt;") == "<b>text</b>")
    let library = try await fixtureModel()
    #expect(ViewDescription.text(library.state.views[1], library: library) == "Unplayed · Shortest first · Show 1")
}

@Test func episodeSelectionSummaryCountsEveryEpisodeAndReportsIncompleteLengths() async throws {
    let library = try await fixtureModel()
    let selection = EpisodeSelectionSummary(ids: ["a", "t1", "a"], library: library)
    #expect(selection.ids == ["a", "t1"])
    #expect(selection.title == "2 Episodes selected")
    #expect(selection.knownLength == 600)
    #expect(selection.lengthText == "10:00")
    #expect(selection.allAvailable)

    let partial = EpisodeSelectionSummary(ids: ["a", "b", "pending"], library: library)
    #expect(partial.title == "3 Episodes selected")
    #expect(partial.knownLength == 300 && partial.unknownLengths == 2)
    #expect(partial.lengthText == "5:00 known · 2 unavailable")
    #expect(!partial.allAvailable)
    let unknown = EpisodeSelectionSummary(ids: ["b", "pending"], library: library)
    #expect(unknown.lengthText == "Unavailable")
}

@MainActor @Test func podcastBackRestoresTheOriginatingListAndBrowsingState() {
    for destination in [Destination.subscriptions, .search, .view("all")] {
        let window = WindowModel()
        window.navigate(to: destination)
        window.search = "Science"
        window.selection = ["a", "b"]
        window.scrollAnchor = RowAnchor(id: "b", index: 1)
        window.navigate(to: .subscription("s"))
        #expect(window.search.isEmpty && window.selection.isEmpty)
        #expect(window.destination == .subscription("s"))
        // Opening another Podcast must keep the same list as the Back destination.
        window.navigate(to: .subscription("t"))
        window.backFromPodcast()
        #expect(window.destination == destination)
        #expect(window.search == "Science" && window.selection == ["a", "b"])
        #expect(window.scrollAnchor == RowAnchor(id: "b", index: 1))
        #expect(window.podcastOrigin == nil)
    }
}

@MainActor @Test func discoveryPodcastBackSurvivesRestorationAndAbandonedNavigation() throws {
    let window = WindowModel()
    window.navigate(to: .search)
    window.search = "Alpha"
    window.selection = ["a"]
    // Discovery overlays Search without changing its sidebar destination.
    window.beginPodcastPage("https://example.com/new-feed")
    #expect(window.search.isEmpty && window.selection.isEmpty)
    window.search = "Podcast filter"
    let saved = window.context(libraryID: "standalone", columns: .all)
    let reopened = WindowModel()
    reopened.restore(try #require(WindowContext.decode(saved.encoded)))
    reopened.backFromPodcast()
    #expect(reopened.destination == .search && reopened.search == "Alpha")
    #expect(reopened.selection == ["a"])

    window.navigate(to: .playlist("default"))
    #expect(window.podcastOrigin == nil)
    window.navigate(to: .subscription("s"))
    window.backFromPodcast()
    #expect(window.destination == .playlist("default"))

    // A page restored from an older archive has no origin; Subscriptions is safe.
    let legacy = WindowModel()
    legacy.destination = .subscription("s")
    legacy.backFromPodcast()
    #expect(legacy.destination == .subscriptions)
}

@MainActor @Test(arguments: [false, true])
func factBadgesTrackEitherPublicationOrder(publishStateFirst: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b")])
    let initial = try await db.readLibraryUpdate(since: nil)
    guard case let .snapshot(snapshot) = initial.value else {
        Issue.record("Expected initial Library snapshot")
        return
    }
    let library = LibraryModel(snapshot: snapshot, deviceID: "this")
    let identity = library.snapshotIdentity
    let quiet = Mutex(false)
    let other = library.episodeBadge("b")
    withObservationTracking {
        _ = other.text
        _ = library.snapshotIdentity
    } onChange: { quiet.withLock { $0 = true } }

    try await db.recordAll([.markPlayed(episodeId: "a", source: .user), .setStar(episodeId: "a", starred: true)], at: 1)
    let update = try await db.readLibraryUpdate(since: initial.revision)
    guard case let .patch(patch) = update.value else {
        Issue.record("Expected targeted fact patch")
        return
    }
    if publishStateFirst { #expect(!library.applyLocalChanges(patch, playlists: [])) }
    let catalogue = try await db.episodeStore.podcastCatalogue("s")
    #expect(catalogue.revision == update.revision)
    let detail = try #require(catalogue.value.first { $0.episode.id == "a" })
    let row = library.row("a", detail: detail)
    let header = await PodcastPageHeader.prepare(.init(subscription: subscription(), publisher: nil))
    let page = await PodcastPageRows.publisherRows(nil, catalogue: catalogue.value, subscribed: true,
                                                  search: "", header: header, library: library)
    let publisherRow = try #require(page.episodes.first { $0.localID == "a" })
    if !publishStateFirst {
        #expect(row.stateText == "Unplayed")
        #expect(publisherRow.stateText == "Unplayed")
        let badgeChanged = Mutex(false)
        withObservationTracking { _ = row.stateText } onChange: { badgeChanged.withLock { $0 = true } }
        #expect(!library.applyLocalChanges(patch, playlists: []))
        #expect(badgeChanged.withLock { $0 })
    }
    #expect(row.stateText == "Played · Starred")
    #expect(publisherRow.stateText == row.stateText)
    #expect(library.episodeFact("a")?.played != nil)
    #expect(library.snapshotIdentity === identity)
    #expect(!quiet.withLock { $0 })
}

@MainActor @Test(arguments: [false, true])
func publisherBadgeShowsRestoredProgressInEitherPublicationOrder(publishStateFirst: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.playlists[0].entries = [.init(episodeId: "a", position: 13, positionAt: 1)]
    try await db.saveState(state)
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b")])
    let mark = Change.markPlayed(episodeId: "a", source: .user)
    let receipt = try await db.reversibleEditWithRevision(at: 2, changes: [mark]) { _ in [mark] }
    let initial = try await db.readLibraryUpdate(since: nil)
    guard case let .snapshot(snapshot) = initial.value else {
        Issue.record("Expected initial Library snapshot")
        return
    }
    #expect(snapshot.state.playlists[0].entries.isEmpty)
    let library = LibraryModel(snapshot: snapshot, deviceID: "this")
    let unrelated = library.episodeBadge("b")
    let quiet = Mutex(false)
    withObservationTracking { _ = unrelated.text } onChange: { quiet.withLock { $0 = true } }

    _ = try await db.reverseEdit(receipt.inverse, at: 3)
    let update = try await db.readLibraryUpdate(since: initial.revision)
    guard case let .patch(patch) = update.value else {
        Issue.record("Expected targeted Undo patch")
        return
    }
    let playlists = await library.preparePlaylistChanges(patch.state.playlists)
    if publishStateFirst { _ = library.applyLocalChanges(patch, playlists: playlists) }
    let catalogue = try await db.episodeStore.podcastCatalogue("s")
    #expect(catalogue.revision == update.revision)
    let header = await PodcastPageHeader.prepare(.init(subscription: subscription(), publisher: nil))
    let page = await PodcastPageRows.publisherRows(nil, catalogue: catalogue.value, subscribed: true,
                                                  search: "", header: header, library: library)
    let row = try #require(page.episodes.first { $0.localID == "a" })
    if !publishStateFirst {
        #expect(row.stateText == "Played")
        _ = library.applyLocalChanges(patch, playlists: playlists)
    }
    #expect(library.memberships("a").first?.position == 13)
    #expect(row.stateText == "In progress")

    // A membership-only change must invalidate this same badge.
    let removal = try await db.record(.removeEntry(playlistId: defaultPlaylistId, episodeId: "a"), at: 4)
    let removed = try await db.readLibraryUpdate(since: update.revision)
    guard case let .patch(removedPatch) = removed.value else {
        Issue.record("Expected targeted removal patch")
        return
    }
    #expect(removal.change == .removeEntry(playlistId: defaultPlaylistId, episodeId: "a"))
    let observed = Mutex(false)
    withObservationTracking { _ = row.stateText } onChange: { observed.withLock { $0 = true } }
    _ = library.applyLocalChanges(removedPatch, playlists: await library.preparePlaylistChanges(removedPatch.state.playlists))
    #expect(row.stateText == "Unplayed")
    #expect(observed.withLock { $0 })
    #expect(!quiet.withLock { $0 })
}

#if DEBUG
@MainActor @Test func publisherBadgeObservationIndexFollowsLiveRows() {
    let initial = State.initial()
    let library = LibraryModel(snapshot: .init(state: initial, subscriptions: []), deviceID: "this")
    let retained = library.episodeBadge("visible")
    for start in stride(from: 0, to: 1_000, by: 100) {
        let badges = (start..<start + 100).map { library.episodeBadge("row-\($0)") }
        #expect(library.episodeBadgeObservationCount == 101)
        withExtendedLifetime(badges) {}
    }
    #expect(library.episodeBadgeObservationCount == 1)
    var after = initial
    after.episodeStates["visible"] = EpisodeState(episodeId: "visible", played: nil, starred: true)
    _ = library.applyLocalState(.init(state: after, subscriptions: []))
    #expect(retained.text == "Unplayed · Starred")
    #expect(library.episodeBadgeObservationCount == 1)
    withExtendedLifetime(retained) {}
}
#endif
