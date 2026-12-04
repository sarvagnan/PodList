#if os(macOS)
import SwiftUI
import AppKit
import PodListDomain
import PodListData

struct PlaylistContentView: SwiftUI.View {
    let playlist: Playlist
    let library: LibraryModel
    let list: EpisodeListProjection
    let stored: StoreEpisodeRows?
    private var rows: [EpisodeRow] { list.rows }
    let isTrashed: Bool
    @Bindable var window: WindowModel
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    @Bindable var presentation: PlaylistPresentation
    @Environment(\.libraryEditOrigin) private var origin
    @Environment(\.macTextScale) private var textScale
    @State private var optionCopy = false
    @State private var rewindTarget: TimelineEvent?
    @State private var storedTimeline = StoredPlaylistTimeline()

    var body: some SwiftUI.View {
        let timelineInput = window.playlistTab == .timeline ? app.database.map {
            StoredPlaylistTimeline.Input(database: $0, id: playlist.id, trashed: isTrashed)
        } : nil
        let activity = timelineInput == nil ? nil : storedTimeline.projection
        VStack(spacing: 0) {
            GeometryReader { geometry in
                let size = EpisodeTableLayout.viewportSize(geometry.size)
                Group {
                    switch window.playlistTab {
                    case .entries:
                        if let stored { storedEntries(stored) } else { entries }
                    case .history:
                        if let stored { storedHistory(stored) }
                    case .timeline:
                        if let activity { timeline(activity) }
                        else { ProgressView("Loading Timeline…").frame(maxWidth: .infinity, maxHeight: .infinity) }
                    }
                }
                .frame(width: size.width, height: size.height)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .disabled(isTrashed)
        .focusedSceneValue(\.podListPlaylist, isTrashed ? nil : PlaylistCommandContext(
            playlist: playlist, entries: library.playlistEntries(playlist.id), presentation: presentation, window: window))
        .focusedSceneValue(\.podListRewind, rewindAction(activity))
        .task(id: timelineInput) { if let timelineInput { await storedTimeline.run(timelineInput) } }
        .onChange(of: activity?.ids, initial: true) { _, ids in
            if !isTrashed, library.snapshot.isReady, let ids { window.reconcileTimeline(ids: ids) }
        }
        .onChange(of: library.snapshot.isReady) { _, ready in
            if ready, !isTrashed, let activity { window.reconcileTimeline(ids: activity.ids) }
        }
        .sheet(item: $rewindTarget) { event in
            RewindSheet(playlistID: playlist.id, target: event.moment, database: app.database, editing: editing) {
                rewindTarget = nil; window.showPlaylistTab(.entries)
            }
        }
    }
    private func storedEntries(_ rows: StoreEpisodeRows) -> some SwiftUI.View {
        let dropSlots = displayedRows.rows.compactMap(\.placeholder)
        return VStack(spacing: 0) {
            if !rows.matches(window) || !rows.loaded {
                ProgressView("Loading Entries…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if rows.displayedCount == 0 && dropSlots.isEmpty {
                PodListEmptyState("No Entries", systemImage: "music.note.list",
                                  description: "Add Episodes to build this Playlist.") {
                    Button("Find Episodes") { window.navigate(to: .search) }
                }
            } else {
                if rows.displayedCount > 0, textScale > 1 {
                    StoredReadingList(rows: rows, window: window, activate: playFromHere,
                        menu: { storedEntryMenu(rows.menuSelection($0)) },
                        rowAction: { id, action in
                            if action == .play { playFromHere([id]) }
                            else { presentation.present(.add([id], false), from: origin) }
                        }, playlistID: playlist.id, remove: removeEntries,
                        drop: { values, index in
                            _ = drop(values, before: rows.id(at: index), optionCopy: NSEvent.modifierFlags.contains(.option))
                        })
                } else if rows.displayedCount > 0 {
                    EpisodeTableViewport { layout in
                        NativeEpisodeTable(rows: rows, layout: layout, playlist: true,
                            selection: window.listBinding(\.selection), anchor: window.listBinding(\.scrollAnchor),
                            activate: { playFromHere(rows.menuSelection($0).ids) },
                            contextMenu: { storedEntryMenu(rows.menuSelection($0)) },
                            rowAction: { index, action in
                                if action == .play, let id = rows.id(at: index) { playFromHere([id]) }
                                else if let id = rows.id(at: index) { presentation.present(.add([id], false), from: origin) }
                            },
                            copyStoredRows: { EpisodePasteboardProvider.copy(ids: $0, rows: rows, library: library) },
                            dragStoredRow: { EpisodePasteboardProvider.drag($0, library: library, playlistID: playlist.id) },
                            activateStoredRows: playFromHere, removeStoredRows: removeEntries,
                            dropStoredRows: { values, index, copy in
                                drop(values, before: rows.id(at: index), optionCopy: copy)
                            }, accessibilityLabel: "Playlist Entries in order; drag to reorder or use Move Up and Move Down in the Episode menu")
                    }
                }
                ForEach(dropSlots) { slot in placeholder(slot) }
            }
        }
        .modifier(PlaylistEpisodeDropTarget(destination: .playlist(playlist.id), app: app, window: window, allowsReorder: true))
        .focusedSceneValue(\.podListRemovePlaylistSelection, rows.selection.ids.isEmpty ? nil : { removeEntries(rows.selection.ids) })
    }

    private func playFromHere(_ ids: [String]) {
        guard !isTrashed, !editing.busy, let id = ids.first else { return }
        EditOrigin.start(origin) { await editing.playFromHere(playlistID: playlist.id, episodeID: id) }
    }

    private func removeEntries(_ ids: [String]) {
        guard !isTrashed, !editing.busy, app.libraryEditing?.busy != true,
              app.libraryEditing?.episodeDrop == nil, !ids.isEmpty else { return }
        EditOrigin.start(origin) { await editing.remove(ids, playlistID: playlist.id) }
    }

    private func storedEntryMenu(_ selection: StoreEpisodeRows.Selection) -> EpisodeTableContextMenu.Presentation? {
        guard !isTrashed, let first = selection.ids.first else { return nil }
        let ids = Set(selection.ids)
        let entries = library.playlistEntries(playlist.id)
        let base = EpisodeMenuActions(ids: selection.ids, library: library, editing: editing,
            presentation: presentation, app: app, origin: origin, storedSelection: selection, lazyChapters: true)
        return .init(items: base.items + [
            .divider,
            .button("Play from Here") { playFromHere([first]) },
            .button("Move Up", enabled: entries?.canMove(ids, down: false) == true) {
                EditOrigin.start(origin) { await editing.move(ids, playlistID: playlist.id, down: false) }
            },
            .button("Move Down", enabled: entries?.canMove(ids, down: true) == true) {
                EditOrigin.start(origin) { await editing.move(ids, playlistID: playlist.id, down: true) }
            },
            .button("Remove from Playlist") { removeEntries(selection.ids) }
        ], enabled: !editing.busy)
    }

    private var displayedRows: PlaylistDropRows {
        app.libraryEditing?.playlistDropRows(list, playlistID: playlist.id) ?? PlaylistDropRows(rows, batches: [], playlistID: playlist.id)
    }
    private var entrySelection: Binding<Set<String>> {
        window.episodeSelection(allowed: list.idSet.union(failedDropIDs))
    }
    private var entries: some SwiftUI.View {
        let displayed = displayedRows
        return Group {
            if displayed.rows.isEmpty {
                // Removing the last Entry can also remove the player inset. Let the
                // empty state own the viewport while the native outline is removed.
                PodListEmptyState("No Entries", systemImage: "music.note.list",
                                  description: "Add Episodes to build this Playlist.") {
                    Button("Find Episodes") { window.navigate(to: .search) }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                entryTable(displayed)
            }
        }
        .onChange(of: displayed.failedIDs) { previous, current in
            window.selection.subtract(Set(previous).subtracting(current))
        }
        .modifier(PlaylistEpisodeDropTarget(destination: .playlist(playlist.id), app: app, window: window, allowsReorder: true))
        .focusedSceneValue(\.podListRemovePlaylistSelection, removeSelection)
    }

    private func entryTable(_ projection: PlaylistDropRows) -> some SwiftUI.View {
        let displayedRows = projection.rows
        let selection = entrySelection
        let activate: (Set<String>) -> Void = { selected in
            EpisodeRowActivation(orderedIDs: list.ids, selection: selected, entriesPlaylistID: playlist.id)?.start(using: editing, origin: origin)
        }
        return VStack(spacing: 0) {
            Group {
                if textScale > 1 {
                    List(selection: selection) {
                        ForEach(displayedRows) { item in
                            if let row = item.entry {
                                MacReadingRow(isSelected: window.selection.contains(row.id)) { entryTitle(row) } metadata: {
                                    "Position \(row.positionText) · Length \(row.durationText) · \(row.stateText)"
                                }
                                .episodeDragSource(row.id).tag(item.id)
                            } else if let slot = item.placeholder {
                                placeholder(slot).tag(item.id).selectionDisabled(slot.failure == nil)
                            }
                        }
                        .dropDestination(for: EpisodeTransfer.self) { values, index in
                            _ = drop(values, at: index)
                        }
                    }
                    .playbackBarScrollClearance()
                } else {
                    EpisodeTableViewport { layout in
                        Table(of: PlaylistDropRow.self, selection: selection) {
                            TableColumn("Entry") { (item: PlaylistDropRow) in
                                if let row = item.entry {
                                    entryTitle(row, state: layout.playbackMark(for: row.playbackMark)).episodeDragSource(row.id)
                                }
                                else if let slot = item.placeholder { placeholder(slot) }
                            }.width(layout.playlistTitle)
                            if layout.showsDateOrPosition {
                                TableColumn("Position") { item in
                                    EntryPositionCell(row: item.entry).episodeDragSource(item.entry?.id)
                                }.width(EpisodeTableLayout.position)
                            }
                            if layout.showsLength {
                                TableColumn("Length") { item in
                                    Text(item.entry?.durationText ?? "—").monospacedDigit().episodeDragSource(item.entry?.id)
                                }.width(EpisodeTableLayout.length)
                            }
                            if layout.showsState {
                                TableColumn("State") { item in
                                    Text(item.entry?.stateText ?? "").fixedSize(horizontal: false, vertical: true).episodeDragSource(item.entry?.id)
                                }.width(EpisodeTableLayout.state)
                            }
                        } rows: {
                            ForEach(displayedRows) { TableRow($0) }
                                .dropDestination(for: EpisodeTransfer.self) { index, values in
                                    _ = drop(values, at: index)
                                }
                        }
                        .tableStyle(.inset)
                        .playbackBarScrollClearance()
                    }
                }
            }
            .dragContainer(for: EpisodeTransfer.self, itemID: \.dragID) { (ids: [String]) in
                ordered(Set(ids)).map { EpisodeTransfer.local($0, sourcePlaylistID: playlist.id, library: library) }
            }
            .dragContainerSelection(ordered(selection.wrappedValue))
            .typeSelectingRows(list.keyboardRows, physicalIDs: projection.physicalIDs,
                selection: selection, anchor: window.listBinding(\.scrollAnchor),
                reselect: { selection.wrappedValue = [$0] }, activate: activate)
            .dragConfiguration(DragConfiguration(allowMove: true))
            .onDragSessionUpdated { session in
                switch session.phase {
                case .initial, .active: PlaylistDragSession.sourceID = playlist.id
                case .ended, .dataTransferCompleted: PlaylistDragSession.sourceID = nil
                @unknown default: break
                }
            }
            .onDropSessionUpdated { session in
                // Keep the last drag modifier through asynchronous payload decoding.
                if session.phase == .entering || session.phase == .active {
                    optionCopy = NSEvent.modifierFlags.contains(.option)
                }
            }
            .alternatingRowBackgrounds(.disabled)
            .contextMenu(forSelectionType: String.self) { selection in
                entryActions(ordered(selection))
            } primaryAction: { activate($0) }
            .onCopyCommand(perform: window.selection.isEmpty ? nil : {
                SelectionCopyContent.episodeProviders(ids: ordered(window.selection), library: library)
            })
            .onDeleteCommand(perform: removeSelection)
            .focusedValue(\.podListSelectedDropRetry, retrySelection)
            .accessibilityLabel("Playlist Entries in order; drag to reorder or use Move Up and Move Down in the Episode menu")

        }
    }
    private var failedDropIDs: [String] {
        displayedRows.failedIDs
    }
    private var retrySelection: (() -> Void)? {
        guard !isTrashed, let editor = app.libraryEditing,
              let retry = EpisodeDrop.selectedRetry(selection: entrySelection.wrappedValue, playlistID: playlist.id, editor: editor) else { return nil }
        return { EditOrigin.start(origin) { await retry() } }
    }
    private var removeSelection: (() -> Void)? {
        let entries = ordered(window.selection)
        let failures = failedDropIDs.filter { window.selection.contains($0) }
        guard !isTrashed, !editing.busy, app.libraryEditing?.busy != true, app.libraryEditing?.episodeDrop == nil,
              !entries.isEmpty || !failures.isEmpty else { return nil }
        return {
            if let editor = app.libraryEditing {
                for id in failures { EpisodeDrop.remove(id, editor: editor) }
            }
            window.selection.subtract(failures)
            if !entries.isEmpty { EditOrigin.start(origin) { await editing.remove(entries, playlistID: playlist.id) } }
        }
    }
    private func placeholder(_ slot: EpisodeDropSlot) -> some SwiftUI.View {
        HStack(spacing: 8) {
            if slot.failure == nil { ProgressView().controlSize(.small).accessibilityHidden(true) }
            Text(slot.accessibleName).lineLimit(textScale > 1 ? nil : 2)
                .help(Presentation.tooltip(slot.failure ?? slot.accessibleName))
            Spacer(minLength: 4)
            if slot.failure != nil, let editor = app.libraryEditing {
                Button("Retry") { EditOrigin.start(origin) { await EpisodeDrop.retry(slot.id, editor: editor) } }
                    .accessibilityLabel("Retry Adding \(slot.title)")
                    .help("Retry adding this episode")
                Button("Remove") { EpisodeDrop.remove(slot.id, editor: editor) }
                    .accessibilityLabel("Remove Failed Drop for \(slot.title)")
                    .help("Remove this failed episode drop")
            }
        }
        .buttonStyle(.borderless).padding(.vertical, 5)
        .disabled(app.libraryEditing?.episodeDrop != nil && slot.failure != nil)
        .accessibilityElement(children: .contain)
    }
    private func entryTitle(_ row: EpisodeRow, state: EpisodePlaybackMark? = nil) -> some SwiftUI.View {
        let selected = window.selection.contains(row.id)
        return HStack(spacing: 8) {
            if let ordinal = row.ordinal { Text(ordinal, format: .number).monospacedDigit().foregroundStyle(MacReadableSecondaryStyle(isSelected: selected)) }
            MacEpisodeRowTitle(title: row.title, podcast: row.podcast, isSelected: selected, isCurrentEntry: row.isCursor)
            Spacer(minLength: 4)
            if let state { MacEpisodeStateMark(state: state, isSelected: selected) }
            Button { EditOrigin.start(origin) { await editing.playFromHere(playlistID: playlist.id, episodeID: row.id) } } label: {
                MacIconLabel(title: "Play from Here", systemImage: "play.fill")
            }
                .labelStyle(.iconOnly).buttonStyle(.borderless).foregroundStyle(MacRowActionStyle()).help("Play from here").accessibilityLabel("Play from Here: \(row.title)")
        }.macRowActions(isSelected: selected).accessibilityElement(children: .contain)
    }
    @ViewBuilder private func entryActions(_ ids: [String]) -> some SwiftUI.View {
        if !ids.isEmpty {
            let selected = Set(ids)
            let entries = library.playlistEntries(playlist.id)
            EpisodeActionItems(ids: ids, library: library, editing: editing, presentation: presentation, app: app)
            Divider()
            Button("Play from Here") { EditOrigin.start(origin) { await editing.playFromHere(playlistID: playlist.id, episodeID: ids.first) } }
            Button("Move Up") { EditOrigin.start(origin) { await editing.move(selected, playlistID: playlist.id, down: false) } }
                .disabled(editing.busy || entries?.canMove(selected, down: false) != true)
            Button("Move Down") { EditOrigin.start(origin) { await editing.move(selected, playlistID: playlist.id, down: true) } }
                .disabled(editing.busy || entries?.canMove(selected, down: true) != true)
            Button("Remove from Playlist") { EditOrigin.start(origin) { await editing.remove(ids, playlistID: playlist.id) } }
        }
    }
    private func ordered(_ selection: Set<String>) -> [String] { list.selectedRows(selection).map(\.id) }
    private func drop(_ values: [EpisodeTransfer], at index: Int) -> Bool {
        let rows = displayedRows.rows
        let boundary = rows.dropFirst(min(max(0, index), rows.count)).lazy.compactMap { $0.entry?.id }.first
        return drop(values, before: boundary, optionCopy: optionCopy)
    }
    private func drop(_ values: [EpisodeTransfer], before id: String?, optionCopy: Bool) -> Bool {
        guard !editing.busy, app.libraryEditing?.busy != true, app.libraryEditing?.episodeDrop == nil else { return false }
        guard let ids = EpisodeDrop.reorderIDs(values, in: playlist) else {
            guard let editor = app.libraryEditing, EpisodeDrop.references(values) != nil else { return false }
            EditOrigin.start(origin) {
                _ = await EpisodeDrop.add(values, to: playlist.id, before: id, editor: editor) { ids in
                    guard app.libraryEditing === editor, let current = app.library else { return }
                    window.didDrop(ids, into: playlist.id, in: current, scroll: false)
                }
            }
            return true
        }
        let boundary = id.flatMap { id in playlist.entries.firstIndex { $0.episodeId == id } } ?? playlist.entries.count
        // An Episode can occur only once in a Playlist. Option-copying its
        // existing Entry therefore keeps it in place and selects it.
        if optionCopy {
            window.selection = ids
            if let stored, let first = values.first?.episodes.first?.episodeID {
                window.scrollAnchor = RowAnchor(id: first, index: stored.index(of: first) ?? 0)
            } else if let first = rows.first(where: { ids.contains($0.id) }) {
                window.scrollAnchor = RowAnchor(id: first.id, index: 0)
            }
        } else {
            EditOrigin.start(origin) { await editing.move(ids, playlistID: playlist.id, to: boundary) }
        }
        return true
    }
    private func storedHistory(_ rows: StoreEpisodeRows) -> some SwiftUI.View {
        Group {
            if !rows.matches(window) || !rows.loaded {
                ProgressView("Loading History…").frame(maxWidth: .infinity, maxHeight: .infinity)
            } else if rows.displayedCount == 0 {
                PodListEmptyState("No History", systemImage: "clock",
                                  description: "Play an Entry to begin. Entries finished through this Playlist’s playback appear here. Manual Played marks do not create History.") {
                    if playlist.entries.isEmpty {
                        Button("Find Episodes") { window.openLibrarySearch() }
                    } else {
                        Button("Play This Playlist") {
                            EditOrigin.start(origin) {
                                await editing.playFromHere(playlistID: playlist.id, episodeID: playlist.cursor ?? playlist.entries.first?.episodeId)
                            }
                        }.disabled(editing.busy).accessibilityIdentifier("playlist.history.play")
                    }
                }
            } else if textScale > 1 {
                StoredReadingList(rows: rows, window: window, activate: playHistory,
                    menu: { historyMenu(rows.menuSelection($0)) }, rowAction: { _, _ in }, showsRowActions: false)
                    .accessibilityLabel("Playlist History")
            } else {
                EpisodeTableViewport { layout in
                    NativeEpisodeTable(rows: rows, layout: layout, history: true,
                        selection: window.listBinding(\.selection), anchor: window.listBinding(\.scrollAnchor),
                        activate: { playHistory(rows.menuSelection($0).ids) },
                        contextMenu: { historyMenu(rows.menuSelection($0)) }, rowAction: { _, _ in }, showsRowActions: false,
                        copyStoredRows: { EpisodePasteboardProvider.copy(ids: $0, rows: rows, library: library) },
                        activateStoredRows: playHistory, accessibilityLabel: "Playlist History")
                }
            }
        }
    }

    private func historyMenu(_ selected: StoreEpisodeRows.Selection) -> EpisodeTableContextMenu.Presentation {
        let menu = EpisodeMenuActions(ids: selected.ids, library: library, editing: editing,
            presentation: presentation, app: app, origin: origin, storedSelection: selected, lazyChapters: true)
        return .init(items: menu.items, enabled: !editing.busy)
    }

    private func playHistory(_ ids: [String]) {
        guard !editing.busy, !ids.isEmpty else { return }
        EditOrigin.start(origin) { await editing.add(ids, placement: .now) }
    }

    private func timeline(_ activity: PlaylistTimelineProjection) -> some SwiftUI.View {
        Group {
            if activity.rows.isEmpty {
                PodListEmptyState("No Listening Timeline", systemImage: "clock.arrow.circlepath", description: "Listening and deliberate edits are kept here for 30 days. Play an Entry to begin.")
            } else if textScale <= 1 {
                let selected = window.listBinding(\.timelineSelection)
                EpisodeTableViewport { layout in
                    NativeEpisodeTable(rows: activity, layout: layout, timeline: true,
                        selection: Binding(get: { selected.wrappedValue.map { [$0] } ?? [] },
                                           set: { selected.wrappedValue = $0.first }),
                        anchor: window.listBinding(\.scrollAnchor), activate: { _ in },
                        contextMenu: { ids in
                            guard !isTrashed, let id = ids.first, let row = activity.byTag[id], row.canRewind else { return nil }
                            return .init(items: [.button("Rewind to Here…") { rewindTarget = row.event }], enabled: !editing.busy)
                        },
                        rowAction: { index, _ in
                            let row = activity.rows[index]
                            if !isTrashed, row.canRewind { rewindTarget = row.event }
                        }, accessibilityLabel: "Listening Timeline")
                }
            } else {
                let selection = window.listBinding(\.timelineSelection)
                List(activity.rows, selection: selection) { row in
                    let event = row.event
                    let selected = selection.wrappedValue == row.tag
                    let canRewind = row.canRewind
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(row.title).macContentFont(.headline)
                            Text(row.dateText).foregroundStyle(MacReadableSecondaryStyle(isSelected: selected))
                            Text(row.eventText).macContentFont(.subheadline).foregroundStyle(MacReadableSecondaryStyle(isSelected: selected))
                        }
                        Spacer()
                        if selected, canRewind {
                            Button("Rewind to Here…") { rewindTarget = event }
                                .buttonStyle(.borderless).foregroundStyle(MacRowAccentStyle())
                                .accessibilityLabel(row.rewindText)
                                .accessibilityIdentifier("timeline.rewind")
                                .help("Preview rewinding this playlist to this moment")
                        }
                    }.padding(.vertical, 4)
                    .contentShape(Rectangle())
                    .simultaneousGesture(TapGesture().onEnded { selection.wrappedValue = row.tag })
                    .accessibilityElement(children: .contain)
                    .accessibilityActions {
                        if canRewind {
                            Button("Rewind to Here…") { rewindTarget = event }
                        }
                    }
                    .contextMenu {
                        if canRewind {
                            Button("Rewind to Here…") { rewindTarget = event }
                        }
                    }
                    .tag(row.tag)
                }
                .playbackBarScrollClearance()
                .typeSelectingRows(activity.keyboardRows, physicalIDs: activity.physicalIDs,
                    selection: selection, anchor: window.listBinding(\.scrollAnchor))
                    .accessibilityLabel("Listening Timeline")
            }
        }
    }
    private func rewindAction(_ activity: PlaylistTimelineProjection?) -> (() -> Void)? {
        guard let activity, !isTrashed, !editing.busy, let id = window.timelineSelection,
              let row = activity.byTag[id], row.canRewind else { return nil }
        return { rewindTarget = row.event }
    }

}

private struct EntryPositionCell: SwiftUI.View {
    let row: EpisodeRow?
    var body: some SwiftUI.View { Text(row?.positionText ?? "—").monospacedDigit() }
}

/// One intrinsically sized control, independent of the current section.
struct PlaylistToolbar: SwiftUI.View {
    @Binding var selection: PlaylistTab

    var body: some SwiftUI.View {
        PlaylistSectionPicker(selection: $selection).fixedSize()
    }
}

/// AppKit's fitted distribution keeps the long Timeline title readable without
/// assigning that same width to Entries and History, leaving room for Search.
private struct PlaylistSectionPicker: NSViewRepresentable {
    @Binding var selection: PlaylistTab
    func makeCoordinator() -> Coordinator { Coordinator(selection: $selection) }
    func makeNSView(context: Context) -> NSSegmentedControl {
        let control = NSSegmentedControl(labels: PlaylistTab.allCases.map(\.rawValue), trackingMode: .selectOne,
            target: context.coordinator, action: #selector(Coordinator.changed(_:)))
        control.segmentDistribution = .fit
        control.setAccessibilityLabel("Playlist section")
        control.setAccessibilityIdentifier("playlist.section")
        return control
    }
    func updateNSView(_ control: NSSegmentedControl, context: Context) {
        context.coordinator.selection = $selection
        control.selectedSegment = PlaylistTab.allCases.firstIndex(of: selection) ?? 0
    }
    final class Coordinator: NSObject {
        var selection: Binding<PlaylistTab>
        init(selection: Binding<PlaylistTab>) { self.selection = selection }
        @objc func changed(_ control: NSSegmentedControl) {
            guard PlaylistTab.allCases.indices.contains(control.selectedSegment) else { return }
            selection.wrappedValue = PlaylistTab.allCases[control.selectedSegment]
        }
    }
}

struct RewindSheet: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    let playlistID: String
    let target: Int64
    let database: LocalDatabase?
    let editing: PlaylistEditingModel
    let done: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var problem: String?
    @State private var preview: RewindDisplay?
    @State private var loaded = false
    var body: some SwiftUI.View {
        PodListSheet(title: "Rewind Playlist", width: 520, actionTitle: "Rewind",
                     actionEnabled: !editing.busy && preview != nil, cancel: { dismiss() }, action: rewind) {
            Text(preview?.date ?? "")
            if let preview {
                VStack(alignment: .leading, spacing: 12) {
                    Text("Goes back to").macContentFont(.headline)
                    Text(preview.cursor)
                    Text("Unplayed again").macContentFont(.headline)
                    Text(preview.unplayed)
                    Text("Back in the Playlist").macContentFont(.headline)
                    Text(preview.restored)
                    Text("Kept").macContentFont(.headline)
                    Text("Later adds, reorders and manual Played marks stay. Positions gained since this moment are reset. The permanent Listening Log is kept. Rewind can be undone.")
                }.frame(maxWidth: .infinity, alignment: .leading)
            } else if loaded { Text("This moment is no longer available.") }
            else { ProgressView("Preparing Rewind…") }
        } status: {
            if let problem { FailureFeedback(message: problem, announcements: editing.announcements, retryTitle: "Retry Rewinding Playlist", retry: rewind) }
        }.interactiveDismissDisabled(editing.busy)
        .task { await load() }
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
            .cancel: { dismiss() },
            .rewind: !editing.busy && preview != nil ? { rewind() } : nil
        ].compactMapValues { $0 }))
    }
    private func rewind() {
        guard !editing.busy, preview != nil else { return }
        EditOrigin.start(origin) {
            if await editing.rewind(playlistID, to: target) { done() }
            else { problem = editing.error ?? "Could not rewind. Try again." }
        }
    }
    private func load() async {
        guard let database else { loaded = true; return }
        let store = database.episodeStore
        async let subscription = database.subscribeToLibraryChanges()
        var applied: Int64 = -1
        func refresh() async {
            let now = Int64(Date().timeIntervalSince1970 * 1000)
            guard let result = try? await store.rewind(playlistID: playlistID, target: target, now: now),
                  !Task.isCancelled, result.revision <= store.publishedRevision else { return }
            preview = await RewindDisplay.prepare(result.value, target: target)
            loaded = true
            applied = result.revision
        }
        await refresh()
        let feed = await subscription
        if applied < min(feed.revision, store.publishedRevision) { await refresh() }
        for await _ in feed.updates {
            guard !Task.isCancelled else { return }
            switch await database.libraryChanges(since: max(0, applied), publishedOnly: true) {
            case .reset:
                await refresh()
            case let .changes(_, changes):
                if applied < 0 || changes.contains(where: { $0.affectsEpisodeRows || $0.stateParts.contains("playlist") }) {
                    await refresh()
                }
            }
        }
    }

    private struct RewindDisplay: Sendable {
        let date: String
        let cursor: String
        let unplayed: String
        let restored: String

        @concurrent static func prepare(_ result: EpisodeRewind?, target: Int64) async -> Self? {
            guard let result else { return nil }
            func title(_ id: String) -> String { result.titles[id] ?? "Episode details pending sync" }
            func titles(_ ids: [String]) -> String { ids.isEmpty ? "None" : ids.map(title).joined(separator: "\n") }
            let preview = result.preview
            let cursor = preview.cursor.map(title) ?? "No Current Entry"
            return .init(date: Presentation.timelineDate(target), cursor: "\(cursor) · \(Presentation.time(preview.position))",
                         unplayed: titles(preview.unplayed), restored: titles(preview.restored))
        }
    }
}
#endif
