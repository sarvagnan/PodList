import Foundation
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

private let feedXML = """
<rss version="2.0"><channel><title>Science &amp; stories</title><description>About science</description><item><guid>one</guid><title>First</title><enclosure url="https://example.com/one.mp3" type="audio/mpeg" length="10"/></item><item><guid>two</guid><title>Second</title><enclosure url="https://example.com/two.mp3" type="audio/mpeg" length="10"/></item></channel></rss>
"""
private actor PublisherFixture: PublisherReader {
    var fail = Set<String>()
    func setFailure(_ url: String, _ failed: Bool) { if failed { fail.insert(url) } else { fail.remove(url) } }
    func read(_ url: URL) async throws -> Data {
        if fail.contains(url.absoluteString) { throw URLError(.notConnectedToInternet) }
        if url.host == "itunes.apple.com" { return Data(#"{"results":[{"collectionName":"Science","artistName":"Author","feedUrl":"https://example.com/rss","artworkUrl600":"https://example.com/art.png"},{"collectionName":"No feed"}]}"#.utf8) }
        return Data(feedXML.utf8)
    }
}
@MainActor private func editing(_ db: LocalDatabase, publisher: PublisherFixture = PublisherFixture(), defaults: UserDefaults? = nil) -> LibraryEditingModel {
    LibraryEditingModel(database: db, source: PodcastLibrary(database: db, publisher: publisher), scope: UUID().uuidString, defaults: defaults ?? UserDefaults(suiteName: UUID().uuidString)!)
}

@Test func unsubscribeRequiresTwoClicksAndResetsOnOtherInteraction() {
    var control = UnsubscribeControl()
    let first = control.click()
    #expect(!first && control.isArmed)
    let second = control.click()
    #expect(second && !control.isArmed)
    let rearm = control.click()
    #expect(!rearm)
    control.reset()
    #expect(!control.isArmed)
    let afterReset = control.click()
    #expect(!afterReset)
    let confirm = control.click()
    #expect(confirm)
}

@MainActor @Test func viewNamesAreUniqueAtomicallyAndTrimmedAcrossWindows() async throws {
    let db = try LocalDatabase(path: ":memory:"); try await db.ensureState()
    let one = editing(db), two = editing(db)
    let view = PodListDomain.View(id: "one", name: "  Commute  ", filter: .init(), sort: .publishedDesc, limit: nil)
    try await one.saveView(view)
    #expect(try await db.loadState().views.first?.name == "Commute")
    await #expect(throws: (any Error).self) { try await two.saveView(.init(id: "two", name: "commUTE", filter: .init(), sort: .publishedDesc, limit: nil)) }
    await #expect(throws: (any Error).self) { try await two.saveView(.init(id: "two", name: " \n", filter: .init(), sort: .publishedDesc, limit: nil)) }
    var renamed = view; renamed.name = "Fresh"
    try await one.saveView(renamed)
    #expect(try await db.loadState().views.count == 1)
    await one.undo()
    #expect(try await db.loadState().views.first?.name == "Commute")
    await one.redo()
    #expect(try await db.loadState().views.first?.name == "Fresh")
    try await one.deleteView(renamed)
    #expect(try await db.loadState().views.isEmpty)
    await one.undo()
    #expect(try await db.loadState().views.first?.name == "Fresh")
}

@MainActor @Test func undoViewDeleteAfterSyncedRestoreAcceptsTheExistingViewDespiteANameConflict() async throws {
    let db = try await fixtureDatabase()
    let actions = editing(db)
    let original = try #require(try await db.loadState().views.first)
    let duplicate = PodListDomain.View(id: "peer-view", name: original.name, filter: .init(played: .unplayed), sort: .publishedDesc, limit: nil)
    try await actions.deleteView(original)
    try await pullPeerChanges([.saveView(view: original), .saveView(view: duplicate)], into: db)
    let restored = try await db.loadState().views
    await actions.undo()
    #expect(actions.error == nil && actions.notice == "Undone: Delete View")
    #expect(try await db.loadState().views == restored)
    #expect(try await db.outbox().isEmpty)
    await actions.redo()
    let redone = try await db.loadState().views
    #expect(!redone.contains { $0.id == original.id } && redone.contains(duplicate))
}

@MainActor @Test func viewMatchingUsesAllConditionsAndSaveValidatesThem() async throws {
    let db = try await fixtureDatabase()
    let model = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this", now: 1000)
    var view = PodListDomain.View(id: "edit", name: "Edited", filter: .init(), sort: .publishedDesc, limit: nil)
    #expect(model.viewEpisodes(view).count == 3)
    view.filter.published = .between(from: 150, to: 250)
    #expect(model.viewEpisodes(view).map(\.id) == ["b"])
    view.filter = .init(podcasts: .init(mode: .include, subscriptionIds: ["s"]), text: "details", played: .unplayed, starred: false, notInAnyPlaylist: nil, minDuration: 100, maxDuration: 400)
    #expect(model.viewEpisodes(view).map(\.id) == ["a"])
    view.filter.notInAnyPlaylist = true
    #expect(model.viewEpisodes(view).isEmpty)
    view.filter = .init(played: .inProgress)
    #expect(model.viewEpisodes(view).map(\.id) == ["a"])
    view.filter = .init(); view.sort = .durationAsc; view.limit = 1
    #expect(model.viewEpisodes(view).count == 1)
    let actions = editing(db)
    try await actions.saveView(view)
    #expect(try await db.loadState().views.last == view)
    view.filter.minDuration = 500; view.filter.maxDuration = 100
    await #expect(throws: (any Error).self) { try await actions.saveView(view) }
    #expect(ViewEdits.problem(view) != nil)
    view.filter = .init(); view.limit = 0
    #expect(ViewEdits.problem(view) != nil)
}

@MainActor @Test func searchPromotionUsesMentionsAndRefusesDuplicateNames() async throws {
    let db = try await fixtureDatabase(), actions = editing(db)
    let model = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    let query = "sciénce details"
    let rows = model.rows(for: .search, search: query)
    let view = PodListDomain.View(id: "search", name: "Science Search", filter: .init(text: query), sort: .publishedDesc, limit: nil)
    #expect(rows.map(\.id) == model.viewEpisodes(view).map(\.id))
    try await actions.saveView(view)
    await #expect(throws: (any Error).self) { try await actions.saveView(.init(id: "another", name: " science search ", filter: .init(), sort: .publishedDesc, limit: nil)) }
}

@MainActor @Test func unsubscribeKeepsOrphansAndStandaloneUndoWorksOffline() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = PublisherFixture(), actions = editing(db, publisher: http)
    try await actions.subscribe("https://example.com/rss")
    let snapshot = try await db.readCatalogueFixture(), sub = try #require(snapshot.subscriptions.first), ep = try #require(snapshot.episodes.first)
    try await actions.edit(.setStar(episodeId: ep.id, starred: true))
    try await actions.unsubscribe(sub)
    let after = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "this")
    #expect(after.libraryEpisodes.map(\.id) == [ep.id])
    #expect(after.fixtureEpisodes.count == 2)
    await http.setFailure(sub.feedUrl, true)
    await actions.undo()
    #expect(actions.redoName == "Unsubscribe" && actions.error == nil)
    await http.setFailure(sub.feedUrl, false)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt == nil)
    await actions.redo()
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt != nil)
    #expect(try await db.outbox().isEmpty)
}

