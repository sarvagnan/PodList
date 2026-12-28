#if os(macOS)
import AppKit
import SwiftUI

/// Tables and Lists use AppKit row scrolling on macOS. Observe the clip view,
/// preserving reading position independently of selection, focus and playback.
struct MacRowScroll: NSViewRepresentable {
    var ids: [String?]
    @Binding var anchor: RowAnchor?
    var titles: [TypeSelectionRow] = []
    var selection: Binding<Set<String>> = .constant([])
    var select: ((String) -> Void)?
    var reselect: ((String) -> Void)?
    var activate: ((Set<String>) -> Void)?
    var countRows: (() -> Int)?
    var idAtRow: ((Int) -> String?)?
    var indexOfRow: ((String) -> Int?)?
    var activateNative: (() -> Bool)?
    var type: ((String, TimeInterval) -> Void)?
    var allowAnchor: (() -> Bool)?
    var selectAll: (() -> Void)?
    var menuAtRow: ((Int, IndexSet) -> EpisodeTableContextMenu.Presentation?)?
    var feedPullApp: ApplicationModel?
    /// A one-shot reveal independent of selection and saved reading anchors.
    struct Center: Equatable {
        let id: String
        let request: Int
    }
    var center: Center?

    func makeNSView(context: Context) -> Probe { Probe() }
    func updateNSView(_ view: Probe, context: Context) {
        if view.titles != titles { view.typing = RowTypeSelection() }
        view.ids = ids; view.anchor = anchor; view.center = center
        view.titles = titles; view.selection = selection; view.select = select
        view.reselect = reselect; view.activate = activate
        view.directCount = countRows; view.directID = idAtRow; view.directIndex = indexOfRow
        view.activateNativeSelection = activateNative; view.typeSelect = type
        view.menuAtRow = menuAtRow; view.selectAllRows = selectAll; view.allowAnchor = allowAnchor
        view.feedPullApp = feedPullApp
        view.changed = { anchor = $0 }
        view.scheduleUpdate()
    }
    static func dismantleNSView(_ view: Probe, coordinator: ()) { view.stopObserving() }

