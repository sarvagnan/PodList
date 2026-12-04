#if os(macOS)
import SwiftUI
import PodListDomain

struct PlaybackQueueSummary: Sendable {
    let name: String
    let countText: String
    let accessibilityValue: String

    init(name: String, count: Int) {
        self.name = name
        countText = "\(count) after current"
        accessibilityValue = "\(name), \(countText)"
    }

    @concurrent static func prepare(_ library: LibraryModel) async -> Self? {
        guard let entries = library.playlistEntries(library.state.activePlaylistId) else { return nil }
        let playlist = entries.playlist
        let firstUpcoming = playlist.cursor.flatMap(entries.index(of:)).map { $0 + 1 } ?? 0
        return Self(name: playlist.name, count: playlist.entries.count - firstUpcoming)
    }
}

struct NowPlayingQueue: SwiftUI.View {
    private struct Row: Identifiable, Sendable {
        let id: String
        let title: String
        let subtitle: String
        let artwork: URL?
        let podcast: String
        let initials: String
        let canMoveUp: Bool
        let canMoveDown: Bool
    }

    private struct Choice: Identifiable, Sendable {
        let id: String
        let name: String
        let active: Bool
    }

    private struct Contents: Sendable {
        let playlistID: String
        let summary: PlaybackQueueSummary
        let rows: [Row]
        let rowIndex: [String: Int]
        let choices: [Choice]
    }

    let library: LibraryModel
    let app: ApplicationModel
    private var editing: PlaylistEditingModel? { app.editing }
    let openPlaylist: () -> Void
    @Environment(\.libraryEditOrigin) private var origin
    @State private var contents: Contents?
    @State private var switching = false
    @State private var selected: String?

