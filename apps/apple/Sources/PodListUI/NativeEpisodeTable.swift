#if os(macOS)
import AppKit
import PodListData
import PodListDomain
import SwiftUI
import UniformTypeIdentifiers

/// Both sources publish reference-identity snapshots. Selection and scroll use
/// the lookup index already built alongside each projection.
@MainActor protocol NativeEpisodeRows: AnyObject {
    var count: Int { get }
    func id(at index: Int) -> String?
    func index(of id: String) -> Int?
    func indexes(for selection: Set<String>) -> IndexSet
    func episode(at index: Int) -> any NativeEpisodeRow
    func podcastName(at index: Int) -> String
}

protocol ProjectedEpisodeRows: NativeEpisodeRows {
    var ids: [String] { get }
    var keyboardRows: [TypeSelectionRow] { get }
    var physicalIDs: [String?] { get }
    var rowIndices: [String: Int] { get }
}

extension ProjectedEpisodeRows {
    var count: Int { ids.count }
    func id(at index: Int) -> String? { ids[index] }
    func index(of id: String) -> Int? { rowIndices[id] }
    func indexes(for selection: Set<String>) -> IndexSet {
        if rowIndices.count != ids.count {
            return IndexSet(ids.indices.filter { selection.contains(ids[$0]) })
        }
        return IndexSet(selection.compactMap(index(of:)))
    }
}

protocol NativeEpisodeRow {
    var id: String { get }
    var actionID: String { get }
    var title: String { get }
    var tablePublished: Int64? { get }
    var durationText: String { get }
    var positionText: String { get }
    var badge: EpisodeBadge { get }
    var ordinal: Int? { get }
    var isCursor: Bool { get }
    var artworkURL: URL? { get }
}

extension NativeEpisodeRow {
    var positionText: String { "—" }
    var artworkURL: URL? { nil }
}

extension EpisodeRow: NativeEpisodeRow {
    var actionID: String { id }
    var tablePublished: Int64? { episode == nil ? nil : published }
}

extension PodcastPageEpisode: NativeEpisodeRow {
    var actionID: String { guid }
    var tablePublished: Int64? { published }
    var ordinal: Int? { nil }
    var isCursor: Bool { false }
}

extension PodcastPageRows: ProjectedEpisodeRows {
    var rowIndices: [String: Int] { indices }
    func episode(at index: Int) -> any NativeEpisodeRow { episodes[index] }
    func podcastName(at index: Int) -> String { podcastTitle }
}

extension PlaylistTimelineProjection: ProjectedEpisodeRows {
    var rowIndices: [String: Int] { index }
    func episode(at index: Int) -> any NativeEpisodeRow { TimelineEpisodeRow(event: rows[index]) }
    func podcastName(at index: Int) -> String { rows[index].eventText }
}

private struct TimelineEpisodeRow: NativeEpisodeRow {
    let event: PlaylistTimelineRow
    var id: String { event.tag }
    var actionID: String { id }
    var title: String { event.title }
    var tablePublished: Int64? { event.event.at }
    var durationText: String { "—" }
    var badge: EpisodeBadge { EpisodeBadge() }
    var ordinal: Int? { nil }
    var isCursor: Bool { false }
}

enum NativeEpisodeColumn: String, CaseIterable {
    case episode = "Episode", published = "Published", length = "Length", state = "State"

    var identifier: NSUserInterfaceItemIdentifier { .init(rawValue) }

    func cellIdentifier(wraps: Bool) -> NSUserInterfaceItemIdentifier {
        wraps ? .init("Wrapped \(rawValue)") : identifier
    }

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
    var playlist = false
    var playlistPlay = PlaylistPlay.keep
    var history = false
    var timeline = false
    @Binding var selection: Set<String>
    @Binding var anchor: RowAnchor?
    let activate: (Set<String>) -> Void
    let contextMenu: (Set<String>) -> EpisodeTableContextMenu.Presentation?
    var swipe: ((String, EpisodeSwipeAction) -> EpisodeSwipeCommand?)?
    var copy: (Set<String>) -> [SelectionCopyContent] = { _ in [] }
    var drag: ((Int) -> EpisodeTransfer)?
    let rowAction: (Int, RowAction) -> Void
    var showsRowActions = true
    var disabledRowIDs: Set<String> = []
    var isDownloaded: ((String) -> Bool)?
    var interacted: (() -> Void)?
    var copyStoredRows: (([String]) -> Void)?
    var dragStoredRow: ((StoredEpisodeDrag) -> (any NSPasteboardWriting)?)?
    var activateStoredRows: (([String]) -> Void)?
    var removeStoredRows: (([String]) -> Void)?
    var dropStoredRows: (([EpisodeTransfer], Int, Bool) -> Bool)?
    var accessibilityLabel: String?
    var dropSlotView: ((EpisodeDropSlot) -> AnyView)?
    var dropSlotMenu: ((EpisodeDropSlot) -> EpisodeTableContextMenu.Presentation?)?
    var deleteCommand: (() -> Void)?
    var feedPullApp: ApplicationModel?
    var sort: Binding<ViewSort>?

