#if os(macOS)
import SwiftUI
import PodListDomain

struct NewPlaylistSheet: SwiftUI.View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let origin: EditOrigin?
    let created: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @FocusState private var focused: Bool
    @State private var nameValidation = FormValidationVisibility()
    private var name: Binding<String> { Binding(get: { editing.drafts["new/name"] }, set: { nameValidation.edited(from: editing.drafts["new/name"], to: $0); editing.drafts["new/name"] = $0 }) }
    var body: some SwiftUI.View {
        let problem = problem
        PodListSheet(title: "New Playlist", width: 420, actionTitle: "Create Playlist",
                     actionEnabled: problem == nil && !editing.busy, cancelEnabled: !editing.busy,
                     cancel: { dismiss() }, action: submit) {
            VStack(alignment: .leading, spacing: 16) {
                LabeledContent("Name") {
                    TextField("Playlist Name", text: name).labelsHidden().disabled(editing.busy).focused($focused).onSubmit { submit() }
                }
                if let problem = nameValidation.message(problem) { Text(problem).foregroundStyle(Color.podListError).macContentFont(.caption) }
            }
        } status: {
            EditingFeedback(editing: editing, retry: submit, reservesSpace: false)
        }.interactiveDismissDisabled(editing.busy).task { focused = true }
            .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
                .cancel: editing.busy ? nil : { dismiss() },
                .createPlaylist: problem == nil && !editing.busy ? { submit() } : nil
            ].compactMapValues { $0 }))
            .onChange(of: nameValidation.message(problem)) { _, message in editing.announcements.error(message) }
            #if DEBUG || PODLIST_UI_TOUR
            .tourWindowResponse(.playlist)
            #endif
    }
    private var problem: String? { PlaylistNames.problem(name.wrappedValue, playlists: app.library?.state.playlists ?? []) }
    private func submit() {
        nameValidation.submitted()
        guard problem == nil, !editing.busy else { return }
        EditOrigin.start(origin) { if let id = await editing.create(name: name.wrappedValue) { editing.drafts.remove("new/name"); created(id) } }
    }
}