    var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.nowPlayingListBodyEvaluated?(.upNext)
        #endif
        let input = library.snapshotIdentity
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Up Next").macContentFont(.title3.weight(.semibold))
                    if let contents {
                        Text("\(contents.summary.name) · Active Playlist")
                            .macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
                    }
                }
                Spacer()
                Button(switching ? "Done" : "Switch Playlist", systemImage: switching ? "checkmark" : "music.note.list") {
                    switching.toggle()
                }
                .disabled(editing == nil || contents == nil)
                .accessibilityIdentifier("nowPlaying.switchPlaylist")
            }
            if let contents {
                if switching { playlistChoices(contents.choices) }
                else { queue(contents) }
            } else {
                ProgressView("Loading Up Next…").frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            Button("Open Active Playlist", action: openPlaylist)
                .buttonStyle(.borderless)
        }
        .padding(.horizontal, 20).padding(.vertical, 16)
        .task(id: input) {
            let next = await Self.prepare(library)
            if !Task.isCancelled {
                if contents?.playlistID != next?.playlistID { selected = nil }
                contents = next
            }
        }
    }

    @ViewBuilder private func queue(_ contents: Contents) -> some SwiftUI.View {
        Text(contents.summary.countText).macContentFont(.caption).foregroundStyle(MacReadableSecondaryStyle())
        if contents.rows.isEmpty {
            ContentUnavailableView("No Upcoming Entries", systemImage: "music.note.list")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            Table(contents.rows, selection: $selected) {
                TableColumn("Upcoming Entries") { row in
                    HStack(spacing: 8) {
                        ArtworkView(url: row.artwork, title: row.podcast, size: 28, initials: row.initials)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(row.title).fontWeight(.medium).lineLimit(1)
                            Text(row.subtitle).macContentFont(.caption)
                                .foregroundStyle(MacReadableSecondaryStyle(isSelected: selected == row.id)).lineLimit(1)
                        }
                        Spacer(minLength: 2)
                        moveButton(row, playlist: contents.playlistID, down: false)
                        moveButton(row, playlist: contents.playlistID, down: true)
                        Button { play(row.id, from: contents.playlistID) } label: {
                            MacIconLabel(title: "Play from Here", systemImage: "play.fill")
                        }
                        .buttonStyle(.borderless)
                        .accessibilityLabel("Play from Here: \(row.title)").help("Play from here")
                        .disabled(editing?.busy != false)
                    }
                    .padding(.vertical, 3)
                    .macRowActions(isSelected: selected == row.id)
                }
            }
            .tableStyle(.inset(alternatesRowBackgrounds: false))
            .contextMenu(forSelectionType: String.self) { ids in
                // A single selection owns the table's actions, including a right-click on an unselected row.
                if let id = ids.first, let index = contents.rowIndex[id] {
                    let row = contents.rows[index]
                    Button("Play from Here") { play(id, from: contents.playlistID) }
                    Button("Move Up") { move(id, in: contents.playlistID, down: false) }.disabled(!row.canMoveUp)
                    Button("Move Down") { move(id, in: contents.playlistID, down: true) }.disabled(!row.canMoveDown)
                }
            } primaryAction: { ids in
                if let id = ids.first { play(id, from: contents.playlistID) }
            }
            .scrollContentBackground(.hidden)
            .accessibilityLabel("Up Next Entries").accessibilityIdentifier("nowPlaying.queue")
        }
    }

    private func playlistChoices(_ choices: [Choice]) -> some SwiftUI.View {
        ScrollView {
            LazyVStack(spacing: 4) {
                ForEach(choices) { choice in
                    Button {
                        if choice.active { switching = false }
                        else { switchPlaylist(choice.id) }
                    } label: {
                        HStack {
                            Text(choice.name)
                            Spacer()
                            if choice.active { Image(systemName: "checkmark").accessibilityHidden(true) }
                        }
                        .frame(maxWidth: .infinity).contentShape(Rectangle()).padding(5)
                    }
                    .buttonStyle(.plain).accessibilityAddTraits(choice.active ? .isSelected : [])
                    .disabled(editing?.busy != false)
                }
            }
        }
    }

    private func moveButton(_ row: Row, playlist: String, down: Bool) -> some SwiftUI.View {
        let title = down ? "Move Down" : "Move Up"
        return Button { move(row.id, in: playlist, down: down) } label: {
            MacIconLabel(title: title, systemImage: down ? "chevron.down" : "chevron.up")
        }
        .buttonStyle(.borderless).help(title)
        .disabled(editing?.busy != false || !(down ? row.canMoveDown : row.canMoveUp))
    }

    private func play(_ id: String, from playlist: String) {
        guard let editing else { return }
        EditOrigin.start(origin) { await editing.playFromHere(playlistID: playlist, episodeID: id) }
    }

    private func move(_ id: String, in playlist: String, down: Bool) {
        guard let editing else { return }
        EditOrigin.start(origin) {
            await editing.edit(name: down ? "Move Down" : "Move Up") { state in
                guard state.activePlaylistId == playlist,
                      let list = state.playlists.first(where: { $0.id == playlist }),
                      let index = list.entries.firstIndex(where: { $0.episodeId == id }) else { return [] }
                let first = list.entries.firstIndex(where: { $0.episodeId == list.cursor }).map { $0 + 1 } ?? 0
                let adjacent = index + (down ? 1 : -1)
                guard index >= first, adjacent >= first, list.entries.indices.contains(adjacent) else { return [] }
                return EpisodeActions.move([id], in: list, to: down ? adjacent + 1 : adjacent)
            }
        }
    }

    private func switchPlaylist(_ id: String) {
        guard let editing else { return }
        EditOrigin.start(origin) {
            let changed = await editing.edit(name: "Switch Playlist", reload: true) { state in
                guard let target = state.playlists.first(where: { $0.id == id }) else { return [] }
                var changes: [Change] = [.setActivePlaylist(playlistId: id)]
                if target.cursor == nil, let first = target.entries.first {
                    changes.append(.setCursor(playlistId: id, episodeId: first.episodeId))
                }
                return changes
            }
            if changed { switching = false }
        }
    }

    @concurrent private static func prepare(_ library: LibraryModel) async -> Contents? {
        let state = library.state
        guard let lookup = library.playlistEntries(state.activePlaylistId) else { return nil }
        let playlist = lookup.playlist
        let first = playlist.cursor.flatMap(lookup.index(of:)).map { $0 + 1 } ?? 0
        let rows = playlist.entries.indices.dropFirst(first).map { index in
            let row = library.row(playlist.entries[index].episodeId)
            return Row(id: row.id, title: row.title, subtitle: "\(row.podcast) · \(row.durationText)",
                       artwork: row.artworkURL, podcast: row.podcast, initials: Presentation.initials(row.podcast),
                       canMoveUp: index > first, canMoveDown: index + 1 < playlist.entries.count)
        }
        let rowIndex = Dictionary(rows.enumerated().map { ($0.element.id, $0.offset) }, uniquingKeysWith: { first, _ in first })
        let choices = state.playlists.map { Choice(id: $0.id, name: $0.name, active: $0.id == playlist.id) }
        return Contents(playlistID: playlist.id, summary: PlaybackQueueSummary(name: playlist.name, count: rows.count),
                        rows: rows, rowIndex: rowIndex, choices: choices)
    }
}
#endif
