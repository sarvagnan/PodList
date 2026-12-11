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
    let stack = try #require(cell.subviews.first as? NSStackView)
    let button = try #require(stack.arrangedSubviews.first { $0 is NSButton && !$0.isHidden })
    let buttonPoint = button.convert(NSPoint(x: button.bounds.midX, y: button.bounds.midY), to: nil)
    #expect(try button.menu(for: rightClick(at: buttonPoint))?.items.map(\.title) == rowMenu.items.map(\.title))
}
#endif
