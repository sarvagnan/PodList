#if os(iOS)
import PodListCore
import PodListData
import enum PodListDomain.Change
import SwiftUI
import AVKit

struct PhonePlayerBar: View {
    let playback: PlaybackController
    let playlist: String?
    let open: () -> Void
    @Environment(\.horizontalSizeClass) private var width

    var body: some View {
        if let metadata = playback.metadata {
            let status = playback.playing?.status
            // The offer of a jump has its own place above the bar.
            let playedElsewhere = status?.dismiss == nil ? status?.title : nil
            let elsewhere = status != nil && playback.playing.map { $0.shownOnly || $0.view.moving } == true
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
                                PhonePlayerCaption(playback: playback, playlist: playlist)
                                // On iPhone, which Device plays matters more than the time, and the line below shows the place.
                                if !elsewhere || width == .regular { Text(playback.positionText.elapsed).monospacedDigit().layoutPriority(1) }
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
                .accessibilityValue("\(playedElsewhere ?? playlist ?? metadata.podcast), \(playback.positionText.elapsed)")
                if elsewhere, let playing = playback.playing, let status {
                    // The buttons that would do nothing here make room for the ones that count.
                    ViewThatFits(in: .horizontal) {
                        PhonePlayingActions(status: status, choose: playing.choose)
                        PhonePlayingActions(status: status, choose: playing.choose, menu: true)
                    }
                    .layoutPriority(1)
                } else { transport }
            }
            .padding(.horizontal, 12)
            .overlay(alignment: .bottom) { PhonePositionLine(playback: playback) }
        }
    }

    @ViewBuilder private var transport: some View {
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
}

/// Where it plays, if not here, and otherwise from which Playlist.
private struct PhonePlayerCaption: View {
    let playback: PlaybackController
    let playlist: String?

    var body: some View {
        if let playing = playback.playing, let status = playing.status, status.dismiss == nil {
            HStack(spacing: 4) {
                if status.busy { ProgressView().controlSize(.mini) }
                else if let symbol = status.symbol { Image(systemName: symbol).imageScale(.small) }
                ViewThatFits(in: .horizontal) {
                    Text(status.title).fixedSize()
                    Text(status.brief ?? status.title)
                }
            }
        } else if playback.playedElsewhere(now: .now) != nil {
            TimelineView(.everyMinute) { Text(playback.playedElsewhere(now: max($0.date, .now)) ?? "") }
        } else if let playlist { Text(playlist) }
    }
}

/// Control and Move Here, or what takes their place. As one menu where they don't fit side by side.
private struct PhonePlayingActions: View {
    let status: PlayingStatus
    let choose: (CorePlayingChoice) -> Void
    var menu = false

    var body: some View {
        if menu, status.actions.count > 1 {
            Menu {
                ForEach(status.actions) { action in
                    Button(action.title) { choose(action.choice) }.disabled(!action.enabled)
                }
            } label: {
                Image(systemName: "ellipsis.circle").font(.title3).frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("\(status.title), Options")
        } else {
            HStack(spacing: 0) {
                ForEach(status.actions) { action in
                    Button { choose(action.choice) } label: {
                        Text(action.title).fontWeight(action.main ? .semibold : .regular).lineLimit(1)
                            .padding(.horizontal, 6).frame(minHeight: 44).contentShape(Rectangle())
                    }
                    .disabled(!action.enabled)
                    .accessibilityLabel(action.spoken ?? action.title)
                }
            }
            .font(.subheadline)
            .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
            .fixedSize()
        }
    }
}

/// "Pixel was at 34:10", above the bar, until it is taken or put away. It floats over the Library.
struct PhoneJumpOffer: View {
    let playback: PlaybackController?

    var body: some View {
        if let playing = playback?.playing, let status = playing.status, let dismiss = status.dismiss {
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) { title(status); Spacer(minLength: 0); buttons(status, dismiss, playing.choose) }
                VStack(alignment: .leading, spacing: 0) {
                    title(status)
                    HStack { buttons(status, dismiss, playing.choose, spread: true) }
                }
            }
            .padding(.leading, 18).padding(.trailing, 6).padding(.vertical, 2)
            .frame(maxWidth: 560)
            .glassEffect(.regular, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
            .padding(.horizontal, 20).padding(.vertical, 6)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("player.jump")
        }
    }

    private func title(_ status: PlayingStatus) -> some View {
        Text(status.title).font(.subheadline.weight(.medium)).lineLimit(1).frame(minHeight: 44)
    }