    final class Probe: NSView {
        var ids: [String?] = []
        var anchor: RowAnchor?
        var changed: ((RowAnchor) -> Void)?
        var titles: [TypeSelectionRow] = []
        var selection: Binding<Set<String>> = .constant([])
        var select: ((String) -> Void)?
        var reselect: ((String) -> Void)?
        var activate: ((Set<String>) -> Void)?
        var activateNativeSelection: (() -> Bool)?
        var typing = RowTypeSelection()
        weak var directTable: NSTableView?
        var directIndex: ((String) -> Int?)?
        var directCount: (() -> Int)?
        var directID: ((Int) -> String?)?
        var visibleRowsChanged: ((Range<Int>) -> Void)?
        var typeSelect: ((String, TimeInterval) -> Void)?
        var selectAllRows: (() -> Void)?
        var allowAnchor: (() -> Bool)?
        var menuAtRow: ((Int, IndexSet) -> EpisodeTableContextMenu.Presentation?)?
        weak var feedPullApp: ApplicationModel?
        var updatingRows = false
        // The concrete attachment is available starting in macOS 27.
        private var feedPull: NSObject?
        private var inputMonitor: Any?
        private weak var table: NSTableView?
        private var observation: NSObjectProtocol?
        var center: Center?
        private var centered: Center?
        private var applied: RowAnchor?
        private var scheduled = false
        private var restoring = false
        private var pendingReselect: UUID?
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil { stopObserving() } else { scheduleUpdate() }
        }
        override func layout() { super.layout(); scheduleUpdate() }
        func scheduleUpdate() {
            guard !scheduled else { return }; scheduled = true
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }; self.scheduled = false; self.updateTable()
            }
        }
        func stopObserving() {
            if let observation { NotificationCenter.default.removeObserver(observation) }
            observation = nil; table = nil
            detachFeedPull()
            if let inputMonitor { NSEvent.removeMonitor(inputMonitor) }
            inputMonitor = nil
            pendingReselect = nil
        }
        isolated deinit {
            if let observation { NotificationCenter.default.removeObserver(observation) }
            if let inputMonitor { NSEvent.removeMonitor(inputMonitor) }
            detachFeedPull()
        }
        private func findTable(_ view: NSView) -> NSTableView? {
            if let table = view as? NSTableView { return table }
            for child in view.subviews { if let result = findTable(child) { return result } }
            return nil
        }
        func updateTable() {
            var found = directTable
            if found == nil {
                guard window != nil else { return }
                var parent = superview
                while let view = parent {
                    found = findTable(view)
                    if found != nil { break }
                    parent = view.superview
                }
            }
            guard let found, found.window != nil, let scrollView = found.enclosingScrollView else { return }
            let clip = scrollView.contentView
            if let center {
                guard centered != center, found.numberOfRows == rowCount, clip.bounds.height > 0,
                      let index = rowIndex(center.id) else { return }
                // The height of a distant row is initially an estimate. Reveal it
                // first, then center the measured row after AppKit has laid it out.
                centered = center
                found.scrollRowToVisible(index)
                DispatchQueue.main.async { [weak self, weak found] in
                    guard let self, self.window != nil, self.center == center, let found,
                          found.numberOfRows == self.rowCount, let index = self.rowIndex(center.id),
                          let scroll = found.enclosingScrollView else { return }
                    let clip = scroll.contentView
                    // As rows become visible their estimates can change again.
                    // Correct those shifts now, never on a later user scroll.
                    for _ in 0..<3 {
                        found.layoutSubtreeIfNeeded()
                        var bounds = clip.bounds
                        bounds.origin.y = found.rect(ofRow: index).midY - bounds.height / 2
                        let origin = clip.constrainBoundsRect(bounds).origin
                        guard abs(clip.bounds.minY - origin.y) > 1 else { break }
                        clip.scroll(to: origin)
                        scroll.reflectScrolledClipView(clip)
                    }
                }
                return
            }
            if table !== found {
                stopObserving(); table = found; applied = nil
                inputMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown]) { [weak self] event in
                    guard let self else { return event }
                    if event.type == .keyDown { return self.handleKey(event) }
                    if event.type == .rightMouseDown || event.modifierFlags.contains(.control) {
                        return self.presentMenu(event) ? nil : event
                    }
                    self.handleMouseDown(event)
                    return event
                }
                clip.postsBoundsChangedNotifications = true
                observation = NotificationCenter.default.addObserver(forName: NSView.boundsDidChangeNotification, object: clip, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.capture() }
                }
            }
            if #available(macOS 27, *) {
                updateFeedPull(in: scrollView)
            }
            // The data source must have caught up before using its row ordinals.
            guard found.numberOfRows == rowCount else { return }
            if allowAnchor?() != false, let anchor, anchor != applied, let index = rowIndex(anchor.id) {
                restoring = true
                // Rects are in document coordinates. Leave the row below the
                // floating header and keep short lists at their native top.
                // The refresh controller's temporary inset is outside contentInsets.
                let header = found.headerView?.frame.height ?? 0
                let top = clip.documentRect.minY - scrollView.contentInsets.top - (directTable == nil ? 0 : header)
                let lastRow = found.rect(ofRow: found.numberOfRows - 1)
                let fits = lastRow.maxY <= top + clip.bounds.height - scrollView.contentInsets.bottom
                var bounds = clip.bounds
                bounds.origin.y = fits || index == 0 ? top : max(top, found.rect(ofRow: index).minY - header)
                clip.scroll(to: clip.constrainBoundsRect(bounds).origin)
                scrollView.reflectScrolledClipView(clip)
                applied = anchor; restoring = false
            }
            if visibleRowsChanged != nil { capture() }
        }

        @available(macOS 27, *)
        private func updateFeedPull(in scroll: NSScrollView) {
            // A SwiftUI List's probe must overlap its scroller while the native
            // hierarchy is mounting, so a neighboring List can't acquire pull.
            guard let feedPullApp, directTable != nil || scroll.bounds.intersects(convert(bounds, to: scroll)) else {
                detachFeedPull()
                return
            }
            if (feedPull as? MacFeedPullRefresh)?.matches(scroll, app: feedPullApp) == true { return }
            detachFeedPull()
            feedPull = MacFeedPullRefresh(scroll: scroll, app: feedPullApp)
        }

        private func detachFeedPull() {
            if #available(macOS 27, *) { (feedPull as? MacFeedPullRefresh)?.detach() }
            feedPull = nil
        }

        func restoreAfterReload() { applied = nil; scheduleUpdate() }
        private func presentMenu(_ event: NSEvent) -> Bool {
            guard let menuAtRow, let table, let window = table.window,
                  event.windowNumber == window.windowNumber, table.numberOfRows == rowCount,
                  let content = window.contentView else { return false }
            let point = table.convert(event.locationInWindow, from: nil)
            let viewPoint = content.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow
            guard table.visibleRect.contains(point), let hit = content.hitTest(viewPoint),
                  hit === table || hit.isDescendant(of: table) else { return false }
            let row = table.row(at: point)
            guard row >= 0, let presentation = menuAtRow(row, table.selectedRowIndexes),
                  let menu = presentation.nativeMenu(anchor: table.rowView(atRow: row, makeIfNecessary: false) ?? table)
            else { return false }
            menu.popUp(positioning: nil, at: point, in: table)
            return true
        }

        func handleMouseDown(_ event: NSEvent) {
            guard let reselect, let table, let window = table.window,
                  event.windowNumber == window.windowNumber, event.clickCount == 1 else { return }
            let point = table.convert(event.locationInWindow, from: nil)
            guard event.modifierFlags.intersection([.command, .shift, .control]).isEmpty,
                  table.visibleRect.contains(point), table.numberOfRows == rowCount,
                  let content = window.contentView,
                  let hit = content.hitTest(content.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow),
                  hit === table || hit.isDescendant(of: table) else { return }
            var hitView: NSView? = hit
            while let view = hitView, view !== table {
                if view is NSControl { return }
                hitView = view.superview
            }
            let index = table.row(at: point)
            guard let id = rowID(index) else { return }
            let previousSelection = selection.wrappedValue
            let wasSelected = previousSelection.contains(id) || table.selectedRowIndexes.contains(index)
            // A click on a row gives that list its keyboard commands, even if
            // the row was restored as selected before the list received focus.
            if window.firstResponder !== table { window.makeFirstResponder(table) }
            // The AppKit Episode table collapses a multiple selection itself, on
            // mouse-up and only if no drag began. Reselecting now would drop the
            // other rows from a drag.
            guard wasSelected, directTable == nil else { return }
            let request = UUID()
            pendingReselect = request
            DispatchQueue.main.async { [weak self] in
                guard let self, self.pendingReselect == request else { return }
                self.pendingReselect = nil
                // The native click may clear the selection or leave it intact.
                // A new selection (for example from Command-A) takes precedence.
                let current = self.selection.wrappedValue
                if current.isEmpty || current == previousSelection || current == [id] { reselect(id) }
            }
        }
        func handleKey(_ event: NSEvent) -> NSEvent? {
            // Only the list's native responder can type-select. Field editors,
            // search, sheets and other windows retain all of their typing.
            guard let table, let window = table.window, event.windowNumber == window.windowNumber,
                  let responder = window.firstResponder as? NSView,
                  !(responder is NSTextView), !(responder is NSTextField),
                  responder === table || responder.isDescendant(of: table) else { return event }
            let modifiers = event.modifierFlags.intersection([.command, .control, .option, .shift])
            let listHasFocus = responder === table || !(responder is NSControl)
            if listHasFocus, modifiers == .command, event.charactersIgnoringModifiers == "a" {
                if let selectAllRows { selectAllRows(); return nil }
                guard reselect != nil else { return event }
                table.selectAll(nil)
                return nil
            }
            let selection = selection.wrappedValue
            if listHasFocus, modifiers.isEmpty, ["\r", "\u{3}"].contains(event.charactersIgnoringModifiers) {
                if let activateNativeSelection {
                    if event.isARepeat || activateNativeSelection() { return nil }
                } else if let activate, !selection.isEmpty {
                    if !event.isARepeat { activate(selection) }
                    return nil
                }
            }
            guard event.modifierFlags.intersection([.command, .control]).isEmpty,
                  let text = event.characters, !text.isEmpty,
                  text.unicodeScalars.allSatisfy({ CharacterSet.alphanumerics.union(.punctuationCharacters).contains($0) }) else { return event }
            if let typeSelect {
                typeSelect(text, event.timestamp)
                return nil
            }
            guard let select, let id = typing.select(text, in: titles,
                selected: selection.count == 1 ? selection.first : nil, at: event.timestamp) else { return event }
            select(id)
            if let index = rowIndex(id) {
                let value = RowAnchor(id: id, index: logicalIndex(index))
                anchor = value; changed?(value)
                // Reveal even when the matching ID is already the saved anchor.
                table.scrollRowToVisible(index)
            }
            return nil
        }

        private func capture() {
            guard !restoring, !updatingRows, let table, table.numberOfRows == rowCount else { return }
            var visible = table.visibleRect
            if directTable != nil, let header = table.headerView?.frame.height {
                visible.origin.y += header
                visible.size.height = max(0, visible.height - header)
            }
            let range = table.rows(in: visible)
            guard range.location != NSNotFound, range.location < rowCount else { return }
            let visibleRows = range.location..<min(NSMaxRange(range), rowCount)
            visibleRowsChanged?(visibleRows)
            guard allowAnchor?() != false else { return }
            // Initial layout notifications must not replace an archive before it is applied.
            guard anchor == nil || (directTable == nil ? applied != nil : anchor == applied) else { return }
            guard let index = visibleRows.first(where: { rowID($0) != nil }), let id = rowID(index) else { return }
            let value = RowAnchor(id: id, index: logicalIndex(index))
            applied = value
            if anchor != value { anchor = value; changed?(value) }
        }

        private var rowCount: Int { directCount?() ?? ids.count }
        private func rowID(_ index: Int) -> String? {
            guard (0..<rowCount).contains(index) else { return nil }
            if let directID { return directID(index) }
            return ids[index]
        }

        private func rowIndex(_ id: String) -> Int? {
            if let directIndex { return directIndex(id) }
            return ids.firstIndex(of: id)
        }

        private func logicalIndex(_ index: Int) -> Int {
            directIndex == nil ? ids[..<index].compactMap { $0 }.count : index
        }
    }
}

