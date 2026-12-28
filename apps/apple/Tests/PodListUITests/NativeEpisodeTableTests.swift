#if os(macOS)
import AppKit
import SwiftUI
import Testing
@testable import PodListData
@testable import PodListUI

@MainActor
func nativeTableFixture(_ rows: any NativeEpisodeRows, width: CGFloat = 660, podcast: Bool = false,
                        selection: Binding<Set<String>> = .constant([]),
                        anchor: Binding<RowAnchor?> = .constant(nil)) -> NativeEpisodeTable {
    NativeEpisodeTable(rows: rows, layout: EpisodeTableLayout(width: width), podcast: podcast,
        selection: selection, anchor: anchor, activate: { _ in }, contextMenu: { _ in nil }, copy: { _ in [] },
        drag: { _ in fatalError("No drag in this test") }, rowAction: { _, _ in })
}

@MainActor
@Test func titleCellReclaimsHiddenActionsAndPreservesHitAreasOnReuse() async throws {
    let library = try await fixtureModel()
    let cell = NativeEpisodeTitleCell()
    cell.frame = NSRect(x: 0, y: 0, width: EpisodeTableLayout.minimumTitleWidth, height: 43)
    cell.present(library.row("a"), podcast: "Podcast", podcastPage: false, inPlaylist: false,
                 showsPlaybackMark: true, selected: false, isDownloaded: { _ in true })
    let text = try #require(cell.label.superview)
    for (visible, playlist, count) in [(true, false, 2), (true, true, 1), (false, false, 0), (true, false, 2)] {
        cell.setActions(visible: visible, enabled: true, showBorders: true, inPlaylist: playlist)
        cell.layoutSubtreeIfNeeded()
        let buttons = cell.subviews.filter { $0 is NSButton && !$0.isHidden }
        #expect(buttons.count == count)
        #expect(text.frame.width > 0)
        let visibleViews = cell.subviews.filter { !$0.isHidden }
        for view in visibleViews {
            #expect(cell.bounds.contains(view.frame))
            #expect(!visibleViews.contains { $0 !== view && $0.frame.intersects(view.frame) })
        }
        for button in buttons {
            #expect(button.frame.size == NSSize(width: 28, height: 28))
        }
        if let play = buttons.last { #expect(play.frame.maxX == cell.bounds.maxX - 4) }
    }
}

@MainActor
@Test func podcastRowLinkKeepsItsHitTargetClearOfTheTitleAndTrailingSpace() async throws {
    let library = try await fixtureModel()
    let cell = NativeEpisodeTitleCell()
    cell.frame = NSRect(x: 0, y: 0, width: 320, height: 43)
    let window = NSWindow(contentRect: cell.frame, styleMask: .borderless, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = cell
    HiddenTestWindows.orderIn(window)
    defer { HiddenTestWindows.close(window) }
    cell.openPodcast = {}
    cell.present(library.row("a"), podcast: "X", podcastPage: false, inPlaylist: false,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)
    cell.layoutSubtreeIfNeeded()
    let text = try #require(cell.label.superview)
    let link = try #require(text.subviews.compactMap { $0 as? NSButton }.first { !$0.isHidden })
    #expect(link.frame.height >= 20 && link.frame.width >= 20)
    #expect(text.bounds.contains(link.frame))
    #expect(!link.frame.intersects(cell.label.frame))
    let titleFrame = cell.label.accessibilityFrame()
    let linkFrame = link.accessibilityFrame()
    #expect(!titleFrame.isEmpty && !linkFrame.isEmpty)
    #expect(!titleFrame.intersects(linkFrame))
    #expect(link.frame.width < text.bounds.width)
    #expect(link.lineBreakMode == .byTruncatingMiddle)
    #expect(cell.label.lineBreakMode == .byTruncatingMiddle)
    let rowMiddle = NSPoint(x: link.frame.midX, y: text.bounds.midY)
    #expect(text.hitTest(text.convert(rowMiddle, to: cell)) !== link)
    #expect(link.frame.minY > text.bounds.midY)
    let edge = NSPoint(x: link.frame.midX, y: link.frame.minY + 1)
    let outside = NSPoint(x: text.bounds.midX, y: link.frame.midY)
    #expect(text.hitTest(text.convert(edge, to: cell)) === link)
    #expect(text.hitTest(text.convert(outside, to: cell)) !== link)
}

@MainActor
@Test func titleCellShowsArtworkOnViewRowsAndHidesItOnPodcastAndTimelineRows() async throws {
    let library = try await fixtureModel()
    let row = library.row("a")
    let artworkURL = try #require(row.artworkURL)
    let cached = NSImage(size: NSSize(width: 28, height: 28))
    let cacheKey = "l \(ArtworkImages.Size.standard.rawValue) \(artworkURL.absoluteString)" as NSString
    ArtworkImages.shared.memory.setObject(cached, forKey: cacheKey)
    defer { ArtworkImages.shared.memory.removeObject(forKey: cacheKey) }

    let cell = NativeEpisodeTitleCell()
    cell.frame = NSRect(x: 0, y: 0, width: EpisodeTableLayout.minimumTitleWidth, height: 43)
    cell.present(row, podcast: "Science Weekly", podcastPage: false, inPlaylist: false,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)
    cell.setActions(visible: true, enabled: true, showBorders: false, inPlaylist: false)
    cell.layoutSubtreeIfNeeded()
    let text = try #require(cell.label.superview)
    #expect(!cell.artwork.isHidden)
    #expect(cell.artwork.frame.size == NSSize(width: 28, height: 28))
    #expect(cell.artwork.image === cached)
    #expect(cell.artwork.initials == "SW")
    #expect(cell.artwork.frame.maxX < text.frame.minX)

    cell.userInterfaceLayoutDirection = .rightToLeft
    cell.needsLayout = true
    cell.layoutSubtreeIfNeeded()
    #expect(cell.artwork.frame.minX > text.frame.maxX)
    cell.userInterfaceLayoutDirection = .leftToRight

    cell.present(row, podcast: "Science Weekly", podcastPage: true, inPlaylist: false,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)
    cell.layoutSubtreeIfNeeded()
    #expect(cell.artwork.isHidden)
    #expect(cell.artwork.image == nil)
    #expect(cell.artwork.requestedURL == nil)

    cell.present(row, podcast: "Science Weekly", podcastPage: false, inPlaylist: false, timeline: true,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)
    cell.layoutSubtreeIfNeeded()
    #expect(cell.artwork.isHidden)
    #expect(cell.artwork.image == nil)

    cell.present(row, podcast: "Science Weekly", podcastPage: false, inPlaylist: true,
                 showsPlaybackMark: false, selected: false, isDownloaded: nil)
    #expect(!cell.artwork.isHidden)
    #expect(cell.artwork.image === cached)
    // Play is only called Play from Here while it keeps the Playlist's order.
    let play = try #require(cell.subviews.compactMap { $0 as? NSButton }.first { $0.toolTip == "Play from here" })
    #expect(play.accessibilityLabel() == "Play from Here: \(row.title)")
    cell.playlistPlay = .top
    #expect(play.toolTip == "Play now" && play.accessibilityLabel() == "Play Now: \(row.title)")
    cell.playlistPlay = .keep
    #expect(play.toolTip == "Play from here")
    cell.prepareForReuse()
    #expect(cell.artwork.image == nil)
    #expect(cell.artwork.requestedURL == nil)
}

@MainActor
@Test func sameWidthDestinationChangeUpdatesColumnsWithoutReloadingRows() async throws {
    let library = try await fixtureModel()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer { coordinator.detach() }
    var table = nativeTableFixture(EpisodeListProjection([library.row("a")]), width: 780)
    #expect(coordinator.apply(table, to: scroll))
    let columns = scroll.table.tableColumns
    #expect(columns.allSatisfy { !$0.isHidden })
    table.timeline = true
    #expect(!coordinator.apply(table, to: scroll))
    #expect(columns.map(\.isHidden) == [false, false, true, true])
    let date = try #require(coordinator.tableView(scroll.table, viewFor: columns[1], row: 0) as? NativeEpisodeCell)
    let sample = NSTextField(labelWithString: "Dec 27, 2026 at 11:59 AM")
    #expect(columns[1].width >= sample.fittingSize.width)
    date.present(sample.stringValue)
    date.frame = NSRect(x: 0, y: 0, width: columns[1].minWidth, height: 43)
    date.layoutSubtreeIfNeeded()
    #expect(date.label.maximumNumberOfLines == 2)
    #expect(date.label.frame.height > sample.fittingSize.height)
    #expect(date.bounds.contains(date.label.frame))
    table.timeline = false
    table.playlist = true
    #expect(!coordinator.apply(table, to: scroll))
    #expect(columns.allSatisfy { !$0.isHidden })
    #expect(columns[1].minWidth == EpisodeTableLayout.position.minimum)
    let position = try #require(coordinator.tableView(scroll.table, viewFor: columns[1], row: 0) as? NativeEpisodeCell)
    #expect(position.identifier != date.identifier)
    #expect(position.label.maximumNumberOfLines == 1)
}

@MainActor
@Test func onlyViewHeadersReverseThePresentationOrder() async throws {
    let library = try await fixtureModel()
    let window = WindowModel()
    window.navigate(to: .view("demo"))
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer { coordinator.detach() }
    var config = nativeTableFixture(EpisodeListProjection([library.row("a")]), width: 860)
    config.sort = Binding(get: { window.displaySort ?? .publishedDesc }, set: { window.displaySort = $0 })
    coordinator.apply(config, to: scroll)
    let columns = scroll.table.tableColumns
    #expect(columns[0].sortDescriptorPrototype == nil)
    #expect(columns[3].sortDescriptorPrototype == nil)
    #expect(scroll.table.sortDescriptors.first?.key == "Published")
    scroll.table.sortDescriptors = [NSSortDescriptor(key: "Published", ascending: true)]
    #expect(window.displaySort == .publishedAsc)
    scroll.table.sortDescriptors = [try #require(columns[2].sortDescriptorPrototype)]
    #expect(window.displaySort == .durationAsc)
    coordinator.apply(config, to: scroll)
    #expect(scroll.table.sortDescriptors.first?.key == "Length")
    scroll.table.sortDescriptors = [NSSortDescriptor(key: "Length", ascending: false)]
    #expect(window.displaySort == .durationDesc)
    window.navigate(to: .playlist("default"))
    #expect(window.displaySort == nil)
    config.sort = nil
    config.playlist = true
    coordinator.apply(config, to: scroll)
    #expect(scroll.table.sortDescriptors.isEmpty)
    #expect(columns[1].sortDescriptorPrototype == nil)
    #expect(columns[2].sortDescriptorPrototype == nil)
    #expect(window.displaySort == nil)
}

@MainActor
@Test func episodeTableColumnResizingOnlyExposesInteractiveDividersAndRespondsToDrags() async throws {
    let library = try await fixtureModel()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer { coordinator.detach() }
    let width: CGFloat = 860
    let tableConfig = nativeTableFixture(EpisodeListProjection([library.row("a")]), width: width)
    coordinator.apply(tableConfig, to: scroll)

    let columns = scroll.table.tableColumns
    // First three columns have right-edge dividers and must be user-resizable; trailing edge of State must not.
    #expect(columns[0].resizingMask.contains(.userResizingMask))
    #expect(columns[1].resizingMask.contains(.userResizingMask))
    #expect(columns[2].resizingMask.contains(.userResizingMask))
    #expect(!columns[3].resizingMask.contains(.userResizingMask))

    // Episode column can be widened past its initial width (previously maximum == ideal prevented widening).
    let initialEpisodeWidth = columns[0].width
    let targetEpisodeWidth = initialEpisodeWidth + 30
    columns[0].width = targetEpisodeWidth
    coordinator.tableViewColumnDidResize(
        Notification(name: NSTableView.columnDidResizeNotification, object: scroll.table, userInfo: ["NSTableColumn": columns[0]])
    )
    #expect(columns[0].width > initialEpisodeWidth)

    // Published column can be widened and stays where dragged while remaining within viewport.
    let targetPublishedWidth: CGFloat = 155
    columns[1].width = targetPublishedWidth
    coordinator.tableViewColumnDidResize(
        Notification(name: NSTableView.columnDidResizeNotification, object: scroll.table, userInfo: ["NSTableColumn": columns[1]])
    )
    #expect(abs(columns[1].width - targetPublishedWidth) <= 1)
    let totalWidth = columns.reduce(CGFloat(0)) { $0 + $1.width }
    #expect(totalWidth <= width - tableConfig.layout.tableChrome + 1)
}

@Test func narrowTablesProtectEpisodeTitlesWithoutDroppingColumns() {
    let minimum = EpisodeTableLayout(width: 490)
    #expect(minimum.showsDateOrPosition && minimum.showsLength)
    #expect(minimum.libraryTitle.ideal >= 245)
    let inspector = EpisodeTableLayout(width: 685)
    #expect(inspector.showsState)
    #expect(inspector.libraryTitle.ideal >= 315)
    #expect(inspector.playlistTitle.ideal >= 320)
    let wide = EpisodeTableLayout(width: 950)
    #expect(wide.libraryPublished.ideal == EpisodeTableLayout.published.ideal)
    #expect(wide.libraryLength.ideal == EpisodeTableLayout.length.ideal)
    #expect(wide.libraryState.ideal == EpisodeTableLayout.state.ideal)
}

@MainActor
@Test func inspectorShowNotesUseRegularBodyFont() {
    #expect(InspectorLayout.notesFont == Font.body)
}

@MainActor
@Test func nowPlayingScrollGestureOpensOnSwipeUpAndClosesOnSwipeDown() {
    var policy = NowPlayingScrollGesturePolicy()
    // Natural scrolling ON: fingers swiping UP sends negative deltaY -> opens when collapsed.
    #expect(policy.handle(deltaX: 0, deltaY: -18, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == nil)
    #expect(policy.handle(deltaX: 0, deltaY: -20, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: false,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == .open)
    // Doesn't re-trigger within the same gesture until gesture ends.
    #expect(policy.handle(deltaX: 0, deltaY: -40, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: false,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == nil)
    #expect(policy.handle(deltaX: 0, deltaY: 0, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: false,
                          isGestureEnd: true, isOpen: false, canCloseFromLocation: false) == nil)

    // Natural scrolling ON: fingers swiping DOWN sends positive deltaY -> closes when expanded & at top/header.
    #expect(policy.handle(deltaX: 0, deltaY: 40, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: true, canCloseFromLocation: false) == nil)
    #expect(policy.handle(deltaX: 0, deltaY: 40, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: true, canCloseFromLocation: true) == .close)

    // Classic scrolling (non-inverted): fingers swiping UP sends positive deltaY -> opens.
    policy.reset()
    #expect(policy.handle(deltaX: 0, deltaY: 36, isDirectionInvertedFromDevice: false,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == .open)

    // Momentum events and primarily horizontal swipes are ignored.
    policy.reset()
    #expect(policy.handle(deltaX: 0, deltaY: -60, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: true, isGestureStart: true,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == nil)
    #expect(policy.handle(deltaX: 50, deltaY: -36, isDirectionInvertedFromDevice: true,
                          hasPreciseDeltas: true, isMomentum: false, isGestureStart: true,
                          isGestureEnd: false, isOpen: false, canCloseFromLocation: false) == nil)
}

