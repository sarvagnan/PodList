#if os(iOS)
import SwiftUI
import PodListDomain

enum PhonePlaylistPanel: Identifiable {
    case create, settings(Playlist), trash, activity(String)
    var id: String {
        switch self {
        case .create: "create"
        case .settings(let playlist): "settings/" + playlist.id
        case .trash: "trash"
        case let .activity(id): "activity/" + id
        }
    }
}

struct PhonePlaylistEditor: SwiftUI.View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    let playlist: Playlist?
    let open: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var name: String
    @State private var clear: Bool
    @State private var submitting = false
    @State private var problem: String?
    @State private var edited = false
    @State private var confirm = false

    init(app: ApplicationModel, editing: PlaylistEditingModel, playlist: Playlist?, open: @escaping (String) -> Void) {
        self.app = app
        self.editing = editing
        self.playlist = playlist
        self.open = open
        _name = State(initialValue: playlist?.name ?? "")
        _clear = State(initialValue: playlist?.clearOnPlayed ?? false)
    }

    var body: some SwiftUI.View {
        Form {
            Section {
                if playlist?.isDefault == true {
                    Text("The Default Playlist cannot be renamed or deleted.")
                } else {
                    TextField("Playlist Name", text: $name)
                        .onChange(of: name) { edited = true; validate() }
                }
                if edited, let problem { Text(problem).foregroundStyle(.red) }
            }
            Section {
                Toggle("Clear on Played", isOn: $clear)
            } footer: {
                Text("Remove Entries when they next become Played. Episodes already marked Played stay in this Playlist.")
            }
            if let playlist, !playlist.isDefault {
                Button("Delete Playlist", role: .destructive) { confirm = true }
                    .confirmationDialog("Move “\(playlist.name)” and its listening history to Trash?", isPresented: $confirm, titleVisibility: .visible) {
                        Button("Move to Trash", role: .destructive) {
                            submitting = true
                            Task {
                                defer { submitting = false }
                                if await editing.delete(playlist) { dismiss() }
                            }
                        }
                    }
            }
            if let error = editing.error { Text(error).foregroundStyle(.red) }
        }
        .onChange(of: app.library?.snapshotIdentity, initial: true) { validate() }
        .navigationTitle(playlist == nil ? "New Playlist" : "Playlist Settings")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
            ToolbarItem(placement: .confirmationAction) {
                Button(playlist == nil ? "Create" : "Save", action: save).disabled(problem != nil || editing.busy)
            }
        }
        .disabled(submitting)
        .interactiveDismissDisabled(submitting)
    }

    private func validate() {
        guard let library = app.library else { return }
        if let playlist, library.playlist(playlist.id) == nil {
            edited = true
            problem = "This Playlist is no longer available."
        } else {
            problem = playlist?.isDefault == true || playlist?.name == name ? nil
                : PlaylistNames.problem(name, playlists: library.state.playlists, excluding: playlist?.id)
        }
    }

    private func save() {
        guard !submitting else { return }
        let clean = name.trimmingCharacters(in: .whitespacesAndNewlines)
        let baseline = playlist, clear = clear
        let id = playlist?.id ?? UUID().uuidString
        submitting = true
        Task {
            defer { submitting = false }
            let saved = await editing.edit(name: baseline == nil ? "New Playlist" : "Playlist Settings") { state in
                guard let baseline else {
                    return [.createPlaylist(playlistId: id, name: clean, clearOnPlayed: clear)]
                }
                guard let current = state.playlists.first(where: { $0.id == id }) else {
                    throw FormFailure(message: "This Playlist was deleted.")
                }
                var changes: [Change] = []
                if !current.isDefault && clean != baseline.name {
                    guard current.name == baseline.name || current.name == clean else {
                        throw FormFailure(message: "This Playlist was renamed elsewhere. Reopen settings to see its new name.")
                    }
                    changes.append(.renamePlaylist(playlistId: id, name: clean))
                }
                if clear != baseline.clearOnPlayed { changes.append(.setClearOnPlayed(playlistId: id, clearOnPlayed: clear)) }
                return changes
            }
            if saved { dismiss(); if baseline == nil { open(id) } }
        }
    }
}

struct PhonePlaylistTrash: SwiftUI.View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    @Environment(\.dismiss) private var dismiss
    @State private var purge: Playlist?

    var body: some SwiftUI.View {
        List {
            Section {
                ForEach(app.library?.trash ?? [], id: \.playlist.id) { item in
                    VStack(alignment: .leading, spacing: 6) {
                        Text(item.playlist.name).font(.headline)
                        let days = app.library?.state.trashDays ?? 30
                        let expiry = Date(timeIntervalSince1970: Double(item.deletedAt) / 1000 + Double(days) * 86400)
                        Text("Expires \(expiry, style: .date)").foregroundStyle(.secondary)
                        HStack {
                            Button("Restore") { Task { _ = await editing.restore(item.playlist.id) } }
                            Spacer()
                            Button("Delete Permanently", role: .destructive) { purge = item.playlist }
                        }.buttonStyle(.borderless).disabled(editing.busy)
                    }
                }
            }
        }
        .overlay {
            if app.library?.trash.isEmpty == true {
                ContentUnavailableView("Trash Is Empty", systemImage: "trash")
            }
        }
        .safeAreaInset(edge: .bottom) { PhoneEpisodeEditStatus(app: app, editing: editing) }
        .navigationTitle("Trash")
        .toolbar { Button("Done") { dismiss() } }
        .alert("Delete “\(purge?.name ?? "")” permanently?", isPresented: Binding(get: { purge != nil }, set: { if !$0 { purge = nil } }), presenting: purge) { item in
            Button("Delete Permanently", role: .destructive) { Task { _ = await editing.deletePermanently(item.id) } }
            Button("Cancel", role: .cancel) {}
        } message: { _ in Text("Its Entries, History and Timeline cannot be recovered.") }
    }
}
#endif