@MainActor @Test func scopedDraftsAndGettingStartedSurviveRecreationAndSeedOnlyOnce() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!
    let source = PodcastLibrary(database: db, publisher: PublisherFixture())
    let first = LibraryEditingModel(database: db, source: source, scope: "one", defaults: defaults)
    first.setDraft("Unfinished", field: "rename.v"); first.showGettingStarted = false
    try await first.initialize()
    #expect(try await db.loadState().views.count == 3)
    try await db.record(.deleteView(viewId: "starter-week"), at: 1)
    let next = LibraryEditingModel(database: db, source: source, scope: "one", defaults: defaults)
    #expect(next.draft("rename.v") == "Unfinished" && !next.showGettingStarted)
    try await next.initialize()
    #expect(try await db.loadState().views.count == 2)
    let separate = LibraryEditingModel(database: db, source: source, scope: "two", defaults: defaults)
    #expect(separate.draft("rename.v").isEmpty)
}

@MainActor @Test func opmlPartialImportProgressAndRetryKeepSuccessfulFeeds() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = PublisherFixture(), actions = editing(db, publisher: http)
    var announcements: [String] = []
    actions.edits.announcements.post = { message, _ in announcements.append(message) }
    let good = "https://example.com/good", bad = "https://example.com/bad"
    await http.setFailure(bad, true)
    await actions.selectOPML("<opml><body><outline xmlUrl='\(good)'/><outline xmlUrl='\(bad)'/><outline xmlUrl='\(good)'/></body></opml>", name: "My podcasts.opml")
    #expect(actions.importName == "My podcasts.opml" && actions.importTotal == 2 && actions.importExisting == 0 && actions.importReady)
    #expect(try await db.readLibraryMetadata().subscriptions.isEmpty)
    #if os(macOS)
    #expect(PersistentMenuActions.imports(actions)[.cancelImport] == nil)
    #expect(PersistentMenuActions.imports(actions)[.retryImport] == nil)
    #expect(PersistentMenuActions.imports(actions)[.showImport] != nil)
    #endif
    await actions.importSelected()
    #expect(actions.importCompleted == 2 && actions.importTotal == 2 && actions.importFailed == [bad] && !actions.busy)
    #if os(macOS)
    actions.importPresented = false
    let commands = PersistentMenuActions.imports(actions)
    #expect(commands[.cancelImport] == nil && commands[.retryImport] != nil)
    let showResults = try #require(commands[.showImport]); showResults()
    #expect(actions.importPresented)
    #endif
    #expect(announcements.filter { $0 == "Imported 1; already in the Library 0; failed 1." }.count == 1)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 1)
    await http.setFailure(bad, false); await actions.retryImport()
    #expect(actions.importFailed.isEmpty)
    #if os(macOS)
    #expect(PersistentMenuActions.imports(actions)[.retryImport] == nil)
    #expect(PersistentMenuActions.imports(actions)[.showImport] != nil)
    #endif
    #expect(try await db.readLibraryMetadata().subscriptions.count == 2)
}

