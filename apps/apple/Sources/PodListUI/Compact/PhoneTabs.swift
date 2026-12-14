#if os(iOS)
import SwiftUI

struct PhoneTabs: View {
    let app: ApplicationModel
    let sections: [BrowseSection]
    let settings: () -> Void
    let subscribe: () -> Void
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    @SceneStorage("phone.navigation") private var saved: Data?
    @AppStorage("phone.lastNavigation") private var lastNavigation: Data?
    @Environment(\.scenePhase) private var phase
    @State private var navigation = PhoneNavigation()
    @State private var restored = false
    @State private var nowPlaying = false
    @State private var playlist: BrowseItem?

    private struct Snapshot: Codable {
        let device: String
        let navigation: PhoneNavigation
    }

    var body: some View {
        TabView(selection: $navigation.tab) {
            ForEach(PhoneTab.allCases, id: \.self) { tab in
                Tab(tab.rawValue, systemImage: tab.symbol, value: tab) {
                    PhoneTabContent(app: app, tab: tab, sections: sections, trail: $navigation[tab],
                                    settings: settings, subscribe: subscribe, perform: perform)
                        .safeAreaInset(edge: .bottom, spacing: 0) {
                            if let editing = app.editing { PhoneEpisodeEditStatus(app: app, editing: editing) }
                            if #unavailable(iOS 26.1) { miniPlayer.background(.bar) }
                        }
                }
            }
        }
        .modifier(PhonePlayerAccessory(enabled: app.playback?.hasDisplay == true, player: miniPlayer))
        .sheet(isPresented: $nowPlaying) {
            if let playback = app.playback {
                PhonePlayerDrawer(app: app, playback: playback, playlist: playlist) { id in
                    nowPlaying = false
                    navigation.showPlaylist(id)
                }
            }
        }
        .onChange(of: sections, initial: true) {
            guard !sections.isEmpty else { return }
            if !restored {
                if let saved = saved ?? lastNavigation, let snapshot = try? JSONDecoder().decode(Snapshot.self, from: saved),
                   snapshot.device == app.library?.deviceID { navigation = snapshot.navigation }
                restored = true
            }
            navigation.reconcile(sections)
            updatePlaylist()
        }
        .onChange(of: app.playback?.queueTarget) { updatePlaylist() }
        .onChange(of: navigation) {
            guard restored, let device = app.library?.deviceID else { return }
            saved = try? JSONEncoder().encode(Snapshot(device: device, navigation: navigation))
        }
        // A fresh scene after a cold launch may have no restoration data. Coalesce
        // scroll and search changes before writing the fallback to this Device.
        .task(id: saved) {
            guard let saved, restored else { return }
            do { try await Task.sleep(for: .milliseconds(350)) } catch { return }
            lastNavigation = saved
        }
        .onChange(of: phase) {
            if phase == .background, restored, let saved { lastNavigation = saved }
        }
    }

    private func updatePlaylist() {
        playlist = app.playback?.queueTarget.flatMap { LibraryBrowse.item(.playlist($0.playlistID), in: sections) }
    }

    @ViewBuilder private var miniPlayer: some View {
        if let playback = app.playback {
            PhonePlayerBar(playback: playback, playlist: playlist?.title) { nowPlaying = true }
        }
    }
}

private struct PhonePlayerAccessory<Player: View>: ViewModifier {
    let enabled: Bool
    let player: Player

    func body(content: Content) -> some View {
        if #available(iOS 26.1, *) {
            content.tabViewBottomAccessory(isEnabled: enabled) { player }
        } else {
            content
        }
    }
}

private struct PhoneTabContent: View {
    let app: ApplicationModel
    let tab: PhoneTab
    let sections: [BrowseSection]
    @Binding var trail: PhoneTrail
    let settings: () -> Void
    let subscribe: () -> Void
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var items: [BrowseItem] = []
    @State private var titles: [Destination: String] = [:]
    @FocusState private var searching: Bool
    @State private var list = BrowseEpisodeList()
    @State private var held: BrowseEpisode?
    @State private var query = ""

    private struct Request: Equatable {
        let destination: Destination?
        let search: String
        let library: LibraryProjectionIdentity?
    }

    var body: some View {
        GeometryReader { geometry in
            if geometry.size.width >= 650 && !typeSize.isAccessibilitySize {
                wide
            } else {
                compact
            }
        }
        .onChange(of: sections, initial: true) {
            items = sections.first { $0.kind == tab.section }?.items ?? []
            titles = Dictionary(uniqueKeysWithValues: items.map { ($0.destination, $0.title) })
        }
        .onChange(of: trail.search, initial: true) { query = trail.search.trimmingCharacters(in: .whitespacesAndNewlines) }
        .onChange(of: trail.episodeID, initial: true) { updateDetails() }
        .onChange(of: list.episodes) { updateDetails() }
        .task(id: Request(destination: trail.destination, search: query, library: app.library?.snapshotIdentity)) {
            if tab == .search {
                guard !query.isEmpty else { return }
                do { try await Task.sleep(for: .milliseconds(180)) } catch { return }
                await list.follow(.search, app: app, search: query, restoring: trail.episodeID ?? trail.anchor)
            } else if let destination = trail.destination {
                await list.follow(destination, app: app, restoring: trail.episodeID ?? trail.anchor)
            }
        }
    }

    private var compact: some View {
        NavigationStack(path: $trail.compactPath) {
            Group {
                if tab == .search { search }
                else { sidebar }
            }
            .navigationDestination(for: PhoneTrail.Route.self) { route in
                switch route {
                case let .list(destination): episodes(destination)
                case .episode: details
                }
            }
        }
    }