@MainActor
@Test func sleepValueCompactTitleUsesShortLabelsForFixedWidthPill() {
    #expect(PlaybackSleepValue(title: "Sleep Off", description: "Off", active: false).compactTitle == "Off")
    #expect(PlaybackSleepValue(title: "End of Chapter", description: "End of Chapter", active: true).compactTitle == "Chapter")
    #expect(PlaybackSleepValue(title: "End of Episode", description: "End of Episode", active: true).compactTitle == "Episode")
    #expect(PlaybackSleepValue(title: "15:00", description: "15:00 remaining", active: true).compactTitle == "15:00")
    #expect(PlaybackSleepValue(title: "1:00:00", description: "1:00:00 remaining", active: true).compactTitle == "1:00:00")
}

@available(macOS 27, *)
@MainActor
@Test func nativePullRefreshFollowsEpisodeListScope() async throws {
    let library = try await fixtureModel()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    let scroll = NativeEpisodeScrollView(podcast: false)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 660, height: 260),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    HiddenTestWindows.orderIn(window)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer {
        coordinator.detach()
        HiddenTestWindows.close(window)
    }

    var configuration = nativeTableFixture(EpisodeListProjection([library.row("a")]))
    configuration.playlist = true
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    #expect(scroll.refreshController == nil)

    configuration.playlist = false
    configuration.feedPullApp = app
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    let controller = try #require(scroll.refreshController)
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    #expect(scroll.refreshController === controller)

    configuration.playlist = true
    configuration.feedPullApp = nil
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    #expect(scroll.refreshController == nil)
    #expect(!controller.isRefreshing)

    let other = NSRefreshController()
    scroll.refreshController = other
    configuration.playlist = false
    configuration.feedPullApp = app
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    coordinator.detach()
    #expect(scroll.refreshController === other)
}

