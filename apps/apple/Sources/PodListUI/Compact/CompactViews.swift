#if os(iOS) || os(tvOS)
import AVFoundation
import PodListData
import SwiftUI
import UIKit

/// Pieces shared by the iPhone, iPad and Apple TV apps.
public enum CompactAudioSession {
    /// Spoken, long-form playback that continues in the background. Playback activates the session.
    public static func configure() {
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio, policy: .longFormAudio)
    }
}

/// Reloads a list when its destination or the Library changes.
struct CompactListKey: Equatable {
    let destination: Destination?
    let library: LibraryProjectionIdentity?
}

/// One stored image per artwork: 256 px in lists and details, 512 px only for the large Now Playing.
struct CompactArtwork: View {
    let url: URL?
    let size: ArtworkImages.Size
    @State private var image: UIImage?

    var body: some View {
        RoundedRectangle(cornerRadius: 8, style: .continuous).fill(.quaternary)
            .overlay {
                if let image { Image(uiImage: image).resizable().scaledToFill() }
                else { Image(systemName: "waveform").foregroundStyle(.secondary) }
            }
            .aspectRatio(1, contentMode: .fit)
            .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            .accessibilityHidden(true)
            .task(id: url) {
                image = nil
                guard let url, ["https", "http"].contains(url.scheme?.lowercased() ?? "") else { return }
                let loaded = await ArtworkImages.shared.image(url, size: size)
                // A load that finishes after the URL changed must not show the old artwork.
                guard !Task.isCancelled else { return }
                image = loaded
            }
    }
}

struct CompactConnectForm: View {
    @Bindable var app: ApplicationModel
    /// A Standalone Device needs a way to add podcasts, which only the iPhone and iPad apps have.
    let offersStandalone: Bool

    var body: some View {
        Form {
            Section {
                // A pasted pairing link fills the address and the code.
                TextField("Server Address", text: Binding(get: { app.serverInput }, set: { app.acceptAddress($0) }),
                          prompt: Text("https://podlist.example.ts.net"))
                    .autocorrectionDisabled()
                    .textInputAutocapitalization(.never)
                    #if os(iOS)
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    #endif
                    .accessibilityIdentifier("connect.address")
                    .onSubmit { Task { await app.connect() } }
                #if os(iOS)
                PhonePairingFields(app: app) { Task { await app.connect() } }
                #else
                SecureField("Pairing Code or Link", text: $app.pairingInput)
                #endif
                Button("Connect") { Task { await app.connect() } }
                    .disabled(app.connecting || app.serverInput.isEmpty)
                if app.connecting { ProgressView() }
            } header: {
                Text("Connect to a Server")
            } footer: {
                Text("On an administrator device, open Settings → Server on your server and create a pairing link. Scan its QR code, paste the link, or enter the address and code.")
            }
            if offersStandalone {
                Section {
                    Button("Start on This Device") { Task { await app.startStandalone() } }
                        .disabled(app.connecting)
                } footer: {
                    Text("PodList fetches feeds itself and keeps your Library on this device.")
                }
            }
            if let error = app.connectionError {
                Section {
                    Text(error).foregroundStyle(.red)
                    #if os(iOS)
                    LibraryRecoveryOptions(app: app)
                    #endif
                }
            }
        }
        .navigationTitle("Welcome to PodList")
    }
}

/// Mounted at the end of a lazy List. Failure requires a deliberate retry.
struct CompactPageFooter: View {
    let app: ApplicationModel
    let list: BrowseEpisodeList

    var body: some View {
        if list.failed {
            Button("Retry Loading Episodes") { Task { await fetch() } }.disabled(list.loading)
        } else if list.hasMore {
            ProgressView().frame(maxWidth: .infinity)
                .task(id: list.episodes.count) { await fetch() }
        }
    }

    private func fetch() async {
        if let store = app.database?.episodeStore { await list.loadMore(store: store) }
    }
}

struct CompactEpisodeRow: View {
    let episode: BrowseEpisode
    /// This Device's download state, so a Download swipe or command shows in the row.
    var download: DownloadPhase? = nil
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        HStack(spacing: 12) {
            CompactArtwork(url: episode.artworkURL, size: .standard).frame(width: 48)
            VStack(alignment: .leading, spacing: 2) {
                Text(episode.title).lineLimit(typeSize.isAccessibilitySize ? nil : 3)
                Text(episode.detail).font(.caption).foregroundStyle(.primary.opacity(0.78))
                    .lineLimit(typeSize.isAccessibilitySize ? nil : 2)
            }
            Spacer(minLength: 0)
            #if os(iOS)
            switch download {
            case .stored:
                Image(systemName: "arrow.down.circle.fill").foregroundStyle(.secondary).accessibilityLabel("Downloaded")
            case .queued, .transferring:
                Image(systemName: "arrow.down.circle.dotted").foregroundStyle(.secondary).accessibilityLabel("Downloading")
                    .symbolEffect(.pulse, options: .repeating, isActive: download == .transferring)
            case .failed:
                Image(systemName: "exclamationmark.circle").foregroundStyle(.red).accessibilityLabel("Download failed")
            case nil:
                EmptyView()
            }
            if episode.starred {
                Image(systemName: "star.fill").foregroundStyle(.secondary).accessibilityLabel("Starred")
            }
            #endif
            if episode.played {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.secondary).accessibilityLabel("Played")
            }
        }
    }
}

struct CompactPlayPause: View {
    let playback: PlaybackController

    var body: some View {
        Button(playback.wantsPlayback ? "Pause" : "Play",
               systemImage: playback.wantsPlayback ? "pause.fill" : "play.fill") { playback.toggle() }
    }
}

