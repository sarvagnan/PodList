import Foundation
import Testing
import PodListDomain
import PodListData
@testable import PodListUI

@MainActor @Test func sidebarSelectionTracksAllViewsAndPodcastParentWithoutChangingContent() {
    let window = WindowModel()
    window.collapsedSidebarSections = ["Views", "Playlists"]
    window.navigate(to: .views)
    #expect(window.sidebarSelection == .views)
    #expect(window.collapsedSidebarSections == ["Playlists"])
    window.navigate(to: .subscription("podcast"))
    window.selection = ["episode"]
    window.search = "query"
    #expect(window.sidebarSelection == .subscriptions)
    #expect(window.destination == .subscription("podcast"))
    #expect(window.selection == ["episode"] && window.search == "query")
    for destination in [Destination.view("view"), .playlist("playlist"), .subscriptions, .search, .trash] {
        window.navigate(to: destination)
        #expect(window.sidebarSelection == destination)
    }
    window.navigate(to: nil)
    #expect(window.sidebarSelection == nil)
}

@Test func sharingUsesEpisodePageThenEnclosureAndRejectsNonWebLinks() {
    #expect(ShareLinks.episode(page: " https://publisher/episode ", enclosure: "https://publisher/audio.mp3")?.absoluteString == "https://publisher/episode")
    #expect(ShareLinks.episode(page: "javascript:alert(1)", enclosure: "https://publisher/audio.mp3")?.absoluteString == "https://publisher/audio.mp3")
    #expect(ShareLinks.episode(page: nil, enclosure: "file:///tmp/audio") == nil)
    #expect(ShareLinks.podcast(page: nil, feed: "https://publisher/rss")?.absoluteString == "https://publisher/rss")
}

@MainActor @Test func addSheetDefaultsToActiveUnlessAnUnfinishedDraftChoseAnotherTarget() {
    let defaults = UserDefaults(suiteName: UUID().uuidString)!
    let drafts = PlaylistDrafts(scope: "test", defaults: defaults)
    var first = State.initial().playlists[0], second = first
    first.id = "one"; second.id = "two"
    drafts["add/target"] = "one"
    #expect(drafts.addTarget(prefix: "add", active: "two", playlists: [first, second], preferNew: false) == "two")
    drafts["add/open"] = "true"
    #expect(drafts.addTarget(prefix: "add", active: "two", playlists: [first, second], preferNew: false) == "one")
    #expect(drafts.addTarget(prefix: "add", active: "two", playlists: [second], preferNew: false) == "two")
    #expect(drafts.addTarget(prefix: "add", active: "two", playlists: [first, second], preferNew: true) == "new")
}

@MainActor @Test func bulkDownloadRulesAreOneUndoStepAndRejectInvalidBatchAtomically() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    #expect(await app.setDownloadRules(subscriptions: ["s", "other"], mode: .allNew, cap: 5))
    #expect(try await db.loadState().downloadRules.filter { $0.mode == .allNew && $0.keepAtMost == 5 }.count == 2)
    await app.editing?.reverse()
    #expect(try await db.loadState().downloadRules.filter { $0.deviceId == app.library?.deviceID }.allSatisfy { $0.mode == .never })
    await app.editing?.reverse(redo: true)
    let before = try await db.outbox()
    #expect(await app.setDownloadRules(subscriptions: ["s", "other"], mode: .allNew, cap: 0) == false)
    #expect(try await db.outbox() == before)
    app.disconnect()
}

@Test func emptyEpisodesDistinguishLoadingSubscriptionsAndMatches() async throws {
    let empty = LibraryModel(fixture: .init(state: .initial(), subscriptions: [], episodes: []), deviceID: "this")
    #expect(empty.emptyEpisodes(syncing: true) == .loading)
    #expect(empty.emptyEpisodes(syncing: false) == .noSubscriptions)
    let removed = LibraryModel(fixture: .init(state: .initial(), subscriptions: [subscription(removed: true)], episodes: []), deviceID: "this")
    #expect(removed.emptyEpisodes(syncing: false) == .noSubscriptions)
    let subscribed = try await fixtureModel()
    #expect(subscribed.emptyEpisodes(syncing: false) == .noMatches)
    #expect(subscribed.emptyEpisodes(syncing: true) == .loading)
}