@MainActor @Test func standaloneStartsWithoutTransportAndRestoresTheSameDatabase() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let store = MemoryConnectionStore()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in fatalError("Standalone must never create a server transport") })
    await app.start(); await app.startStandalone()
    #expect(app.isStandalone && app.origin == nil && app.library?.state.views.count == 3)
    #expect(store.currentOrigin == "standalone")
    await app.record(.setPlaybackSettings(settings: .init(speed: 1.5, skipIntro: 15, skipOutro: 20, volumeBoost: true)))
    await app.record(.setTrashDays(days: 7))
    let second = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db })
    await second.start()
    #expect(second.library?.state.playbackSettings.speed == 1.5)
    #expect(second.library?.state.trashDays == 7)
    #expect(try await db.outbox().isEmpty)
    app.disconnect(); second.disconnect()
}

private actor SubscriptionTransport: SyncTransport {
    var fail = false
    var sub = subscription()
    func setFailure(_ value: Bool) { fail = value }
    func request(method: String, path: String, body: String?) async throws -> String {
        if fail { throw URLError(.notConnectedToInternet) }
        if method == "DELETE" { sub.unsubscribedAt = 100 }
        else if method == "POST" { sub.unsubscribedAt = nil }
        return try ProtocolJSON.encode(sub)
    }
}
@MainActor @Test func failedServerUndoAndRedoRemainAvailableForRetry() async throws {
    let db = try LocalDatabase(path: ":memory:"); try await db.ensureState()
    let transport = SubscriptionTransport()
    let actions = LibraryEditingModel(database: db, source: PodcastLibrary(database: db, transport: transport), scope: UUID().uuidString)
    try await actions.subscribe("https://example.com/s")
    try await actions.unsubscribe(subscription())
    await transport.setFailure(true); await actions.undo()
    #expect(actions.undoName == "Unsubscribe" && actions.error != nil)
    await transport.setFailure(false); await actions.undo()
    #expect(actions.redoName == "Unsubscribe" && actions.error == nil)
    await transport.setFailure(true); await actions.redo()
    #expect(actions.redoName == "Unsubscribe" && actions.error != nil)
    await transport.setFailure(false); await actions.redo()
    #expect(actions.undoName == "Unsubscribe" && actions.error == nil)
}

