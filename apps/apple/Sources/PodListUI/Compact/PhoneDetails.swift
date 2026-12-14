#if os(iOS)
import PodListData
import SwiftUI

/// The detail read only uses the local Episode record. In particular, a visit
/// must never fetch the publisher’s chapter file or audio.
struct PhoneDetailContent: Sendable {
    struct Membership: Identifiable, Sendable {
        let id: String
        let name: String
        let position: String
    }

    let row: BrowseEpisode
    let podcast: String
    let subscriptionID: String?
    let notes: PlaybackShowNotes.Document
    let shareURL: URL?
    let chapters: [ChapterRow]
    let entries: [Membership]
    let playable: Bool

    @concurrent static func load(_ id: String, playlist: String?, store: EpisodeStore, library: LibraryModel) async -> Self? {
        guard let record = try? await store.detail(id).value else { return nil }
        let episode = record.episode
        let show = library.subscription(episode.subscriptionId)
        let details = LibraryBrowse.details(record, podcast: show?.title, artwork: show?.artwork?.url)
        let fact = library.episodeFact(id)
        let row = BrowseEpisode(id: id, title: details.title, detail: details.detail, artworkURL: details.artworkURL,
                                played: fact?.played != nil, starred: fact?.starred == true, playlistID: playlist)
        let entries = library.state.playlists.compactMap { list -> Membership? in
            guard let lookup = library.playlistEntries(list.id), let index = lookup.index(of: id) else { return nil }
            return Membership(id: list.id, name: list.name, position: Presentation.time(lookup.playlist.entries[index].position))
        }
        return Self(row: row, podcast: details.podcast, subscriptionID: show?.unsubscribedAt == nil ? show?.id : nil,
                    notes: PlaybackShowNotes.document(episode.description, duration: episode.duration, base: ShareLinks.web(record.websiteURL)),
                    shareURL: ShareLinks.episode(page: record.websiteURL, enclosure: episode.audioUrl),
                    chapters: ChapterRow.rows(episode.chapters), entries: entries, playable: ShareLinks.web(episode.audioUrl) != nil)
    }
}

