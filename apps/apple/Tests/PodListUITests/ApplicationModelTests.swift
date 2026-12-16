#if os(macOS)
import AppKit
import class SwiftUI.NSHostingController
#endif
import Foundation
import Testing
import PodListData
import PodListDomain
@testable import PodListUI

@MainActor final class MemoryConnectionStore: ConnectionStore {
    var currentOrigin: String?
    var ids: [String: String] = [:]
    func databaseID(for origin: String) -> String {
        if let id = ids[origin] { return id }
        let id = UUID().uuidString; ids[origin] = id; return id
    }
}

private actor FakeTransport: SyncTransport {
    var offline = false
    var updateRequired = false
    func setUpdateRequired(_ value: Bool) { updateRequired = value }
    var healthResponse = #"{"status":"ok","protocolVersion":4}"#
    var snapshot: State
    init(snapshot: State = fixtureState()) { self.snapshot = snapshot }
    var paths: [String] = []
    private var podcastRefreshFails = false
    private var otherPodcastRefreshFails = false
    /// When set, the server answers that both podcasts weren't due (protocol v8 NotDue).
    private var notDueAt: [String: Int64] = [:]
    private var unfollowed = false
    func unfollowScience() { unfollowed = true }
    func setNotDue(_ value: [String: Int64]) { notDueAt = value }
    func setRefreshFailures(otherPodcast: Bool = false, podcast: Bool = false) {
        otherPodcastRefreshFails = otherPodcast; podcastRefreshFails = podcast
    }
    private var pauseNextRefresh = false
    private var pausedRefresh: CheckedContinuation<Void, Never>?
    private var refreshWaiter: CheckedContinuation<Void, Never>?
    func holdNextRefresh() { pauseNextRefresh = true }
    func waitForPausedRefresh() async {
        if pausedRefresh != nil { return }
        await withCheckedContinuation { refreshWaiter = $0 }
    }
    func releaseRefresh() { pausedRefresh?.resume(); pausedRefresh = nil }
    var seen = Set<String>()
    private var pauseNextPull = false
    private var pausedPull: CheckedContinuation<Void, Never>?
    private var pauseWaiter: CheckedContinuation<Void, Never>?
    func setOffline(_ value: Bool) { offline = value }
    func setHealth(_ value: String) { healthResponse = value }
    func holdNextPull() { pauseNextPull = true }
    func waitForPausedPull() async {
        if pausedPull != nil { return }
        await withCheckedContinuation { pauseWaiter = $0 }
    }
    func releasePull() { pausedPull?.resume(); pausedPull = nil }
    func request(method: String, path: String, body: String?) async throws -> String {
        paths.append(path)
        if offline { throw URLError(.notConnectedToInternet) }
        switch path {
        case "/api/health": return healthResponse
        case "/api/devices": return body!
        case "/api/subscriptions/s/refresh":
            if pauseNextRefresh {
                pauseNextRefresh = false
                await withCheckedContinuation { continuation in
                    pausedRefresh = continuation
                    refreshWaiter?.resume(); refreshWaiter = nil
                }
                try Task.checkCancellation()
            }
            if podcastRefreshFails { throw FeedRefreshFailure.publisherFailed }
            if let checkedAt = notDueAt["s"] { return #"{"_tag":"NotDue","checkedAt":\#(checkedAt)}"# }
            if unfollowed { throw FeedRefreshFailure.subscriptionNotFound }
            return #"{"_tag":"Updated","added":1,"changed":0}"#
        case "/api/subscriptions/t/refresh":
            if otherPodcastRefreshFails { throw FeedRefreshFailure.publisherFailed }
            if let checkedAt = notDueAt["t"] { return #"{"_tag":"NotDue","checkedAt":\#(checkedAt)}"# }
            return #"{"_tag":"NotModified"}"#
        case "/api/subscriptions/bring-over": return ""
        case "/api/sync/push":
            struct Push: Decodable { let operations: [PodListDomain.Operation] }
            let operations = try ProtocolJSON.decode(Push.self, from: body!).operations
            let result = StateRules.replay(snapshot, operations: operations, applied: seen)
            snapshot = result.state; seen = result.applied
            return #"{"accepted":0,"cursor":8}"#
        case let p where p.hasPrefix("/api/sync/pull"):
            if updateRequired { throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion: 6) }
            if pauseNextPull {
                pauseNextPull = false
                await withCheckedContinuation { continuation in
                    pausedPull = continuation
                    pauseWaiter?.resume(); pauseWaiter = nil
                }
            }
            return try ProtocolJSON.encode(PullPage(cursor: 8, snapshot: snapshot, operations: []))
        case let p where p.hasPrefix("/api/library/changes"):
            return try ProtocolJSON.encode(LibraryPage(cursor: unfollowed ? 10 : 9, subscriptions: [subscription(removed: unfollowed), subscription("t", title: "Talk")], episodes: [episode(), episode("b")], more: false))
        default: throw SyncResponseFailure("Unexpected request \(method) \(path)")
        }
    }
}

@MainActor @Test func playlistSettingsRenameUndoesAndRedoesAcrossSyncedLibraryDestinations() async throws {
    let id = "settings-commute"
    var initial = fixtureState()
    initial.playlists.append(.init(id: id, name: "Commute", isDefault: false, clearOnPlayed: true,
                                  entries: [], cursor: nil, history: [], timeline: []))
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport(snapshot: initial)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    let editing = try #require(app.editing)
    let editor = try #require(app.libraryEditing)
    let playlist = try #require(app.library?.state.playlists.first { $0.id == id })
    let window = WindowModel()
    window.navigate(to: .playlist(id))
    var draft = editing.drafts.playlistSettings(playlist)
    draft.name = "  Commute edited  "
    let saved = await EditOrigin.$current.withValue(.library(window.destination)) {
        await draft.apply(playlistName: playlist.name, using: editing)
    }
    try #require(saved)
    #expect(editing.undoTitle == "Undo Settings for Commute")

    func checkName(_ expected: String) async throws {
        #expect(try await db.loadState().playlists.first { $0.id == id }?.name == expected)
        await app.sync()
        #expect(app.library?.sidebar.flatMap(\.items).first { $0.destination == .playlist(id) }?.name == expected)
        #expect(await transport.snapshot.playlists.first { $0.id == id }?.name == expected)
        #expect(editor.error == nil)
    }

    try await checkName("Commute edited")
    // The pull still contains the pre-Undo server snapshot when it completes.
    await transport.holdNextPull()
    let refreshDuringUndo = Task { await app.sync() }
    await transport.waitForPausedPull()
    await editor.undo { #expect($0.isEmpty) }
    #expect(editing.redoTitle == "Redo Settings for Commute")
    await transport.releasePull()
    await refreshDuringUndo.value
    #expect(app.library?.state.playlists.first { $0.id == id }?.name == "Commute")

    // Now let sync push Undo and hold that snapshot while Search dispatches Redo.
    await transport.holdNextPull()
    let refreshDuringRedo = Task { await app.sync() }
    await transport.waitForPausedPull()
    window.navigate(to: .trash)
    window.navigate(to: .search)
    #expect(editing.historyTitle(at: .library(window.destination), redo: true) == nil)
    await editor.redo { #expect($0.isEmpty) }
    #expect(editing.undoTitle == "Undo Settings for Commute")
    await transport.releasePull()
    await refreshDuringRedo.value
    #expect(app.library?.state.playlists.first { $0.id == id }?.name == "Commute edited")
    try await checkName("Commute edited")
    await editor.undo { #expect($0.isEmpty) }
    #expect(editing.redoTitle == "Redo Settings for Commute")
    try await checkName("Commute")
    app.disconnect()
}

@MainActor @Test func manualFeedRefreshPostsThenSyncsAndDisablesBothCommandsUntilDone() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    #expect(app.feedRefreshAction(.all) == nil)
    app.serverInput = "https://example.com"
    await app.connect()
    var announcements: [String] = []
    app.announcements.post = { text, _ in announcements.append(text) }
    #expect(PersistentMenuActions.context(app)[.refresh] != nil)
    #expect(PersistentMenuActions.context(app)[.retryFeedRefresh] == nil)
    #expect(app.feedRefreshAction(.subscription("s")) != nil)
    #expect(app.feedRefreshAction(.subscription("missing")) == nil)
    let initialRequestCount = await transport.paths.count
    await transport.setRefreshFailures(otherPodcast: true)
    await transport.holdNextPull()
    let refresh = Task { await app.refreshFeeds(.all) }
    await transport.waitForPausedPull()
    #expect(app.feedRefreshProgress == "Syncing refreshed feeds…")
    #expect(app.feedRefreshCount == FeedRefreshCount(completed: 2, total: 2))
    #expect(!app.canCancelFeedRefresh)
    #expect(PersistentMenuActions.context(app)[.refresh] == nil)
    #expect(app.feedRefreshAction(.subscription("s")) == nil)
    await app.refreshFeeds(.subscription("s"))
    await transport.releasePull()
    await refresh.value
    let allPaths = await transport.paths.dropFirst(initialRequestCount)
    #expect(Array(allPaths.prefix(2)) == ["/api/subscriptions/s/refresh", "/api/subscriptions/t/refresh"])
    #expect(allPaths.contains { $0.hasPrefix("/api/library/changes?") })
    #expect(app.feedRefreshProgress == nil && app.syncError == nil)
    #expect(app.feedRefreshIssue?.target == .all)
    #expect(announcements == ["Refreshing All Feeds…", "Could not refresh 1 of 2 feeds. Try again."])
    #expect(PersistentMenuActions.context(app)[.retryFeedRefresh] != nil)

    await app.refreshFeeds(.subscription("s"))
    let podcastPaths = await transport.paths.dropFirst(initialRequestCount + allPaths.count)
    #expect(podcastPaths.first == "/api/subscriptions/s/refresh")
    #expect(podcastPaths.contains { $0.hasPrefix("/api/library/changes?") })
    #expect(app.feedRefreshIssue == nil)
    #expect(announcements.suffix(2) == ["Refreshing Science…", "Podcast refreshed."])

    await transport.setRefreshFailures(podcast: true)
    await app.refreshFeeds(.subscription("s"))
    #expect(app.feedRefreshIssue?.target == .subscription("s"))
    #expect(app.feedRefreshIssue?.message == "Could not refresh “Science”. Check your connection and try again.")
    #expect(app.syncError == nil)
    app.disconnect()
    #expect(app.feedRefreshIssue == nil)
}

#if os(macOS)
private enum NativeFeedRefreshState: CaseIterable { case unavailable, ready, menuRefresh, detachedDuringRefresh }

@available(macOS 27, *)
@MainActor @Test(arguments: NativeFeedRefreshState.allCases)
private func nativePullRefreshEndsItsSpinner(_ state: NativeFeedRefreshState) async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    if state != .unavailable {
        app.serverInput = "https://example.com"
        await app.connect()
        try #require(app.canRefreshFeeds)
    }

    let scroll = NativeEpisodeScrollView(podcast: true)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 660, height: 260),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window); app.disconnect() }
    let attachment = try #require(MacFeedPullRefresh(scroll: scroll, app: app))
    defer { attachment.detach() }
    let controller = try #require(scroll.refreshController)
    let action = try #require(controller.action)
    let initialCount = await transport.paths.count
    let menuFinished = StoreTestSignal()
    if state != .unavailable { await transport.holdNextRefresh() }
    if state == .menuRefresh {
        app.announcements.post = { text, _ in
            if text == "Feeds refreshed." { menuFinished.send() }
        }
        let menuRefresh = try #require(app.feedRefreshAction(.all))
        menuRefresh()
        await transport.waitForPausedRefresh()
    }

    controller.beginRefreshing()
    try #require(controller.isRefreshing)
    try #require(NSApp.sendAction(action, to: controller.target, from: controller))
    let task = try #require(attachment.task)
    switch state {
    case .unavailable:
        await task.value
        #expect(await transport.paths.count == initialCount)
    case .menuRefresh:
        await task.value
        #expect(app.canCancelFeedRefresh)
        #expect(await transport.paths.count == initialCount + 1)
        await transport.releaseRefresh()
        try await menuFinished.wait("the menu refresh to finish")
    case .ready, .detachedDuringRefresh:
        await transport.waitForPausedRefresh()
        #expect(controller.isRefreshing)
        if state == .detachedDuringRefresh {
            let playlist = NativeEpisodeScrollView(podcast: false)
            window.contentView = playlist
            attachment.detach()
            #expect(!controller.isRefreshing)
            #expect(controller.action == nil && controller.target == nil)
            #expect(playlist.refreshController == nil)
            #expect(app.canCancelFeedRefresh)
        }
        await transport.releaseRefresh()
        await task.value
        let requests = await transport.paths.dropFirst(initialCount).filter { $0.hasSuffix("/refresh") }
        #expect(requests == ["/api/subscriptions/s/refresh", "/api/subscriptions/t/refresh"])
        #expect(app.feedRefreshStatus == "Feeds refreshed.")
    }
    #expect(!controller.isRefreshing)
}
#endif