    @Environment(\.libraryPlaybackBarInset) private var playbackInset
    @Environment(\.accessibilityShowButtonShapes) private var showButtonShapes
    @Environment(\.episodeSwipeSettings) private var episodeSwipes
    @Environment(\.episodeNavigationActions) private var episodeNavigationActions

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NativeEpisodeScrollView {
        let scroll = NativeEpisodeScrollView(podcast: podcast)
        context.coordinator.attach(to: scroll)
        return scroll
    }

    func updateNSView(_ scroll: NativeEpisodeScrollView, context: Context) {
        context.coordinator.apply(self, to: scroll, swipes: episodeSwipes)
    }

    static func dismantleNSView(_ scroll: NativeEpisodeScrollView, coordinator: Coordinator) {
        coordinator.detach()
        scroll.table.coordinator = nil
    }

    @MainActor final class Coordinator: NSObject, NSTableViewDataSource, NSTableViewDelegate {
        fileprivate let scrolling = MacRowScroll.Probe(frame: .zero)
        private var configuration: NativeEpisodeTable?
        private var indicatedSort: ViewSort?
        private var swipeSettings = EpisodeSwipeSettings()
        private var appliedSelection: Set<String> = []
        private var applyingSelection = false
        private var applyingColumns = false
        private var userWidths: [NativeEpisodeColumn: CGFloat] = [:]
        private var appliedAccessibilityLabel: String?
        private var appliedSupportsDrop: Bool?
        private var cachedRowIndex = -1
        private var cachedRowEpisode: (any NativeEpisodeRow)?
        private var storeObservation: UUID?
        private var typeQueue: Task<Void, Never>?
        #if DEBUG
        var beforeSelectionCommandRead: (() async -> Void)?
        var selectionCommandStarted: ((Task<Void, Never>) -> Void)?
        #endif
        private var typeGeneration: UInt64?

        func attach(to scroll: NativeEpisodeScrollView) {
            let table = scroll.table
            table.coordinator = self
            table.dataSource = self
            table.delegate = self
            table.target = self
            table.doubleAction = #selector(activateClickedRow(_:))
            scrolling.directTable = table
            scrolling.directIndex = { [weak self] id in self?.configuration?.rows.index(of: id) }
        }

        func detach() {
            scrolling.stopObserving()
            typeQueue?.cancel()
            if let storeObservation, let rows = configuration?.rows as? StoreEpisodeRows {
                rows.stopObserving(storeObservation)
            }
        }

        /// Row identity is the only input that can trigger a full reload.
        @discardableResult
        func apply(_ next: NativeEpisodeTable, to scroll: NativeEpisodeScrollView,
                   swipes: EpisodeSwipeSettings = .init()) -> Bool {
            let previous = configuration
            let reload = previous?.rows !== next.rows
            let table = scroll.table
            if swipes != swipeSettings, table.rowActionsVisible { table.rowActionsVisible = false }
            swipeSettings = swipes
            configuration = next
            let order = next.sort?.wrappedValue
            if indicatedSort != order {
                updateSortIndicator(order, in: table)
                indicatedSort = order
            }
            scrolling.feedPullApp = next.feedPullApp
            if previous?.playlist != next.playlist || previous?.history != next.history || previous?.timeline != next.timeline {
                table.tableColumns[0].title = next.playlist ? "Entry" : "Episode"
                table.tableColumns[1].title = next.playlist ? "Position" : next.history ? "Finished" : next.timeline ? "Date" : "Published"
                table.allowsMultipleSelection = !next.timeline
            }
            let defaultLabel = next.podcast ? "Podcast Episodes, resizable columns" : "Episodes, resizable columns"
            let label = next.accessibilityLabel ?? defaultLabel
            if appliedAccessibilityLabel != label {
                appliedAccessibilityLabel = label
                table.setAccessibilityLabel(label)
            }
            let supportsDrop = next.dropStoredRows != nil
            if appliedSupportsDrop != supportsDrop {
                appliedSupportsDrop = supportsDrop
                if supportsDrop {
                    table.registerForDraggedTypes([.init(UTType.podListEpisode.identifier)])
                    table.setDraggingSourceOperationMask([.move, .copy], forLocal: true)
                } else {
                    table.unregisterDraggedTypes()
                    table.setDraggingSourceOperationMask(.copy, forLocal: true)
                }
            }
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
                cachedRowIndex = -1
                cachedRowEpisode = nil
                if let storeObservation, let rows = previous?.rows as? StoreEpisodeRows {
                    rows.stopObserving(storeObservation)
                }
                scrolling.ids = (next.rows as? any ProjectedEpisodeRows)?.physicalIDs ?? []
                scrolling.titles = (next.rows as? any ProjectedEpisodeRows)?.keyboardRows ?? []
                scrolling.typing = RowTypeSelection()
                observeStoredRows(next.rows as? StoreEpisodeRows, in: table)
            }
            if previous?.layout.width != next.layout.width || previous?.podcast != next.podcast ||
                previous?.playlist != next.playlist || previous?.timeline != next.timeline {
                updateColumns(in: table, layout: next.layout, podcast: next.podcast, playlist: next.playlist, timeline: next.timeline)
            }
            // Create cells only after the destination's visible columns are known.
            if reload {
                table.reloadData()
            } else if previous?.layout.showsState != next.layout.showsState {
                table.enumerateAvailableRowViews { row, _ in
                    (row.view(atColumn: 0) as? NativeEpisodeTitleCell)?.showsPlaybackMark = !next.layout.showsState
                }
            }
            let selectionChanged = reload || next.selection != appliedSelection
            if selectionChanged {
                appliedSelection = next.selection
                let indices = (next.rows as? StoreEpisodeRows)?.selectedIndexes ?? next.rows.indexes(for: appliedSelection)
                if indices != table.selectedRowIndexes {
                    table.selectRowIndexes(indices, byExtendingSelection: false)
                }
            }
            if selectionChanged, let rows = next.rows as? StoreEpisodeRows {
                // Selection and SQL results publish outside representable updates.
                Task { [weak self, weak rows] in
                    guard let self, let rows, let latest = configuration, latest.rows === rows else { return }
                    rows.syncSelection(latest.selection)
                }
            }
            if !reload, previous?.showsRowActions != next.showsRowActions || previous?.disabledRowIDs != next.disabledRowIDs
                || previous?.showButtonShapes != next.showButtonShapes {
                table.enumerateAvailableRowViews { row, index in
                    guard let cell = row.view(atColumn: 0) as? NativeEpisodeTitleCell else { return }
                    self.updateActions(in: cell, row: index, using: next)
                }
            }
            if !reload, previous?.playlistPlay != next.playlistPlay {
                table.enumerateAvailableRowViews { row, _ in
                    (row.view(atColumn: 0) as? NativeEpisodeTitleCell)?.playlistPlay = next.playlistPlay
                }
            }
            let inset = NSEdgeInsets(top: 0, left: 0, bottom: next.playbackInset ?? 0, right: 0)
            if scroll.contentInsets.bottom != inset.bottom { scroll.contentInsets = inset }
            scrolling.scheduleUpdate()
            return reload
        }