struct PhoneEpisodeDetails: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    var add: (() -> Void)? = nil
    var showPodcast: ((String) -> Void)? = nil
    let play: () -> Void
    @State private var content: PhoneDetailContent?
    @State private var loading = true
    @State private var message: String?
    @State private var badge = EpisodeBadge()
    @State private var retry = 0
    private struct Request: Equatable {
        let id: String
        let library: LibraryProjectionIdentity?
        let retry: Int
    }

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    HStack(alignment: .top, spacing: 16) {
                        CompactArtwork(url: content?.row.artworkURL ?? episode.artworkURL, size: .standard).frame(width: 92)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(content?.row.title ?? episode.title).font(.title3.bold())
                            if let content, let id = content.subscriptionID, let showPodcast {
                                Button(content.podcast) { showPodcast(id) }
                            } else { Text(content?.podcast ?? "").foregroundStyle(.secondary) }
                            Text(content?.row.detail ?? episode.detail).font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    if let content {
                        commands(content)
                        if !content.entries.isEmpty {
                            Divider()
                            Text("In Your Playlists").font(.headline)
                            ForEach(content.entries) { entry in
                                Button {
                                    Task { await app.editing?.playFromHere(playlistID: entry.id, episodeID: episode.id) }
                                } label: {
                                    LabeledContent(entry.name, value: "Resume at \(entry.position)")
                                }
                                .frame(minHeight: 44)
                                .disabled(app.editing?.busy != false || !content.playable)
                            }
                        }
                        let chapters = app.playback?.displayedEpisodeID == episode.id ? app.playback?.chapterRows ?? [] : content.chapters
                        if !chapters.isEmpty {
                            DisclosureGroup("Chapters") {
                                PhoneChapters(rows: chapters, fallback: content.row.artworkURL, seek: seek)
                            }
                        }
                        Divider()
                        Text("Show Notes").font(.headline)
                        ForEach(content.notes.sections) { section in
                            Text(section.text).textSelection(.enabled).id(section.id)
                        }
                        .environment(\.openURL, OpenURLAction { url in
                            if let web = ShareLinks.web(url.absoluteString) { return .systemAction(web) }
                            let handled = content.notes.activate(url, seek: seek, scroll: { proxy.scrollTo($0, anchor: .top) }, resource: { _ in })
                            return handled ? .handled : .discarded
                        })
                    } else if loading { ProgressView() }
                    else {
                        Text("Episode information isn’t available yet. Try again after the Library syncs.")
                        Button("Retry") { retry += 1 }
                    }
                }.padding().frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .navigationTitle("Episode")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { if let url = content?.shareURL { ShareLink(item: url) } }
        .alert("Episode", isPresented: Binding(get: { message != nil }, set: { if !$0 { message = nil } })) {
            Button("OK", role: .cancel) {}
        } message: { Text(message ?? "") }
        .task(id: Request(id: episode.id, library: app.library?.snapshotIdentity, retry: retry)) {
            guard let store = app.database?.episodeStore, let library = app.library else { return }
            if content?.row.id != episode.id { content = nil }
            badge = library.episodeBadge(episode.id)
            loading = true
            let result = await PhoneDetailContent.load(episode.id, playlist: episode.playlistID, store: store, library: library)
            guard !Task.isCancelled else { return }
            content = result
            loading = false
        }
    }

    @ViewBuilder private func commands(_ content: PhoneDetailContent) -> some View {
        let status = app.downloadStatus(for: episode.id)
        let action = EpisodeDownloadAction.primary(for: status?.phase)
        if !content.playable { Text("Audio isn’t available yet.").foregroundStyle(.secondary) }
        Button(episode.playlistID == nil ? "Play Now" : "Play from Here", systemImage: "play.fill", action: play)
            .buttonStyle(.borderedProminent)
            .disabled(!content.playable || app.playback == nil || app.editing?.busy != false)
        if let add {
            Button("Add to Playlist", systemImage: "plus", action: add)
                .buttonStyle(.bordered).disabled(app.editing?.busy != false)
        }
        if let editing = app.editing {
            HStack {
                Button(badge.starred ? "Unstar" : "Star", systemImage: badge.starred ? "star.fill" : "star") {
                    Task { await editing.setStar([episode.id], starred: !badge.starred) }
                }
                Button(badge.played ? "Mark Unplayed" : "Mark Played", systemImage: badge.played ? "checkmark.circle.fill" : "circle") {
                    Task { await editing.markPlayed([episode.id], played: !badge.played) }
                }
            }.disabled(editing.busy).frame(minHeight: 44)
        }
        if app.supportsManualDownloads {
            if status?.phase == .stored { Label("Downloaded on This Device", systemImage: "checkmark.circle") }
            if let status, status.phase == .transferring || status.phase == .queued {
                ProgressView(value: status.total > 0 ? Double(status.received) / Double(status.total) : nil)
                    .accessibilityLabel("Downloading")
            }
            if let error = status?.error { Text(error).foregroundStyle(.red) }
            Button(action.title, systemImage: action.swipeLabel.symbol) { action.perform([episode.id], app: app) }
                .disabled(!content.playable && action == .download)
        }
    }

    private func seek(_ position: Double) {
        guard let playback = app.playback, playback.displayedEpisodeID == episode.id else {
            message = "Start this Episode to jump to a time in it."
            return
        }
        playback.seek(position)
    }
}

struct PhoneChapters: View {
    let rows: [ChapterRow]
    let fallback: URL?
    let seek: (Double) -> Void

    var body: some View {
        ForEach(rows) { row in
            Button {
                seek(row.chapter.start)
            } label: {
                HStack {
                    CompactArtwork(url: ShareLinks.web(row.chapter.artwork?.url) ?? fallback, size: .standard).frame(width: 44)
                    Text(row.title).multilineTextAlignment(.leading)
                    Spacer()
                    Text(Presentation.time(row.chapter.start)).monospacedDigit()
                }.contentShape(Rectangle())
            }.buttonStyle(.plain)
        }
    }
}
#endif