@MainActor @Test func manualFeedRefreshSaysWhenFeedsThatWerentDueWereChecked() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    let now = Int64(Date().timeIntervalSince1970 * 1000)
    await transport.setNotDue(["t": now - 27 * 60_000 - 1])
    await app.refreshFeeds(.all)
    #expect(app.feedRefreshIssue == nil)
    #expect(app.feedRefreshStatus == "Refreshed 1 feed. The other 1 was checked within the last 28 minutes.")
    #expect(app.libraryEditing?.notice == app.feedRefreshStatus)
    await transport.setNotDue(["s": now - 12 * 60_000 - 1_000, "t": now])
    await app.refreshFeeds(.subscription("s"))
    #expect(app.feedRefreshStatus == "Checked 12 minutes ago.")
    await app.refreshFeeds(.all)
    #expect(app.feedRefreshStatus == "All feeds were checked within the last 13 minutes.")
    await transport.setNotDue([:])
    await app.refreshFeeds(.all)
    #expect(app.feedRefreshStatus == "Feeds refreshed.")
    #expect(app.libraryEditing?.notice == "Feeds refreshed.")
    app.disconnect()
    #expect(app.feedRefreshStatus == nil)
}

@MainActor @Test(arguments: [false, true])
func manualRefreshReconcilesUnfollowedPodcast(previouslyChecked: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    defer { app.disconnect() }
    await transport.unfollowScience()
    if previouslyChecked { await transport.setNotDue(["s": 1]) }
    await app.refreshFeeds(.subscription("s"))
    #expect(app.library?.activeSubscription("s") == nil)
    #expect(app.feedRefreshIssue == nil)
    #expect(app.feedRefreshStatus == "You’re no longer subscribed to “Science”.")
}

