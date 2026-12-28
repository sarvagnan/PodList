#if os(iOS)
import Observation
import enum PodListDomain.Placement
import enum PodListDomain.PlaylistNames
import enum PodListDomain.PlaylistPlay
import SwiftUI

struct PhoneEpisodeLink: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    let swipes: EpisodeSwipeSettings
    let open: () -> Void
    let perform: (BrowseEpisodeActions.Item) -> Void

    var body: some View {
        HStack(spacing: 4) {
            Button(action: open) {
                VStack(alignment: .leading) {
                    CompactEpisodeRow(episode: episode, download: app.downloadStatus(for: episode.id)?.phase)
                    if let id = episode.playlistID, let library = app.library,
                       let entry = library.memberships(episode.id).first(where: { $0.id == id }) {
                        HStack {
                            if library.playlist(id)?.cursor == episode.id {
                                Text(library.state.activePlaylistId == id ? "Current" : "Resume Here").bold()
                            }
                            Text("Position \(Presentation.time(entry.position))")
                                .monospacedDigit()
                        }.font(.caption).foregroundStyle(.secondary)
                    }
                }.contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            Button {
                perform(.init(id: .addToPlaylist, label: .add))
            } label: {
                Image(systemName: "plus").font(.title3).frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("Add to Playlist, \(episode.title)")
            .disabled(app.editing?.busy != false)
        }
        .modifier(EpisodeRowActions(app: app, episode: episode, swipes: swipes, perform: perform))
    }
}

/// A multi-selection changes the context menu only. Swipes and accessibility actions target this row.
struct EpisodeRowActions: ViewModifier {
    let app: ApplicationModel
    let episode: BrowseEpisode
    let swipes: EpisodeSwipeSettings
    var batch: [String]? = nil
    let perform: (BrowseEpisodeActions.Item) -> Void
    @Environment(\.layoutDirection) private var layout
    private var playlistPlay: PlaylistPlay { app.playChoices.playlistPlay }

    private struct Input: Equatable {
        let episode: BrowseEpisode
        let swipes: EpisodeSwipeSettings
        let layout: LayoutDirection
        let playlistPlay: PlaylistPlay
    }

    private struct Availability: Equatable {
        let canEdit: Bool
        let canPlay: Bool
        let download: EpisodeDownloadAction?
    }

    @State private var resolved: (Input, BrowseEpisodeActions)?

    func body(content: Content) -> some View {
        let input = Input(episode: episode, swipes: swipes, layout: layout, playlistPlay: playlistPlay)
        let actions = resolved?.0 == input ? resolved?.1 : nil
        content
            .swipeActions(edge: .leading) { swipeButton(actions?.leading) }
            .swipeActions(edge: .trailing) { swipeButton(actions?.trailing) }
            .contextMenu {
                if let batch { batchActions(batch) } else { actionButtons(actions?.items ?? []) }
            }
            .accessibilityActions { actionButtons(actions?.items ?? []) }
            .task(id: input) { await resolve(input) }
    }

    @ViewBuilder private func batchActions(_ ids: [String]) -> some View {
        if let editing = app.editing {
            Section("\(ids.count) Episodes") {
                Button("Star", systemImage: "star") { Task { await editing.setStar(ids, starred: true) } }
                Button("Unstar", systemImage: "star.slash") { Task { await editing.setStar(ids, starred: false) } }
                Button("Mark Played", systemImage: "checkmark.circle") { Task { await editing.markPlayed(ids, played: true) } }
                Button("Mark Unplayed", systemImage: "circle") { Task { await editing.markPlayed(ids, played: false) } }
                if let id = episode.playlistID {
                    Button("Remove from Playlist", systemImage: "minus.circle", role: .destructive) {
                        Task { await editing.remove(ids, playlistID: id) }
                    }
                }
            }
        }
    }

    @ViewBuilder private var entryActions: some View {
        if let id = episode.playlistID, let editing = app.editing, let lookup = app.library?.playlistEntries(id) {
            if playlistPlay != .keep, app.playback != nil {
                Button(EpisodeSwipeLabel.playFromHere.title, systemImage: EpisodeSwipeLabel.playFromHere.symbol) {
                    Task { await editing.playFromHere(playlistID: id, episodeID: episode.id) }
                }
            }
            if lookup.canMove([episode.id], down: false) {
                Button("Move Up", systemImage: "arrow.up") { Task { await editing.move([episode.id], playlistID: id, down: false) } }
            }
            if lookup.canMove([episode.id], down: true) {
                Button("Move Down", systemImage: "arrow.down") { Task { await editing.move([episode.id], playlistID: id, down: true) } }
            }
            Button("Remove from Playlist", systemImage: "minus.circle", role: .destructive) {
                Task { await editing.remove([episode.id], playlistID: id) }
            }
        }
    }

    private func resolve(_ input: Input) async {
        let changes = Observations {
            let commands = PhoneEpisodeCommands(editing: app.editing, playback: app.playback)
            let download: EpisodeDownloadAction? = commands.canEdit && app.supportsManualDownloads && !input.episode.isPlaceholder
                ? .primary(for: app.downloadStatus(for: input.episode.id)?.phase) : nil
            return Availability(canEdit: commands.canEdit, canPlay: commands.canPlay, download: download)
        }
        var previous: Availability?
        for await availability in changes {
            guard !Task.isCancelled else { return }
            // Download progress can change without changing any command.
            guard availability != previous else { continue }
            previous = availability
            resolved = (input, BrowseEpisodeActions(episode: input.episode, settings: input.swipes, layout: input.layout,
                canEdit: availability.canEdit, canPlay: availability.canPlay, download: availability.download,
                playlistPlay: input.playlistPlay))
        }
    }

    @ViewBuilder private func swipeButton(_ item: BrowseEpisodeActions.Item?) -> some View {
        if let item {
            EpisodeSwipeButton(label: item.label) { perform(item) }
        }
    }

    @ViewBuilder private func actionButtons(_ items: [BrowseEpisodeActions.Item]) -> some View {
        ForEach(items) { item in
            Button { perform(item) } label: { Label(item.label.title, systemImage: item.label.symbol) }
        }
        entryActions
    }
}

struct PhoneAddToPlaylist: View {
    let episode: BrowseEpisode
    let playlists: [BrowseItem]
    let library: LibraryModel?
    let editing: PlaylistEditingModel
    var batch: [String]? = nil
    var added: (() -> Void)? = nil
    @Environment(\.dismiss) private var dismiss
    private enum Target: Equatable { case existing(Destination), new }
    @State private var target: Target?
    @State private var name = ""
    @State private var nameProblem: String?
    @State private var submissionFailure: String?
    @State private var submitting = false
    @FocusState private var naming: Bool
    @State private var isCurrent = false

    private func checkCursor() {
        guard case let .existing(.playlist(id)) = target else { isCurrent = false; return }
        isCurrent = (batch?.count ?? 1) == 1 && library?.playlist(id)?.cursor == episode.id
    }

    private func validateName() {
        nameProblem = PlaylistNames.problem(name, playlists: library?.state.playlists ?? [])
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    if let batch, batch.count > 1 { Text("\(batch.count) Episodes in list order") }
                    else { CompactEpisodeRow(episode: episode) }
                }
                Section("Playlist") {
                    ForEach(playlists) { playlist in
                        choice(.existing(playlist.destination), title: playlist.title, active: playlist.active)
                    }
                    choice(.new, title: "New Playlist", active: false)
                    if target == .new {
                        TextField("Playlist Name", text: $name).focused($naming)
                            .onChange(of: name, initial: true) {
                                submissionFailure = nil
                                validateName()
                            }
                        if !name.isEmpty, let nameProblem { Text(nameProblem).foregroundStyle(.red) }
                    }
                }
                Section {
                    if isCurrent {
                        Text("Already current in this Playlist").foregroundStyle(.secondary)
                    } else {
                        Button("Play Next", systemImage: "text.insert") { submit(.next) }
                        Button("Play Last", systemImage: "text.append") { submit(.last) }
                    }
                    if batch == nil { Button("Play Now", systemImage: "play.fill") { submit(.now) } }
                } footer: {
                    if let submissionFailure { Text(submissionFailure).foregroundStyle(.red) }
                    else if batch == nil { Text("Play Now switches to the selected Playlist.") }
                }
                .disabled(target == nil || (target == .new && (name.isEmpty || nameProblem != nil)))
            }
            .disabled(submitting || editing.busy)
            .navigationTitle("Add to Playlist")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }.disabled(submitting)
                }
            }
            .onChange(of: target) { checkCursor() }
            .onChange(of: library?.snapshotIdentity) {
                checkCursor()
                if target == .new { validateName() }
            }
            .onChange(of: playlists, initial: true) {
                if target == nil, let initial = playlists.first(where: { $0.active }) ?? playlists.first {
                    target = .existing(initial.destination)
                } else if case let .existing(destination) = target, !playlists.contains(where: { $0.destination == destination }) {
                    target = nil
                    submissionFailure = "That Playlist is no longer available. Choose another."
                }
            }
        }
        .interactiveDismissDisabled(submitting)
    }

    private func choice(_ value: Target, title: String, active: Bool) -> some View {
        Button {
            target = value
            submissionFailure = nil
            naming = value == .new
        } label: {
            HStack {
                Label(title, systemImage: value == .new ? "plus" : "music.note.list")
                if active { Text("Active").font(.caption).foregroundStyle(.secondary) }
                Spacer()
                if target == value { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
            }
            .contentShape(Rectangle())
        }
        .foregroundStyle(.primary)
        .accessibilityAddTraits(target == value ? .isSelected : [])
    }

    private func submit(_ placement: Placement) {
        guard let target, !submitting else { return }
        let id: String?
        switch target {
        case let .existing(.playlist(value)): id = value
        case .new: id = nil
        default: return
        }
        submitting = true
        submissionFailure = nil
        Task {
            defer { submitting = false }
            guard !editing.busy else {
                submissionFailure = PhoneEpisodeCommands.busyMessage
                return
            }
            if await editing.add(batch ?? [episode.id], to: id, newName: id == nil ? name : nil,
                                 placement: placement, preserveTargetCursor: true) != nil {
                added?()
                dismiss()
            } else {
                submissionFailure = editing.error ?? "The Episode could not be added. Try again."
            }
        }
    }
}