    @ViewBuilder private func buttons(_ status: PlayingStatus, _ dismiss: CorePlayingChoice, _ choose: @escaping (CorePlayingChoice) -> Void,
                                      spread: Bool = false) -> some View {
        ForEach(status.actions) { action in
            Button { choose(action.choice) } label: {
                Text(action.title).font(.subheadline.weight(.semibold)).lineLimit(1).frame(minHeight: 44).contentShape(Rectangle())
            }
        }
        if spread { Spacer(minLength: 0) }
        Button { choose(dismiss) } label: {
            Image(systemName: "xmark").font(.subheadline).frame(width: 44, height: 44).contentShape(Rectangle())
        }
        .accessibilityLabel("Dismiss")
    }
}

/// The same in Now Playing.
struct PhonePlayingStatus: View {
    let playing: PlayingDevice
    let status: PlayingStatus
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 10) {
                if status.busy { ProgressView() }
                else if let symbol = status.symbol { Image(systemName: symbol).font(.title3) }
                VStack(alignment: .leading, spacing: 1) {
                    Text(status.title).font(.subheadline.weight(.semibold))
                    if let detail = status.detail { Text(detail).font(.footnote).foregroundStyle(.secondary) }
                }
                Spacer(minLength: 0)
                if let dismiss = status.dismiss {
                    Button("Dismiss", systemImage: "xmark") { playing.choose(dismiss) }.labelStyle(CompactIconLabel())
                }
            }
            .accessibilityElement(children: status.dismiss == nil ? .combine : .contain)
            let layout = typeSize.isAccessibilitySize ? AnyLayout(VStackLayout(spacing: 8)) : AnyLayout(HStackLayout(spacing: 8))
            layout {
                ForEach(status.actions) { action in
                    PhonePlayingButton(action: action) { playing.choose(action.choice) }
                }
            }
        }
        .padding(14)
        .background(.quaternary.opacity(0.6), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
        .frame(maxWidth: 560)
        .padding(.horizontal)
        .accessibilityIdentifier("player.elsewhere")
    }
}

private struct PhonePlayingButton: View {
    let action: PlayingStatus.Action
    let press: () -> Void

    var body: some View {
        let button = Button(action: press) {
            Text(action.title).fontWeight(.medium).multilineTextAlignment(.center).frame(maxWidth: .infinity, minHeight: 30)
        }
        .disabled(!action.enabled)
        .accessibilityLabel(action.spoken ?? action.title)
        .buttonBorderShape(.capsule)
        // The app's blue is too dark for text on the grey of this card.
        if action.main { button.buttonStyle(.borderedProminent) } else { button.buttonStyle(.bordered).tint(.primary) }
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

    /// The sheet of an iPad is not tall enough for the full picture and what is said about another Device.
    private var artworkWidth: CGFloat {
        if height == .compact { return 96 }
        return UIDevice.current.userInterfaceIdiom == .pad && playback.playing?.status != nil ? 140 : 260
    }

    private struct Request: Equatable {
        let target: PlaybackQueueTarget?
        let library: LibraryProjectionIdentity?
    }

    var body: some View {
        NavigationStack(path: $path) {
            ScrollView {
                VStack(spacing: 16) {
                    if let playing = playback.playing, let status = playing.status {
                        PhonePlayingStatus(playing: playing, status: status)
                    }
                    CompactNowPlaying(playback: playback, artworkWidth: artworkWidth)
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
            Group {
                Menu {
                    PlaybackSpeedItems(controller: playback)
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
            }
            .disabled(!playback.acceptsButtons)
            PhoneAudioRoute().frame(width: 44, height: 44)
        }.padding(.horizontal)
        if !playback.chapterRows.isEmpty {
            HStack {
                Button("Previous Chapter", systemImage: "backward.end.fill") { playback.chapter(-1) }
                    .disabled(!playback.chapterNavigation.canGoBack || !playback.acceptsButtons)
                Text(playback.chapterNavigation.title).multilineTextAlignment(.center)
                Button("Next Chapter", systemImage: "forward.end.fill") { playback.chapter(1) }
                    .disabled(!playback.chapterNavigation.canGoForward || !playback.acceptsButtons)
            }.labelStyle(CompactIconLabel()).padding(.horizontal)
            DisclosureGroup {
                PhoneChapters(rows: playback.chapterRows, fallback: playback.metadata?.artwork, seek: playback.seek)
                    .disabled(!playback.acceptsButtons)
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