@MainActor @Test func refreshAllExcludesCheckTimesForRemovedPodcasts() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    defer { app.disconnect() }
    await transport.unfollowScience()
    await transport.setNotDue(["s": 1, "t": Int64(Date().timeIntervalSince1970 * 1000)])
    await app.refreshFeeds(.all)
    #expect(app.feedRefreshIssue == nil)
    #expect(app.feedRefreshStatus == "Checked just now.")
}

@MainActor @Test(arguments: [false, true])
func refreshAllExcludesMissingPodcastsButKeepsPublisherFailures(otherFails: Bool) async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    defer { app.disconnect() }
    await transport.unfollowScience()
    await transport.setRefreshFailures(otherPodcast: otherFails)
    await app.refreshFeeds(.all)
    #expect(app.library?.activeSubscription("s") == nil)
    if otherFails {
        #expect(app.feedRefreshIssue?.message == "Could not refresh 1 of 1 feed. Try again.")
    } else {
        #expect(app.feedRefreshIssue == nil)
        #expect(app.feedRefreshStatus == "Feeds refreshed.")
    }
}

@MainActor @Test func pairedFeedIntervalEditRechecksTheServerBeforeRefusing() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    await transport.setHealth(#"{"status":"ok","protocolVersion":7}"#)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    defer { app.disconnect() }
    let editing = try #require(app.editing)
    let initialRequests = await transport.paths.count
    let change = Change.setFeedRefreshInterval(minutes: 60)

    #expect(try await db.getMeta("serverProtocolVersion") == "7")
    #expect(await editing.edit([change], name: "Feed Check Interval") == false)
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.feedRefreshMinutes() == FeedRefreshInterval.defaultMinutes)

    await transport.setHealth(#"{"status":"ok","protocolVersion":8}"#)
    #expect(await editing.edit([change], name: "Feed Check Interval"))
    #expect(try await db.outbox().map(\.change) == [change])
    #expect(try await db.feedRefreshMinutes() == 60)
    #expect(try await db.getMeta("serverProtocolVersion") == "8")
    #expect(Array(await transport.paths.dropFirst(initialRequests)) == ["/api/health", "/api/health"])
}

