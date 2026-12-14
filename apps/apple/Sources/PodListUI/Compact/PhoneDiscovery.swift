#if os(iOS)
import PodListData
import SwiftUI

struct PhoneDiscovery: View {
    let app: ApplicationModel
    let editor: LibraryEditingModel
    let initial: String
    @Environment(\.dismiss) private var dismiss
    @State private var term = ""
    @State private var results: [DirectoryPodcast]?
    @State private var known: Set<String> = []
    @State private var request: Request?
    @State private var failure: String?
    @State private var working = false
    @State private var path: [String] = []
    private struct Request: Equatable { let text: String; let id = UUID() }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section {
                    TextField("Podcast name or feed URL", text: $term)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                        .submitLabel(.search).onSubmit(search)
                    Button("Search or Preview Feed", action: search).disabled(term.isEmpty)
                } footer: { Text("Search the podcast directory or enter a feed URL to read the publisher’s feed directly.") }
                if working { ProgressView() }
                if let failure { Text(failure).foregroundStyle(.red) }
                if let results {
                    if results.isEmpty { Text("No matching podcasts. Try another name or a feed URL.") }
                    ForEach(results) { item in
                        HStack {
                            Button { path.append(item.feedUrl) } label: {
                                HStack {
                                    CompactArtwork(url: ShareLinks.web(item.thumbnailArtworkUrl), size: .standard).frame(width: 48)
                                    VStack(alignment: .leading) {
                                        Text(item.title).font(.headline)
                                        if let author = item.author { Text(author).font(.caption).foregroundStyle(.secondary) }
                                    }
                                }.contentShape(Rectangle())
                            }.buttonStyle(.plain)
                            Spacer()
                            if known.contains(item.feedUrl) {
                                Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityLabel("Subscribed")
                            } else {
                                Button("Subscribe to \(item.title)", systemImage: "plus.circle") {
                                    working = true
                                    failure = nil
                                    Task {
                                        defer { working = false }
                                        do { try await editor.subscribe(item.feedUrl); known.insert(item.feedUrl) }
                                        catch { failure = LibraryMessages.failure(error) }
                                    }
                                }.labelStyle(.iconOnly).buttonStyle(.borderless).disabled(working || editor.edits.busy)
                            }
                        }
                    }
                }
            }
            .navigationTitle("Add Podcast")
            .toolbar { Button("Done") { dismiss() } }
            .navigationDestination(for: String.self) { feed in
                PhonePodcastPreview(app: app, editor: editor, feed: feed, known: $known)
            }
        }
        .onAppear {
            editor.beginAddingPodcasts()
            if !initial.isEmpty { term = initial; search() }
        }
        .onDisappear { editor.endAddingPodcasts() }
        .onChange(of: app.library?.snapshotIdentity, initial: true) {
            known = Set(app.library?.subscriptions.compactMap { $0.unsubscribedAt == nil ? $0.feedUrl : nil } ?? [])
        }
        .task(id: request) {
            guard let request else { return }
            working = true
            defer { if !Task.isCancelled { working = false } }
            do {
                let matches = try await editor.source.search(request.text)
                guard !Task.isCancelled else { return }
                results = matches
            } catch { if !Task.isCancelled { failure = LibraryMessages.failure(error) } }
        }
    }

    private func search() {
        let text = term.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        failure = nil
        results = nil
        if ShareLinks.web(text) != nil { request = nil; working = false; path.append(text) }
        else if text.contains("://") { failure = "Enter an HTTP or HTTPS podcast feed URL." }
        else { request = Request(text: text) }
    }
}

private struct PhonePodcastPreview: View {
    let app: ApplicationModel
    let editor: LibraryEditingModel
    let feed: String
    @Binding var known: Set<String>
    @State private var parsed: ParsedFeed?
    @State private var episodes: [ParsedEpisode] = []
    @State private var retry = 0
    @State private var filter = ""
    @State private var working = false
    @State private var failure: String?
    @State private var adding: BrowseEpisode?
    @State private var playlists: [BrowseItem] = []

    var body: some View {
        List {
            if let parsed {
                Section {
                    HStack {
                        CompactArtwork(url: ShareLinks.web(parsed.artworkUrl), size: .standard).frame(width: 76)
                        Text(parsed.title).font(.headline)
                    }
                    if let description = parsed.description { Text(description).font(.callout).lineLimit(6) }
                    if known.contains(feed) {
                        Label("Subscribed", systemImage: "checkmark.circle.fill").foregroundStyle(.green)
                    } else {
                        Button("Subscribe") {
                            perform { try await editor.subscribe(feed); known.insert(feed) }
                        }
                    }
                }
                if episodes.isEmpty { Text("No matching Episodes") }
                ForEach(episodes, id: \.guid) { episode in
                    VStack(alignment: .leading) {
                        Text(episode.title).font(.headline)
                        HStack {
                            Button("Play Now", systemImage: "play.fill") {
                                perform { try await editor.bring(feed, guid: episode.guid, play: true, app: app) }
                            }
                            Spacer()
                            Button("Add to Playlist", systemImage: "plus") {
                                perform {
                                    let id = try await editor.prepareEpisode(feed, guid: episode.guid)
                                    playlists = app.browseSections([.playlists]).first?.items ?? []
                                    adding = BrowseEpisode(id: id, title: episode.title, detail: parsed.title,
                                                           artworkURL: ShareLinks.web(episode.artworkUrl ?? parsed.artworkUrl),
                                                           played: false, starred: false, playlistID: nil)
                                }
                            }
                        }.buttonStyle(.borderless).frame(minHeight: 44)
                    }
                }
            } else if failure == nil { ProgressView("Reading Feed…") }
            else { Button("Retry") { retry += 1 } }
        }
        .disabled(working || editor.edits.busy)
        .safeAreaInset(edge: .bottom) {
            if working { ProgressView() }
            if let failure = failure ?? editor.edits.error { Text(failure).foregroundStyle(.red).padding().background(.bar) }
        }
        .sheet(item: $adding) { episode in
            PhoneAddToPlaylist(episode: episode, playlists: playlists, library: app.library, editing: editor.edits)
        }
        .navigationTitle("Podcast")
        .searchable(text: $filter, prompt: "Search this podcast")
        .task(id: retry) {
            failure = nil
            do {
                let result = try await editor.source.readPodcast(feed)
                guard !Task.isCancelled else { return }
                parsed = result
                await update()
            } catch { if !Task.isCancelled { failure = LibraryMessages.failure(error) } }
        }
        .task(id: filter) { await update() }
    }

    private func update() async {
        guard let parsed else { return }
        let term = filter
        let rows = await Self.matches(parsed.episodes, term: term)
        if !Task.isCancelled && term == filter { episodes = rows }
    }

    @concurrent private static func matches(_ episodes: [ParsedEpisode], term: String) async -> [ParsedEpisode] {
        guard !term.isEmpty else { return episodes }
        return episodes.filter { $0.title.localizedStandardContains(term) || $0.description.localizedStandardContains(term) }
    }

    private func perform(_ action: @escaping @MainActor () async throws -> Void) {
        working = true
        failure = nil
        Task {
            defer { working = false }
            do { try await action() } catch { failure = LibraryMessages.failure(error) }
        }
    }
}
#endif
