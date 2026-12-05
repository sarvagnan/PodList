#if os(macOS)
import AppKit
import SQLite3
import SwiftUI
import Testing
import PodListData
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
@Test func nativeEpisodeTableReloadsOnlyWhenProjectionIdentityChanges() async throws {
    let library = try await fixtureModel()
    let row = library.row("a")
    let rows = EpisodeListProjection([row])
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    coordinator.attach(to: scroll)

    #expect(coordinator.apply(nativeTableFixture(rows), to: scroll))
    #expect(scroll.table.numberOfRows == 1)
    #expect(!coordinator.apply(nativeTableFixture(rows, width: 500, selection: .constant(["a"]),
                                           anchor: .constant(RowAnchor(id: "a", index: 0))), to: scroll))
    #expect(scroll.table.selectedRowIndexes == [0])
    #expect(coordinator.apply(nativeTableFixture(EpisodeListProjection([row])), to: scroll))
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
@Test(arguments: [
    (399.0, [NativeEpisodeColumn.episode]),
    (400.0, [.episode, .published]),
    (401.0, [.episode, .published]),
    (479.0, [.episode, .published]),
    (480.0, [.episode, .published, .length]),
    (481.0, [.episode, .published, .length]),
    (639.0, [.episode, .published, .length]),
    (640.0, [.episode, .published, .length, .state]),
    (641.0, [.episode, .published, .length, .state])
])
func nativeEpisodeTableUsesTheResponsiveColumnThresholds(width: Double, expected: [NativeEpisodeColumn]) {
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    coordinator.attach(to: scroll)
    coordinator.apply(nativeTableFixture(EpisodeListProjection.empty, width: width), to: scroll)

    #expect(scroll.table.tableColumns.filter { !$0.isHidden }.map(\.identifier) == expected.map(\.identifier))
    #expect(scroll.table.allowsColumnResizing)
    #expect(scroll.table.tableColumns.allSatisfy { $0.sortDescriptorPrototype == nil })
}

@MainActor
@Test func nativeEpisodeTableRelayoutsVisibleCellsWhenColumnsResize() async throws {
    let library = try await fixtureModel()
    let rows = EpisodeListProjection([library.row("a"), library.row("b")])
    let host = NSHostingView(rootView: EpisodeTableViewport { layout in nativeTableFixture(rows, width: layout.width) })
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 955, height: 350),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    defer { window.close() }
    func findTable(in view: NSView) -> NativeEpisodeNSTableView? {
        (view as? NativeEpisodeNSTableView) ?? view.subviews.lazy.compactMap { findTable(in: $0) }.first
    }
    func layout() async {
        for _ in 0..<3 {
            host.layoutSubtreeIfNeeded()
            await withCheckedContinuation { continuation in DispatchQueue.main.async { continuation.resume() } }
        }
    }
    await layout()
    let table = try #require(findTable(in: host))
    func frames() throws -> [(column: CGRect, cell: CGRect)] {
        try table.tableColumns.indices.filter { !table.tableColumns[$0].isHidden }.map { index in
            let cell = try #require(table.view(atColumn: index, row: 0, makeIfNecessary: false))
            let column = table.rect(ofColumn: index)
            let frame = table.convert(cell.bounds, from: cell)
            #expect(abs(frame.width - table.tableColumns[index].width) <= 1)
            #expect(frame.minX >= column.minX && frame.maxX <= column.maxX)
            return (column, frame)
        }
    }
    let initial = try frames()
    #expect(initial.count == 4)
    for width: CGFloat in [687, 600, 955] {
        window.setContentSize(NSSize(width: width, height: 350))
        await layout()
        #expect(findTable(in: host) === table)
        let current = try frames()
        #expect(current.count == (width == 600 ? 3 : 4))
        for (old, new) in zip(initial, current) {
            // The leading inset is constant. The trailing inset differs by
            // three points when hiding State makes Length the last column.
            #expect(abs((new.cell.minX - old.cell.minX) - (new.column.minX - old.column.minX)) <= 1)
            #expect(abs((new.cell.maxX - old.cell.maxX) - (new.column.maxX - old.column.maxX)) <= 4)
        }
    }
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
    let loadDeadline = ContinuousClock.now.advanced(by: .seconds(10))
    while rows.selection.summary?.id != "a" && ContinuousClock.now < loadDeadline {
        try await Task.sleep(for: .milliseconds(5))
    }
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
    chapters.delegate?.menuNeedsUpdate?(chapters)
    let chapterDeadline = ContinuousClock.now.advanced(by: .seconds(5))
    while chapters.item(withTitle: "Start") == nil && ContinuousClock.now < chapterDeadline {
        try await Task.sleep(for: .milliseconds(5))
    }
    #expect(chapters.item(withTitle: "Start")?.isEnabled == true)

    let cell = try #require(table.view(atColumn: 0, row: 0, makeIfNecessary: false))
    let stack = try #require(cell.subviews.first as? NSStackView)
    let button = try #require(stack.arrangedSubviews.first { $0 is NSButton && !$0.isHidden })
    let buttonPoint = button.convert(NSPoint(x: button.bounds.midX, y: button.bounds.midY), to: nil)
    #expect(try button.menu(for: rightClick(at: buttonPoint))?.items.map(\.title) == rowMenu.items.map(\.title))
}

