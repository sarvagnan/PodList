#if os(macOS)
import AppKit
import SwiftUI

/// Both sources publish reference-identity snapshots. Selection and scroll use
/// the lookup index already built alongside each projection.
protocol NativeEpisodeRows: AnyObject {
    var ids: [String] { get }
    var keyboardRows: [TypeSelectionRow] { get }
    var physicalIDs: [String?] { get }
    var rowIndices: [String: Int] { get }
    func episode(at index: Int) -> any NativeEpisodeRow
    func podcastName(at index: Int) -> String
}

protocol NativeEpisodeRow {
    var id: String { get }
    var actionID: String { get }
    var title: String { get }
    var tablePublished: Int64? { get }
    var durationText: String { get }
    var badge: EpisodeBadge { get }
    var ordinal: Int? { get }
    var isCursor: Bool { get }
}

extension EpisodeRow: NativeEpisodeRow {
    var actionID: String { id }
    var tablePublished: Int64? { episode == nil ? nil : published }
}

extension PodcastPageEpisode: NativeEpisodeRow {
    var actionID: String { guid }
    var tablePublished: Int64? { published }
    var durationText: String { duration.map(Presentation.time) ?? "—" }
    var ordinal: Int? { nil }
    var isCursor: Bool { false }
}

extension EpisodeListProjection: NativeEpisodeRows {
    var rowIndices: [String: Int] { index }
    func episode(at index: Int) -> any NativeEpisodeRow { rows[index] }
    func podcastName(at index: Int) -> String { rows[index].podcast }
}

extension PodcastPageRows: NativeEpisodeRows {
    var rowIndices: [String: Int] { indices }
    func episode(at index: Int) -> any NativeEpisodeRow { episodes[index] }
    func podcastName(at index: Int) -> String { podcastTitle }
}

enum NativeEpisodeColumn: String, CaseIterable {
    case episode = "Episode", published = "Published", length = "Length", state = "State"

    var identifier: NSUserInterfaceItemIdentifier { .init(rawValue) }

    static func visible(in layout: EpisodeTableLayout) -> [Self] {
        switch (layout.showsDateOrPosition, layout.showsLength, layout.showsState) {
        case (_, _, true): allCases
        case (_, true, _): [.episode, .published, .length]
        case (true, _, _): [.episode, .published]
        default: [.episode]
        }
    }

    func limits(in layout: EpisodeTableLayout, podcast: Bool) -> EpisodeTableLayout.ColumnWidth {
        switch self {
        case .episode: podcast ? layout.podcastTitle : layout.libraryTitle
        case .published: podcast ? EpisodeTableLayout.published : layout.libraryPublished
        case .length: podcast ? EpisodeTableLayout.length : layout.libraryLength
        case .state: podcast ? EpisodeTableLayout.podcastState : layout.libraryState
        }
    }
}

struct NativeEpisodeTable: NSViewRepresentable {
    enum RowAction { case add, play }

    let rows: any NativeEpisodeRows
    let layout: EpisodeTableLayout
    var podcast = false
    @Binding var selection: Set<String>
    @Binding var anchor: RowAnchor?
    let activate: (Set<String>) -> Void
    let contextMenu: (Set<String>) -> EpisodeTableContextMenu.Presentation?
    let copy: (Set<String>) -> [SelectionCopyContent]
    let drag: (Int) -> EpisodeTransfer
    let rowAction: (Int, RowAction) -> Void
    var showsRowActions = true
    var disabledRowIDs: Set<String> = []
    var isDownloaded: ((String) -> Bool)?
    var interacted: (() -> Void)?
    @Environment(\.libraryPlaybackBarInset) private var playbackInset
    @Environment(\.accessibilityShowButtonShapes) private var showButtonShapes

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NativeEpisodeScrollView {
        let scroll = NativeEpisodeScrollView(podcast: podcast)
        context.coordinator.attach(to: scroll)
        return scroll
    }

    func updateNSView(_ scroll: NativeEpisodeScrollView, context: Context) {
        context.coordinator.apply(self, to: scroll)
    }

    static func dismantleNSView(_ scroll: NativeEpisodeScrollView, coordinator: Coordinator) {
        coordinator.scrolling.stopObserving()
        scroll.table.coordinator = nil
    }

    @MainActor final class Coordinator: NSObject, NSTableViewDataSource, NSTableViewDelegate {
        fileprivate let scrolling = MacRowScroll.Probe(frame: .zero)
        private var configuration: NativeEpisodeTable?
        private var appliedSelection: Set<String> = []
        private var applyingSelection = false
        private var appliedWidth: CGFloat?
        private var applyingColumns = false
        private var userWidths: [NativeEpisodeColumn: CGFloat] = [:]
        private let dates = NSCache<NSNumber, NSString>()
        private var dateStyle: Date.FormatStyle?

