#if os(iOS)
import PodListData
import SwiftUI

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
                            Text(metadata.title).font(.subheadline.weight(.semibold))
                            HStack(spacing: 6) {
                                if let playlist { Text(playlist) }
                                Text(playback.positionText.elapsed).monospacedDigit().layoutPriority(1)
                            }
                            .font(.caption).foregroundStyle(.secondary)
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
                Button { playback.toggle() } label: {
                    Image(systemName: playback.wantsPlayback ? "pause.fill" : "play.fill")
                        .font(.title3).frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(playback.wantsPlayback ? "Pause" : "Play")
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
    let openPlaylist: (String) -> Void
    @Environment(\.dismiss) private var dismiss
    @Environment(\.verticalSizeClass) private var height
    @State private var upcoming: [BrowseEpisode]?
    @State private var failed = false

    private struct Request: Equatable {
        let target: PlaybackQueueTarget?
        let library: LibraryProjectionIdentity?
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    CompactNowPlaying(playback: playback, artworkWidth: height == .compact ? 96 : 260)
                    if let playlist, case let .playlist(id) = playlist.destination {
                        Button { openPlaylist(id) } label: {
                            Label("Open \(playlist.title)", systemImage: "music.note.list")
                        }
                        .buttonStyle(.bordered)
                    }
                    VStack(alignment: .leading, spacing: 12) {
                        Text("Up Next").font(.headline)
                        if let upcoming {
                            if upcoming.isEmpty { Text("End of Playlist").foregroundStyle(.secondary) }
                            ForEach(upcoming) { episode in
                                Button {
                                    Task {
                                        _ = await PhoneEpisodeCommands(editing: app.editing, playback: playback)
                                            .perform(.play, for: episode)
                                    }
                                } label: { CompactEpisodeRow(episode: episode).contentShape(Rectangle()) }
                                .buttonStyle(.plain).disabled(app.editing?.busy != false)
                            }
                        } else if failed {
                            Text("Queue Unavailable").foregroundStyle(.secondary)
                        } else { ProgressView() }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading).padding()
                }
            }
            .navigationTitle("Now Playing")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Close", systemImage: "xmark") { dismiss() } }
        }
        .presentationDragIndicator(.visible)
        .onChange(of: playback.hasDisplay) { if !playback.hasDisplay { dismiss() } }
        .task(id: Request(target: playback.queueTarget, library: app.library?.snapshotIdentity)) {
            guard let target = playback.queueTarget, let library = app.library, let store = app.database?.episodeStore else { return }
            do {
                let rows = try await Self.preview(library, store: store, target: target)
                guard !Task.isCancelled else { return }
                upcoming = rows
                failed = false
            } catch {
                guard !Task.isCancelled else { return }
                upcoming = nil
                failed = true
            }
        }
    }

    /// The drawer previews a few rows. Open Playlist gives access to the whole queue.
    @concurrent nonisolated private static func preview(_ library: LibraryModel, store: EpisodeStore,
                                                        target: PlaybackQueueTarget) async throws -> [BrowseEpisode] {
        guard let lookup = library.playlistEntries(target.playlistID) else { return [] }
        let first = PlaybackQueueTarget.firstUpcoming(in: lookup.playlist, loaded: target, indexOf: lookup.index(of:))
        let rows = try await store.rows(.playlist(target.playlistID), range: first..<(first + 5), generation: 0)
        return LibraryBrowse.episodes(rows.value, playlistID: target.playlistID)
    }
}
#endif