@MainActor
@Test
func nativeEpisodeSelectionAndMenuStayResponsiveWithAContendedWriter() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    let db = try LocalDatabase(path: path, standalone: true)
    var rawWriter: OpaquePointer?
    try #require(sqlite3_open_v2(path, &rawWriter, SQLITE_OPEN_READWRITE, nil) == SQLITE_OK)
    defer { sqlite3_close(rawWriter) }
    try await db.saveState(fixtureState())
    try await db.upsertLibrary(subscriptions: [subscription()], episodes: [episode(), episode("b")])
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()
    let library = try #require(app.library)
    let browse = WindowModel()
    browse.navigate(to: .view("all"))
    let ids = ["a", "b"]
    let view = try #require(library.savedView("all"))
    let storedRows = StoreEpisodeRows()
    let reader = Task { await storedRows.run(.view(view, now: library.now), database: db, window: browse) }
    defer { reader.cancel() }
    let deadline = ContinuousClock.now + .seconds(30)
    while storedRows.totalCount == nil && ContinuousClock.now < deadline {
        try await Task.sleep(for: .milliseconds(2))
    }
    try #require(storedRows.totalCount == ids.count)
    let presentation = PlaylistPresentation()
    let configuration = NativeEpisodeTable(rows: storedRows, layout: EpisodeTableLayout(width: 685),
        selection: browse.listBinding(\.selection),
        anchor: .constant(nil), activate: { _ in }, contextMenu: { targets in
            let selected = storedRows.menuSelection(targets)
            let actions = EpisodeMenuActions(ids: selected.ids, library: library, editing: app.editing, presentation: presentation,
                                             app: app, origin: nil, storedSelection: selected, lazyChapters: true)
            return .init(items: actions.items)
        }, copy: { _ in [] }, rowAction: { _, _ in })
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
    let clicks = try ids.indices.map { index in
        let row = table.rect(ofRow: index)
        let point = table.convert(NSPoint(x: row.width * 0.08, y: row.midY), to: nil)
        let hit = try #require(scroll.hitTest(point))
        let event = try #require(NSEvent.mouseEvent(with: .rightMouseDown, location: point, modifierFlags: [],
            timestamp: 0, windowNumber: window.windowNumber, context: nil, eventNumber: index, clickCount: 1, pressure: 1))
        return (hit, event)
    }

    try #require(sqlite3_exec(rawWriter, "BEGIN IMMEDIATE", nil, nil, nil) == SQLITE_OK)
    let (started, signal) = AsyncStream<Void>.makeStream()
    let maintenance = Task.detached(priority: .utility) {
        signal.yield(())
        signal.finish()
        let count = try await db.indexPendingEpisodes()
        try await db.prepareSpotlightRebuild()
        _ = try await db.seedSpotlightRebuildChunk()
        return count
    }
    for await _ in started { break }
    var longestSelection: Duration = .zero
    var longestMenu: Duration = .zero
    for index in [0, 1, 0, 1] {
        let selectionStart = ContinuousClock.now
        table.selectRowIndexes([index], byExtendingSelection: false)
        longestSelection = max(longestSelection, selectionStart.duration(to: .now))
        #expect(browse.selection == [ids[index]])

        let (hit, event) = clicks[index]
        let menuStart = ContinuousClock.now
        let menu = hit.menu(for: event)
        longestMenu = max(longestMenu, menuStart.duration(to: .now))
        #expect(menu?.item(withTitle: "Share Episode…")?.isEnabled == true)
    }
    try #require(sqlite3_exec(rawWriter, "ROLLBACK", nil, nil, nil) == SQLITE_OK)
    #expect(try await maintenance.value == 2)
    await app.shutdownPlayback()
    print("Contended writer selection max: \(longestSelection), Episode menu max: \(longestMenu)")
    #expect(longestSelection < .milliseconds(50))
    #expect(longestMenu < .milliseconds(50))
}

#if DEBUG
@MainActor
private final class ContextTrackingProbe: NSObject {
    private let marker: String
    private weak var menu: NSMenu?
    private(set) var began = false

    init(marker: String) { self.marker = marker }

