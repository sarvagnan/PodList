#if os(macOS)
import AppKit
import SwiftUI
import PodListData
import PodListDomain
import Testing
import UniformTypeIdentifiers
@testable import PodListUI

@MainActor private func waitForReview(_ condition: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation) async throws {
    let deadline = ContinuousClock.now + .seconds(20)
    while !condition(), .now < deadline { try await Task.sleep(for: .milliseconds(2)) }
    try #require(condition(), sourceLocation: sourceLocation)
}

#if DEBUG
@MainActor private final class ReviewBarrier {
    private(set) var waiting = false
    private var continuation: CheckedContinuation<Void, Never>?
    func hold() async {
        waiting = true
        await withCheckedContinuation { continuation = $0 }
    }
    func release() { continuation?.resume(); continuation = nil }
}
#endif

@MainActor @Test func reviewRequestSeparatesOverlayFromSubscription() async throws {
    let db = try await fixtureDatabase()
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test")
    let sub = try #require(library.subscriptions.first)
    let direct = StoreEpisodeRequest.make(database: db, destination: .subscription(sub.id), search: "",
                                          podcastPage: true, library: library)
    let overlay = StoreEpisodeRequest.make(database: db, destination: .search, search: "",
                                           podcastPage: true, library: library, podcastFeed: sub.feedUrl)
    #expect(direct != overlay)
}

#if DEBUG
@MainActor @Test func reviewUnpublishedOrderRetainsExternalSelectionAndPublisherAnchor() async throws {
    let db = try await fixtureDatabase()
    let window = WindowModel()
    window.navigate(to: .playlist("default"))
    let rows = StoreEpisodeRows()
    var subscribed = false
    rows.changeSubscriptionReady = { subscribed = true }
    let task = Task { await rows.run(.playlist("default"), database: db, window: window) }
    defer { task.cancel() }
    try await waitForReview { rows.totalCount != nil && subscribed }
    let order = ReviewBarrier()
    rows.beforeOrderRead = order.hold
    defer { order.release() }
    try await db.record(.addEntry(playlistId: "default", episodeId: "t1", placement: .last), at: 10)
    try await waitForReview { order.waiting }
    window.selection = ["t1"]
    rows.syncSelection(window.selection)
    await rows.waitForSelection()
    #expect(window.selection == ["t1"])
    rows.setPublisherSelection(true, for: window.listID)
    window.scrollAnchor = RowAnchor(id: "publisher-only", index: 0)
    order.release()
    await rows.waitForOrder()
    #expect(window.scrollAnchor?.id == "publisher-only")
    await rows.waitForSelection()
    #expect(rows.selection.ids == ["t1"])
    rows.beforeOrderRead = nil
    rows.setPublisherSelection(false, for: window.listID)
    await rows.waitForOrder()
    #expect(window.scrollAnchor?.id == rows.id(at: 0))
}
#endif

@MainActor @Test func reviewReadingPagesRetainLateRowMetadataAndIndex() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let items = (0..<90).map { episode("reading-\($0)", published: Int64(90 - $0)) }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: items)
    let window = WindowModel()
    window.navigate(to: .search)
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.search(""), database: db, window: window) }
    defer { task.cancel() }
    try await waitForReview { rows.totalCount == 90 }
    let page = try #require(await rows.readingRows(40..<80))
    let item = try #require(page[57])
    #expect(rows.summary(for: item.id)?.title == item.title)
    #expect(rows.index(of: item.id) == 57)
}

@MainActor @Test func reviewReadingCopyKeepsOrderedItemsAndURLPromises() async throws {
    let db = try await fixtureDatabase()
    let snapshot = StoreEpisodeSelectionSnapshot(order: [11, 12], indexes: [0, 1],
                                                 knownIDs: nil, entryIDs: ["a", "pending"])
    let providers = db.episodeStore.pasteboardProviders(snapshot: snapshot, generation: 0)
    #expect(providers.count == 2)
    #expect(providers.first?.hasItemConformingToTypeIdentifier(UTType.url.identifier) == true)
}