struct AddPlaylistSheet: SwiftUI.View {
    let ids: [String]
    let preferNew: Bool
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let origin: EditOrigin?
    private let preserveActiveCursor: Bool
    var cancelled: (() -> Void)? = nil
    let done: () -> Void
    @State private var target = ""
    @State private var attemptedPlacement: Placement = .last
    @State private var nameValidation = FormValidationVisibility()
    @Environment(\.dismiss) private var dismiss
    @StateObject private var draftPrefix: SheetState<String>
    private var prefix: String { draftPrefix.value }
    init(ids: [String], preferNew: Bool, app: ApplicationModel, editing: PlaylistEditingModel,
         origin: EditOrigin?, preserveActiveCursor: Bool = false, cancelled: (() -> Void)? = nil, done: @escaping () -> Void) {
        self.ids = ids; self.preferNew = preferNew; self.app = app; self.editing = editing
        self.origin = origin; self.preserveActiveCursor = preserveActiveCursor; self.cancelled = cancelled; self.done = done
        _draftPrefix = StateObject(wrappedValue: SheetState("add/" + ((try? JSONEncoder().encode(ids))?.base64EncodedString() ?? "")))
    }
    private var name: Binding<String> { Binding(get: { editing.drafts[prefix + "/name"] }, set: { nameValidation.edited(from: editing.drafts[prefix + "/name"], to: $0); editing.drafts[prefix + "/name"] = $0; editing.drafts[prefix + "/open"] = "true" }) }
    private var playlists: [Playlist] { app.library?.state.playlists ?? [] }
    private var problem: String? {
        target == "new" ? PlaylistNames.problem(name.wrappedValue, playlists: playlists) : playlists.contains(where: { $0.id == target }) ? nil : "Choose a Playlist."
    }
    var body: some SwiftUI.View {
        let problem = problem
        fields(problem: problem)
        .interactiveDismissDisabled(editing.busy)
        .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [
            .cancel: editing.busy ? nil : { if let cancelled { cancelled() } else { dismiss() } },
            .playNow: problem == nil && !editing.busy ? { submit(.now) } : nil,
            .playNext: problem == nil && !editing.busy ? { submit(.next) } : nil,
            .playLast: problem == nil && !editing.busy ? { submit(.last) } : nil
        ].compactMapValues { $0 }))
        .onChange(of: nameValidation.message(problem)) { _, message in editing.announcements.error(message) }
        .onAppear {
            target = editing.drafts.addTarget(prefix: prefix, active: app.library?.state.activePlaylistId ?? "", playlists: playlists, preferNew: preferNew)
        }
    }
    private func fields(problem: String?) -> some SwiftUI.View {
        PodListSheet(title: "Add \(CountText.format(ids.count, .episode)) to a Playlist", width: 540,
                     actionTitle: "Add", actionEnabled: problem == nil && !editing.busy,
                     cancelEnabled: !editing.busy, cancel: { if let cancelled { cancelled() } else { dismiss() } },
                     action: { submit(.last) }) {
            VStack(alignment: .leading, spacing: 16) {
                Picker("Playlist", selection: Binding(get: { target }, set: { target = $0; editing.drafts[prefix + "/target"] = $0; editing.drafts[prefix + "/open"] = "true" })) {
                    ForEach(playlists, id: \.id) { playlist in
                        Text(playlist.name + (playlist.id == app.library?.state.activePlaylistId ? " (Active)" : "")).tag(playlist.id)
                    }
                    Divider()
                    Text("New Playlist…").tag("new")
                }
                Text("Add places the Episodes at the end of the Playlist.")
                    .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    .fixedSize(horizontal: false, vertical: true)
                if target == "new" {
                    LabeledContent("Name") {
                        TextField("Playlist Name", text: name).labelsHidden().disabled(editing.busy).onSubmit { submit(.last) }
                    }
                    if let problem = nameValidation.message(problem) { Text(problem).macContentFont(.caption).foregroundStyle(Color.podListError) }
                }
            }
        } status: {
            EditingFeedback(editing: editing, retry: { submit(attemptedPlacement) }, reservesSpace: false)
        } secondary: {
            Button("Play Now") { submit(.now) }.disabled(problem != nil || editing.busy)
            Button("Play Next") { submit(.next) }.disabled(problem != nil || editing.busy)
        }
    }
    private func submit(_ placement: Placement) {
        attemptedPlacement = placement
        nameValidation.submitted()
        guard problem == nil, !editing.busy else { return }
        EditOrigin.start(origin) {
            if await editing.add(ids, to: target == "new" ? nil : target, newName: target == "new" ? name.wrappedValue : nil, placement: placement,
                                 preserveActiveCursor: preserveActiveCursor) != nil {
                editing.drafts.remove(prefix + "/name"); editing.drafts.remove(prefix + "/target"); editing.drafts.remove(prefix + "/open"); done()
            }
        }
    }
}

struct PlaylistSettingsSheet: SwiftUI.View {
    let id: String
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let presentation: PlaylistPresentation
    let origin: EditOrigin?
    let done: () -> Void
    @FocusState private var focused: Bool
    @State private var draft: PlaylistSettingsDraft?
    @State private var retrySave = false
    private var playlist: Playlist? { app.library?.playlist(id) }
    private var trashedPlaylist: Playlist? { app.library?.trash.first { $0.playlist.id == id }?.playlist }
    private var isDeleted: Bool { trashedPlaylist != nil }
    private var name: Binding<String> { Binding(get: { draft?.name ?? playlist?.name ?? "" }, set: { value in
        guard var updated = draft else { return }; updated.name = value
        editing.drafts.stage(updated); draft = updated
    }) }
    private var stagedNameProblem: String? {
        guard let stagedName = draft?.name, playlist?.isDefault == false else { return nil }
        return PlaylistNames.problem(stagedName, playlists: app.library?.state.playlists ?? [], excluding: id)
    }
    private var canSave: Bool { playlist != nil && draft != nil && stagedNameProblem == nil && !editing.busy }
    private var settingsSheet: some SwiftUI.View {
        let action: () -> Void = isDeleted ? done : apply
        let retry: (() -> Void)?
        if retrySave { retry = { apply() } }
        else { retry = nil }
        return PodListSheet(title: "Playlist Settings", width: 500, actionTitle: isDeleted ? "Close" : "Save",
                     actionEnabled: isDeleted ? !editing.busy : canSave,
                     cancelTitle: isDeleted ? nil : "Cancel", cancelEnabled: !editing.busy,
                     cancel: dismissSettings, action: action) {
            if let trashedPlaylist {
                Text("“\(trashedPlaylist.name)” is in the Trash. To change its settings, restore it first. Your edits below come back when you do.")
                    .fixedSize(horizontal: false, vertical: true)
            }
            settingsFields
        } status: {
            EditingFeedback(editing: editing, retry: retry, reservesSpace: false)
        } secondary: {
            if isDeleted {
                Button("Restore Playlist", action: restorePlaylist).disabled(editing.busy)
            } else if playlist?.isDefault == false {
                Button("Delete Playlist", role: .destructive, action: deletePlaylist).disabled(editing.busy)
            }
        }
    }