@MainActor @Test func disconnectIgnoresAnEarlierSessionsDelayedSync() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let store = MemoryConnectionStore(), transport = FakeTransport()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    await transport.holdNextPull()
    let syncing = Task { await app.sync() }
    await transport.waitForPausedPull()
    #expect(app.syncing)
    app.disconnect()
    await transport.releasePull()
    await syncing.value
    #expect(app.library == nil && app.origin == nil && !app.syncing)
    #expect(app.syncError == nil && app.lastSync == nil && store.currentOrigin == nil)
}

@Test func firstRunAddressValidation() throws {
    #expect(try ConnectionValidation.address(" https://PODLIST.example/ \n").origin.absoluteString == "https://podlist.example")
    #expect(try ConnectionValidation.address("http://127.0.0.1:8080").origin.port == 8080)
    for input in ["", "podlist.example", "http://example.com", "https://x/api", "https://user:secret@x", "https://x?token=1", "file:///tmp/db", "https://x:0"] {
        #expect(throws: (any Error).self) { try ConnectionValidation.address(input) }
    }
}

@MainActor @Test func connectChecksHealthPersistsAndSyncsThenRetriesOffline() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let store = MemoryConnectionStore(), transport = FakeTransport()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    await app.start()
    #expect(!app.starting && app.library == nil)
    app.serverInput = "http://127.0.0.1:4040"
    await app.connect()
    #expect(app.origin == "http://127.0.0.1:4040")
    #expect(store.currentOrigin == app.origin)
    #expect(try await db.episodeStore.count(.search(""), generation: 0).value == 2)
    #expect(app.lastSync != nil && app.syncError == nil)
    #expect(await transport.paths == ["/api/health", "/api/devices", "/api/sync/pull?since=0", "/api/library/changes?since=0"])
    #expect(try await db.outbox().isEmpty)
    await transport.setOffline(true)
    await app.sync()
    #expect(app.syncError == "Could not reach the server. Check the address and your connection, then try again.")
    #expect(try await db.episodeStore.count(.search(""), generation: 0).value == 2)
    await transport.setOffline(false)
    await app.sync()
    #expect(app.syncError == nil)
    #expect(await transport.paths.contains("/api/sync/pull?since=8"))
    app.disconnect()
    #expect(app.origin == nil && app.library == nil && store.currentOrigin == nil)
    #expect(try await db.readCatalogueFixture().episodes.count == 2)
}