/// Elapsed and remaining time, formatted by the controller once a second.
struct CompactPositionText: View {
    let playback: PlaybackController

    var body: some View {
        HStack {
            Text(playback.positionText.elapsed)
            Spacer()
            Text(playback.positionText.remaining)
        }
        .font(.caption.monospacedDigit())
        .foregroundStyle(.secondary)
    }
}

struct CompactProgress: View {
    let playback: PlaybackController
    #if os(iOS)
    @State private var scrubbing: Double?
    #endif

    var body: some View {
        let position = playback.display?.position ?? 0
        let duration = max(playback.seekDuration ?? 0, position, 1)
        VStack(spacing: 4) {
            #if os(iOS)
            Slider(value: Binding(get: { scrubbing ?? position }, set: { scrubbing = $0 }), in: 0...duration) { editing in
                if !editing, let scrubbing { playback.seek(scrubbing); self.scrubbing = nil }
            }
            .accessibilityLabel("Position").accessibilityValue(Presentation.time(scrubbing ?? position))
            .overlay {
                Canvas { context, size in
                    for row in playback.chapterRows where row.chapter.start > 0 && row.chapter.start < duration {
                        let x = 14 + (size.width - 28) * row.chapter.start / duration
                        context.fill(Path(CGRect(x: x, y: size.height / 2 - 4, width: 1, height: 8)), with: .color(.primary.opacity(0.55)))
                    }
                }
                .allowsHitTesting(false).accessibilityHidden(true)
            }
            .onChange(of: playback.displayedEpisodeID) { scrubbing = nil }
            #else
            ProgressView(value: position, total: duration)
            #endif
            CompactPositionText(playback: playback)
        }
    }
}

#if os(iOS)
struct CompactPlaylistHeader: View {
    let app: ApplicationModel
    let id: String

    var body: some View {
        if let library = app.library, let playlist = library.playlist(id) {
            HStack {
                if library.state.activePlaylistId == id {
                    Label("Active", systemImage: "speaker.wave.2")
                } else {
                    Button(playlist.entries.isEmpty ? "Make Active" : "Play This") {
                        Task { await app.editing?.playFromHere(playlistID: id, episodeID: playlist.cursor ?? playlist.entries.first?.episodeId) }
                    }
                    .buttonStyle(.borderedProminent)
                }
                Spacer()
                if playlist.cursor == nil && !playlist.entries.isEmpty { Text("No current Entry").foregroundStyle(.secondary) }
            }
        }
    }
}

extension BrowseEpisodeList {
    func reorder(_ offsets: IndexSet, to boundary: Int, playlistID id: String, app: ApplicationModel) {
        guard let entries = app.library?.playlist(id)?.entries,
              boundary <= entries.count, offsets.allSatisfy({ episodes.indices.contains($0) }) else { return }
        let moved = Set(offsets.map { episodes[$0].id })
        // The boundary after a partial page is still before the next unloaded Entry.
        let before = boundary < episodes.count ? episodes[boundary].id
            : boundary < entries.count ? entries[boundary].episodeId : nil
        Task { await app.editing?.move(moved, playlistID: id, before: before) }
    }
}

/// Size the label inside the control so the padding is also tappable.
struct CompactIconLabel: LabelStyle {
    func makeBody(configuration: Configuration) -> some View {
        Label(configuration).labelStyle(.iconOnly)
            .frame(minWidth: 44, minHeight: 44).contentShape(Rectangle())
    }
}

#endif

/// The large Now Playing: the sheet on iPhone and iPad, full screen on Apple TV.
struct CompactNowPlaying: View {
    let playback: PlaybackController
    #if os(tvOS)
    @State private var showingChapters = false
    #endif
    var artworkWidth: CGFloat = 320
    private var shownOnly: Bool { playback.playing?.shownOnly == true }

    var body: some View {
        VStack(spacing: 24) {
            CompactArtwork(url: playback.metadata?.artwork, size: .large)
                #if os(tvOS)
                .frame(maxWidth: 512)
                #else
                .frame(maxWidth: artworkWidth)
                #endif
            VStack(spacing: 4) {
                Text(playback.metadata?.title ?? "Not Playing").font(.title2.bold()).multilineTextAlignment(.center)
                Text(playback.metadata?.podcast ?? "").foregroundStyle(.secondary)
                if playback.playedElsewhere(now: .now) != nil {
                    TimelineView(.everyMinute) { Text(playback.playedElsewhere(now: max($0.date, .now)) ?? "") }
                        .font(.footnote).foregroundStyle(.secondary)
                }
            }
            CompactProgress(playback: playback).disabled(shownOnly)
            HStack(spacing: 48) {
                Button("Back 15 Seconds", systemImage: "gobackward.15") { playback.skip(-15) }.disabled(shownOnly)
                CompactPlayPause(playback: playback)
                Button("Forward 30 Seconds", systemImage: "goforward.30") { playback.skip(30) }.disabled(shownOnly)
            }
            #if os(iOS)
            .labelStyle(CompactIconLabel())
            #else
            .labelStyle(.iconOnly)
            #endif
            .font(.largeTitle)
            #if os(tvOS)
            if !playback.chapterRows.isEmpty {
                Button("Chapters") { showingChapters = true }
                    .disabled(shownOnly)
                    .sheet(isPresented: $showingChapters) {
                        List(playback.chapterRows) { row in
                            Button(row.title) {
                                playback.seek(row.chapter.start)
                                showingChapters = false
                            }
                        }
                    }
            }
            #endif
            if let error = playback.error { Text(error).foregroundStyle(.red).font(.callout) }
        }
        .padding()
        .frame(maxWidth: 720)
    }
}
#endif