    var body: some SwiftUI.View {
        settingsSheet
        .interactiveDismissDisabled(editing.busy)
        .onExitCommand { if !editing.busy { dismissSettings() } }
        .background {
            if isDeleted {
                Button("Close", action: done).keyboardShortcut(.cancelAction).disabled(editing.busy)
                    .opacity(0).frame(width: 0, height: 0).accessibilityHidden(true).focusable(false)
            }
        }
        .onChange(of: isDeleted) { _, deleted in if deleted { focused = false } }
        .onAppear {
            if draft == nil, let playlist {
                let restored = editing.drafts.playlistSettings(playlist)
                if editing.drafts["rename-open/\(id)"] == "true", !playlist.isDefault { focused = true }
                editing.drafts.stage(restored); draft = restored
                editing.drafts.remove("rename/\(id)"); editing.drafts.remove("rename-open/\(id)")
            }
        }
        .focusedSceneValue(\.podListPanelActions, panelActions)
        .onChange(of: presentation.settingsRequest) { _, request in
            guard let request, request.playlistID == id else { return }
            switch request.action {
            case .rename:
                if playlist?.isDefault == false, !editing.busy { focused = true }
            case .delete: deletePlaylist()
            case .restore: restorePlaylist()
            }
        }
        .onChange(of: stagedNameProblem) { _, message in editing.announcements.error(message) }
    }
    private var panelActions: MenuActionContext {
        var actions: [MenuAction: () -> Void] = [:]
        if !editing.busy {
            if isDeleted { actions[.close] = done }
            else {
                actions[.cancel] = dismissSettings
                if canSave { actions[.save] = apply }
            }
        }
        return MenuActionContext(actions: actions)
    }
    @ViewBuilder private var settingsFields: some SwiftUI.View {
        if let playlist = playlist ?? trashedPlaylist {
            VStack(alignment: .leading, spacing: 16) {
                LabeledContent("Name") {
                    VStack(alignment: .leading, spacing: 10) {
                        TextField("Playlist Name", text: name).labelsHidden().disabled(playlist.isDefault)
                            .focused($focused).onSubmit { apply() }
                        if let stagedNameProblem { Text(stagedNameProblem).macContentFont(.caption).foregroundStyle(Color.podListError) }
                        if playlist.isDefault {
                            Text("The Default Playlist cannot be renamed or deleted.").macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle()).fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                Toggle("Clear on Played", isOn: Binding(get: { draft?.clearOnPlayed ?? playlist.clearOnPlayed }, set: { value in
                    guard var updated = draft else { return }; updated.clearOnPlayed = value
                    editing.drafts.stage(updated); draft = updated
                }))
                Text("When Clear on Played is on, Entries leave this Playlist when their Episode next becomes Played. Turning it on does not remove Entries whose Episodes are already Played.").macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle()).fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 420, alignment: .leading)
            }.disabled(editing.busy || isDeleted)
        } else { Text("Playlist unavailable.") }
    }
    private func deletePlaylist() {
        guard let playlist, !playlist.isDefault, !editing.busy else { return }
        retrySave = false
        EditOrigin.start(origin) { _ = await editing.delete(playlist) }
    }
    private func restorePlaylist() {
        guard isDeleted, !editing.busy else { return }
        retrySave = false
        EditOrigin.start(origin) { _ = await editing.restore(id) }
    }
    private func dismissSettings() {
        if !isDeleted { editing.drafts.discardPlaylistSettings(id) }
        done()
    }
    private func apply() {
        guard canSave, let draft, let playlist else { return }
        retrySave = true
        EditOrigin.start(origin) {
            let saved = await draft.apply(playlistName: playlist.name, using: editing)
            if saved { editing.drafts.discardPlaylistSettings(id); done() }
        }
    }
}