/// The same named session Undo and Redo used by the Mac's Library status row.
struct PhoneEpisodeEditStatus: View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    @State private var notice: String?
    @State private var undoTitle: String?
    @State private var redoTitle: String?

    private var canRetryDownload: Bool { editing.error == nil && app.downloadError != nil }

    var body: some View {
        VStack(spacing: 0) {
            if let notice { Text(notice).padding(.horizontal).padding(.top, 6) }
            if let error = editing.error ?? app.downloadError {
                Text(error).foregroundStyle(.red).frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal).padding(.top, 8)
            }
            if undoTitle != nil || redoTitle != nil || editing.canRetry || canRetryDownload {
                ViewThatFits(in: .horizontal) {
                    HStack { buttons }
                    VStack { buttons }
                }
            }
        }
        .font(.footnote)
        .buttonStyle(.borderless)
        .frame(maxWidth: .infinity)
        .background(.bar)
        .task(id: editing.feedbackNotice?.id) {
            guard let feedback = editing.feedbackNotice, feedback.expiresAt > Date() else { notice = nil; return }
            notice = feedback.message
            do { try await Task.sleep(for: .seconds(max(0, feedback.expiresAt.timeIntervalSinceNow))) } catch { return }
            notice = nil
        }
        .onChange(of: editing.history.undo?.id, initial: true) { _, id in
            undoTitle = id == nil ? nil : editing.undoTitle
        }
        .onChange(of: editing.history.redo?.id, initial: true) { _, id in
            redoTitle = id == nil ? nil : editing.redoTitle
        }
    }

    @ViewBuilder private var buttons: some View {
        if editing.canRetry {
            Button("Retry") { Task { await editing.retryFailure() } }.frame(minHeight: 44)
        } else if canRetryDownload {
            Button("Retry Download") { app.retryDownloadFailure() }.frame(minHeight: 44)
        }
        if let undoTitle {
            Button { Task { await editing.reverse() } } label: {
                Text(undoTitle).frame(minHeight: 44).contentShape(Rectangle())
            }.disabled(editing.busy)
        }
        if let redoTitle {
            Button { Task { await editing.reverse(redo: true) } } label: {
                Text(redoTitle).frame(minHeight: 44).contentShape(Rectangle())
            }.disabled(editing.busy)
        }
    }
}
#endif
