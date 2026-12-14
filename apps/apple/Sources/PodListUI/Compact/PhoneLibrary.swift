#if os(iOS)
import CoreSpotlight
import PodListData
import SwiftUI

/// The iPhone and iPad app: Welcome until a Library opens, then the Library.
public struct PodListPhoneRoot: View {
    let app: ApplicationModel

    @State private var incoming: PhoneIncoming?

    @Binding private var sharedURL: URL?

    public init(app: ApplicationModel, sharedURL: Binding<URL?> = .constant(nil)) {
        self.app = app
        _sharedURL = sharedURL
    }

    public var body: some View {
        Group {
            if app.library != nil { PhoneLibrary(app: app, incoming: $incoming).id(app.library?.deviceID) }
            else if app.starting { ProgressView() }
            else { NavigationStack { CompactConnectForm(app: app, offersStandalone: true) } }
        }
        .onChange(of: PhoneAlerts.shared.opened, initial: true) {
            guard let request = PhoneAlerts.shared.opened else { return }
            incoming = request
            PhoneAlerts.shared.opened = nil
        }
        .onChange(of: sharedURL, initial: true) {
            guard let url = sharedURL else { return }
            incoming = PhoneIncoming(url: url, device: app.library?.deviceID)
            sharedURL = nil
        }
        .onOpenURL { incoming = PhoneIncoming(url: $0, device: app.library?.deviceID) }
        .onContinueUserActivity(CSSearchableItemActionType) { activity in
            guard let value = activity.userInfo?[CSSearchableItemActivityIdentifier] as? String,
                  let url = URL(string: value), PodListLink(url: url) != nil else { return }
            incoming = PhoneIncoming(url: url, device: app.library?.deviceID)
        }
        .task {
            HttpTransport.scheduleLegacyCacheCleanup()
            await app.start()
        }
    }
}

/// Shared presentation and edit commands. Each device owns its navigation.
struct PhoneLibrary: View {
    let app: ApplicationModel
    @Binding var incoming: PhoneIncoming?
    @AppStorage private var alertView: String

    init(app: ApplicationModel, incoming: Binding<PhoneIncoming?>) {
        self.app = app
        _incoming = incoming
        _alertView = AppStorage(wrappedValue: "", "PodList.alertView." + (app.library?.deviceID ?? ""))
    }

    @State private var linkedDestination: Destination?
    @State private var sharedEpisode: BrowseEpisode?
    @State private var sections: [BrowseSection] = []
    @State private var playlists: [BrowseItem] = []
    @State private var libraryEmpty = false
    /// Selection is keyed by destination and Episode ID; the held values are the rebuilt ones.
    @State private var destination: Destination?
    @State private var item: BrowseItem?
    @State private var episodeID: String?
    @State private var episode: BrowseEpisode?
    @State private var list = BrowseEpisodeList()
    @State private var nowPlaying = false
    @State private var addingPodcast = false
    @State private var showingSettings = false
    @State private var episodeToAdd: BrowseEpisode?
    @State private var episodeActionFailure: String?
    @State private var feedAddress = ""

    var body: some View {
        Group {
            if sections.isEmpty { ProgressView() }
            else if UIDevice.current.userInterfaceIdiom == .phone {
                PhoneTabs(app: app, sections: sections, linkedDestination: $linkedDestination, settings: { showingSettings = true },
                          subscribe: { feedAddress = ""; addingPodcast = true }) { action, episode in
                    perform(action.id, for: episode, downloadLabel: action.label)
                }
            } else {
                tablet
            }
        }
        .task(id: alertView) {
            if let library = app.library, let database = app.database {
                await PhoneAlerts.shared.observe(database, library: library, viewID: alertView)
            }
        }
        .task(id: pendingLink) {
            guard let request = pendingLink, let library = app.library, let db = app.database else { return }
            let result = await request.resolve(library: library, store: db.episodeStore)
            guard !Task.isCancelled, request == incoming, app.database === db else { return }
            incoming = nil
            switch result {
            case .destination(let value):
                if UIDevice.current.userInterfaceIdiom == .phone { linkedDestination = value }
                else { destination = value }
            case .preview(let row): sharedEpisode = row
            case .podcast(let feed): feedAddress = feed; addingPodcast = true
            case .failure(let message): episodeActionFailure = message
            }
        }
        .sheet(item: $sharedEpisode) { row in
            PhoneSharedEpisode(app: app, episode: row, playlists: playlists)
        }
        .sheet(isPresented: $showingSettings) { PhoneSettings(app: app, alertView: $alertView) }
        .sheet(item: $episodeToAdd) { episode in
            if let editing = app.editing {
                PhoneAddToPlaylist(episode: episode, playlists: playlists, library: app.library, editing: editing)
            }
        }
        .sheet(isPresented: $nowPlaying) {
            if let playback = app.playback {
                CompactNowPlaying(playback: playback).presentationDetents([.large]).presentationDragIndicator(.visible)
            }
        }
        .sheet(isPresented: $addingPodcast) {
            if let editor = app.libraryEditing {
                PhoneDiscovery(app: app, editor: editor, initial: feedAddress)
            }
        }
        .alert("Episode Action Unavailable", isPresented: Binding(
            get: { episodeActionFailure != nil },
            set: { if !$0 { episodeActionFailure = nil } }
        ), presenting: episodeActionFailure) { _ in
            Button("OK", role: .cancel) {}
        } message: { message in
            Text(message)
        }
        .onChange(of: app.library?.snapshotIdentity, initial: true) {
            if !alertView.isEmpty, let library = app.library, library.snapshot.isReady, library.savedView(alertView) == nil {
                alertView = ""
            }
            sections = app.browseSections([.views, .playlists, .subscriptions])
            playlists = sections.first { $0.kind == .playlists }?.items ?? []
            libraryEmpty = sections.allSatisfy { $0.items.isEmpty }
        }
    }