@Test func reviewHistoryPrefixMissAtFiveThousandRows() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    state.playlists[0].history = (0..<5_000).map { .init(episodeId: "history-\($0 % 100)", finishedAt: Int64($0)) }
    try await db.saveState(state)
    let episodes = (0..<100).map { episode("history-\($0)", title: "Episode \($0)") }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: episodes)
    let query = EpisodeListQuery.history(state.activePlaylistId)
    let store = db.episodeStore
    let order = try await store.order(query, generation: 0).value
    let start = ContinuousClock.now
    let miss = try await store.nextTitle(prefix: "xyznever", fallback: "xyznever", after: nil,
                                         rowIDs: order, list: query, generation: 0)
    let elapsed = start.duration(to: .now)
    print("5k History prefix miss: \(elapsed)")
    #expect(miss.value == nil)
    #expect(elapsed < .milliseconds(500))
}

#if DEBUG
@MainActor @Test func reviewPendingPlaylistCommandsUsePhysicalSelectionAndCancelAfterNavigation() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    var state = State.initial()
    let id = state.activePlaylistId
    let entries = (0..<90).map { "command-\($0)" }
    state.playlists[0].entries = entries.map { .init(episodeId: $0, position: 0, positionAt: 0) }
    try await db.saveState(state)
    let window = WindowModel()
    window.navigate(to: .playlist(id))
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.playlist(id), database: db, window: window) }
    defer { task.cancel() }
    try await waitForReview { rows.totalCount == 90 }
    rows.select([0])
    await rows.waitForSelection()
    let pending = ReviewBarrier()
    rows.beforeSelectionRead = pending.hold
    defer { pending.release() }
    let range = 44..<88
    rows.select(IndexSet(range))
    try await waitForReview { pending.waiting }
    #expect(rows.selection.ids == [entries[0]])
    var removed: [String] = []
    await rows.performSelection(in: rows.selectedIndexes) { removed = $0 }?.value
    #expect(removed == Array(entries[range]))
    let snapshot = rows.selectionSnapshot(in: rows.selectedIndexes)
    let drag = db.episodeStore.readingDrag(snapshot: snapshot, generation: rows.generation, playlistID: id)
    let transfer: Data = try await withCheckedThrowingContinuation { reply in
        _ = drag.loadDataRepresentation(forTypeIdentifier: UTType.podListEpisode.identifier) { data, error in
            if let data { reply.resume(returning: data) }
            else { reply.resume(throwing: error ?? CocoaError(.fileNoSuchFile)) }
        }
    }
    #expect(try EpisodeTransfer.decoded(transfer).episodes.compactMap(\.episodeID) == Array(entries[range]))

    let command = ReviewBarrier()
    defer { command.release() }
    var activated = false
    let captured = rows.performSelection(in: rows.selectedIndexes, beforeRead: command.hold) { _ in activated = true }
    try await waitForReview { command.waiting }
    window.search = "other"
    command.release()
    await captured?.value
    #expect(!activated)
}
#endif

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