extension WindowModel {
    /// An outgoing AppKit view can still emit selection and bounds changes during teardown.
    func listBinding<Value>(_ path: ReferenceWritableKeyPath<WindowModel, Value>) -> Binding<Value> {
        let list = listID
        return Binding(get: { self[keyPath: path] }, set: {
            if self.listID == list { self[keyPath: path] = $0 }
        })
    }

    func episodeSelection(episodeIDs: [String], otherIDs: [String] = []) -> Binding<Set<String>> {
        episodeSelection(allowed: Set(episodeIDs).union(otherIDs))
    }

    func episodeSelection(allowed: Set<String>) -> Binding<Set<String>> {
        let selection = listBinding(\.selection)
        return Binding(get: { selection.wrappedValue }, set: { ids in
            let selected = ids.intersection(allowed)
            guard selection.wrappedValue != selected else { return }
            selection.wrappedValue = selected
            #if PODLIST_UI_TOUR
            if selection.wrappedValue == selected, selected.count == 1, let id = selected.first {
                TourResponseTiming.inspectorSelectionHandled(id)
            }
            #endif
        })
    }
}

extension SwiftUI.View {
    /// One native responder handler for every selectable custom List and Table.
    /// Passing physical rows separately preserves Section-header scroll offsets.
    func typeSelectingRows(_ rows: [TypeSelectionRow], physicalIDs: [String?]? = nil,
                           selection: Binding<Set<String>>, anchor: Binding<RowAnchor?>,
                           reselect: ((String) -> Void)? = nil,
                           activate: ((Set<String>) -> Void)? = nil,
                           menuAtRow: ((Int, IndexSet) -> EpisodeTableContextMenu.Presentation?)? = nil,
                           feedPullApp: ApplicationModel? = nil) -> some SwiftUI.View {
        background(MacRowScroll(ids: physicalIDs ?? rows.map { Optional($0.id) }, anchor: anchor,
            titles: rows, selection: selection, select: { selection.wrappedValue = [$0] },
            reselect: reselect, activate: activate, menuAtRow: menuAtRow, feedPullApp: feedPullApp))
    }

    func typeSelectingRows(_ rows: [TypeSelectionRow], physicalIDs: [String?]? = nil,
                           selection: Binding<String?>, anchor: Binding<RowAnchor?>,
                           activate: ((Set<String>) -> Void)? = nil) -> some SwiftUI.View {
        typeSelectingRows(rows, physicalIDs: physicalIDs, selection: Binding<Set<String>>(
            get: { selection.wrappedValue.map { [$0] } ?? [] },
            set: { selection.wrappedValue = $0.first }), anchor: anchor, activate: activate)
    }

}
#endif