@MainActor @Test func connectedPermanentDeletionChecksFreshSupportAndLeavesOldServerSyncUsable() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    let editing = try #require(app.editing)
    let id = try #require(await editing.create(name: "To Delete"))
    let playlist = try #require(try await db.loadState().playlists.first { $0.id == id })
    #expect(await editing.delete(playlist))
    await app.sync()
    let before = try await db.loadState()
    let undo = editing.history.undo?.id
    #expect(await editing.deletePermanently(id) == false)
    #expect(editing.error?.contains("Update the PodList server") == true)
    #expect(editing.history.undo?.id == undo)
    #expect(try await db.loadState() == before)
    #expect(try await db.outbox().isEmpty)
    #expect(await editing.setStar(["a"], starred: true))
    await app.sync()
    #expect(app.syncError == nil)
    #expect(try await db.outbox().isEmpty)
    await transport.setHealth(#"{"status":"ok","protocolVersion":5}"#)
    #expect(await editing.deletePermanently(id))
    await app.sync()
    #expect(app.syncError == nil)
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.loadState().trash?.contains { $0.playlist.id == id } == false)
    app.disconnect()
}

@MainActor @Test func checkFeedsSavesAfterThePairedServerUpdatesAndIsRefusedWhileItHasnt() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    await transport.setHealth(#"{"status":"ok","protocolVersion":7}"#)
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    let editing = try #require(app.editing)
    #expect(try await db.getMeta("serverProtocolVersion") == "7")
    // The server hasn't been updated: the save is refused with the existing message.
    #expect(await editing.edit([.setFeedRefreshInterval(minutes: 60)], name: "Check Feeds") == false)
    #expect(editing.error == "Update the PodList server to save this change.")
    #expect(try await db.outbox().isEmpty)
    // The server moved to v8 after pairing; the stale stored version is refreshed before refusing.
    await transport.setHealth(#"{"status":"ok","protocolVersion":8}"#)
    #expect(await editing.edit([.setFeedRefreshInterval(minutes: 60)], name: "Check Feeds"))
    #expect(editing.error == nil)
    #expect(try await db.getMeta("serverProtocolVersion") == "8")
    #expect(try await db.outbox().map(\.change) == [.setFeedRefreshInterval(minutes: 60)])
    #expect(try await db.loadState().feedRefreshMinutes == 60)
    app.disconnect()
}

@MainActor @Test func failedHealthNeverPersistsConnectionAndInvalidInputDoesNotCallNetwork() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let store = MemoryConnectionStore(), transport = FakeTransport()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "http://remote.example"
    await app.connect()
    #expect(app.connectionError != nil && !app.connecting)
    #expect(await transport.paths.isEmpty)
    app.serverInput = "https://example.com"
    await transport.setHealth(#"{"status":"broken","protocolVersion":4}"#)
    await app.connect()
    #expect(store.currentOrigin == nil && app.library == nil && app.connectionError != nil)
    await transport.setHealth("not json")
    await app.connect()
    #expect(app.connectionError?.contains("unreadable") == true)
}

@MainActor @Test func launchLoadsCachedLibraryBeforeOfflineSyncAndKeepsDeviceIdentity() async throws {
    let db = try await fixtureDatabase()
    let id = try await db.installation().id
    try await db.setMeta("registered", "true")
    let store = MemoryConnectionStore(), transport = FakeTransport()
    store.currentOrigin = "https://example.com"
    await transport.setOffline(true)
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    await app.start()
    #expect(app.library?.snapshot.state == fixtureState())
    #expect(app.origin == "https://example.com" && app.syncError != nil)
    #expect(app.library?.deviceID == id)
    #expect(try await db.installation().id == id)
    let requestCount = await transport.paths.count
    await app.start()
    #expect(await transport.paths.count == requestCount)
    #expect(await transport.paths.allSatisfy { $0 != "/api/devices" && $0 != "/api/health" })
}

@MainActor @Test func persistentStoreSeparatesServersAndRetainsDatabaseIDsOnDisconnect() throws {
    let suite = "PodListUITests." + UUID().uuidString
    let defaults = try #require(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let first = UserDefaultsConnectionStore(defaults: defaults)
    let a = first.databaseID(for: "https://a.example"), b = first.databaseID(for: "https://b.example")
    #expect(a != b)
    first.currentOrigin = "https://a.example"
    let restarted = UserDefaultsConnectionStore(defaults: defaults)
    #expect(restarted.currentOrigin == "https://a.example")
    restarted.currentOrigin = nil
    #expect(restarted.databaseID(for: "https://a.example") == a)
    #expect(restarted.databaseID(for: "https://b.example") == b)
}


@MainActor @Test func standaloneBringOverDeclineKeepsLibrariesSeparateAndOfferInSettings() async throws {
    let source = try LocalDatabase(path: ":memory:", standalone: true), server = try LocalDatabase(path: ":memory:")
    try await source.ensureState()
    var local = episode(); local.id = "local-a"
    try await source.upsertLibrary(subscriptions: [subscription()], episodes: [local])
    try await source.record(.setStar(episodeId: local.id, starred: true), at: 1)
    let before = try await source.readCatalogueFixture()
    let store = MemoryConnectionStore(), transport = FakeTransport()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { $0 == "standalone" ? source : server }, transportFactory: { _ in transport })
    await app.startStandalone()
    app.serverInput = "https://example.com"
    await app.connect()
    #expect(app.origin == "https://example.com" && app.bringOverPreview?.mergedEpisodes == 1)
    #expect(app.bringOverPreview?.starred == 1)
    app.declineBringOver()
    #expect(app.bringOverPreview == nil && app.bringOverAvailable)
    #expect(try await server.bringOverJob() == nil)
    #expect(try await source.readCatalogueFixture() == before)
    #expect(try await server.loadState() == fixtureState())
    #expect(await transport.paths.allSatisfy { !$0.contains("bring-over") && !$0.contains("push") })
    await app.offerBringOver()
    #expect(app.bringOverPreview != nil)
    app.declineBringOver(); app.disconnect()
    await app.startStandalone()
    #expect(app.isStandalone)
    #expect(try await source.hasEpisode(id: "local-a"))
    app.disconnect()
}