@MainActor @Test func standaloneDirectorySearchResolvesNamesAndSkipsResultsWithoutFeeds() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let source = PodcastLibrary(database: db, publisher: PublisherFixture())
    let results = try await source.search(" science ")
    #expect(results.count == 1 && results.first?.title == "Science")
    #expect(results.first?.feedUrl == "https://example.com/rss")
}

@MainActor @Test func sharedHistoryOrdersPlaylistViewAndSubscriptionEdits() async throws {
    let db = try await fixtureDatabase()
    let actions = editing(db)
    let history = actions.edits
    let playlist = try #require(await history.create(name: "Commute"))
    let view = PodListDomain.View(id: "v-latest", name: "Latest", filter: .init(), sort: .publishedDesc, limit: nil)
    try await actions.saveView(view)
    try await actions.edit(.setSubscriptionOverrides(subscriptionId: "s", playbackSettings: .init(speed: 1.75), playedThreshold: 60))
    #expect(history.undoTitle == "Undo Subscription Settings")
    await history.reverse()
    #expect(try await db.readLibraryMetadata().subscriptions.first { $0.id == "s" }?.playbackSettings.speed == 1.5)
    #expect(history.undoTitle == "Undo Edit View")
    await history.reverse()
    #expect(try await db.loadState().views.contains { $0.id == view.id } == false)
    #expect(history.undoTitle == "Undo New Playlist")
    await history.reverse()
    #expect(try await db.loadState().playlists.contains { $0.id == playlist } == false)
    #expect(history.redoTitle == "Redo New Playlist")
    await history.reverse(redo: true)
    await history.reverse(redo: true)
    await history.reverse(redo: true)
    #expect(try await db.readLibraryMetadata().subscriptions.first { $0.id == "s" }?.playbackSettings.speed == 1.75)
    #expect(try await db.loadState().views.contains(view))
    #expect(try await db.loadState().playlists.contains { $0.id == playlist })
    await history.reverse()
    _ = await history.setStar(["a"], starred: true)
    #expect(history.redoTitle == "Redo")
    #expect(actions.undoName == "Star")
}

@MainActor @Test func changingLibraryClearsSharedHistoryAndRejectsLateRegistrations() async throws {
    let db = try LocalDatabase(path: ":memory:"); try await db.ensureState()
    let actions = editing(db)
    try await actions.saveView(.init(id: "old", name: "Old Library", filter: .init(), sort: .publishedDesc, limit: nil))
    #expect(actions.undoName == "Edit View")
    actions.endSession()
    #expect(actions.undoName == nil)
    try await actions.saveView(.init(id: "pending", name: "Late old edit", filter: .init(), sort: .publishedDesc, limit: nil))
    #expect(actions.undoName == nil)
}