@MainActor @Test func reviewPlaylistInspectorKeepsScopeAndMissingEpisode() async throws {
    let db = try await fixtureDatabase()
    var state = try await db.loadState()
    let id = state.activePlaylistId
    state.playlists[0].entries = [.init(episodeId: "a", position: 20, positionAt: 0),
                                  .init(episodeId: "unknown", position: 15, positionAt: 0)]
    var other = state.playlists[0]
    other.id = "other-review"
    other.entries = [.init(episodeId: "a", position: 300, positionAt: 0)]
    state.playlists.append(other)
    try await db.saveState(state)
    let library = LibraryModel(fixture: try await db.readCatalogueFixture(), deviceID: "test")
    for (playlist, position) in [(id, 20.0), (other.id, 300.0)] {
        let window = WindowModel()
        window.navigate(to: .playlist(playlist))
        let rows = StoreEpisodeRows()
        let task = Task { await rows.run(.playlist(playlist), database: db, window: window) }
        defer { task.cancel() }
        try await waitForReview { rows.totalCount != nil }
        rows.select([0])
        await rows.waitForSelection()
        let detail = try #require(rows.selection.detail)
        let row = library.row("a", detail: detail, entry: rows.selection.summary, playlistID: rows.selection.playlistID)
        #expect(row.position == position)
        let playback = PlaybackDisplay(episodeID: "a", playlistID: other.id, title: "Alpha", podcast: "Test",
                                       position: 310, duration: 500, speed: 1, playing: true, buffering: false,
                                       chapters: [], artwork: nil, sleep: nil)
        #expect(InspectorArtwork.artworkPosition(for: row, playback: playback) == (playlist == other.id ? 310 : 20))
        if playlist == id {
            rows.select([1])
            await rows.waitForSelection()
            let missing = library.row("unknown", detail: rows.selection.detail, entry: rows.selection.summary,
                                      playlistID: rows.selection.playlistID)
            #expect(missing.episode == nil)
            #expect(missing.position == 15)
            #expect(missing.title == "Episode details pending sync")
        }
    }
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
    try await waitForReview { editor.busy }
    held.signal()
    _ = try await preceding.value
    let result = await pending.value
    guard case let .changed(revised?) = result else { Issue.record("Expected a fresh confirmation"); return }
    #expect(revised.unplayed.isEmpty)
    #expect(try await db.loadState().playlists[0].history.count == 1)
    #expect(await editor.rewind(id, to: 100, confirming: revised) == .committed)
    #expect(try await db.loadState().episodeStates["b"]?.played?.source == .user)
}

@MainActor @Test func reviewUnselectedTimelineRowExposesRewindAccessibilityAction() async throws {
    let db = try await fixtureDatabase()
    var state = try await db.loadState()
    let id = state.activePlaylistId
    state.playlists[0].timeline = [.init(at: 10, episodeId: "a", position: 20)]
    try await db.saveState(state)
    let activity = PlaylistTimelineProjection(try await db.episodeStore.timeline(playlistID: id, trashed: false, now: 12).value)
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    var configuration = nativeTableFixture(activity)
    configuration.timeline = true
    coordinator.apply(configuration, to: scroll)
    let row = try #require(coordinator.tableView(scroll.table, rowViewForRow: 0))
    #expect(!row.isSelected)
    #expect(row.accessibilityCustomActions()?.map(\.name) == ["Rewind to Here…"])
}

#if DEBUG
@MainActor @Test func reviewReadingPagesPreserveAnUnchangedPageAndSelection() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    let items = (0..<90).map { episode("paged-\($0)", published: Int64(90 - $0)) }
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: items)
    let window = WindowModel()
    window.navigate(to: .search)
    let rows = StoreEpisodeRows()
    let holdOrder = ReviewBarrier()
    rows.beforeOrderRead = holdOrder.hold
    defer { holdOrder.release() }
    let task = Task { await rows.run(.search(""), database: db, window: window) }
    defer { task.cancel() }
    try await waitForReview { rows.displayedCount == 40 && holdOrder.waiting }
    rows.selectAll()
    holdOrder.release()
    try await waitForReview { rows.totalCount == 90 }
    await rows.waitForSelection()

    let pages = ReadingEpisodePages()
    let page = pages.page(55)
    let observer = rows.observe { pages.apply($0, rows: rows) }
    defer { rows.stopObserving(observer) }
    pages.apply(.selection, rows: rows)
    pages.show(55, page: page, rows: rows)
    try await waitForReview { page.values[55] != nil }
    #expect(pages.selection.count == 90)
    let before = pages.version
    pages.apply(.order(.init(removed: [], inserted: [])), rows: rows)
    #expect(pages.version == before)
    #expect(pages.page(55) === page)
    #expect(page.values[55]?.id == "paged-55")
    pages.apply(.cells([55]), rows: rows)
    #expect(page.revision == 1)
    #expect(page.values[55]?.id == "paged-55")
}

private struct ReviewPublisher: PublisherReader {
    func read(_ url: URL) async throws -> Data {
        Data("<rss><channel><title>Science</title><item><guid>review-remote</guid><title>Publisher only</title><enclosure url='https://example.com/remote.mp3'/></item></channel></rss>".utf8)
    }
}