@MainActor @Test func acceptedBringOverResumesOnServerLaunchAfterOfflineFailure() async throws {
    let source = try LocalDatabase(path: ":memory:", standalone: true), server = try LocalDatabase(path: ":memory:")
    try await source.ensureState()
    var local = episode(); local.id = "local-a"
    try await source.upsertLibrary(subscriptions: [subscription()], episodes: [local])
    try await source.record(.setStar(episodeId: local.id, starred: true), at: 1)
    let store = MemoryConnectionStore(), transport = FakeTransport()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { $0 == "standalone" ? source : server }, transportFactory: { _ in transport })
    await app.startStandalone(); app.serverInput = "https://example.com"; await app.connect()
    #expect(app.bringOverPreview != nil)
    await transport.setOffline(true)
    await app.acceptBringOver()
    #expect(try await server.bringOverJob()?.complete == false)
    #expect(app.bringOverError != nil && app.bringOverPreview == nil)
    app.disconnect()
    store.currentOrigin = "https://example.com"
    await transport.setOffline(false)
    let restarted = ApplicationModel(store: store, automaticSync: false, databaseFactory: { $0 == "standalone" ? source : server }, transportFactory: { _ in transport })
    await restarted.start()
    #expect(restarted.bringOverJob?.complete == true && restarted.bringOverError == nil)
    #expect(restarted.library?.state.episodeStates["a"]?.starred == true)
    #expect(try await source.loadState().episodeStates["local-a"]?.starred == true)
    #expect(!restarted.bringOverAvailable && restarted.bringOverPreview == nil)
    restarted.disconnect()
}

@MainActor @Test func compatibilityPauseAnnouncesUpdateKeepsLocalEditsAndRequiresManualRetry() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    var announcements: [String] = []
    app.announcements.post = { text, _ in announcements.append(text) }
    await transport.setUpdateRequired(true)
    await app.sync()
    #expect(app.syncError == "Update PodList to keep syncing")
    #expect(announcements.contains("Update PodList to keep syncing"))
    let count = await transport.paths.count
    let editing = try #require(app.editing)
    #expect(await editing.setStar(["a"], starred: true))
    await app.sync()
    #expect(app.syncError == "Update PodList to keep syncing")
    #expect(await transport.paths.count == count)
    #expect(try await db.outbox().count == 1)
    await transport.setUpdateRequired(false)
    await app.sync(forceRefresh: true)
    #expect(app.syncError == nil)
    #expect(try await db.outbox().isEmpty)
    #expect(try await db.loadState().episodeStates["a"]?.starred == true)
    app.disconnect()
}