@MainActor @Test func subscriptionRequestsShareUndoOrderWithViewsAndPlaylists() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let actions = editing(db), history = actions.edits
    _ = await history.create(name: "Commute")
    try await actions.subscribe("https://example.com/rss")
    let sub = try #require(try await db.readLibraryMetadata().subscriptions.first)
    try await actions.saveView(.init(id: "v", name: "View", filter: .init(), sort: .publishedDesc, limit: nil))
    try await actions.unsubscribe(sub)
    #expect(history.undoTitle == "Undo Unsubscribe")
    await history.reverse()
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt == nil)
    #expect(history.undoTitle == "Undo Edit View")
    await history.reverse()
    #expect(history.undoTitle == "Undo Subscribe")
    await history.reverse()
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt != nil)
    #expect(history.undoTitle == "Undo New Playlist")
}

@MainActor @Test func cancellingEditViewDiscardsOnlyThisWindowsDraftAfterAPeerSave() async throws {
    let db = try await fixtureDatabase(), editor = editing(db)
    let original = try #require(try await db.loadState().views.first)
    var first = editor.viewDraft(for: original, in: "first", creating: false)
    first.edit(.mentions) { $0.filter.text = "science" }
    editor.stageViewDraft(first, in: "first")
    #expect(try await editor.savedView(original.id) == original)

    var second = editor.viewDraft(for: original, in: "second", creating: false)
    second.edit(.name) { $0.name = "Saved in another window" }
    try await editor.saveViewDraft(second, creating: false)
    let written = try await db.outbox()
    var secondDraft = second
    secondDraft.edit(.sort) { $0.sort = .durationDesc }
    editor.stageViewDraft(secondDraft, in: "second")
    editor.discardViewDraft(original.id, in: "first", creating: false)

    #expect(try await editor.savedView(original.id) == second.value)
    #expect(try await db.outbox() == written)
    #expect(editor.undoName == "Edit View")
    #expect(editor.viewDraft(for: second.value, in: "first", creating: false).touched.isEmpty)
    #expect(editor.viewDraft(for: second.value, in: "second", creating: false) == secondDraft)
}

@MainActor @Test func editViewKeepsRawNumbersAndMergesUntouchedFieldsAcrossSync() async throws {
    let db = try await fixtureDatabase(), editor = editing(db)
    let original = PodListDomain.View(id: "editing", name: "Original", filter: .init(published: .lastDays(days: 7)), sort: .publishedDesc, limit: nil)
    try await pullPeerChanges([.saveView(view: original)], into: db)
    var draft = editor.viewDraft(for: original, in: "window", creating: false)
    let locale = Locale(identifier: "en_US")
    draft.setNumber("007", for: .published, locale: locale)
    draft.setNumber("-", for: .minimumLength, locale: locale)
    var peer = original
    peer.name = "Renamed by peer"
    peer.filter.published = nil
    peer.limit = 12
    try await pullPeerChanges([.saveView(view: peer)], into: db)
    draft.receive(peer)
    #expect(draft.numbers == [.published: "007", .minimumLength: "-"])
    #expect(draft.value.filter.published == .lastDays(days: 7))
    #expect(draft.value.name == peer.name && draft.value.limit == 12)

    draft.setNumber("2.5", for: .minimumLength, locale: locale)
    peer.sort = .durationAsc
    try await pullPeerChanges([.saveView(view: peer)], into: db)
    try await editor.saveViewDraft(draft, creating: false)
    var expected = peer
    expected.filter.published = .lastDays(days: 7)
    expected.filter.minDuration = 150
    #expect(try await editor.savedView(original.id) == expected)
    await editor.undo()
    #expect(try await editor.savedView(original.id) == peer)
}

@MainActor @Test func cancellingNewViewClearsDraftWithoutCreatingOrDeletingOtherViews() async throws {
    let db = try await fixtureDatabase(), editor = editing(db)
    let before = try await db.loadState().views
    let new = PodListDomain.View(id: "new-session", name: "", filter: .init(), sort: .publishedDesc, limit: nil)
    editor.setDraft(new.id, field: "newViewID.window")
    var draft = editor.viewDraft(for: new, in: "window", creating: true)
    draft.edit(.name) { $0.name = "Unfinished" }
    editor.stageViewDraft(draft, in: "window")
    editor.discardViewDraft(new.id, in: "window", creating: true)
    #expect(try await db.loadState().views == before)
    #expect(!editor.hasDraft("newViewID.window"))
    #expect(editor.viewDraft(for: new, in: "window", creating: true).value == new)
}