        private func observeStoredRows(_ rows: StoreEpisodeRows?, in table: NativeEpisodeNSTableView) {
            scrolling.allowAnchor = rows.map { rows in { [weak rows] in rows?.canRestoreReadingAnchor == true } }
            scrolling.directCount = rows.map { rows in { [weak rows] in rows?.count ?? 0 } }
            scrolling.directID = rows.map { rows in { [weak rows] index in rows?.anchorID(at: index) } }
            scrolling.visibleRowsChanged = rows.map { rows in { [weak rows] range in rows?.loadRows(range) } }
            scrolling.activateNativeSelection = rows.map { _ in
                { [weak self, weak table] in
                    guard let self, let table, canCopy(in: table) else { return false }
                    activateSelection(in: table)
                    return true
                }
            }
            scrolling.typeSelect = rows.map { rows in
                { [weak self, weak rows, weak table] text, time in
                    guard let self, let rows, let table else { return }
                    self.typeSelect(text, at: time, rows: rows, table: table)
                }
            }
            storeObservation = rows?.observe { [weak self, weak rows, weak table] update in
                guard let self, let rows, let table, configuration?.rows === rows else { return }
                apply(update, in: table)
            }
        }

        private func apply(_ update: StoreEpisodeRows.Update, in table: NativeEpisodeNSTableView) {
            guard let configuration else { return }
            applyingSelection = true
            scrolling.updatingRows = true
            defer {
                applyingSelection = false
                scrolling.updatingRows = false
                scrolling.scheduleUpdate()
            }
            switch update {
            case .order(let change):
                cachedRowIndex = -1
                cachedRowEpisode = nil
                scrolling.anchor = configuration.anchor
                if let change {
                    if !change.removed.isEmpty || !change.inserted.isEmpty {
                        table.beginUpdates()
                        if !change.removed.isEmpty { table.removeRows(at: change.removed, withAnimation: []) }
                        if !change.inserted.isEmpty { table.insertRows(at: change.inserted, withAnimation: []) }
                        table.endUpdates()
                        scrolling.restoreAfterReload()
                    }
                } else {
                    table.reloadData()
                    scrolling.restoreAfterReload()
                }
            case .cells(let rows):
                cachedRowIndex = -1
                cachedRowEpisode = nil
                if !rows.isEmpty {
                    table.reloadData(forRowIndexes: rows, columnIndexes: IndexSet(table.tableColumns.indices))
                }
                return
            case .selection:
                break
            }
            appliedSelection = configuration.selection
            let selected = (configuration.rows as? StoreEpisodeRows)?.selectedIndexes
                ?? configuration.rows.indexes(for: appliedSelection)
            if table.selectedRowIndexes != selected { table.selectRowIndexes(selected, byExtendingSelection: false) }
        }

        private func typeSelect(_ text: String, at time: TimeInterval, rows: StoreEpisodeRows, table: NativeEpisodeNSTableView) {
            if typeGeneration != rows.generation {
                typeQueue?.cancel()
                scrolling.typing = RowTypeSelection()
                typeGeneration = rows.generation
            }
            let previous = typeQueue
            let generation = rows.generation
            typeQueue = Task { [weak self, weak rows, weak table] in
                await previous?.value
                guard let self, let rows, let table, !Task.isCancelled, rows.generation == generation,
                      configuration?.rows === rows else { return }
                let input = scrolling.typing.input(text, at: time)
                let selected = table.selectedRowIndexes
                let match = await rows.revealTitle(input.prefix, fallback: text, cycling: input.cycling,
                                                   selectedIndex: selected.count == 1 ? selected.first : nil)
                guard !Task.isCancelled, configuration?.rows === rows, rows.generation == generation else { return }
                if match == nil || match?.usedFallback == true { scrolling.typing.useFallback(text) }
                guard let match else { return }
                table.selectRowIndexes(IndexSet(integer: match.position), byExtendingSelection: false)
                table.scrollRowToVisible(match.position)
            }
        }