@MainActor @Test func cancelledFeedRefreshStopsBeforeCheckingAnotherPublisher() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    await transport.holdNextRefresh()
    let refresh = Task { await app.refreshFeeds(.all) }
    await transport.waitForPausedRefresh()
    #expect(app.feedRefreshCount == FeedRefreshCount(completed: 0, total: 2))
    #expect(app.feedRefreshProgress == "Refreshing 1 of 2…")
    #expect(app.canCancelFeedRefresh)
    app.cancelFeedRefresh()
    #expect(app.feedRefreshProgress == "Cancelling Feed Refresh…")
    #expect(!app.canCancelFeedRefresh)
    await transport.releaseRefresh()
    await refresh.value
    #expect(!(await transport.paths.contains("/api/subscriptions/t/refresh")))
    #expect(app.feedRefreshProgress == nil && app.feedRefreshIssue == nil)
    #expect(app.canRefreshFeeds)
    #expect(app.libraryEditing?.notice == "Feed refresh cancelled. The server may finish the current feed.")
}

#if DEBUG
private struct NoDownloadTransport: AudioDownloadTransport {
    func recover() async {}
    func fetch(_ url: URL, progress: @escaping @Sendable (Int64, Int64) -> Void) async throws -> AudioTransfer {
        Issue.record("Stored test audio should not trigger a transfer")
        throw URLError(.resourceUnavailable)
    }
}

@MainActor @Test(arguments: [false, true])
func factOnlyEditsWakeTheDownloadPlanner(protectedInCatalogue: Bool) async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let files = try AudioFiles(directory: directory)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)
    let device = try await db.installation()
    var state = State.initial()
    state.episodeStates["protected"] = EpisodeState(episodeId: "protected", played: Played(at: 1, source: .user), starred: true)
    state.downloadRules = [.init(subscriptionId: "s", deviceId: device.id, mode: .allNew, keepAtMost: nil, since: 0)]
    try await db.saveState(state)
    let episodes = [episode("outside")] + (protectedInCatalogue ? [episode("protected")] : [])
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    for id in ["outside", "protected"] {
        try Data([1]).write(to: files.target(id))
    }
    let manifest = """
        {"statuses":{"outside":{"phase":"stored","manual":false,"received":1,"total":1},
                     "protected":{"phase":"stored","manual":false,"received":1,"total":1}},
         "sources":{},"legacySince":{}}
        """
    try Data(manifest.utf8).write(to: directory.appendingPathComponent("downloads.json"))
    let downloads = try DownloadStore(directory: directory, identifier: UUID().uuidString, transport: NoDownloadTransport())
    try await downloads.start()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    app.installDownloadsForTesting(downloads)
    await app.settleDownloadPlanForTesting()
    try #require(await downloads.stored("outside") != nil)
    try #require(await downloads.stored("protected") != nil)
    let library = try #require(app.library)
    let identity = library.snapshotIdentity
    let editor = try #require(app.editing)
    try #require(await editor.markPlayed(["outside"], played: true))
    await app.settleDownloadPlanForTesting()
    #expect(await downloads.stored("outside") == nil)
    #expect(await downloads.stored("protected") != nil)
    try #require(await editor.setStar(["protected"], starred: false))
    await app.settleDownloadPlanForTesting()
    #expect(await downloads.stored("protected") == nil)
    #expect(library.snapshotIdentity === identity)
    app.disconnect()
}

@MainActor @Test func cancelledServerFeedRefreshReportsCancellationBeforeFollowUpSyncFinishes() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://\(UUID().uuidString.lowercased()).example"
    await app.connect()
    let editing = try #require(app.libraryEditing)
    let importKey = "PodList.\(editing.scope).opmlImport"
    let journal = #"{"name":"Paused.opml","feeds":["https://example.com/rss"],"results":{},"failures":{},"paused":true}"#
    UserDefaults.standard.set(Data(journal.utf8), forKey: importKey)
    defer { UserDefaults.standard.removeObject(forKey: importKey) }
    var announcements: [String] = []
    app.announcements.post = { text, _ in announcements.append(text) }
    let notice = "Feed refresh cancelled. The server may finish the current feed."

    await transport.holdNextRefresh()
    await transport.holdNextPull()
    let refresh = Task { await app.refreshFeeds(.all) }
    await transport.waitForPausedRefresh()
    app.cancelFeedRefresh()
    await transport.releaseRefresh()

    await transport.waitForPausedPull()
    #expect(app.syncing)
    #expect(app.feedRefreshProgress == nil)
    #expect(editing.notice == notice)
    #expect(announcements == ["Refreshing All Feeds…", notice])
    await transport.releasePull()
    await refresh.value

    #expect(!app.syncing)
    #expect(app.feedRefreshIssue == nil)
    #expect(editing.importPaused)
    #expect(editing.notice == notice)
    #expect(announcements == ["Refreshing All Feeds…", notice])
}