@available(macOS 27, *)
@MainActor
@Test func nativePullRefreshInsetDoesNotChangeTheSavedRow() async throws {
    let library = try await fixtureModel()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false)
    let scroll = NativeEpisodeScrollView(podcast: false)
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 660, height: 200),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    HiddenTestWindows.orderIn(window)
    let coordinator = NativeEpisodeTable.Coordinator()
    coordinator.attach(to: scroll)
    defer {
        coordinator.detach()
        HiddenTestWindows.close(window)
    }

    let rows = EpisodeListProjection(["a", "b", "c", "d", "e", "f"].map { library.row($0) })
    let first = RowAnchor(id: "a", index: 0)
    let second = RowAnchor(id: "b", index: 1)
    var saved: RowAnchor? = first
    var writes: [RowAnchor?] = []
    var configuration = nativeTableFixture(rows, anchor: Binding(get: { saved }, set: {
        saved = $0
        writes.append($0)
    }))
    configuration.feedPullApp = app
    coordinator.apply(configuration, to: scroll)
    scroll.layoutSubtreeIfNeeded()
    await flushNativeTableUpdate()
    let header = try #require(scroll.table.headerView).frame.height
    #expect(header > 0)
    let clip = scroll.contentView
    let top = clip.bounds.minY
    #expect(top == -header)
    let topInset = scroll.contentInsets.top

    let controller = try #require(scroll.refreshController)
    controller.beginRefreshing()
    try #require(controller.isRefreshing)
    // Exercise the extra clip space independently of the native animation,
    // which does not always advance in a transparent test window.
    clip.setBoundsOrigin(NSPoint(x: clip.bounds.minX, y: top - 60))
    try #require(clip.bounds.minY < top)
    #expect(scroll.contentInsets.top == topInset)
    #expect(saved == first)
    #expect(writes.isEmpty)

    // A saved row restores at the normal floating-header offset.
    saved = second
    coordinator.apply(configuration, to: scroll)
    await flushNativeTableUpdate()
    let rowTop = scroll.table.rect(ofRow: 1).minY - header
    #expect(clip.bounds.minY == rowTop)
    controller.endRefreshing()
    #expect(clip.bounds.minY == rowTop)
    #expect(saved == second)
    #expect(writes.isEmpty)
}

