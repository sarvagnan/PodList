#if os(macOS)
import AppKit
import SwiftUI
import Testing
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
