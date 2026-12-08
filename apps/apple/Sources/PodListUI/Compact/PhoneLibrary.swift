#if os(iOS)
import PodListData
import SwiftUI

/// The iPhone and iPad app: Welcome until a Library opens, then the Library.
public struct PodListPhoneRoot: View {
    let app: ApplicationModel

    public init(app: ApplicationModel) { self.app = app }

    public var body: some View {
        Group {
            if app.library != nil { PhoneLibrary(app: app) }
            else if app.starting { ProgressView() }
            else { NavigationStack { CompactConnectForm(app: app, offersStandalone: true) } }
        }
        .task { await app.start() }
    }
}

/// Sidebar, Episodes and Episode details. On iPhone the split view collapses into one stack.
struct PhoneLibrary: View {
    let app: ApplicationModel
    @State private var sections: [BrowseSection] = []
    @State private var libraryEmpty = false
    @State private var item: BrowseItem?
    @State private var episode: BrowseEpisode?
    @State private var list = BrowseEpisodeList()
    @State private var nowPlaying = false
    @State private var addingPodcast = false
    @State private var feedAddress = ""

    var body: some View {
        NavigationSplitView {
            PhoneSidebar(sections: sections, isEmpty: libraryEmpty, selection: $item)
                .navigationTitle("PodList")
                .refreshable { await app.sync() }
                .toolbar {
                    if app.isStandalone {
                        Button("Add Podcast", systemImage: "plus") { feedAddress = ""; addingPodcast = true }
                    }
                }
        } content: {
            PhoneEpisodeList(app: app, list: list, item: item, selection: $episode)
        } detail: {
            if let episode { PhoneEpisodeDetails(app: app, episode: episode) }
            else { ContentUnavailableView("No Episode Selected", systemImage: "waveform") }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if let playback = app.playback { CompactMiniPlayer(playback: playback) { nowPlaying = true } }
        }
        .sheet(isPresented: $nowPlaying) {
            if let playback = app.playback {
                CompactNowPlaying(playback: playback).presentationDetents([.large]).presentationDragIndicator(.visible)
            }
        }
        .alert("Add Podcast", isPresented: $addingPodcast) {
            TextField("Feed Address", text: $feedAddress)
                .keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
            Button("Cancel", role: .cancel) {}
            Button("Subscribe") { subscribe(feedAddress) }
        } message: {
            Text("Enter the address of a podcast’s feed.")
        }
        .onChange(of: app.library?.snapshotIdentity, initial: true) {
            sections = app.browseSections([.views, .playlists, .subscriptions])
            libraryEmpty = sections.allSatisfy { $0.items.isEmpty }
            if let current = item, !sections.contains(where: { $0.items.contains(current) }) { item = nil }
        }
        .onChange(of: item) { episode = nil }
    }

    private func subscribe(_ address: String) {
        guard let editor = app.libraryEditing else { return }
        let feed = address.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !feed.isEmpty else { return }
        editor.run { try await editor.subscribe(feed) }
    }
}

struct PhoneSidebar: View {
    let sections: [BrowseSection]
    let isEmpty: Bool
    @Binding var selection: BrowseItem?

    var body: some View {
        List(selection: $selection) {
            ForEach(sections) { section in
                Section(section.title) {
                    ForEach(section.items) { item in
                        Label(item.title, systemImage: Self.symbol(section.kind, active: item.active)).tag(item)
                    }
                }
            }
        }
        .overlay {
            if isEmpty {
                ContentUnavailableView("Your Library Is Empty", systemImage: "books.vertical",
                                       description: Text("Subscriptions, Views and Playlists appear here after they sync."))
            }
        }
    }

    static func symbol(_ kind: BrowseSection.Kind, active: Bool) -> String {
        switch kind {
        case .views: "line.3.horizontal.decrease.circle"
        case .playlists: active ? "play.circle.fill" : "list.bullet"
        case .subscriptions: "dot.radiowaves.left.and.right"
        }
    }
}

struct PhoneEpisodeList: View {
    let app: ApplicationModel
    let list: BrowseEpisodeList
    let item: BrowseItem?
    @Binding var selection: BrowseEpisode?

    var body: some View {
        Group {
            if item == nil {
                ContentUnavailableView("Choose a View or Playlist", systemImage: "sidebar.left")
            } else if list.episodes.isEmpty {
                if list.loading { ProgressView() }
                else { ContentUnavailableView(list.failed ? "Episodes Unavailable" : "No Episodes", systemImage: "waveform") }
            } else {
                List(list.episodes, selection: $selection) { episode in
                    CompactEpisodeRow(episode: episode)
                        .tag(episode)
                        .swipeActions(edge: .leading) {
                            Button("Play", systemImage: "play.fill") { app.play(episode) }.tint(.accentColor)
                        }
                        .contextMenu {
                            Button("Play", systemImage: "play.fill") { app.play(episode) }
                        }
                }
            }
        }
        .navigationTitle(item?.title ?? "")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: CompactListKey(destination: item?.destination, library: app.library?.snapshotIdentity)) {
            guard let destination = item?.destination else { return }
            await list.load(destination, app: app)
        }
    }
}

struct PhoneEpisodeDetails: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    @State private var details: BrowseEpisodeDetails?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                HStack(alignment: .top, spacing: 16) {
                    CompactArtwork(url: details?.artworkURL ?? episode.artworkURL, size: .standard).frame(width: 96)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(episode.title).font(.title3.bold())
                        Text(details?.podcast ?? "").foregroundStyle(.secondary)
                        Text(details?.detail ?? episode.detail).font(.caption).foregroundStyle(.secondary)
                    }
                }
                Button("Play", systemImage: "play.fill") { app.play(episode) }
                    .buttonStyle(.borderedProminent)
                if let notes = details?.notes, !notes.isEmpty {
                    Text(notes).textSelection(.enabled)
                }
            }
            .padding()
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .navigationTitle("Episode")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: episode.id) {
            details = nil
            details = await BrowseEpisodeList.details(episode.id, app: app)
        }
    }
}
#endif