    @objc func willTrack(_ notification: Notification) {
        guard let menu = notification.object as? NSMenu, menu.item(withTitle: marker) != nil else { return }
        began = true
        self.menu = menu
        let timeout = Timer(timeInterval: 0.2, target: self, selector: #selector(endTracking), userInfo: nil, repeats: false)
        RunLoop.main.add(timeout, forMode: .eventTracking)
    }

    @objc private func endTracking() { menu?.cancelTrackingWithoutAnimation() }
}

@MainActor
@Test func storedEpisodeMenuUsesPositionedPresentationOnMouseDownDuringOrderRefresh() async throws {
    let db = try await fixtureDatabase()
    let app = ApplicationModel(store: MemoryConnectionStore(), automaticSync: false, databaseFactory: { _ in db })
    await app.startStandalone()
    await app.playback?.settle()
    let library = try #require(app.library)
    let browse = WindowModel()
    browse.navigate(to: .view("all"))
    let view = try #require(library.savedView("all"))
    let rows = StoreEpisodeRows()
    let task = Task { await rows.run(.view(view, now: library.now), database: db, window: browse) }
    var pendingOrder: CheckedContinuation<Void, Never>?
    defer {
        task.cancel()
        pendingOrder?.resume()
    }
    func waitFor(_ condition: () -> Bool) async throws {
        let deadline = ContinuousClock.now + .seconds(30)
        while !condition(), ContinuousClock.now < deadline { try await Task.sleep(for: .milliseconds(2)) }
        try #require(condition())
    }
    try await waitFor { rows.totalCount != nil && rows.id(at: 0) != nil }
    let first = try #require(rows.id(at: 0))
    let presentation = PlaylistPresentation()
    let marker = "Episode mouse-down tracking test"
    let configuration = NativeEpisodeTable(rows: rows, layout: EpisodeTableLayout(width: 685),
        selection: browse.listBinding(\.selection), anchor: .constant(nil), activate: { _ in },
        contextMenu: { targets in
            #expect(targets == [first])
            let actions = EpisodeMenuActions(ids: [first], library: library, editing: app.editing, presentation: presentation,
                app: app, origin: nil, storedSelection: rows.menuSelection(targets), lazyChapters: true)
            return .init(items: actions.items + [.button(marker) {}])
        }, rowAction: { _, _ in })
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 685, height: 350),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    coordinator.attach(to: scroll)
    defer {
        coordinator.detach()
        window.close()
    }
    coordinator.apply(configuration, to: scroll)
    scroll.layoutSubtreeIfNeeded()
    let table = scroll.table
    table.selectRowIndexes([0], byExtendingSelection: false)
    try await waitFor { browse.selection == [first] }

    rows.beforeOrderRead = { await withCheckedContinuation { pendingOrder = $0 } }
    try await db.upsertLibrary(subscriptions: [], episodes: [episode("new-menu-test", published: 1)])
    try await waitFor { pendingOrder != nil }

    // Bound AppKit's nested tracking loop if the implicit contextual path runs.
    let observer = ContextTrackingProbe(marker: marker)
    NotificationCenter.default.addObserver(observer, selector: #selector(ContextTrackingProbe.willTrack),
        name: NSMenu.didBeginTrackingNotification, object: nil)
    defer { NotificationCenter.default.removeObserver(observer) }
    var positions: [NSPoint] = []
    table.presentMouseDownMenu = { menu, point in
        #expect(menu.item(withTitle: "Share Episode…")?.isEnabled == true)
        #expect(pendingOrder != nil)
        positions.append(point)
    }
    let frame = table.rect(ofRow: 0)
    let rowPoint = NSPoint(x: frame.width * 0.08, y: frame.midY)
    let point = table.convert(rowPoint, to: nil)
    let hit = try #require(scroll.hitTest(point))
    let down = try #require(NSEvent.mouseEvent(with: .rightMouseDown, location: point, modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
        context: nil, eventNumber: 1, clickCount: 1, pressure: 1))
    hit.rightMouseDown(with: down)
    #expect(positions == [rowPoint], "The row press must present the menu at the click position before any release")
    #expect(!observer.began, "The original secondary-button event must not drive native context tracking")
    #expect(browse.selection == [first])
}
#endif

@MainActor
@Test func nativeEpisodeTableRestoresAnchorBelowTheStickyHeaderAfterReload() async throws {
    let library = try await fixtureModel()
    let rows = (0..<30).map { library.row(String($0)) }
    let coordinator = NativeEpisodeTable.Coordinator()
    let scroll = NativeEpisodeScrollView(podcast: false)
    let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 660, height: 350),
                          styleMask: .titled, backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = scroll
    defer { window.close() }
    coordinator.attach(to: scroll)
    let table = scroll.table
    func restore(_ rows: [EpisodeRow], position: RowAnchor) async throws -> CGFloat {
        coordinator.apply(nativeTableFixture(EpisodeListProjection(rows), anchor: .constant(position)), to: scroll)
        scroll.layoutSubtreeIfNeeded()
        await withCheckedContinuation { continuation in DispatchQueue.main.async { continuation.resume() } }
        let header = try #require(table.headerView)
        return table.rect(ofRow: position.index).minY - table.visibleRect.minY - header.frame.height
    }

    let offset = try await restore(rows, position: RowAnchor(id: "10", index: 10))
    #expect(abs(offset) <= 1)
    let reordered = Array(rows[4...]) + Array(rows[..<4])
    let reorderedOffset = try await restore(reordered, position: RowAnchor(id: "10", index: 6))
    #expect(abs(reorderedOffset) <= 1)
    let topOffset = try await restore(reordered, position: RowAnchor(id: "4", index: 0))
    #expect(topOffset >= 0)
    #expect(!window.isVisible)
}
#endif