    private var pendingLink: PhoneIncoming? {
        guard app.library?.snapshot.isReady == true, !sections.isEmpty, !showingSettings,
              !addingPodcast, !nowPlaying, sharedEpisode == nil, episodeToAdd == nil else { return nil }
        return incoming
    }

    private var tablet: some View {
        NavigationSplitView {
            PhoneSidebar(sections: sections, isEmpty: libraryEmpty, selection: $destination)
                .navigationTitle("PodList")
                // Standalone pull to refresh is a manual feed refresh: it checks the feeds that are due
                // and says when the others were checked. With a server it syncs.
                .refreshable {
                    if app.isStandalone { await app.refreshFeeds(.all) } else { await app.sync() }
                }
                .safeAreaInset(edge: .bottom, spacing: 0) {
                    if let status = app.feedRefreshIssue?.message ?? app.feedRefreshStatus {
                        Text(status).font(.footnote).foregroundStyle(.secondary)
                            .frame(maxWidth: .infinity, alignment: .leading).padding(.horizontal).padding(.vertical, 6)
                    }
                }
                .toolbar {
                    Button("Settings", systemImage: "gearshape") { showingSettings = true }
                    if app.isStandalone {
                        Button("Add Podcast", systemImage: "plus") { feedAddress = ""; addingPodcast = true }
                    }
                }
        } content: {
            PhoneEpisodeList(app: app, list: list, item: item, selection: $episodeID,
                             swipes: app.episodeSwipePreferences.settings) { item, episode in
                perform(item.id, for: episode, downloadLabel: item.label)
            }
        } detail: {
            if let episode {
                PhoneEpisodeDetails(app: app, episode: episode) { perform(.play, for: episode) }
            } else {
                ContentUnavailableView("No Episode Selected", systemImage: "waveform")
            }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            VStack(spacing: 0) {
                if let editing = app.editing { PhoneEpisodeEditStatus(app: app, editing: editing) }
                if let playback = app.playback { CompactMiniPlayer(playback: playback) { nowPlaying = true } }
            }
        }
        .onChange(of: sections, initial: true) {
            item = LibraryBrowse.item(destination, in: sections)
            if item == nil { destination = nil }
        }
        .onChange(of: destination) {
            item = LibraryBrowse.item(destination, in: sections)
            episodeID = nil
        }
        .onChange(of: episodeID) { selectEpisode() }
        .onChange(of: list.episodes) { if episodeID != nil { selectEpisode() } }
    }

    /// Keeps the held Episode when a reload drops it, so its details stay open.
    private func selectEpisode() {
        guard let episodeID else { episode = nil; return }
        if let current = list.episodes.first(where: { $0.id == episodeID }) { episode = current }
        else if episode?.id != episodeID { episode = nil }
    }

    private func perform(_ action: EpisodeSwipeAction, for episode: BrowseEpisode, downloadLabel: EpisodeSwipeLabel? = nil) {
        Task {
            let commands = PhoneEpisodeCommands(editing: app.editing, playback: app.playback)
            switch await commands.perform(action, for: episode) {
            case .handled:
                break
            case .choosePlaylist:
                episodeToAdd = episode
            case .download:
                let download = EpisodeDownloadAction.primary(for: app.downloadStatuses[episode.id]?.phase)
                guard app.supportsManualDownloads, download.swipeLabel == downloadLabel else { return }
                download.perform([episode.id], app: app)
            case .unavailable(let message):
                episodeActionFailure = message
            }
        }
    }
}