struct PlaylistTrashView: SwiftUI.View {
    @Environment(\.libraryEditOrigin) private var origin
    let library: LibraryModel
    let editing: PlaylistEditingModel
    let search: String
    @Binding var selectedIDs: Set<String>
    @State private var deleting: Playlist?
    @Binding var scrollAnchor: RowAnchor?
    private var selection: String? { selectedIDs.first }
    private var selectionBinding: Binding<String?> {
        Binding(get: { selection }, set: { selectedIDs = $0.map { [$0] } ?? [] })
    }
    var body: some SwiftUI.View {
        let items = library.trash(search: search)
        VStack(alignment: .leading) {
            if library.trash.isEmpty {
                PodListEmptyState("Trash Is Empty", systemImage: "trash", description: "Deleted Playlists are kept for \(CountText.format(library.state.trashDays ?? 30, .day)), together with their History and Listening Timeline.")
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                Text("Deleted Playlists are kept for \(CountText.format(library.state.trashDays ?? 30, .day)), together with their History and Listening Timeline.")
                    .macContentFont(.subheadline).foregroundStyle(MacReadableSecondaryStyle()).padding(.vertical, 12).padding(.horizontal, 14)
                List(items, id: \.playlist.id, selection: selectionBinding) { item in
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text(item.playlist.name).macContentFont(.headline)
                            Text("\(CountText.format(item.playlist.entries.count, .entry)) · Deleted \(Date(timeIntervalSince1970: Double(item.deletedAt) / 1000).formatted(date: .abbreviated, time: .omitted))").foregroundStyle(MacReadableSecondaryStyle(isSelected: selection == item.playlist.id))
                        }
                        Spacer()
                        Button("Restore") { EditOrigin.start(origin) { _ = await editing.restore(item.playlist.id) } }
                            .accessibilityLabel("Restore Playlist \(item.playlist.name)").disabled(editing.busy)
                    }.padding(.vertical, 4).tag(item.playlist.id)
                    .contextMenu {
                        Button("Restore") { EditOrigin.start(origin) { _ = await editing.restore(item.playlist.id) } }.disabled(editing.busy)
                        Button("Delete Permanently…", role: .destructive) { confirmDeletion(item.playlist) }.disabled(editing.busy)
                    }
                }
                .playbackBarScrollClearance()
                .typeSelectingRows(items
                    .map { TypeSelectionRow(id: $0.playlist.id, title: $0.playlist.name) }, selection: selectionBinding, anchor: $scrollAnchor)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .focusedSceneValue(\.podListRestore, restoreAction)
        .focusedSceneValue(\.podListDeletePermanently, deletePermanentlyAction)
        .focusedSceneValue(\.podListPanelActions, deleting == nil ? nil : MenuActionContext(actions: [
            .cancel: { deleting = nil }, .deletePermanently: editing.busy ? nil : { deleteConfirmed() }
        ].compactMapValues { $0 }))
        .confirmationDialog("Delete “\(deleting?.name ?? "Playlist")” Permanently?", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible) {
            Button("Delete Permanently", role: .destructive, action: deleteConfirmed)
            Button("Cancel", role: .cancel) { deleting = nil }
        } message: {
            Text("This removes the Playlist, its History and Listening Timeline from Trash. This cannot be undone. Episodes and the permanent Listening Log are kept.")
        }
    }
    private func deleteConfirmed() {
        if let id = deleting?.id { Task { await editing.deletePermanently(id) } }
        deleting = nil
    }
    private func confirmDeletion(_ playlist: Playlist) {
        guard !editing.busy else { return }
        deleting = playlist
    }
    private var deletePermanentlyAction: (() -> Void)? {
        guard !editing.busy, deleting == nil, let playlist = selectedPlaylist else { return nil }
        return { confirmDeletion(playlist) }
    }
    private var selectedPlaylist: Playlist? {
        TrashSelectionAction.playlist(in: library, selection: selection, search: search, busy: editing.busy)
    }
    private var restoreAction: (() -> Void)? {
        guard deleting == nil, let id = selectedPlaylist?.id else { return nil }
        return { EditOrigin.start(origin) { _ = await editing.restore(id) } }
    }
}
#endif