#if os(macOS)
/// The Episode's website link comes from feed refresh. Showing an Episode without one does not read its feed.
@MainActor @Test func inspectingAnEpisodeWithoutAWebsiteFetchesNoFeed() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = FakeTransport()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false,
                               databaseFactory: { _ in db }, transportFactory: { _ in transport })
    app.serverInput = "https://example.com"
    await app.connect()
    let library = try #require(app.library)
    try #require(try await db.query("SELECT website_url FROM episode WHERE id = 'a'").first?["website_url"] == .null)
    let window = NSWindow(contentViewController: NSHostingController(rootView:
        EpisodeInspector(row: library.row("a", detail: nil), library: library, app: app,
                         playlistPresentation: PlaylistPresentation(), selectedIDs: ["a"])))
    window.isReleasedWhenClosed = false
    window.setContentSize(NSSize(width: 300, height: 700))
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window) }
    window.contentView?.layoutSubtreeIfNeeded()
    try await Task.sleep(for: .milliseconds(300))
    #expect(await !transport.paths.contains("/api/podcasts/read"))
    app.disconnect()
}
#endif

/// pod-i18: Chapters are read from a download when it lands, so panes and menus can show them
/// without a request of their own.
@MainActor @Test func landedDownloadStoresItsID3Chapters() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    let files = try AudioFiles(directory: directory)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path, standalone: true)
    try await db.ensureState()
    var landed = episode("landed"); landed.chapters = []
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [landed])
    func big(_ n: Int) -> [UInt8] { [UInt8((n >> 24) & 255), UInt8((n >> 16) & 255), UInt8((n >> 8) & 255), UInt8(n & 255)] }
    func frame(_ name: String, _ body: [UInt8]) -> [UInt8] { Array(name.utf8) + big(body.count) + [0, 0] + body }
    let chapter = frame("CHAP", Array("c".utf8) + [0] + big(60_000) + big(120_000) + big(0) + big(0)
        + frame("TIT2", [3] + Array("From the file".utf8)))
    let tag = Data(Array("ID3".utf8) + [3, 0, 0] + [0, 0, UInt8(chapter.count >> 7), UInt8(chapter.count & 127)] + chapter)
    try tag.write(to: files.target("landed"))
    let manifest = """
        {"statuses":{"landed":{"phase":"stored","manual":true,"received":\(tag.count),"total":\(tag.count)}},
         "sources":{},"legacySince":{}}
        """
    try Data(manifest.utf8).write(to: directory.appendingPathComponent("downloads.json"))
    let downloads = try DownloadStore(directory: directory, identifier: UUID().uuidString, transport: NoDownloadTransport())
    try await downloads.start()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    app.installDownloadsForTesting(downloads)
    func status(_ phase: DownloadPhase) throws -> DownloadStatus {
        try JSONDecoder().decode(DownloadStatus.self, from: Data(#"{"phase":"\#(phase.rawValue)","manual":true,"received":0,"total":0}"#.utf8))
    }
    func stored() async throws -> String? {
        try await db.query("SELECT chapters FROM episode WHERE id = 'landed'").first?["chapters"]?.string
    }
    // Already stored at launch: not a landing, so nothing is read.
    await app.receiveDownloadStatuses(["landed": try status(.stored)])
    try await Task.sleep(for: .milliseconds(50))
    #expect(try await stored() == "[]")
    await app.receiveDownloadStatuses(["landed": try status(.transferring)])
    await app.receiveDownloadStatuses(["landed": try status(.stored)])
    var waits = 0
    while try await stored() == "[]", waits < 200 { waits += 1; try await Task.sleep(for: .milliseconds(10)) }
    #expect(try await stored()?.contains("From the file") == true)
    app.disconnect()
}
#endif

@MainActor @Test func concurrentShortcutsOpenTheCacheBeforeTheFirstSyncCompletes() async throws {
    let db = try await fixtureDatabase()
    try await db.setMeta("registered", "true")
    let store = MemoryConnectionStore(), transport = FakeTransport()
    store.currentOrigin = "https://example.com"
    await transport.holdNextPull()
    let app = ApplicationModel(store: store, automaticSync: false, databaseFactory: { _ in db }, transportFactory: { _ in transport })
    let first = Task { await app.prepareForIntent() }
    let second = Task { await app.prepareForIntent() }
    await transport.waitForPausedPull()
    await first.value
    await second.value
    #expect(!app.starting)
    #expect(app.library?.state == fixtureState())
    await transport.releasePull()
    while app.syncing { await Task.yield() }
    #expect(await transport.paths.filter { $0.hasPrefix("/api/sync/pull") }.count == 1)
}