@MainActor
private func flushNativeTableUpdate() async {
    await withCheckedContinuation { continuation in
        DispatchQueue.main.async { continuation.resume() }
    }
}

@MainActor
@Test func nativeEpisodeTableReconcilesSelectionByIDAcrossReloads() async throws {
    let library = try await fixtureModel()
    let a = library.row("a"), b = library.row("b"), c = library.row("c")
    var selected: Set<String> = ["a", "c"]
    var writes: [Set<String>] = []
    let binding = Binding(get: { selected }, set: { writes.append($0); selected = $0 })
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    coordinator.attach(to: scroll)

    coordinator.apply(nativeTableFixture(EpisodeListProjection([a, b, c]), selection: binding), to: scroll)
    #expect(scroll.table.selectedRowIndexes == [0, 2])
    coordinator.apply(nativeTableFixture(EpisodeListProjection([c, a, b]), selection: binding), to: scroll)
    #expect(scroll.table.selectedRowIndexes == [0, 1])
    coordinator.apply(nativeTableFixture(EpisodeListProjection([c, b]), selection: binding), to: scroll)
    #expect(scroll.table.selectedRowIndexes == [0])
    #expect(writes.isEmpty)

    scroll.table.selectRowIndexes([1], byExtendingSelection: false)
    #expect(selected == ["b"])
    #expect(writes == [["b"]])
}