@MainActor @Test func gettingStartedWaitsForCatalogueCompletionThenHidesAfterSubscription() async throws {
    let db = try LocalDatabase(path: ":memory:"); try await db.ensureState()
    let editor = editing(db)
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(!editor.showGettingStarted)
    try await editor.initialize()
    #expect(try await db.loadState().views.isEmpty)
    try await db.setMeta("userCursor", "0")
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(!editor.showGettingStarted)
    try await db.upsertLibrary(subscriptions: [], episodes: [], cursor: 1)
    editor.reconcile(try await db.readLibraryMetadata())
    try await editor.initialize()
    #expect(!editor.showGettingStarted)
    #expect(try await db.loadState().views.isEmpty)
    try await db.upsertLibrary(subscriptions: [], episodes: [], cursor: 2, catalogueComplete: true)
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(editor.showGettingStarted)
    try await editor.initialize()
    #expect(try await db.loadState().views.count == 3)
    try await editor.subscribe("https://example.com/rss")
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(!editor.showGettingStarted)
}

@MainActor @Test func gettingStartedWaitsForAllAddFlowsWithoutErasingInput() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let editor = editing(db)
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(editor.showGettingStarted)
    editor.beginAddingPodcasts(); editor.beginAddingPodcasts()
    editor.setDraft("another unfinished feed", field: "addPodcasts")
    try await editor.subscribe("https://example.com/rss")
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(editor.showGettingStarted)
    #expect(editor.draft("addPodcasts") == "another unfinished feed")
    editor.endAddingPodcasts()
    #expect(editor.showGettingStarted)
    editor.endAddingPodcasts()
    #expect(!editor.showGettingStarted)
    #expect(editor.draft("addPodcasts") == "another unfinished feed")
}

@MainActor @Test func reopenedGettingStartedStaysAndRemembersDismissal() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!
    let source = PodcastLibrary(database: db, publisher: PublisherFixture())
    let editor = LibraryEditingModel(database: db, source: source, scope: "reopened", defaults: defaults)
    try await editor.subscribe("https://example.com/rss")
    let snapshot = try await db.readLibraryMetadata()
    editor.reconcile(snapshot)
    #expect(!editor.showGettingStarted)
    editor.showGettingStarted = true
    editor.reconcile(snapshot)
    editor.beginAddingPodcasts(); editor.endAddingPodcasts()
    #expect(editor.showGettingStarted)
    let recreated = LibraryEditingModel(database: db, source: source, scope: "reopened", defaults: defaults)
    recreated.reconcile(snapshot)
    #expect(recreated.showGettingStarted)
    recreated.showGettingStarted = false
    recreated.reconcile(snapshot)
    #expect(!recreated.showGettingStarted)
    let dismissed = LibraryEditingModel(database: db, source: source, scope: "reopened", defaults: defaults)
    dismissed.reconcile(snapshot)
    #expect(!dismissed.showGettingStarted)
}

@MainActor @Test func gettingStartedKeepsLastDecisionDuringTemporaryLoading() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let editor = editing(db)
    let loading = LibrarySnapshot(state: .initial(), subscriptions: [], isReady: false)
    editor.reconcile(loading)
    #expect(!editor.showGettingStarted)
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(editor.showGettingStarted)
    editor.reconcile(loading)
    #expect(editor.showGettingStarted)
    try await editor.subscribe("https://example.com/rss")
    editor.reconcile(try await db.readLibraryMetadata())
    #expect(!editor.showGettingStarted)
    editor.reconcile(loading)
    #expect(!editor.showGettingStarted)
}