@Test func syncScheduleCoalescesBurstsAndRestartsTimeoutAfterEveryPass() {
    var schedule = SyncSchedule()
    let first = schedule.trigger()
    let burst = schedule.trigger()
    #expect(first && !burst) // Do not restart the first trigger's settling window.
    schedule.begin()
    let firstDelay = schedule.finish()
    #expect(firstDelay == .seconds(60))
    #expect(schedule.phase == .waiting)
    schedule.timeoutReached()
    #expect(schedule.phase == .settling)
    let timeoutBurst = schedule.trigger()
    #expect(!timeoutBurst)
    schedule.begin()
    let duringPass = schedule.trigger() // An edit after the push needs another pass.
    let coalesced = schedule.trigger()
    #expect(!duringPass && !coalesced)
    let retryDelay = schedule.finish()
    #expect(retryDelay == .seconds(2))
    #expect(schedule.phase == .settling)
    schedule.begin()
    let finalDelay = schedule.finish()
    #expect(finalDelay == .seconds(60))
}

private struct PodcastPagePublisher: PublisherReader {
    func read(_ url: URL) async throws -> Data {
        Data("<rss><channel><title>Podcast</title><item><guid>one</guid><title>Episode</title><enclosure url='https://example.com/audio'/></item></channel></rss>".utf8)
    }
}

@MainActor @Test func podcastPagePreparationAndChooserShareNamedUndoBeforeAndAfterSubscribe() async throws {
    for subscribed in [false, true] {
        let db = try LocalDatabase(path: ":memory:", standalone: true)
        try await db.ensureState()
        let source = PodcastLibrary(database: db, publisher: PodcastPagePublisher())
        let feed = "https://example.com/rss"
        if subscribed { _ = try await source.subscribe(feed) }
        let defaults = UserDefaults(suiteName: UUID().uuidString)!
        let editor = LibraryEditingModel(database: db, source: source, scope: "test", defaults: defaults)
        let id = try await editor.prepareEpisode(feed, guid: "one")
        #expect(editor.edits.history.undo == nil) // Reading metadata is not a Playlist edit.
        #expect(await editor.edits.add([id], placement: .now) != nil)
        #expect(editor.undoName == "Play Now")
        #expect(try await db.loadState().playlists[0].cursor == id)
        await editor.undo()
        #expect(try await db.loadState().playlists[0].entries.isEmpty)
        #expect(editor.redoName == "Play Now")
        await editor.redo()
        #expect(try await db.loadState().playlists[0].cursor == id)
        await editor.undo()
        #expect(await editor.edits.add([id], newName: "Commute", placement: .next) != nil)
        #expect(editor.undoName == "Play Next")
        #expect(try await db.loadState().playlists.last?.name == "Commute")
        await editor.undo()
        #expect(try await db.loadState().playlists.count == 1)
        await editor.redo()
        #expect(try await db.loadState().playlists.last?.entries.first?.episodeId == id)
        #expect((try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt == nil) == subscribed)
    }
}

@MainActor @Test func publisherActionCannotCrossLibrarySwitchDuringPreparation() async throws {
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
        databaseFactory: { _ in try LocalDatabase(path: ":memory:", standalone: true) })
    await app.startStandalone()
    defer { app.disconnect() }
    for play in [true, false] {
        let original = try #require(app.libraryEditing)
        var presented: String?
        await original.performPublisherAction(in: app, play: play) {
            // Complete a switch while the old publisher request is suspended.
            app.disconnect()
            await app.startStandalone()
            return "old-episode"
        } present: { presented = $0 }
        let replacement = try #require(app.libraryEditing)
        #expect(original !== replacement)
        #expect(presented == nil)
        #expect(replacement.edits.history.undo == nil)
        #expect(original.edits.history.undo == nil)
    }
}