        private func updateColumns(in table: NativeEpisodeNSTableView, layout: EpisodeTableLayout, podcast: Bool, playlist: Bool, timeline: Bool) {
            applyingColumns = true
            defer { applyingColumns = false }
            let visible: [NativeEpisodeColumn] = timeline ? [.episode, .published] : NativeEpisodeColumn.visible(in: layout)
            let lastVisible = visible.last
            for (kind, column) in zip(NativeEpisodeColumn.allCases, table.tableColumns) {
                // Setting a column's visibility can resize its neighbours in AppKit.
                let hidden = !visible.contains(kind)
                if column.isHidden != hidden { column.isHidden = hidden }
                // Only dividers between visible columns are user-resizable; the trailing edge of
                // the rightmost column has no neighbor in a non-horizontally-scrolling table.
                let desiredMask: NSTableColumn.ResizingOptions = (hidden || kind == lastVisible)
                    ? .autoresizingMask
                    : [.userResizingMask, .autoresizingMask]
                if column.resizingMask != desiredMask { column.resizingMask = desiredMask }
                let limits = if timeline {
                    switch kind {
                    case .episode: EpisodeTableLayout.ColumnWidth(
                        minimum: EpisodeTableLayout.minimumTitleWidth,
                        ideal: max(EpisodeTableLayout.minimumTitleWidth, layout.width - 210),
                        maximum: max(EpisodeTableLayout.minimumTitleWidth, layout.width - 120))
                    // Leave room for both the date and the day period (AM/PM).
                    default: EpisodeTableLayout.ColumnWidth(minimum: 100, ideal: 180, maximum: 240)
                    }
                } else if playlist {
                    switch kind {
                    case .episode: layout.playlistTitle
                    case .published: EpisodeTableLayout.position
                    case .length: layout.libraryLength
                    case .state: layout.libraryState
                    }
                } else { kind.limits(in: layout, podcast: podcast) }
                // Relax old bounds before resizing. Tightening either bound
                // first can silently clamp the width and skip AppKit's resize.
                if limits.minimum < column.minWidth { column.minWidth = limits.minimum }
                if limits.maximum > column.maxWidth { column.maxWidth = limits.maximum }
                let width = min(max(userWidths[kind] ?? limits.ideal, limits.minimum), limits.maximum)
                if column.width != width { column.width = width }
                if column.minWidth != limits.minimum { column.minWidth = limits.minimum }
                if column.maxWidth != limits.maximum { column.maxWidth = limits.maximum }
            }
            fitColumns(in: table, preserving: nil)
        }

        /// Keeps all visible columns fitted cleanly within the viewport width without clipping off-screen.
        /// When a user drags a column divider, preserves the dragged column's width and smoothly absorbs
        /// the delta in neighboring columns (prioritizing the flexible Episode column when a metadata column is dragged).
        private func fitColumns(in table: NSTableView, preserving resized: NativeEpisodeColumn?) {
            guard let configuration, let title = table.tableColumns.first else { return }
            let visibleColumns = table.tableColumns.filter { !$0.isHidden }
            guard !visibleColumns.isEmpty else { return }
            let availableTotal = max(0, configuration.layout.width - configuration.layout.tableChrome)
            let currentTotal = visibleColumns.reduce(CGFloat(0)) { $0 + $1.width }
            var delta = availableTotal - currentTotal
            guard abs(delta) > 0.5 else { return }

            let absorbers: [NSTableColumn]
            if let resized,
               let resizedIndex = visibleColumns.firstIndex(where: { $0.identifier == resized.identifier }) {
                if resized == .episode {
                    // Resizing Episode trades space primarily with columns to its right.
                    absorbers = Array(visibleColumns.dropFirst(resizedIndex + 1))
                } else {
                    // Resizing a metadata column trades space with the column immediately to its right
                    // first, then falls back to Episode so dragging feels direct and predictable.
                    let trailing = Array(visibleColumns.dropFirst(resizedIndex + 1))
                    let leading = Array(visibleColumns.prefix(resizedIndex).reversed())
                    absorbers = trailing + leading
                }
            } else {
                // Viewport resize: let Episode absorb space first, then trim metadata columns if cramped.
                absorbers = [title] + Array(visibleColumns.dropFirst().reversed())
            }

            for column in absorbers where abs(delta) > 0.5 {
                let target = min(max(column.width + delta, column.minWidth), column.maxWidth)
                let applied = target - column.width
                if abs(applied) > 0.5 {
                    column.width = target
                    delta -= applied
                }
            }
            // If every other column hit its min/max bound, clamp the resized column back inside viewport.
            if abs(delta) > 0.5, let resized,
               let resizedColumn = visibleColumns.first(where: { $0.identifier == resized.identifier }) {
                let target = min(max(resizedColumn.width + delta, resizedColumn.minWidth), resizedColumn.maxWidth)
                if abs(target - resizedColumn.width) > 0.5 {
                    resizedColumn.width = target
                    userWidths[resized] = target
                }
            }
        }

