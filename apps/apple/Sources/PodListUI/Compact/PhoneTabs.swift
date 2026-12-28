#if os(iOS)
import SwiftUI

struct PhoneTabs: View {
    let app: ApplicationModel
    let sections: [BrowseSection]
    @Binding var linkedDestination: Destination?
    let settings: () -> Void
    let subscribe: () -> Void
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    @SceneStorage("phone.navigation") private var saved: Data?
    @AppStorage("phone.lastNavigation") private var lastNavigation: Data?
    @Environment(\.scenePhase) private var phase
    @State private var navigation = PhoneNavigation()
    @AppStorage("PodList.focus") private var focusData: Data?
    @State private var focus = PhoneFocusHistory()
    @State private var restored = false
    @State private var nowPlaying = false
    @State private var playlist: BrowseItem?
    @State private var playerChoices: [BrowseItem] = []
    @State private var panel: PhonePlaylistPanel?
    @State private var viewRequest: PhoneViewRequest?

    private struct Snapshot: Codable {
        let device: String
        let navigation: PhoneNavigation
        var focus: PhoneFocusHistory?
    }

    var body: some View {
        TabView(selection: $navigation.tab) {
            ForEach(PhoneTab.allCases, id: \.self) { tab in
                Tab(tab.rawValue, systemImage: tab.symbol, value: tab) {
                    PhoneTabContent(app: app, tab: tab, sections: sections, trail: $navigation[tab],
                                    settings: settings, subscribe: subscribe, perform: perform,
                                    playlistPanel: { panel = $0 }, showPodcast: { id in
                                        navigation[.library].open(.subscription(id))
                                        navigation.tab = .library
                                    }, findEpisodes: { navigation.tab = .search },
                                    editView: { id, search in
                                        guard let editor = app.libraryEditing else { return }
                                        viewRequest = .make(editor: editor, existing: id.flatMap { app.library?.savedView($0) }, search: search)
                                    })
                        .safeAreaInset(edge: .bottom, spacing: 0) {
                            if let editing = app.editing { PhoneEpisodeEditStatus(app: app, editing: editing) }
                            PhoneJumpOffer(playback: app.playback)
                            if #unavailable(iOS 26.1) { miniPlayer.background(.bar) }
                        }
                }
            }
        }
        .modifier(PhoneUndoBridge(editing: app.editing))
        .modifier(PhonePlayerAccessory(enabled: app.playback?.hasDisplay == true, player: miniPlayer))
        .sheet(item: $panel) { panel in
            if let editing = app.editing {
                NavigationStack {
                    switch panel {
                    case .create:
                        PhonePlaylistEditor(app: app, editing: editing, playlist: nil) { navigation.showPlaylist($0) }
                    case .settings(let playlist):
                        PhonePlaylistEditor(app: app, editing: editing, playlist: playlist) { navigation.showPlaylist($0) }
                    case let .activity(id): PhoneActivity(app: app, editing: editing, id: id)
                    case .trash: PhonePlaylistTrash(app: app, editing: editing)
                    }
                }
            }
        }
        .sheet(item: $viewRequest) { request in
            if let editor = app.libraryEditing {
                PhoneViewEditor(app: app, editor: editor, request: request) { id in
                    viewRequest = nil
                    if let id { navigation[.views].open(.view(id)) }
                    else { navigation[.views] = PhoneTrail() }
                    navigation.tab = .views
                }
            }
        }
        .sheet(isPresented: $nowPlaying) {
            if let playback = app.playback {
                PhonePlayerDrawer(app: app, playback: playback, playlist: playlist, playlists: playerChoices)
            }
        }
        .onChange(of: sections, initial: true) {
            guard !sections.isEmpty else { return }
            if !restored {
                if let saved = saved ?? lastNavigation, let snapshot = try? JSONDecoder().decode(Snapshot.self, from: saved),
                   snapshot.device == app.library?.deviceID {
                    navigation = snapshot.navigation
                    focus = snapshot.focus ?? PhoneFocusHistory()
                }
                restored = true
            }
            playerChoices = sections.first { $0.kind == .playlists }?.items ?? []
            navigation.reconcile(sections) { app.library?.subscription($0) != nil }
            applyFocus()
            updatePlaylist()
        }
        .onChange(of: linkedDestination, initial: true) {
            guard let value = linkedDestination else { return }
            linkedDestination = nil
            switch value {
            case .view: navigation.tab = .views
            case .playlist: navigation.tab = .playlists
            case .subscription: navigation.tab = .library
            default: return
            }
            navigation[navigation.tab] = PhoneTrail(destination: value)
        }
        .onChange(of: app.playback?.queueTarget) { updatePlaylist() }
        .onChange(of: focusData) { applyFocus() }
        .onChange(of: SnapshotState(navigation: navigation, focus: focus)) {
            guard restored, let device = app.library?.deviceID else { return }
            saved = try? JSONEncoder().encode(Snapshot(device: device, navigation: navigation, focus: focus))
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

    private struct SnapshotState: Equatable {
        let navigation: PhoneNavigation
        let focus: PhoneFocusHistory
    }

    private func applyFocus() {
        guard restored, let device = app.library?.deviceID else { return }
        let request = focusData.flatMap { try? JSONDecoder().decode(PhoneFocus.self, from: $0) }
        focus.apply(request, device: device, sections: sections, navigation: &navigation)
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

private struct PodcastFilter: ViewModifier {
    let enabled: Bool
    @Binding var query: String

    func body(content: Content) -> some View {
        if enabled { content.searchable(text: $query, prompt: "Find a podcast") }
        else { content }
    }
}

struct PhonePodcastMatches: View {
    let sections: [BrowseSection]
    let query: String
    let open: (String) -> Void

    var body: some View {
        let matches = sections.first { $0.kind == .subscriptions }?.items.matchingPodcasts(query) ?? []
        if !matches.isEmpty {
            ScrollView(.horizontal) {
                LazyHStack {
                    ForEach(matches) { item in
                        Button {
                            if case let .subscription(id) = item.destination { open(id) }
                        } label: {
                            Label(item.title, systemImage: "dot.radiowaves.left.and.right").frame(minHeight: 44)
                        }.buttonStyle(.bordered)
                    }
                }.padding(.horizontal)
            }.fixedSize(horizontal: false, vertical: true)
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

    let playlistPanel: (PhonePlaylistPanel) -> Void
    let showPodcast: (String) -> Void
    let findEpisodes: () -> Void
    let editView: (String?, String?) -> Void
    @State private var summary = ""

    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var podcastFilter = ""
    @State private var items: [BrowseItem] = []
    @State private var titles: [Destination: String] = [:]
    @FocusState private var searching: Bool
    @State private var list = BrowseEpisodeList()
    @State private var held: BrowseEpisode?
    @State private var query = ""
    @State private var selecting = false
    @State private var selected: Set<String> = []
    @State private var targets: [BrowseItem] = []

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
            targets = sections.first { $0.kind == .playlists }?.items ?? []
            items = sections.first { $0.kind == tab.section }?.items ?? []
            titles = Dictionary(uniqueKeysWithValues: items.map { ($0.destination, $0.title) })
        }
        .onChange(of: trail.search, initial: true) { query = trail.search.trimmingCharacters(in: .whitespacesAndNewlines) }
        .onChange(of: trail.episodeID, initial: true) { updateDetails() }
        .onChange(of: list.episodes) {
            updateDetails()
            if selecting && !list.loading { selected.formIntersection(list.episodes.map(\.id)) }
        }
        .onChange(of: trail.destination) { endSelection() }
        .onChange(of: query) { endSelection() }
        .task(id: Request(destination: trail.destination, search: query, library: app.library?.snapshotIdentity)) {
            if tab == .search {
                guard !query.isEmpty else { return }
                do { try await Task.sleep(for: .milliseconds(180)) } catch { return }
                await list.follow(.search, app: app, search: query, restoring: trail.episodeID ?? trail.anchor)
            } else if let destination = trail.destination {
                if case let .view(id) = destination, let library = app.library, let view = library.savedView(id) {
                    summary = await ViewDescription.prepare(.init(view: view, subscriptionTitle: { library.subscription($0)?.title }))
                    guard !Task.isCancelled else { return }
                }
                if tab == .library && !query.isEmpty {
                    do { try await Task.sleep(for: .milliseconds(180)) } catch { return }
                }
                await list.follow(destination, app: app, search: query, restoring: trail.episodeID ?? trail.anchor)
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
        let filtered = tab == .library ? items.matchingPodcasts(podcastFilter) : items
        return List {
            if tab == .views, let editor = app.libraryEditing, editor.showGettingStarted {
                PhoneIntroduction(editor: editor, subscribe: subscribe)
            }
            ForEach(filtered) { item in
                Button {
                    trail.open(item.destination)
                } label: {
                    HStack {
                        VStack(alignment: .leading) {
                            Label(item.title, systemImage: PhoneSidebar.symbol(tab.section ?? .views, active: item.active))
                            if case let .playlist(id) = item.destination, let playlist = app.library?.playlist(id) {
                                HStack {
                                    Text(CountText.format(playlist.entries.count, .entry))
                                    if playlist.clearOnPlayed { Text("Clear on Played") }
                                }.font(.caption).foregroundStyle(.secondary)
                            }
                        }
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
        }
        .modifier(PodcastFilter(enabled: tab == .library, query: $podcastFilter))
        .navigationTitle(tab.rawValue)
        .overlay {
            if !items.isEmpty && filtered.isEmpty {
                ContentUnavailableView.search(text: podcastFilter)
            } else if items.isEmpty && !(tab == .views && app.libraryEditing?.showGettingStarted == true) {
                ContentUnavailableView(tab == .library ? "No Podcasts" : "No \(tab.rawValue)", systemImage: tab.symbol)
            }
        }
        .toolbar {
            if tab == .playlists {
                Button("Trash", systemImage: "trash") { playlistPanel(.trash) }
                Button("New Playlist", systemImage: "plus") { playlistPanel(.create) }
            }
            if tab == .views {
                Button("New View", systemImage: "plus") { editView(nil, nil) }
            }
            if tab == .library {
                Button("Settings", systemImage: "gearshape", action: settings)
                Button("Add Podcast", systemImage: "plus", action: subscribe)
            }
        }
        .refreshable {
            if app.isStandalone { await app.refreshFeeds(.all) } else { await app.sync() }
        }
        .safeAreaInset(edge: .bottom) {
            if tab == .library, let editor = app.libraryEditing, editor.busy && editor.importTotal > 0 {
                Button("Importing \(editor.importCompleted) of \(editor.importTotal) podcasts", action: settings)
            }
            if let status = app.feedRefreshIssue?.message ?? app.feedRefreshStatus ?? app.syncError {
                Text(status).font(.footnote).foregroundStyle(.secondary).padding(.horizontal)
            }
        }
    }

    private var search: some View {
        Group {
            if query.isEmpty {
                ContentUnavailableView("Search Library", systemImage: "magnifyingglass",
                    description: Text("Find podcasts by name and episodes by title, podcast or show notes."))
            } else {
                VStack(spacing: 0) {
                    PhonePodcastMatches(sections: sections, query: query, open: showPodcast)
                    rows(.search)
                }
            }
        }
        .navigationTitle("Search")
        .toolbar {
            if !query.isEmpty {
                Button("Save as View", systemImage: "bookmark") { searching = false; editView(nil, query) }
            }
        }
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
            if case let .subscription(id) = destination, let editor = app.libraryEditing {
                rows(.subscription(id))
                    .navigationTitle(app.library?.subscription(id)?.title ?? "Podcast")
                    .searchable(text: $trail.search, prompt: "Search this podcast")
                    .searchFocused($searching)
                    .refreshable {
                        if app.library?.activeSubscription(id) != nil { await app.refreshFeeds(.subscription(id)) }
                    }
                    .toolbar { PhoneSubscriptionControls(app: app, id: id, editor: editor).id(id) }
                    .safeAreaInset(edge: .bottom) {
                        if let text = app.feedRefreshProgress ?? app.feedRefreshIssue?.message ?? app.feedRefreshStatus {
                            Text(text).font(.footnote).padding(.horizontal)
                        }
                    }
            } else if let destination {
                rows(destination).navigationTitle(titles[destination] ?? tab.rawValue)
                    .toolbar {
                        if case let .playlist(id) = destination, let playlist = app.library?.playlist(id) {
                            Button("History and Timeline", systemImage: "clock.arrow.circlepath") { playlistPanel(.activity(id)) }
                            if !playlist.entries.isEmpty { EditButton() }
                            Button("Playlist Settings", systemImage: "gearshape") { playlistPanel(.settings(playlist)) }
                        }
                        if case let .view(id) = destination {
                            Button("Edit View", systemImage: "slider.horizontal.3") { editView(id, nil) }
                        }
                    }
            } else {
                ContentUnavailableView("Select a List", systemImage: tab.symbol)
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    private func rows(_ destination: Destination) -> some View {
        // Reserve Select's space while the first page loads. Otherwise a tap
        // intended for Edit View can land on Select as the toolbar shifts.
        rowContent(destination)
            .toolbar {
                if tab != .playlists {
                    Button(selecting ? "Cancel" : "Select", systemImage: selecting ? "xmark" : "checkmark.circle") {
                        searching = false
                        if selecting { endSelection() } else { selecting = true }
                    }
                    .labelStyle(.iconOnly)
                    .disabled(!selecting && (list.destination != destination || list.search != query || list.episodes.isEmpty))
                }
            }
    }

    @ViewBuilder private func rowContent(_ destination: Destination) -> some View {
        if list.destination != destination || list.search != query {
            ProgressView()
        } else if list.episodes.isEmpty {
            if list.loading { ProgressView() }
            else if list.failed { CompactPageFooter(app: app, list: list) }
            else if case let .playlist(id) = destination {
                VStack {
                    playlistHeader(id).padding()
                    ContentUnavailableView {
                        Label("Empty Playlist", systemImage: "music.note.list")
                    } description: { Text("No current Entry.") } actions: { Button("Find Episodes", action: findEpisodes) }
                }
            }
            else if tab != .playlists, sections.first(where: { $0.kind == .subscriptions })?.items.isEmpty == true {
                ContentUnavailableView {
                    Label("No Podcasts", systemImage: "books.vertical")
                } actions: { Button("Add Podcast", action: subscribe) }
            }
            else if tab == .search || !query.isEmpty { ContentUnavailableView.search(text: query) }
            else if case let .view(id) = destination {
                ContentUnavailableView {
                    Label("No Matching Episodes", systemImage: "waveform")
                } description: { Text(summary) } actions: { Button("Edit Conditions") { editView(id, nil) } }
            }
            else { ContentUnavailableView("No Episodes", systemImage: "waveform") }
        } else {
            populated(destination)
        }
    }

    private func populated(_ destination: Destination) -> some View {
        ScrollViewReader { proxy in
            List {
                if case let .view(id) = destination, let view = app.library?.savedView(id) {
                    VStack(alignment: .leading) {
                        PhoneViewCount(app: app, filter: view.filter, limit: view.limit)
                        Text(summary).font(.footnote).foregroundStyle(.primary.opacity(0.8))
                    }
                } else if destination == .search {
                    PhoneViewCount(app: app, filter: .init(text: query), limit: nil)
                    Button("Save as View") { searching = false; editView(nil, query) }
                }
                if case let .subscription(id) = destination, let podcast = app.library?.subscription(id) {
                    DisclosureGroup("About This Podcast") {
                        HStack(alignment: .top) {
                            CompactArtwork(url: ShareLinks.web(podcast.artwork?.url), size: .standard).frame(width: 80)
                            Text(podcast.description ?? podcast.title).font(.callout)
                        }
                    }
                }
                if case let .playlist(id) = destination { playlistHeader(id) }
                ForEach(list.episodes) { episode in
                    if selecting {
                        Button {
                            if !selected.insert(episode.id).inserted { selected.remove(episode.id) }
                        } label: {
                            HStack {
                                Image(systemName: selected.contains(episode.id) ? "checkmark.circle.fill" : "circle")
                                    .foregroundStyle(Color.accentColor).font(.title2)
                                CompactEpisodeRow(episode: episode)
                            }.frame(minHeight: 56).contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityAddTraits(selected.contains(episode.id) ? .isSelected : [])
                        .moveDisabled(true)
                    } else {
                        PhoneEpisodeLink(app: app, episode: episode, swipes: app.episodeSwipePreferences.settings, open: {
                            searching = false
                            held = episode
                            trail.inspect(episode.id)
                        }) { action in
                            searching = false
                            perform(action, episode)
                        }
                        .frame(minHeight: 56)
                        .moveDisabled(tab != .playlists)
                    }
                }
                .onMove { offsets, target in reorder(offsets, to: target) }
                .listRowInsets(.vertical, 6)
                CompactPageFooter(app: app, list: list)
            }
            // Keep scrolling text above the translucent transport and tab bar.
            .padding(.bottom, 4)
            .id(destination)
            .safeAreaInset(edge: .bottom) {
                if selecting, let editing = app.editing {
                    PhoneSelectionBar(app: app, editing: editing, playlists: targets, rows: list.episodes,
                                      selection: selected, done: endSelection)
                }
            }
            .scrollDismissesKeyboard(.immediately)
            .onAppear { if let anchor = trail.anchor { proxy.scrollTo(anchor, anchor: .top) } }
            .onScrollTargetVisibilityChange(idType: String.self) { ids in
                if let first = ids.first, trail.anchor != first { trail.anchor = first }
            }
        }
    }

    @ViewBuilder private func playlistHeader(_ id: String) -> some View {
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

    private func endSelection() {
        selected.removeAll()
        selecting = false
    }

    private func reorder(_ offsets: IndexSet, to boundary: Int) {
        guard case let .playlist(id) = trail.destination, let entries = app.library?.playlist(id)?.entries,
              boundary <= entries.count, offsets.allSatisfy({ list.episodes.indices.contains($0) }) else { return }
        let moved = Set(offsets.map { list.episodes[$0].id })
        // The boundary after a partial page is still before the next unloaded Entry.
        let before = boundary < list.episodes.count ? list.episodes[boundary].id
            : boundary < entries.count ? entries[boundary].episodeId : nil
        Task { await app.editing?.move(moved, playlistID: id, before: before) }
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
            }, showPodcast: showPodcast) {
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