        func attach(to scroll: NativeEpisodeScrollView) {
            let table = scroll.table
            table.coordinator = self
            table.dataSource = self
            table.delegate = self
            table.target = self
            table.doubleAction = #selector(activateClickedRow(_:))
            // Recognize the secondary click on release so AppKit never tracks
            // that click's mouse-up against the just-opened menu.
            let secondaryClick = NSClickGestureRecognizer(target: self, action: #selector(showContextMenu(_:)))
            secondaryClick.buttonMask = 0x2
            secondaryClick.delaysSecondaryMouseButtonEvents = true
            table.addGestureRecognizer(secondaryClick)
            scrolling.directTable = table
            scrolling.directIndex = { [weak self] id in self?.configuration?.rows.rowIndices[id] }
        }

        /// Row identity is the only input that can trigger a full reload.
        @discardableResult
        func apply(_ next: NativeEpisodeTable, to scroll: NativeEpisodeScrollView) -> Bool {
            let previous = configuration
            let reload = previous?.rows !== next.rows
            let table = scroll.table
            configuration = next
            applyingSelection = true
            scrolling.updatingRows = true
            defer {
                applyingSelection = false
                scrolling.updatingRows = false
            }
            scrolling.anchor = next.anchor
            scrolling.changed = { next.anchor = $0 }
            scrolling.selection = next.$selection
            scrolling.select = { next.selection = [$0] }
            scrolling.reselect = scrolling.select
            scrolling.activate = next.activate
            if reload {
                scrolling.ids = next.rows.physicalIDs
                scrolling.titles = next.rows.keyboardRows
                scrolling.typing = RowTypeSelection()
                table.reloadData()
            }
            updateColumns(in: table, layout: next.layout, podcast: next.podcast)
            if reload || next.selection != appliedSelection {
                appliedSelection = next.selection
                let indices = indexes(for: appliedSelection, in: next.rows)
                if indices != table.selectedRowIndexes {
                    table.selectRowIndexes(indices, byExtendingSelection: false)
                }
            }
            if !reload, previous?.showsRowActions != next.showsRowActions || previous?.disabledRowIDs != next.disabledRowIDs
                || previous?.showButtonShapes != next.showButtonShapes {
                table.enumerateAvailableRowViews { row, index in
                    guard let cell = row.view(atColumn: 0) as? NativeEpisodeTitleCell else { return }
                    self.updateActions(in: cell, row: index, using: next)
                }
            }
            let inset = NSEdgeInsets(top: 0, left: 0, bottom: next.playbackInset ?? 0, right: 0)
            if scroll.contentInsets.bottom != inset.bottom { scroll.contentInsets = inset }
            scrolling.scheduleUpdate()
            return reload
        }

        private func indexes(for selection: Set<String>, in rows: any NativeEpisodeRows) -> IndexSet {
            if rows.rowIndices.count != rows.ids.count {
                return IndexSet(rows.ids.indices.filter { selection.contains(rows.ids[$0]) })
            }
            return IndexSet(selection.compactMap { rows.rowIndices[$0] })
        }

        private func updateColumns(in table: NativeEpisodeNSTableView, layout: EpisodeTableLayout, podcast: Bool) {
            guard appliedWidth != layout.width else { return }
            appliedWidth = layout.width
            applyingColumns = true
            defer { applyingColumns = false }
            let visible = NativeEpisodeColumn.visible(in: layout)
            for (kind, column) in zip(NativeEpisodeColumn.allCases, table.tableColumns) {
                column.isHidden = !visible.contains(kind)
                let limits = kind.limits(in: layout, podcast: podcast)
                // Relax old bounds before resizing. Tightening either bound
                // first can silently clamp the width and skip AppKit's resize.
                if limits.minimum < column.minWidth { column.minWidth = limits.minimum }
                if limits.maximum > column.maxWidth { column.maxWidth = limits.maximum }
                column.width = min(max(userWidths[kind] ?? limits.ideal, limits.minimum), limits.maximum)
                column.minWidth = limits.minimum
                column.maxWidth = limits.maximum
            }
            fitPodcastColumns(in: table)
            // Existing title cells need the compact playback mark immediately
            // when State disappears, independently of any row reload.
            table.enumerateAvailableRowViews { row, _ in
                (row.view(atColumn: 0) as? NativeEpisodeTitleCell)?.showsPlaybackMark = !layout.showsState
            }
        }

        private func fitPodcastColumns(in table: NSTableView) {
            guard let configuration, configuration.podcast, let title = table.tableColumns.first else { return }
            let metadata = table.tableColumns.dropFirst().filter { !$0.isHidden }
            let chrome = configuration.layout.tableChrome
            var spare = max(0, configuration.layout.width - chrome - title.minWidth - metadata.reduce(0) { $0 + $1.minWidth })
            for column in metadata {
                let extra = min(spare, column.width - column.minWidth)
                column.width = column.minWidth + extra
                spare -= extra
            }
            let available = configuration.layout.width - metadata.reduce(chrome) { $0 + $1.width }
            let desired = userWidths[.episode] ?? available
            title.width = max(title.minWidth, min(desired, available))
        }

        func tableViewColumnDidResize(_ notification: Notification) {
            guard !applyingColumns, let table = notification.object as? NSTableView,
                  let column = notification.userInfo?["NSTableColumn"] as? NSTableColumn,
                  let kind = NativeEpisodeColumn(rawValue: column.identifier.rawValue) else { return }
            userWidths[kind] = column.width
            applyingColumns = true
            fitPodcastColumns(in: table)
            applyingColumns = false
        }

        func numberOfRows(in tableView: NSTableView) -> Int { configuration?.rows.ids.count ?? 0 }

        func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
            let reuseID = NSUserInterfaceItemIdentifier("EpisodeRow")
            let view = tableView.makeView(withIdentifier: reuseID, owner: self) as? NativeEpisodeRowView ?? NativeEpisodeRowView()
            view.identifier = reuseID
            return view
        }