        func tableViewColumnDidResize(_ notification: Notification) {
            guard !applyingColumns, let table = notification.object as? NSTableView,
                  let column = notification.userInfo?["NSTableColumn"] as? NSTableColumn,
                  let kind = NativeEpisodeColumn(rawValue: column.identifier.rawValue) else { return }
            userWidths[kind] = column.width
            applyingColumns = true
            fitColumns(in: table, preserving: kind)
            applyingColumns = false
        }

        private func updateSortIndicator(_ order: ViewSort?, in table: NSTableView) {
            let published = NativeEpisodeColumn.published.rawValue
            let length = NativeEpisodeColumn.length.rawValue
            let date = table.tableColumn(withIdentifier: NativeEpisodeColumn.published.identifier)
            let duration = table.tableColumn(withIdentifier: NativeEpisodeColumn.length.identifier)
            date?.sortDescriptorPrototype = order == nil ? nil : NSSortDescriptor(key: published, ascending: false)
            duration?.sortDescriptorPrototype = order == nil ? nil : NSSortDescriptor(key: length, ascending: true)
            let descriptors: [NSSortDescriptor] = switch order {
            case .publishedAsc, .publishedDesc: [NSSortDescriptor(key: published, ascending: order == .publishedAsc)]
            case .durationAsc, .durationDesc: [NSSortDescriptor(key: length, ascending: order == .durationAsc)]
            case nil: []
            }
            if table.sortDescriptors != descriptors { table.sortDescriptors = descriptors }
        }

        func tableView(_ tableView: NSTableView, sortDescriptorsDidChange oldDescriptors: [NSSortDescriptor]) {
            guard let sort = configuration?.sort, let descriptor = tableView.sortDescriptors.first,
                  let key = descriptor.key, let column = NativeEpisodeColumn(rawValue: key) else { return }
            let order: ViewSort
            switch column {
            case .published: order = descriptor.ascending ? .publishedAsc : .publishedDesc
            case .length: order = descriptor.ascending ? .durationAsc : .durationDesc
            default: return
            }
            if sort.wrappedValue != order { sort.wrappedValue = order }
        }

        func numberOfRows(in tableView: NSTableView) -> Int { configuration?.rows.count ?? 0 }