@MainActor @Test func reviewRenderedPodcastKeepsPublisherSelectionUntilMergeCompletes() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    defer { app.disconnect() }
    let library = try #require(app.library)
    let subscription = try #require(library.subscriptions.first(where: { $0.unsubscribedAt == nil }))
    let editor = LibraryEditingModel(database: db, source: PodcastLibrary(database: db, publisher: ReviewPublisher()),
                                     scope: "astrareview", defaults: UserDefaults(suiteName: UUID().uuidString)!)
    let window = WindowModel()
    window.navigate(to: .subscription(subscription.id))
    window.selection = ["review-remote"]
    window.scrollAnchor = .init(id: "review-remote", index: 0)
    let rows = StoreEpisodeRows()
    let merge = ReviewBarrier()
    defer { merge.release() }
    var displayed: PodcastPageRows?
    var prepared: PodcastPageSelection?
    let view = PodcastPageScreen(feedURL: subscription.feedUrl, app: app, editor: editor, library: library, stored: rows, window: window,
                                 selection: window.listBinding(\.selection), search: window.listBinding(\.search),
                                 scrollAnchor: window.listBinding(\.scrollAnchor), selectedPublisher: { prepared = $0 },
                                 displayed: { displayed = $0 },
                                 beforePublisherMerge: merge.hold)
        .task { await rows.run(.podcast(subscription.id), database: db, window: window) }
    let host = NSWindow(contentViewController: NSHostingController(rootView: view))
    host.isReleasedWhenClosed = false
    defer { host.close() }
    host.setContentSize(NSSize(width: 900, height: 560))

    func nativeTable(in view: NSView) -> NativeEpisodeNSTableView? {
        if let table = view as? NativeEpisodeNSTableView { return table }
        for subview in view.subviews {
            if let table = nativeTable(in: subview) { return table }
        }
        return nil
    }
    var storedTable: NativeEpisodeNSTableView?
    try await waitForReview {
        host.contentView?.layoutSubtreeIfNeeded()
        storedTable = host.contentView.flatMap { nativeTable(in: $0) }
        return merge.waiting && rows.totalCount != nil && (storedTable?.numberOfRows ?? 0) > 0
    }
    #expect(storedTable?.accessibilityLabel() == "Podcast Episodes, resizable columns")
    #expect(window.selection == ["review-remote"])
    #expect(window.scrollAnchor?.id == "review-remote")
    merge.release()
    try await waitForReview { displayed?.idSet.contains("review-remote") == true }
    #expect(window.selection == ["review-remote"])
    #expect(window.scrollAnchor?.id == "review-remote")
    try await waitForReview { prepared?.preview?.title == "Publisher only" }
    #expect(prepared?.inspectorIDs == ["review-remote"])
    #expect(prepared?.preview?.durationText == "—")
    #expect(prepared?.preview?.dateText.isEmpty == false)
}
#endif

@MainActor @Test func reviewLargerTextRowExposesDownloadedStatus() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.saveState(.initial())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode()])
    let window = WindowModel()
    window.navigate(to: .search)
    let rows = StoreEpisodeRows()
    let content = StoredReadingList(rows: rows, window: window, activate: { _ in }, menu: { _ in nil },
                                    rowAction: { _, _ in }, showsRowActions: false,
                                    isDownloaded: { $0 == "a" })
        .environment(\.macTextScale, 1.5)
        .task { await rows.run(.search(""), database: db, window: window) }
    let host = NSWindow(contentViewController: NSHostingController(rootView: content))
    host.isReleasedWhenClosed = false
    defer { HiddenTestWindows.close(host) }
    host.setContentSize(NSSize(width: 700, height: 510))
    HiddenTestWindows.orderIn(host)
    let view = try #require(host.contentView)
    func hasDownloaded(_ node: Any, depth: Int = 0) -> Bool {
        guard depth < 18 else { return false }
        let children: [Any]
        if let v = node as? NSView {
            if let image = v as? NSImageView, image.accessibilityLabel() == "Downloaded" { return true }
            children = v.subviews
        } else { return false }
        return children.contains { hasDownloaded($0, depth: depth + 1) }
    }
    try await waitForReview {
        view.superview?.layoutSubtreeIfNeeded()
        view.layoutSubtreeIfNeeded()
        return hasDownloaded(view)
    }
}
#endif
