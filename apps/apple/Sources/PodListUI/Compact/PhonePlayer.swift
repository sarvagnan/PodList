#if os(iOS)
import PodListData
import enum PodListDomain.Change
import SwiftUI
import AVKit

struct PhonePlayerBar: View {
    let playback: PlaybackController
    let playlist: String?
    let open: () -> Void

    var body: some View {
        if let metadata = playback.metadata {
            HStack(spacing: 4) {
                Button(action: open) {
                    HStack(spacing: 10) {
                        CompactArtwork(url: metadata.artwork, size: .standard).frame(width: 36)
                        VStack(alignment: .leading, spacing: 1) {
                            ViewThatFits(in: .horizontal) {
                                Text(metadata.title).fixedSize()
                                Text(metadata.title).font(.caption.bold()).lineLimit(1)
                            }
                            .font(.subheadline.weight(.semibold))
                            HStack(spacing: 6) {
                                if let playlist { Text(playlist) }
                                Text(playback.positionText.elapsed).monospacedDigit().layoutPriority(1)
                            }
                            .font(.caption.weight(.medium)).foregroundStyle(Color(uiColor: .label))
                        }
                        .lineLimit(1)
                        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                        Spacer(minLength: 0)
                    }
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Now Playing, \(metadata.title)")
                .accessibilityValue("\(playlist ?? metadata.podcast), \(playback.positionText.elapsed)")
                Button { playback.skip(-15) } label: {
                    Image(systemName: "gobackward.15").frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .accessibilityLabel("Back 15 Seconds")
                Button { playback.toggle() } label: {
                    Image(systemName: playback.wantsPlayback ? "pause.fill" : "play.fill")
                        .font(.title3).frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(playback.wantsPlayback ? "Pause" : "Play")
                Button { playback.skip(30) } label: {
                    Image(systemName: "goforward.30").frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .accessibilityLabel("Forward 30 Seconds")
            }
            .padding(.horizontal, 12)
            .overlay(alignment: .bottom) { PhonePositionLine(playback: playback) }
        }
    }
}

private struct PhonePositionLine: View {
    let playback: PlaybackController

    var body: some View {
        if let duration = playback.seekDuration, duration > 0 {
            ProgressView(value: min(duration, max(0, playback.display?.position ?? 0)), total: duration)
                .progressViewStyle(.linear).scaleEffect(x: 1, y: 0.5).padding(.horizontal, 20)
                .accessibilityHidden(true).allowsHitTesting(false)
        }
    }
}

struct PhonePlayerDrawer: View {
    let app: ApplicationModel
    let playback: PlaybackController
    let playlist: BrowseItem?
    let playlists: [BrowseItem]
    @State private var count = 0
    @State private var adding: BrowseEpisode?
    @State private var current: BrowseEpisode?
    @State private var path: [Route] = []
    private enum Route: Hashable { case entries, details(BrowseEpisode) }
    @Environment(\.dismiss) private var dismiss
    @Environment(\.verticalSizeClass) private var height
    @State private var upcoming: [BrowseEpisode]?
    @State private var failed = false

    private struct Request: Equatable {
        let target: PlaybackQueueTarget?
        let library: LibraryProjectionIdentity?
    }

    var body: some View {
        NavigationStack(path: $path) {
            ScrollView {
                VStack(spacing: 16) {
                    CompactNowPlaying(playback: playback, artworkWidth: height == .compact ? 96 : 260)
                    controls
                    if let current {
                        Button { path.append(.details(current)) } label: {
                            Label("Episode Details", systemImage: "info.circle")
                                .frame(minHeight: 44).contentShape(Rectangle())
                        }
                    }
                    if let playlist {
                        Button { path.append(.entries) } label: {
                            Label("Open \(playlist.title)", systemImage: "music.note.list")
                                .frame(minHeight: 44).contentShape(Rectangle())
                        }
                        .buttonStyle(.bordered)
                    }
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Up Next (\(count))").font(.headline)
                        if let upcoming {
                            if upcoming.isEmpty { Text("End of Playlist").foregroundStyle(.secondary) }
                            ForEach(upcoming) { episode in
                                upcomingRow(episode)
                            }
                        } else if failed {
                            Text("Queue Unavailable").foregroundStyle(.secondary)
                        } else { ProgressView() }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading).padding()
                }
            }
            .navigationDestination(for: Route.self) { route in
                switch route {
                case .entries:
                    if let playlist, case let .playlist(id) = playlist.destination {
                        PhoneQueueEntries(app: app, id: id, title: playlist.title, select: { path.append(.details($0)) })
                            .id(id).toolbar { switcher }
                    }
                case let .details(row):
                    PhoneEpisodeDetails(app: app, episode: row, add: { adding = row }) {
                        Task {
                            if let editing = app.editing, let id = row.playlistID,
                               await editing.playFromHere(playlistID: id, episodeID: row.id) { path = [] }
                        }
                    }
                }
            }
            .navigationTitle("Now Playing")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) { switcher }
                ToolbarItem(placement: .topBarTrailing) { Button("Close", systemImage: "xmark") { dismiss() } }
            }
        }
        .safeAreaInset(edge: .bottom) {
            if let editing = app.editing { PhoneEpisodeEditStatus(app: app, editing: editing) }
        }
        .sheet(item: $adding) { row in
            if let editing = app.editing {
                PhoneAddToPlaylist(episode: row, playlists: playlists, library: app.library, editing: editing)
            }
        }
        .presentationDragIndicator(.visible)
        .onChange(of: playback.hasDisplay) { if !playback.hasDisplay { dismiss() } }
        .task(id: Request(target: playback.queueTarget, library: app.library?.snapshotIdentity)) {
            guard let target = playback.queueTarget, let library = app.library, let store = app.database?.episodeStore else { return }
            if current?.id != target.episodeID || current?.playlistID != target.playlistID {
                current = nil
                upcoming = nil
            }
            do {
                let rows = try await Self.preview(library, store: store, target: target)
                guard !Task.isCancelled else { return }
                upcoming = rows.0
                count = rows.1
                failed = false
                if current == nil, let detail = await BrowseEpisodeList.details(target.episodeID, store: store, library: library), !Task.isCancelled {
                    let facts = library.episodeFact(target.episodeID)
                    current = BrowseEpisode(id: detail.id, title: detail.title, detail: detail.detail, artworkURL: detail.artworkURL,
                                            played: facts?.played != nil, starred: facts?.starred == true, playlistID: target.playlistID)
                }
            } catch {
                guard !Task.isCancelled else { return }
                upcoming = nil
                failed = true
            }
        }
    }

    private var switcher: some View {
        Menu("Switch Playlist", systemImage: "arrow.triangle.2.circlepath") {
            ForEach(playlists) { item in
                Button(item.title, systemImage: item.active ? "checkmark" : "music.note.list") {
                    guard case let .playlist(id) = item.destination, let editing = app.editing else { return }
                    Task {
                        let changed = await editing.edit(name: "Switch Playlist", reload: true) { state in
                            guard let target = state.playlists.first(where: { $0.id == id }) else { return [] }
                            var changes: [PodListDomain.Change] = [.setActivePlaylist(playlistId: id)]
                            if target.cursor == nil, let first = target.entries.first {
                                changes.append(.setCursor(playlistId: id, episodeId: first.episodeId))
                            }
                            return changes
                        }
                        if changed { path = [] }
                    }
                }.disabled(item.active)
            }
        }
    }

    @ViewBuilder private var controls: some View {
        if playback.error != nil { Button("Retry Playback") { playback.play() } }
        HStack(spacing: 24) {
            Menu {
                ForEach([0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3], id: \.self) { speed in
                    Button("\(speed.formatted())×") { playback.setSpeed(speed) }
                }
            } label: {
                Text(playback.speedTitle).frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("Playback Speed, \(playback.speedTitle)")
            Menu {
                ForEach([5, 10, 15, 30, 45, 60], id: \.self) { minutes in
                    Button("\(minutes) minutes") { playback.sleepAfter(minutes: Double(minutes)) }
                }
                if !playback.chapterRows.isEmpty { Button("End of Chapter") { playback.sleepAtChapterEnd() } }
                Button("End of Episode") { playback.setSleep(.episodeEnd) }
                Button("Sleep Off") { playback.setSleep(nil) }
            } label: {
                Label(playback.sleepValue.title, systemImage: "moon")
                    .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
            }
            PhoneAudioRoute().frame(width: 44, height: 44)
        }.padding(.horizontal)
        if !playback.chapterRows.isEmpty {
            HStack {
                Button("Previous Chapter", systemImage: "backward.end.fill") { playback.chapter(-1) }
                    .disabled(!playback.chapterNavigation.canGoBack)
                Text(playback.chapterNavigation.title).multilineTextAlignment(.center)
                Button("Next Chapter", systemImage: "forward.end.fill") { playback.chapter(1) }
                    .disabled(!playback.chapterNavigation.canGoForward)
            }.labelStyle(CompactIconLabel()).padding(.horizontal)
            DisclosureGroup {
                PhoneChapters(rows: playback.chapterRows, fallback: playback.metadata?.artwork, seek: playback.seek)
            } label: {
                Text("Chapters").frame(minHeight: 44).contentShape(Rectangle())
            }.padding(.horizontal)
        }
    }

    @ViewBuilder private func upcomingRow(_ row: BrowseEpisode) -> some View {
        if let id = row.playlistID, let editing = app.editing {
            HStack {
                Button {
                    Task { await editing.playFromQueue(playlistID: id, episodeID: row.id) }
                } label: { CompactEpisodeRow(episode: row).contentShape(Rectangle()) }
                .buttonStyle(.plain)
                Menu("Entry Actions", systemImage: "ellipsis.circle") {
                    Button("Episode Details") { path.append(.details(row)) }
                    if row.id != upcoming?.first?.id {
                        Button("Move Up") { Task { await editing.moveInQueue(playlistID: id, episodeID: row.id, loaded: playback.queueTarget, down: false) } }
                    }
                    if count > (upcoming?.count ?? 0) || row.id != upcoming?.last?.id {
                        Button("Move Down") { Task { await editing.moveInQueue(playlistID: id, episodeID: row.id, loaded: playback.queueTarget, down: true) } }
                    }
                    Button("Remove from Playlist", role: .destructive) { Task { await editing.removeFromQueue(playlistID: id, episodeID: row.id) } }
                }.labelStyle(CompactIconLabel())
            }.disabled(editing.busy)
        }
    }

    /// The drawer previews a few rows. Open Playlist gives access to the whole queue.
    @concurrent nonisolated private static func preview(_ library: LibraryModel, store: EpisodeStore,
                                                        target: PlaybackQueueTarget) async throws -> ([BrowseEpisode], Int) {
        guard let lookup = library.playlistEntries(target.playlistID) else { return ([], 0) }
        let first = PlaybackQueueTarget.firstUpcoming(in: lookup.playlist, loaded: target, indexOf: lookup.index(of:))
        let rows = try await store.rows(.playlist(target.playlistID), range: first..<(first + 5), generation: 0)
        return (LibraryBrowse.episodes(rows.value, playlistID: target.playlistID), max(0, lookup.playlist.entries.count - first))
    }
}

private struct PhoneAudioRoute: UIViewRepresentable {
    func makeUIView(context: Context) -> AVRoutePickerView { AVRoutePickerView() }
    func updateUIView(_ view: AVRoutePickerView, context: Context) {}
}

private struct PhoneQueueEntries: View {
    let app: ApplicationModel
    let id: String
    let title: String
    let select: (BrowseEpisode) -> Void
    @State private var list = BrowseEpisodeList()
    @State private var adding: BrowseEpisode?

    var body: some View {
        List {
            ForEach(list.episodes) { row in
                PhoneEpisodeLink(app: app, episode: row, swipes: app.episodeSwipePreferences.settings, open: { select(row) }) { action in
                    if action.id == .addToPlaylist { adding = row }
                    else if action.id == .download {
                        let download = EpisodeDownloadAction.primary(for: app.downloadStatus(for: row.id)?.phase)
                        if download.swipeLabel == action.label { download.perform([row.id], app: app) }
                    } else {
                        Task { _ = await PhoneEpisodeCommands(editing: app.editing, playback: app.playback).perform(action.id, for: row, label: action.label) }
                    }
                }
            }
            CompactPageFooter(app: app, list: list)
        }
        .sheet(item: $adding) { row in
            if let editing = app.editing {
                PhoneAddToPlaylist(episode: row, playlists: app.browseSections([.playlists]).first?.items ?? [], library: app.library, editing: editing)
            }
        }
        .navigationTitle(title)
        .task(id: app.library?.snapshotIdentity) { await list.follow(.playlist(id), app: app) }
    }
}
#endif