        func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
            let reuseID = NSUserInterfaceItemIdentifier("EpisodeRow")
            let view = tableView.makeView(withIdentifier: reuseID, owner: self) as? NativeEpisodeRowView ?? NativeEpisodeRowView()
            view.identifier = reuseID
            if let configuration, configuration.timeline, configuration.showsRowActions, (0..<configuration.rows.count).contains(row),
               let timeline = configuration.rows.episode(at: row) as? TimelineEpisodeRow, timeline.event.canRewind {
                view.setAccessibilityCustomActions([NSAccessibilityCustomAction(name: "Rewind to Here…") { [weak self, weak view, weak tableView] in
                    guard let self, let view, let tableView, let latest = self.configuration else { return false }
                    let index = tableView.row(for: view)
                    guard (0..<latest.rows.count).contains(index) else { return false }
                    latest.rowAction(index, .play)
                    return true
                }])
            } else { view.setAccessibilityCustomActions(nil) }
            return view
        }

        func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
            guard let configuration, let tableColumn,
                  let kind = NativeEpisodeColumn(rawValue: tableColumn.identifier.rawValue),
                  (0..<configuration.rows.count).contains(row) else { return nil }
            if let rows = configuration.rows as? StoreEpisodeRows, let slot = rows.dropSlot(at: row) {
                guard kind == .episode, let content = configuration.dropSlotView?(slot) else { return nil }
                return NSHostingView(rootView: content)
            }
            let episode: any NativeEpisodeRow
            if cachedRowIndex == row, let cached = cachedRowEpisode {
                episode = cached
            } else {
                let fetched = configuration.rows.episode(at: row)
                cachedRowIndex = row
                cachedRowEpisode = fetched
                episode = fetched
            }
            // A timestamp may need a second line after a divider drag. Keep its
            // reusable cells separate from single-line Published and Position.
            let wraps = kind == .published && (configuration.timeline || configuration.history)
                || kind == .state && configuration.podcast
            let cell = tableView.makeView(withIdentifier: kind.cellIdentifier(wraps: wraps), owner: self) as? NativeEpisodeCell
                ?? (kind == .episode ? NativeEpisodeTitleCell()
                    : NativeEpisodeCell(column: kind, wraps: wraps))
            if let title = cell as? NativeEpisodeTitleCell {
                let podcast = configuration.rows.podcastName(at: row)
                let subtitle = configuration.history && !configuration.layout.showsDateOrPosition
                    ? "\(podcast) · Finished \(finished(episode.tablePublished))" : podcast
                title.playlistPlay = configuration.playlistPlay
                title.present(episode, podcast: subtitle,
                              podcastPage: configuration.podcast, inPlaylist: configuration.playlist,
                              timeline: configuration.timeline,
                              artworkTitle: podcast,
                              showsPlaybackMark: !configuration.layout.showsState,
                              selected: tableView.selectedRowIndexes.contains(row),
                              isDownloaded: configuration.isDownloaded)
                if let timeline = episode as? TimelineEpisodeRow { title.presentRewind(timeline.event.rewindText) }
                updateActions(in: title, row: row, episode: episode, using: configuration)
                if title.perform == nil {
                    title.perform = { [weak self, weak cell, weak tableView] action in
                        guard let self, let cell, let tableView, let latest = self.configuration else { return }
                        let row = tableView.row(for: cell)
                        guard (0..<latest.rows.count).contains(row) else { return }
                        latest.rowAction(row, action)
                    }
                }
                if !configuration.podcast, !configuration.timeline, configuration.episodeNavigationActions?.openPodcast != nil {
                    if title.openPodcast == nil {
                        title.openPodcast = { [weak self, weak cell, weak tableView] in
                            guard let self, let cell, let tableView, let latest = self.configuration else { return }
                            let row = tableView.row(for: cell)
                            guard (0..<latest.rows.count).contains(row),
                                  let subID = self.subscriptionID(at: row, in: latest) else { return }
                            latest.episodeNavigationActions?.openPodcast?(subID)
                        }
                    }
                } else {
                    title.openPodcast = nil
                }
            } else {
                switch kind {
                case .published:
                    cell.present((episode as? TimelineEpisodeRow)?.event.dateText ??
                                 (configuration.playlist ? episode.positionText
                                     : configuration.history ? finished(episode.tablePublished) : published(episode.tablePublished)))
                case .length: cell.present(episode.durationText)
                case .state: cell.observeBadge(episode.badge)
                case .episode: break
                }
            }
            return cell
        }

        private func updateActions(in cell: NativeEpisodeTitleCell, row: Int, episode: (any NativeEpisodeRow)? = nil, using configuration: NativeEpisodeTable) {
            guard (0..<configuration.rows.count).contains(row) else { return }
            let episode = episode ?? configuration.rows.episode(at: row)
            let visible = (episode as? TimelineEpisodeRow).map { configuration.showsRowActions && $0.event.canRewind && cell.rowSelected }
                ?? configuration.showsRowActions
            let enabled = configuration.rows.id(at: row) != nil &&
                (configuration.disabledRowIDs.isEmpty || !configuration.disabledRowIDs.contains(episode.actionID))
            cell.setActions(visible: visible,
                            enabled: enabled,
                            showBorders: configuration.showButtonShapes, inPlaylist: configuration.playlist || configuration.timeline)
        }

        private func finished(_ timestamp: Int64?) -> String {
            guard let timestamp else { return "—" }
            return Presentation.timelineDate(timestamp)
        }

        private func published(_ timestamp: Int64?) -> String {
            guard let timestamp else { return "—" }
            return Presentation.tablePublishedDate(timestamp)
        }

        func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool {
            guard let rows = configuration?.rows as? StoreEpisodeRows, let slot = rows.dropSlot(at: row) else { return true }
            return slot.failure != nil
        }

        func tableViewSelectionDidChange(_ notification: Notification) {
            guard !applyingSelection, let table = notification.object as? NSTableView, let configuration else { return }
            let interval = PerformanceSignposts.begin("NativeEpisodeSelectionChange")
            defer { PerformanceSignposts.end("NativeEpisodeSelectionChange", interval) }
            if !table.selectedRowIndexes.isEmpty {
                configuration.episodeNavigationActions?.openInspector?()
            }
            if let rows = configuration.rows as? StoreEpisodeRows {
                rows.select(table.selectedRowIndexes)
                return
            }
            if configuration.timeline {
                table.enumerateAvailableRowViews { row, index in
                    guard let cell = row.view(atColumn: 0) as? NativeEpisodeTitleCell else { return }
                    cell.rowSelected = table.selectedRowIndexes.contains(index)
                    self.updateActions(in: cell, row: index, using: configuration)
                }
            }
            let selection = selectedIDs(in: table)
            appliedSelection = selection
            configuration.selection = selection
        }

        private func selectedIDs(in table: NSTableView) -> Set<String> {
            guard let rows = configuration?.rows else { return [] }
            return Set(table.selectedRowIndexes.lazy.filter { (0..<rows.count).contains($0) }.compactMap(rows.id(at:)))
        }

        @objc private func activateClickedRow(_ table: NSTableView) {
            guard let configuration, (0..<configuration.rows.count).contains(table.clickedRow) else { return }
            activateSelection(in: table)
        }

        func activateSelection(in table: NSTableView) {
            guard let configuration else { return }
            if let rows = configuration.rows as? StoreEpisodeRows {
                let activate = configuration.activateStoredRows ?? { configuration.activate(Set($0)) }
                resolveSelectionCommand(in: table, rows: rows, perform: activate)
            } else {
                configuration.activate(selectedIDs(in: table))
            }
        }

        private func resolveSelectionCommand(in table: NSTableView, rows: StoreEpisodeRows,
                                             requiresCurrentList: Bool = true,
                                             perform: @escaping ([String]) -> Void) {
            #if DEBUG
            let beforeRead = beforeSelectionCommandRead
            #else
            let beforeRead: (() async -> Void)? = nil
            #endif
            let task = rows.performSelection(in: table.selectedRowIndexes, requiresCurrentList: requiresCurrentList,
                                             beforeRead: beforeRead, perform: perform)
            #if DEBUG
            if let task { selectionCommandStarted?(task) }
            #else
            _ = task
            #endif
        }

        func menu(in table: NSTableView, at event: NSEvent) -> NSMenu? {
            guard let configuration else { return nil }
            let interval = PerformanceSignposts.begin("NativeEpisodeMenuBuild")
            defer { PerformanceSignposts.end("NativeEpisodeMenuBuild", interval) }
            let index = table.row(at: table.convert(event.locationInWindow, from: nil))
            guard (0..<configuration.rows.count).contains(index), let id = configuration.rows.id(at: index) else { return nil }
            let ids: Set<String>
            if let rows = configuration.rows as? StoreEpisodeRows {
                if let slot = rows.dropSlot(at: index) {
                    return configuration.dropSlotMenu?(slot)?.nativeMenu(anchor: table.rowView(atRow: index, makeIfNecessary: false) ?? table)
                }
                ids = rows.menuIDs(clicked: id, row: index, selected: table.selectedRowIndexes)
            } else {
                ids = table.selectedRowIndexes.contains(index) ? selectedIDs(in: table) : [id]
            }
            return configuration.contextMenu(ids)?.nativeMenu(anchor: table.rowView(atRow: index, makeIfNecessary: false) ?? table)
        }

        func tableView(_ tableView: NSTableView, rowActionsForRow row: Int,
                       edge: NSTableView.RowActionEdge) -> [NSTableViewRowAction] {
            let edgeForSettings: HorizontalEdge
            switch edge {
            case .leading: edgeForSettings = .leading
            case .trailing: edgeForSettings = .trailing
            @unknown default: return []
            }
            let layout: LayoutDirection = tableView.userInterfaceLayoutDirection == .rightToLeft ? .rightToLeft : .leftToRight
            let choice = swipeSettings.action(on: edgeForSettings, layout: layout)
            guard choice != .none, tableView.numberOfSelectedRows < 2, let configuration, let resolve = configuration.swipe,
                  let id = swipeTarget(at: row, in: configuration), let label = resolve(id, choice)?.label else { return [] }

            let action = NSTableViewRowAction(style: .regular, title: label.title) { [weak self, weak tableView] _, index in
                tableView?.rowActionsVisible = false
                guard let self, tableView?.numberOfSelectedRows ?? 0 < 2,
                      let current = self.configuration, self.swipeTarget(at: index, in: current) == id,
                      self.swipeSettings.action(on: edgeForSettings, layout: layout) == choice,
                      let command = current.swipe?(id, choice), command.label == label else { return }
                current.interacted?()
                command.perform()
            }
            action.image = NSImage(systemSymbolName: label.symbol, accessibilityDescription: label.title)
            return [action]
        }

        private func swipeTarget(at row: Int, in configuration: NativeEpisodeTable) -> String? {
            guard (0..<configuration.rows.count).contains(row),
                  (configuration.rows as? StoreEpisodeRows)?.dropSlot(at: row) == nil,
                  configuration.disabledRowIDs.isEmpty ||
                    !configuration.disabledRowIDs.contains(configuration.rows.episode(at: row).actionID) else { return nil }
            return configuration.rows.id(at: row)
        }

        func canCopy(in table: NSTableView) -> Bool {
            let indexes = table.selectedRowIndexes
            return (configuration?.rows as? StoreEpisodeRows)?.hasNativeSelection(in: indexes) ?? !indexes.isEmpty
        }

        func copy(in table: NSTableView) {
            if let rows = configuration?.rows as? StoreEpisodeRows, let copy = configuration?.copyStoredRows {
                // Search can replace the native table while a Copy resolves.
                // Its row source keeps the sequence across table replacements.
                let request = rows.beginCopy()
                resolveSelectionCommand(in: table, rows: rows, requiresCurrentList: false) { ids in
                    guard rows.copySequence == request else { return }
                    copy(ids)
                }
                return
            }
            guard let items = configuration?.copy(selectedIDs(in: table)), !items.isEmpty else { return }
            let pasteboard = NSPasteboard.general
            pasteboard.clearContents()
            pasteboard.writeObjects(items.map { $0.pasteboardItem() })
        }

        func deleteSelection(in table: NSTableView) -> Bool {
            if let delete = configuration?.deleteCommand { delete(); return true }
            guard let rows = configuration?.rows as? StoreEpisodeRows,
                  let remove = configuration?.removeStoredRows else { return false }
            resolveSelectionCommand(in: table, rows: rows, perform: remove)
            return true
        }

        func tableView(_ tableView: NSTableView, validateDrop info: any NSDraggingInfo,
                       proposedRow row: Int, proposedDropOperation dropOperation: NSTableView.DropOperation) -> NSDragOperation {
            guard configuration?.dropStoredRows != nil else { return [] }
            tableView.setDropRow(tableView.episodeDropRow(at: info.draggingLocation), dropOperation: .above)
            return info.draggingSource as? NSTableView === tableView && !NSEvent.modifierFlags.contains(.option) ? .move : .copy
        }

        func tableView(_ tableView: NSTableView, acceptDrop info: any NSDraggingInfo, row: Int,
                       dropOperation: NSTableView.DropOperation) -> Bool {
            guard let drop = configuration?.dropStoredRows else { return false }
            let type = NSPasteboard.PasteboardType(UTType.podListEpisode.identifier)
            let values = (info.draggingPasteboard.pasteboardItems ?? []).compactMap {
                $0.data(forType: type).flatMap { try? EpisodeTransfer.decoded($0) }
            }
            // `row` is from the last `validateDrop`, which can be a row behind the pointer.
            return !values.isEmpty && drop(values, tableView.episodeDropRow(at: info.draggingLocation), NSEvent.modifierFlags.contains(.option))
        }

        func interacted() { configuration?.interacted?() }
        func rowClicked() { configuration?.episodeNavigationActions?.openInspector?() }

        private func subscriptionID(at row: Int, in configuration: NativeEpisodeTable) -> String? {
            if let storeRows = configuration.rows as? StoreEpisodeRows {
                return storeRows.subscriptionID(at: row)
            }
            return (configuration.rows.episode(at: row) as? EpisodeRow)?.subscriptionID
        }
        func selectAllStoredRows() -> Bool {
            guard let rows = configuration?.rows as? StoreEpisodeRows else { return false }
            rows.selectAll()
            return true
        }

        func tableView(_ tableView: NSTableView, pasteboardWriterForRow row: Int) -> (any NSPasteboardWriting)? {
            guard let configuration, (0..<configuration.rows.count).contains(row) else { return nil }
            if let rows = configuration.rows as? StoreEpisodeRows, let drag = configuration.dragStoredRow {
                return rows.dragSnapshot(at: row).flatMap(drag)
            }
            return configuration.drag?(row).pasteboardItem()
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
    /// The context target can differ from the keyboard selection. Keep the
    /// outline out of the hit-test and accessibility trees while the menu tracks.
    final class ContextOutline: NSView {
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func draw(_ dirtyRect: NSRect) {
            NSColor.keyboardFocusIndicatorColor.setStroke()
            let path = NSBezierPath(roundedRect: bounds.insetBy(dx: 1, dy: 1), xRadius: 6, yRadius: 6)
            path.lineWidth = 2
            path.stroke()
        }
    }

    func outlineContextTarget(at point: NSPoint) -> ContextOutline? {
        let index = row(at: point)
        guard index >= 0, !selectedRowIndexes.contains(index),
              let target = rowView(atRow: index, makeIfNecessary: false) else { return nil }
        let outline = ContextOutline(frame: target.bounds)
        outline.autoresizingMask = [.width, .height]
        outline.setAccessibilityElement(false)
        target.addSubview(outline)
        return outline
    }
    weak var coordinator: NativeEpisodeTable.Coordinator?
    #if DEBUG
    var presentMouseDownMenu: ((NSMenu, NSPoint) -> Void)?
    #endif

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

    override func menu(for event: NSEvent) -> NSMenu? { coordinator?.menu(in: self, at: event) }

    override func rightMouseDown(with event: NSEvent) {
        guard let menu = menu(for: event) else {
            super.rightMouseDown(with: event)
            return
        }
        let point = convert(event.locationInWindow, from: nil)
        let outline = outlineContextTarget(at: point)
        defer { outline?.removeFromSuperview() }
        #if DEBUG
        if let presentMouseDownMenu {
            presentMouseDownMenu(menu, point)
            return
        }
        #endif
        // A positioned popup avoids tracking the secondary-button press through its release.
        menu.popUp(positioning: nil, at: point, in: self)
    }

    override func mouseDown(with event: NSEvent) {
        coordinator?.interacted()
        let point = convert(event.locationInWindow, from: nil)
        let clicked = row(at: point)
        super.mouseDown(with: event)
        if clicked >= 0, selectedRowIndexes.contains(clicked) {
            coordinator?.rowClicked()
        }
    }

    override func keyDown(with event: NSEvent) {
        if (event.keyCode == 51 || event.keyCode == 117), coordinator?.deleteSelection(in: self) == true { return }
        super.keyDown(with: event)
    }

    @objc func copy(_ sender: Any?) { coordinator?.copy(in: self) }

    override func selectAll(_ sender: Any?) {
        if coordinator?.selectAllStoredRows() != true { super.selectAll(sender) }
    }

    override func validateUserInterfaceItem(_ item: any NSValidatedUserInterfaceItem) -> Bool {
        if item.action == #selector(copy(_:)) { return coordinator?.canCopy(in: self) == true }
        return super.validateUserInterfaceItem(item)
    }
}

extension NSTableView {
    /// The row that an Episode dropped here goes above: the edge nearest to the pointer. The table's own proposal
    /// for the lower half of a row is that row, which would put the Episode above it.
    func episodeDropRow(at windowPoint: NSPoint) -> Int {
        guard numberOfRows > 0 else { return 0 }
        let y = convert(windowPoint, from: nil).y
        let row = row(at: NSPoint(x: bounds.midX, y: y))
        guard row >= 0 else { return y < rect(ofRow: 0).minY ? 0 : numberOfRows }
        return y < rect(ofRow: row).midY ? row : row + 1
    }
}

#endif