@MainActor @Test func opmlSelectionCancelErrorsAndDuplicatesNeverSubscribeBeforeImport() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let actions = editing(db)
    let feed = "https://example.com/known"
    try await actions.subscribe(feed)
    let xml = "<opml><body><outline xmlUrl='\(feed)'/><outline xmlUrl='\(feed)'/></body></opml>"
    await actions.selectOPML(xml, name: "Known.opml")
    #expect(actions.importTotal == 1 && actions.importExisting == 1)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 1)
    actions.cancelImportSelection()
    await actions.importSelected()
    #expect(actions.importTotal == 0 && actions.importCompleted == 0)
    await actions.selectOPML("<broken>", name: "Broken.opml")
    #expect(!actions.importReady && actions.error == "This file is not valid OPML. Check the XML near line 1.")
    await actions.selectOPML(xml, name: "Known.opml")
    await actions.importSelected()
    #expect(actions.importResults[feed] == "Already in the Library")
    #expect(actions.importCompleted == 1)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 1)
}

private actor PausedImportPublisher: PublisherReader {
    var waiting: CheckedContinuation<Void, Never>?
    var started = false
    var reads = 0
    let pauseAtRead: Int
    init(pauseAtRead: Int = 1) { self.pauseAtRead = pauseAtRead }
    func read(_ url: URL) async throws -> Data {
        reads += 1
        if reads == pauseAtRead {
            started = true
            await withCheckedContinuation { waiting = $0 }
        }
        return Data(feedXML.utf8)
    }
    func release() { waiting?.resume(); waiting = nil }
}
@MainActor @Test func closingImportSheetKeepsAppOwnedTaskAndCountProgress() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let publisher = PausedImportPublisher()
    let actions = LibraryEditingModel(database: db, source: PodcastLibrary(database: db, publisher: publisher), scope: UUID().uuidString, defaults: UserDefaults(suiteName: UUID().uuidString)!)
    let feed = "https://example.com/one"
    await actions.selectOPML("<opml><body><outline xmlUrl='\(feed)'/></body></opml>", name: "One.opml")
    actions.startImport()
    while !(await publisher.started) { await Task.yield() }
    #expect(actions.busy && actions.importCompleted == 0 && actions.importTotal == 1)
    actions.importPresented = false
    await publisher.release()
    while actions.busy { await Task.yield() }
    #expect(actions.importCompleted == 1 && actions.importResults[feed] == "Added")
    #expect(try await db.readLibraryMetadata().subscriptions.count == 1)
}

@MainActor @Test func cancellingImportKeepsCompletedAndCurrentPodcastAndResumesOnlyOnRequest() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!, scope = UUID().uuidString
    let publisher = PausedImportPublisher(pauseAtRead: 2)
    let source = PodcastLibrary(database: db, publisher: publisher)
    let actions = LibraryEditingModel(database: db, source: source, scope: scope, defaults: defaults)
    let feeds = ["https://example.com/first", "https://example.com/current", "https://example.com/remaining"]
    var announcements: [String] = []
    actions.edits.announcements.post = { message, _ in announcements.append(message) }
    await actions.selectOPML("<opml><body>\(feeds.map { "<outline xmlUrl='\($0)'/>" }.joined())</body></opml>", name: "Three.opml")
    actions.startImport()
    while !(await publisher.started) { await Task.yield() }
    #expect(actions.importCompleted == 1 && actions.importTotal == 3)
    #if os(macOS)
    actions.importPresented = false
    #expect(PersistentMenuActions.imports(actions)[.retryImport] == nil)
    let cancelImport = try #require(PersistentMenuActions.imports(actions)[.cancelImport]); cancelImport()
    #expect(PersistentMenuActions.imports(actions)[.cancelImport] == nil)
    #else
    actions.cancelImport()
    #endif
    actions.cancelImport() // Repeated clicks cannot start a second cancellation.
    #expect(actions.busy && actions.importCancellationRequested)
    await publisher.release()
    while actions.busy { await Task.yield() }
    #expect(actions.importCompleted == 2 && actions.importReady && actions.importPaused)
    #expect(actions.importResults[feeds[0]] == "Added" && actions.importResults[feeds[1]] == "Added")
    #expect(actions.importResults[feeds[2]] == nil && actions.importFailed.isEmpty)
    #expect(await publisher.reads == 2)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 2)
    #expect(actions.notice?.contains("Import cancelled after 2 of 3.") == true)
    #expect(announcements.filter { $0.hasPrefix("Import cancelled") }.count == 1)

    let relaunched = LibraryEditingModel(database: db, source: source, scope: scope, defaults: defaults)
    relaunched.resumeImport()
    #expect(!relaunched.busy && relaunched.importPaused && relaunched.importReady)
    #expect(relaunched.importCompleted == 2 && relaunched.importTotal == 3)
    #expect(await publisher.reads == 2)
    relaunched.startImport()
    while relaunched.busy { await Task.yield() }
    #expect(relaunched.importCompleted == 3 && !relaunched.importPaused && !relaunched.importReady)
    #expect(await publisher.reads == 3)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 3)
    #expect(defaults.data(forKey: "PodList.\(scope).opmlImport") == nil)
}