@MainActor
@Test func reviewMultiEpisodeContextMenuDoesNotOfferChapters() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    let actions = EpisodeMenuActions(ids: ["a", "b"], library: app.library, editing: app.editing,
        presentation: nil, app: app, origin: nil,
        storedSelection: .init(ids: ["a", "b"], store: db.episodeStore), lazyChapters: true)
    #expect(!actions.items.contains { item in
        if case .lazySubmenu("Play Chapter", _, _) = item { return true }
        return false
    })
}

@MainActor
@Test func nativeEpisodeContextMenuOffersShareForTheSelectedCatalogueEpisode() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    let library = try #require(app.library)
    let browse = WindowModel()
    browse.navigate(to: .search)
    browse.search = "Alpha"
    browse.selection = ["a"]
    let rows = StoreEpisodeRows()
    let reader = Task { await rows.run(.search("Alpha"), database: db, window: browse) }
    defer { reader.cancel() }
    try await waitForInitialStoreOrder(rows)
    await rows.waitForSelection()
    try #require(rows.selection.summary?.id == "a")
    let presentation = PlaylistPresentation()
    let configuration = NativeEpisodeTable(rows: rows, layout: EpisodeTableLayout(width: 685),
        selection: browse.listBinding(\.selection), anchor: .constant(nil), activate: { _ in },
        contextMenu: { targets in
            let selected = rows.menuSelection(targets)
            let actions = EpisodeMenuActions(ids: selected.ids, library: library, editing: app.editing, presentation: presentation,
                                             app: app, origin: nil, storedSelection: selected, lazyChapters: true)
            return .init(items: actions.items)
        }, copy: { _ in [] }, drag: { _ in fatalError("No drag in this test") }, rowAction: { _, _ in })
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 685, height: 350),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    defer { window.close() }
    coordinator.attach(to: scroll)
    coordinator.apply(configuration, to: scroll)
    scroll.layoutSubtreeIfNeeded()
    let table = scroll.table
    let row = table.rect(ofRow: 0)
    func rightClick(at point: NSPoint) throws -> NSEvent {
        try #require(NSEvent.mouseEvent(with: .rightMouseDown, location: point, modifierFlags: [],
                                       timestamp: 0, windowNumber: window.windowNumber, context: nil,
                                       eventNumber: 0, clickCount: 1, pressure: 1))
    }
    #expect(rows.selection.summary?.shareURL == "https://example.com/a.mp3")
    let point = table.convert(NSPoint(x: row.width * 0.08, y: row.midY), to: nil)
    let hit = try #require(scroll.hitTest(point))
    let rowMenu = try #require(hit.menu(for: rightClick(at: point)), "A right-click on the Episode row must offer Share Episode…")
    for title in ["Share Episode…", "Copy Link", "Copy PodList Link", "Play Now", "Play Next in Default", "Play Last in Default",
                  "Add to a Playlist…", "Download", "Star", "Mark Played"] {
        #expect(rowMenu.item(withTitle: title)?.isEnabled == true, "\(title)")
    }
    #expect(rowMenu.item(withTitle: "Resume in Playlist")?.submenu?.items.isEmpty == false)
    let chapters = try #require(rowMenu.item(withTitle: "Play Chapter")?.submenu)
    let chaptersPublished = StoreTestSignal()
    let observer = NotificationCenter.default.addObserver(forName: NSMenu.didAddItemNotification,
                                                           object: chapters, queue: nil) { _ in
        chaptersPublished.send()
    }
    defer { NotificationCenter.default.removeObserver(observer) }
    chapters.delegate?.menuNeedsUpdate?(chapters)
    try await chaptersPublished.wait("the lazy Chapters submenu items")
    #expect(chapters.item(withTitle: "Start")?.isEnabled == true)

    let cell = try #require(table.view(atColumn: 0, row: 0, makeIfNecessary: false))
    let button = try #require(cell.subviews.first { $0 is NSButton && !$0.isHidden })
    let buttonPoint = button.convert(NSPoint(x: button.bounds.midX, y: button.bounds.midY), to: nil)
    #expect(try button.menu(for: rightClick(at: buttonPoint))?.items.map(\.title) == rowMenu.items.map(\.title))
    #if DEBUG
    let target = try #require(table.rowView(atRow: 0, makeIfNecessary: false))
    table.selectRowIndexes(IndexSet(integer: 0), byExtendingSelection: false)
    #expect(table.outlineContextTarget(at: table.convert(point, from: nil)) == nil)
    table.deselectAll(nil)
    var presented = false
    table.presentMouseDownMenu = { _, _ in
        presented = true
        let outline = target.subviews.compactMap { $0 as? NativeEpisodeNSTableView.ContextOutline }.first
        #expect(outline?.frame == target.bounds)
        #expect(outline?.hitTest(.zero) == nil)
        #expect(table.selectedRowIndexes.isEmpty)
    }
    defer { table.presentMouseDownMenu = nil }
    table.rightMouseDown(with: try rightClick(at: point))
    #expect(presented && table.selectedRowIndexes.isEmpty)
    #expect(!target.subviews.contains { $0 is NativeEpisodeNSTableView.ContextOutline })
    #endif
}