        func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
            guard let configuration, let tableColumn,
                  let kind = NativeEpisodeColumn(rawValue: tableColumn.identifier.rawValue),
                  configuration.rows.ids.indices.contains(row) else { return nil }
            let episode = configuration.rows.episode(at: row)
            let cell = tableView.makeView(withIdentifier: kind.identifier, owner: self) as? NativeEpisodeCell
                ?? (kind == .episode ? NativeEpisodeTitleCell()
                    : NativeEpisodeCell(column: kind, wraps: configuration.podcast && kind == .state))
            if let title = cell as? NativeEpisodeTitleCell {
                title.present(episode, podcast: configuration.rows.podcastName(at: row),
                              podcastPage: configuration.podcast, showsPlaybackMark: !configuration.layout.showsState,
                              isDownloaded: configuration.isDownloaded)
                title.rowSelected = tableView.selectedRowIndexes.contains(row)
                updateActions(in: title, row: row, using: configuration)
                title.perform = { [weak self, weak cell, weak tableView] action in
                    guard let self, let cell, let tableView, let latest = self.configuration else { return }
                    let row = tableView.row(for: cell)
                    guard latest.rows.ids.indices.contains(row) else { return }
                    latest.rowAction(row, action)
                }
            } else {
                switch kind {
                case .published: cell.present(published(episode.tablePublished))
                case .length: cell.present(episode.durationText)
                case .state: cell.observeBadge(episode.badge)
                case .episode: break
                }
            }
            return cell
        }

        private func updateActions(in cell: NativeEpisodeTitleCell, row: Int, using configuration: NativeEpisodeTable) {
            guard configuration.rows.ids.indices.contains(row) else { return }
            cell.setActions(visible: configuration.showsRowActions,
                            enabled: !configuration.disabledRowIDs.contains(configuration.rows.episode(at: row).actionID),
                            showBorders: configuration.showButtonShapes)
        }

        private func published(_ timestamp: Int64?) -> String {
            guard let timestamp else { return "—" }
            var style = Date.FormatStyle.dateTime.day().month(.abbreviated).year().locale(.current)
            style.timeZone = .current
            if dateStyle != style {
                dateStyle = style
                dates.removeAllObjects()
                dates.countLimit = 512
            }
            let key = NSNumber(value: timestamp)
            if let cached = dates.object(forKey: key) { return cached as String }
            let text = Date(timeIntervalSince1970: Double(timestamp) / 1000).formatted(style)
            dates.setObject(text as NSString, forKey: key)
            return text
        }

        func tableViewSelectionDidChange(_ notification: Notification) {
            guard !applyingSelection, let table = notification.object as? NSTableView, let configuration else { return }
            let selection = selectedIDs(in: table)
            appliedSelection = selection
            configuration.selection = selection
        }