@MainActor @Test func cancellingBeforeImportStartsSkipsEveryFeedAndCanDiscardRemainder() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!, scope = UUID().uuidString
    let publisher = PausedImportPublisher()
    let source = PodcastLibrary(database: db, publisher: publisher)
    let actions = LibraryEditingModel(database: db, source: source, scope: scope, defaults: defaults)
    await actions.selectOPML("<opml><body><outline xmlUrl='https://example.com/pending'/></body></opml>", name: "Pending.opml")
    actions.startImport()
    actions.cancelImport()
    while actions.busy { await Task.yield() }
    #expect(actions.importCompleted == 0 && actions.importReady && actions.importPaused)
    #expect(await publisher.reads == 0)
    #expect(try await db.readLibraryMetadata().subscriptions.isEmpty)
    #expect(defaults.data(forKey: "PodList.\(scope).opmlImport") != nil)
    actions.cancelImportSelection()
    #expect(!actions.importReady && !actions.importPaused && actions.importTotal == 0)
    #expect(defaults.data(forKey: "PodList.\(scope).opmlImport") == nil)
    actions.resumeImport()
    #expect(!actions.busy && actions.importTotal == 0)
}

@MainActor @Test func confirmedImportJournalResumesOnLaunchAndSkipsAlreadyAddedPodcasts() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let defaults = UserDefaults(suiteName: UUID().uuidString)!, scope = UUID().uuidString
    let publisher = PublisherFixture(), source = PodcastLibrary(database: db, publisher: publisher)
    let known = "https://example.com/known", pending = "https://example.com/pending"
    _ = try await source.subscribe(known)
    let actions = LibraryEditingModel(database: db, source: source, scope: scope, defaults: defaults)
    await actions.selectOPML("<opml><body><outline xmlUrl='\(pending)'/></body></opml>", name: "Pending.opml")
    #expect(defaults.data(forKey: "PodList.\(scope).opmlImport") == nil)
    // A previous process stopped after Subscribe succeeded, before recording its result.
    defaults.set(try JSONSerialization.data(withJSONObject: ["name": "Resume.opml", "feeds": [known, pending], "results": [:] as [String: String], "failures": [:] as [String: String]]), forKey: "PodList.\(scope).opmlImport")
    let relaunched = LibraryEditingModel(database: db, source: source, scope: scope, defaults: defaults)
    relaunched.resumeImport()
    while relaunched.busy { await Task.yield() }
    #expect(relaunched.importName == "Resume.opml" && relaunched.importCompleted == 2)
    #expect(relaunched.importResults[known] == "Already in the Library")
    #expect(relaunched.importResults[pending] == "Added")
    #expect(defaults.data(forKey: "PodList.\(scope).opmlImport") == nil)
    #expect(try await db.readLibraryMetadata().subscriptions.count == 2)
}