/// Device preferences and Publisher Feeds settings for iPhone and iPad.
struct PhoneSettings: View {
    let app: ApplicationModel
    @Binding var alertView: String
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    if let library = app.library {
                        NavigationLink("New Episode Notifications") { PhoneAlertSettings(library: library, selected: $alertView) }
                        NavigationLink("Downloads") { PhoneDownloads(app: app, library: library) }
                    }
                    NavigationLink("Listening Stats") { PhoneStatistics(app: app) }
                    if let editor = app.libraryEditing, let library = app.library {
                        NavigationLink("Import and Export OPML") { PhoneOPML(editor: editor, library: library) }
                    }
                }
                if let library = app.library, let editing = app.editing {
                    PhonePreferences(library: library, editing: editing).id(library.deviceID)
                }
                PhoneConnection(app: app)
                if let editor = app.libraryEditing {
                    Button("Show Getting Started in Views") { editor.showGettingStarted = true; dismiss() }
                }
                Section("Episode Swipes") {
                    EpisodeSwipePickers(preferences: app.episodeSwipePreferences)
                }
                Section {
                    if let library = app.library, let editor = app.libraryEditing, let editing = app.editing {
                        PhoneFeedCheckInterval(library: library, editing: editing).id(editor.scope)
                    }
                    let refresh = app.feedRefreshAction(.all)
                    Button("Refresh Now") { refresh?() }.disabled(refresh == nil)
                    if let progress = app.feedRefreshProgress {
                        HStack { ProgressView(); Text(progress) }.foregroundStyle(.secondary)
                    } else if let status = app.feedRefreshIssue?.message ?? app.feedRefreshStatus {
                        Text(status).foregroundStyle(.secondary)
                    }
                } header: {
                    Text("Publisher Feeds")
                } footer: {
                    Text("Each feed is checked at most this often, including Refresh Now and pull to refresh.")
                }
            }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { dismiss() } }
        }
    }
}

private struct PhoneFeedCheckInterval: View {
    let library: LibraryModel
    let editing: PlaylistEditingModel
    // Built once per view identity, not on every body pass, like the Mac's Check Feeds field.
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }

    init(library: LibraryModel, editing: PlaylistEditingModel) {
        self.library = library; self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits.feedCheck(library, drafts: editing.drafts)))
    }

    var body: some View {
        Picker(FeedCheckChoices.setting, selection: Binding(get: { draft.feedRefreshMinutes }, set: { save($0) })) {
            ForEach(FeedCheckChoices.all, id: \.minutes) { Text($0.label).tag($0.minutes) }
        }
        .onChange(of: library.feedRefreshMinutes) { _, minutes in draft.reconcile(feedRefreshMinutes: minutes) }
        if let error = draft.failures[FeedCheckChoices.setting] {
            Text(error).foregroundStyle(.red)
            Button("Retry Saving Settings") { save(draft.feedRefreshMinutes) }
        }
    }

    private func save(_ minutes: Int64) { draft.saveFeedCheck(minutes, using: editing) }
}

struct PhoneSidebar: View {
    let sections: [BrowseSection]
    let isEmpty: Bool
    @Binding var selection: Destination?

    var body: some View {
        List(selection: $selection) {
            ForEach(sections) { section in
                Section(section.title) {
                    ForEach(section.items) { item in
                        NavigationLink(value: item.destination) {
                            Label(item.title, systemImage: Self.symbol(section.kind, active: item.active))
                        }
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
    @Binding var selection: String?
    let swipes: EpisodeSwipeSettings
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    var body: some View {
        Group {
            if item == nil {
                ContentUnavailableView("Choose a View or Playlist", systemImage: "sidebar.left")
            } else if list.destination != item?.destination {
                ProgressView()
            } else if list.episodes.isEmpty {
                if list.loading { ProgressView() }
                else if list.failed { CompactPageFooter(app: app, list: list) }
                else { ContentUnavailableView("No Episodes", systemImage: "waveform") }
            } else {
                List(selection: $selection) {
                    ForEach(list.episodes) { episode in
                        PhoneEpisodeLink(app: app, episode: episode, swipes: swipes) { perform($0, episode) }
                    }
                    CompactPageFooter(app: app, list: list)
                }
            }
        }
        .navigationTitle(item?.title ?? "")
        .navigationBarTitleDisplayMode(.inline)
        .task(id: CompactListKey(destination: item?.destination, library: app.library?.snapshotIdentity)) {
            guard let destination = item?.destination else { return }
            await list.follow(destination, app: app)
        }
    }
}

#endif