        private func selectedIDs(in table: NSTableView) -> Set<String> {
            guard let rows = configuration?.rows.ids else { return [] }
            return Set(table.selectedRowIndexes.lazy.filter { rows.indices.contains($0) }.map { rows[$0] })
        }

        @objc private func activateClickedRow(_ table: NSTableView) {
            guard let configuration, configuration.rows.ids.indices.contains(table.clickedRow) else { return }
            configuration.activate(selectedIDs(in: table))
        }

        @objc private func showContextMenu(_ gesture: NSClickGestureRecognizer) {
            guard let table = gesture.view as? NSTableView else { return }
            let point = gesture.location(in: table)
            menu(in: table, at: point)?.popUp(positioning: nil, at: point, in: table)
        }

        func menu(in table: NSTableView, at point: NSPoint) -> NSMenu? {
            guard let configuration else { return nil }
            let index = table.row(at: point)
            guard configuration.rows.ids.indices.contains(index) else { return nil }
            let ids = table.selectedRowIndexes.contains(index) ? selectedIDs(in: table) : [configuration.rows.ids[index]]
            return configuration.contextMenu(ids)?.nativeMenu(anchor: table.rowView(atRow: index, makeIfNecessary: false) ?? table)
        }

        func canCopy(in table: NSTableView) -> Bool { !table.selectedRowIndexes.isEmpty }
        func copy(in table: NSTableView) {
            guard let items = configuration?.copy(selectedIDs(in: table)), !items.isEmpty else { return }
            let pasteboard = NSPasteboard.general
            pasteboard.clearContents()
            pasteboard.writeObjects(items.map { $0.pasteboardItem() })
        }

        func interacted() { configuration?.interacted?() }

        func tableView(_ tableView: NSTableView, pasteboardWriterForRow row: Int) -> (any NSPasteboardWriting)? {
            guard let configuration, configuration.rows.ids.indices.contains(row) else { return nil }
            return configuration.drag(row).pasteboardItem()
        }

        func tableView(_ tableView: NSTableView, draggingSession session: NSDraggingSession,
                       willBeginAt screenPoint: NSPoint, forRowIndexes rowIndexes: IndexSet) {
            configuration?.interacted?()
        }
    }
}

final class NativeEpisodeScrollView: NSScrollView {
    let table = NativeEpisodeNSTableView()

    init(podcast: Bool) {
        super.init(frame: .zero)
        drawsBackground = false
        hasVerticalScroller = !podcast
        hasHorizontalScroller = false
        autohidesScrollers = true
        automaticallyAdjustsContentInsets = false
        table.setAccessibilityLabel(podcast ? "Podcast Episodes, resizable columns" : "Episodes, resizable columns")
        documentView = table
    }

    required init?(coder: NSCoder) { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window == nil { table.coordinator?.scrolling.stopObserving() }
        else { table.coordinator?.scrolling.scheduleUpdate() }
    }

    override func layout() {
        super.layout()
        table.coordinator?.scrolling.scheduleUpdate()
    }
}

final class NativeEpisodeNSTableView: NSTableView {
    weak var coordinator: NativeEpisodeTable.Coordinator?

    init() {
        super.init(frame: .zero)
        style = .inset
        rowSizeStyle = .custom
        rowHeight = 43
        intercellSpacing = NSSize(width: 17, height: 0)
        usesAutomaticRowHeights = false
        autoresizingMask = [.width]
        columnAutoresizingStyle = .noColumnAutoresizing
        allowsMultipleSelection = true
        allowsColumnReordering = false
        allowsColumnResizing = true
        allowsTypeSelect = false // MacRowScroll handles the Episode-specific matching rules.
        usesAlternatingRowBackgroundColors = false
        setDraggingSourceOperationMask(.copy, forLocal: true)
        setDraggingSourceOperationMask(.copy, forLocal: false)
        for kind in NativeEpisodeColumn.allCases {
            let column = NSTableColumn(identifier: kind.identifier)
            column.title = kind.rawValue
            column.resizingMask = .userResizingMask
            addTableColumn(column)
        }
    }

    required init?(coder: NSCoder) { nil }

    override func menu(for event: NSEvent) -> NSMenu? {
        coordinator?.menu(in: self, at: convert(event.locationInWindow, from: nil))
    }

    override func mouseDown(with event: NSEvent) {
        coordinator?.interacted()
        super.mouseDown(with: event)
    }

    @objc func copy(_ sender: Any?) { coordinator?.copy(in: self) }

    override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
        if item.action == #selector(copy(_:)) { return coordinator?.canCopy(in: self) == true }
        return super.validateUserInterfaceItem(item)
    }
}
#endif
