#if os(iOS)
import Observation
import SwiftUI

struct PhoneEpisodeLink: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    let swipes: EpisodeSwipeSettings
    let addToPlaylist: (BrowseEpisode) -> Void
    @Environment(\.layoutDirection) private var layout

    private struct Input: Equatable {
        let episode: BrowseEpisode
        let swipes: EpisodeSwipeSettings
        let layout: LayoutDirection
    }

    private struct Availability: Equatable {
        let canEdit: Bool
        let canPlay: Bool
        let download: EpisodeDownloadAction?
    }

    @State private var resolved: (Input, BrowseEpisodeActions)?

    var body: some View {
        let input = Input(episode: episode, swipes: swipes, layout: layout)
        let actions = resolved?.0 == input ? resolved?.1 : nil
        NavigationLink(value: episode.id) { CompactEpisodeRow(episode: episode) }
            .swipeActions(edge: .leading) { swipeButton(actions?.leading) }
            .swipeActions(edge: .trailing) { swipeButton(actions?.trailing) }
            .contextMenu { actionButtons(actions?.items ?? []) }
            .accessibilityActions { actionButtons(actions?.items ?? []) }
            .task(id: input) { await resolve(input) }
    }

    private func resolve(_ input: Input) async {
        let changes = Observations {
            let canEdit = app.editing != nil
            let download: EpisodeDownloadAction? = canEdit && app.supportsManualDownloads
                ? .primary(for: app.downloadStatus(for: input.episode.id)?.phase) : nil
            return Availability(canEdit: canEdit, canPlay: canEdit && app.playback != nil, download: download)
        }
        var previous: Availability?
        for await availability in changes {
            guard !Task.isCancelled else { return }
            // Download progress can change without changing any command.
            guard availability != previous else { continue }
            previous = availability
            resolved = (input, BrowseEpisodeActions(episode: input.episode, settings: input.swipes, layout: input.layout,
                canEdit: availability.canEdit, canPlay: availability.canPlay, download: availability.download))
        }
    }

    @ViewBuilder private func swipeButton(_ item: BrowseEpisodeActions.Item?) -> some View {
        if let item {
            EpisodeSwipeButton(label: item.label) { perform(item) }
        }
    }

    private func actionButtons(_ items: [BrowseEpisodeActions.Item]) -> some View {
        ForEach(items) { item in
            Button { perform(item) } label: { Label(item.label.title, systemImage: item.label.symbol) }
        }
    }

    private func perform(_ item: BrowseEpisodeActions.Item) {
        guard let editing = app.editing, resolved?.0.episode == episode,
              resolved?.1.items.contains(item) == true else { return }
        switch item.id {
        case .play:
            guard app.playback != nil else { return }
            Task {
                if let playlistID = episode.playlistID {
                    await editing.playFromHere(playlistID: playlistID, episodeID: episode.id)
                } else {
                    await editing.add([episode.id], placement: .now)
                }
            }
        case .star:
            Task { await editing.setStar([episode.id], starred: !episode.starred) }
        case .markPlayed:
            Task { await editing.markPlayed([episode.id], played: !episode.played) }
        case .addToPlaylist:
            addToPlaylist(episode)
        case .download:
            let action = EpisodeDownloadAction.primary(for: app.downloadStatuses[episode.id]?.phase)
            guard app.supportsManualDownloads, action.swipeLabel == item.label else { return }
            action.perform([episode.id], app: app)
        case .none:
            break
        }
    }
}

struct PhoneAddToPlaylist: View {
    let episode: BrowseEpisode
    let playlists: [BrowseItem]
    let editing: PlaylistEditingModel
    @Environment(\.dismiss) private var dismiss
    @State private var target: Destination?
    @State private var submitted = false

    var body: some View {
        NavigationStack {
            Form {
                Section(episode.title) {
                    Picker("Playlist", selection: $target) {
                        ForEach(playlists) { playlist in
                            Text(playlist.title).tag(Optional(playlist.destination))
                        }
                    }
                    .disabled(editing.busy)
                    if submitted, let error = editing.error { Text(error).foregroundStyle(.red) }
                }
            }
            .navigationTitle("Add to Playlist")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel") { dismiss() }.disabled(editing.busy)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Add", action: submit).disabled(target == nil || editing.busy)
                }
            }
            .onChange(of: playlists, initial: true) {
                if !playlists.contains(where: { $0.destination == target }) {
                    target = (playlists.first { $0.active } ?? playlists.first)?.destination
                }
            }
        }
        .interactiveDismissDisabled(editing.busy)
    }

    private func submit() {
        guard case let .playlist(id) = target, !editing.busy else { return }
        submitted = true
        Task {
            if await editing.add([episode.id], to: id, placement: .last) != nil { dismiss() }
        }
    }
}

/// The same named session Undo and Redo used by the Mac's Library status row.
struct PhoneEpisodeEditStatus: View {
    let app: ApplicationModel
    let editing: PlaylistEditingModel
    @State private var undoTitle: String?
    @State private var redoTitle: String?

    private var canRetryDownload: Bool { editing.error == nil && app.downloadError != nil }

    var body: some View {
        VStack(spacing: 0) {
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
            Button(undoTitle) { Task { await editing.reverse() } }.disabled(editing.busy).frame(minHeight: 44)
        }
        if let redoTitle {
            Button(redoTitle) { Task { await editing.reverse(redo: true) } }.disabled(editing.busy).frame(minHeight: 44)
        }
    }
}
#endif