    private var wide: some View {
        HStack(spacing: 0) {
            if tab != .search && !trail.sidebarHidden {
                NavigationStack { sidebar.navigationBarTitleDisplayMode(.inline) }.frame(width: 260)
                Divider()
            }
            NavigationStack {
                if tab == .search { search.navigationBarTitleDisplayMode(.inline) }
                else {
                    episodes(trail.destination).toolbar {
                        ToolbarItem(placement: .topBarLeading) {
                            Button(trail.sidebarHidden ? "Show Sidebar" : "Hide Sidebar", systemImage: "sidebar.left") {
                                if trail.sidebarHidden { trail.showSidebar() }
                                else if trail.destination != nil { trail.sidebarHidden = true }
                            }
                            .disabled(trail.destination == nil)
                        }
                    }
                }
            }
            if trail.episodeID != nil {
                Divider()
                NavigationStack {
                    details.toolbar {
                        ToolbarItem(placement: .topBarTrailing) {
                            Button("Close", systemImage: "xmark") { trail.episodeID = nil }
                        }
                    }
                }
            }
        }
    }

    private var sidebar: some View {
        List(items) { item in
            Button {
                trail.open(item.destination)
            } label: {
                HStack {
                    Label(item.title, systemImage: PhoneSidebar.symbol(tab.section ?? .views, active: item.active))
                    Spacer()
                    if item.active { Text("Active").font(.caption).foregroundStyle(.secondary) }
                    Image(systemName: "chevron.right").font(.caption.weight(.semibold)).foregroundStyle(.tertiary)
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .listRowBackground(item.destination == trail.destination ? Color.accentColor.opacity(0.14) : nil)
            .accessibilityAddTraits(item.destination == trail.destination ? .isSelected : [])
        }
        .navigationTitle(tab.rawValue)
        .overlay {
            if items.isEmpty {
                ContentUnavailableView(tab == .library ? "No Podcasts" : "No \(tab.rawValue)", systemImage: tab.symbol)
            }
        }
        .toolbar {
            if tab == .library {
                Button("Settings", systemImage: "gearshape", action: settings)
                if app.isStandalone { Button("Add Podcast", systemImage: "plus", action: subscribe) }
            }
        }
        .refreshable {
            if app.isStandalone { await app.refreshFeeds(.all) } else { await app.sync() }
        }
        .safeAreaInset(edge: .bottom) {
            if let status = app.feedRefreshIssue?.message ?? app.feedRefreshStatus {
                Text(status).font(.footnote).foregroundStyle(.secondary).padding(.horizontal)
            }
        }
    }

    private var search: some View {
        Group {
            if query.isEmpty {
                ContentUnavailableView("Search Episodes", systemImage: "magnifyingglass",
                    description: Text("Find episodes by title, podcast or show notes."))
            } else {
                rows(.search)
            }
        }
        .navigationTitle("Search")
        .searchable(text: $trail.search, placement: .navigationBarDrawer(displayMode: .always),
                    prompt: "Episodes or podcasts")
        .searchFocused($searching)
        .onChange(of: trail.search) {
            trail.anchor = nil
            trail.episodeID = nil
        }
    }

    private func episodes(_ destination: Destination?) -> some View {
        Group {
            if let destination {
                rows(destination).navigationTitle(titles[destination] ?? tab.rawValue)
            } else {
                ContentUnavailableView("Select a List", systemImage: tab.symbol)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    @ViewBuilder private func rows(_ destination: Destination) -> some View {
        if list.destination != destination || list.search != query {
            ProgressView()
        } else if list.episodes.isEmpty {
            if list.loading { ProgressView() }
            else if list.failed { CompactPageFooter(app: app, list: list) }
            else if tab == .search { ContentUnavailableView.search(text: query) }
            else { ContentUnavailableView("No Episodes", systemImage: "waveform") }
        } else {
            ScrollViewReader { proxy in
                List {
                    ForEach(list.episodes) { episode in
                        PhoneEpisodeLink(app: app, episode: episode, swipes: app.episodeSwipePreferences.settings, open: {
                            searching = false
                            held = episode
                            trail.inspect(episode.id)
                        }) { action in
                            searching = false
                            perform(action, episode)
                        }
                    }
                    CompactPageFooter(app: app, list: list)
                }
                .id(destination)
                .scrollDismissesKeyboard(.immediately)
                .onAppear { if let anchor = trail.anchor { proxy.scrollTo(anchor, anchor: .top) } }
                .onScrollTargetVisibilityChange(idType: String.self) { ids in
                    if let first = ids.first { trail.anchor = first }
                }
            }
        }
    }

    private func updateDetails() {
        guard let id = trail.episodeID else { held = nil; return }
        if let row = list.episodes.first(where: { $0.id == id }) { held = row }
        else if held?.id != id { held = nil }
    }

    @ViewBuilder private var details: some View {
        if let held, held.id == trail.episodeID {
            PhoneEpisodeDetails(app: app, episode: held, add: {
                perform(.init(id: .addToPlaylist, label: .add), held)
            }) {
                perform(.init(id: .play, label: held.playlistID == nil ? .playNow : .playFromHere), held)
            }
            .id(held.id)
        } else if list.loading {
            ProgressView()
        } else {
            ContentUnavailableView("Episode Unavailable", systemImage: "waveform")
        }
    }
}
#endif