private final class ThreeRows: NSObject, NSTableViewDataSource {
    func numberOfRows(in tableView: NSTableView) -> Int { 3 }
}

@MainActor
@Test func droppedEpisodesGoToTheNearestEdgeOfARow() throws {
    let table = NSTableView(frame: NSRect(x: 0, y: 0, width: 300, height: 300)), data = ThreeRows()
    #expect(table.episodeDropRow(at: .zero) == 0)
    table.style = .plain
    table.rowHeight = 43
    table.addTableColumn(NSTableColumn(identifier: .init("title")))
    table.dataSource = data
    table.reloadData()
    let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 300, height: 300), styleMask: .borderless, backing: .buffered, defer: true)
    window.contentView?.addSubview(table)
    func drop(_ row: Int, _ part: CGFloat) -> Int {
        let rect = table.rect(ofRow: row)
        return table.episodeDropRow(at: table.convert(NSPoint(x: 20, y: rect.minY + rect.height * part), to: nil))
    }
    #expect((0..<3).map { drop($0, 0.05) } == [0, 1, 2])
    #expect((0..<3).map { drop($0, 0.45) } == [0, 1, 2])
    #expect((0..<3).map { drop($0, 0.55) } == [1, 2, 3])
    #expect((0..<3).map { drop($0, 0.95) } == [1, 2, 3])
    #expect(drop(2, 3) == 3)
    #expect(drop(0, -1) == 0)
}
#endif
