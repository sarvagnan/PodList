#if os(tvOS)
import PodListData
import SwiftUI

/// The Apple TV app: connect to a server, browse Views and Playlists, play full screen. No downloads.
public struct PodListTVRoot: View {
    let app: ApplicationModel

    public init(app: ApplicationModel) { self.app = app }

    public var body: some View {
        Group {
            if app.library != nil { TVLibrary(app: app) }
            else if app.starting { ProgressView() }
            else { NavigationStack { CompactConnectForm(app: app, offersStandalone: false) } }
        }
        .task {
            HttpTransport.scheduleLegacyCacheCleanup()
            await app.start()
        }
    }
}

struct TVLibrary: View {
    let app: ApplicationModel
    @State private var sections: [BrowseSection] = []
    @State private var podcastQuery = ""
    @State private var nowPlaying = false

    var body: some View {
        NavigationStack {
            List {
                if app.playback?.hasDisplay == true {
                    Button("Now Playing", systemImage: "waveform") { nowPlaying = true }
                }
                if !podcastQuery.isEmpty, let shows = sections.first(where: { $0.kind == .subscriptions }) {
                    Section("Podcasts") {
                        ForEach(shows.items.matchingPodcasts(podcastQuery)) { item in
                            NavigationLink(item.title, value: item)
                        }
                    }
                }
                ForEach(sections.filter { $0.kind != .subscriptions }) { section in
                    Section(section.title) {
                        ForEach(section.items) { item in
                            NavigationLink(item.title, value: item)
                        }
                    }
                }
            }
            .searchable(text: $podcastQuery, prompt: "Find a podcast")
            .navigationTitle("PodList")
            .navigationDestination(for: BrowseItem.self) { item in
                TVEpisodeList(app: app, item: item) { nowPlaying = true }
            }
        }
        .fullScreenCover(isPresented: $nowPlaying) {
            if let playback = app.playback { CompactNowPlaying(playback: playback) }
        }
        .onChange(of: app.library?.snapshotIdentity, initial: true) {
            sections = app.browseSections([.views, .playlists, .subscriptions])
        }
    }
}

struct TVEpisodeList: View {
    let app: ApplicationModel
    let item: BrowseItem
    let open: () -> Void
    @State private var list = BrowseEpisodeList()

    var body: some View {
        Group {
            if list.destination != item.destination {
                ProgressView()
            } else if list.episodes.isEmpty {
                if list.loading { ProgressView() }
                else if list.failed { CompactPageFooter(app: app, list: list) }
                else { ContentUnavailableView("No Episodes", systemImage: "waveform") }
            } else {
                List {
                    ForEach(list.episodes) { episode in
                        Button { app.play(episode); open() } label: { CompactEpisodeRow(episode: episode) }
                    }
                    CompactPageFooter(app: app, list: list)
                }
            }
        }
        .navigationTitle(item.title)
        .task(id: CompactListKey(destination: item.destination, library: app.library?.snapshotIdentity)) {
            await list.follow(item.destination, app: app)
        }
    }
}
#endif
