#if os(iOS)
import CoreSpotlight
import PodListData
import AppIntents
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
                PadLibrary(app: app, sections: sections, linkedDestination: $linkedDestination, settings: { showingSettings = true },
                           subscribe: { feedAddress = ""; addingPodcast = true }) { action, episode in
                    perform(action.id, for: episode, downloadLabel: action.label)
                }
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
            case .destination(let value): linkedDestination = value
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
        }
    }

    private var pendingLink: PhoneIncoming? {
        guard app.library?.snapshot.isReady == true, !sections.isEmpty, !showingSettings,
              !addingPodcast, sharedEpisode == nil, episodeToAdd == nil else { return nil }
        return incoming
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

/// Settings for iPhone and iPad: the shared groups, each with its own page.
struct PhoneSettings: View {
    let app: ApplicationModel
    @Binding var alertView: String
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        NavigationStack {
            List(SettingsGroup.allCases) { group in
                NavigationLink(value: group) { Label(group.title, systemImage: group.symbol) }
            }
            .navigationDestination(for: SettingsGroup.self) { group in
                page(group).navigationTitle(group.title)
            }
            .navigationTitle("Settings")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { dismiss() } }
        }
    }

    @ViewBuilder private func page(_ group: SettingsGroup) -> some View {
        Form {
            switch group {
            case .playback:
                if let library = app.library, let editing = app.editing {
                    PhonePlaybackSettings(library: library, editing: editing).id(library.deviceID)
                } else { PhonePlayPlacement() }
            case .playlists: PhonePlaylistSettings(app: app, alertView: $alertView)
            case .appearance:
                Section("Episode swipes") { EpisodeSwipePickers(preferences: app.episodeSwipePreferences) }
            case .server: PhoneConnection(app: app)
            case .automation: PhoneAutomation()
            case .help:
                if let editor = app.libraryEditing {
                    Button("Show Getting started in Views") { editor.showGettingStarted = true; dismiss() }
                }
                NavigationLink("Listening stats") { PhoneStatistics(app: app) }
            }
        }
    }
}

private struct PhonePlaylistSettings: View {
    let app: ApplicationModel
    @Binding var alertView: String

    var body: some View {
        if let library = app.library, let editing = app.editing {
            Section { PhoneDeletedPlaylists(library: library, editing: editing).id(library.deviceID) }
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
        } footer: {
            Text("Each feed is checked at most this often, including Refresh Now and pull to refresh.")
        }
        if let library = app.library {
            Section {
                NavigationLink("New Episode notifications") { PhoneAlertSettings(library: library, selected: $alertView) }
                NavigationLink("Downloads") { PhoneDownloads(app: app, library: library) }
                if let editor = app.libraryEditing {
                    NavigationLink("Import and export (OPML)") { PhoneOPML(editor: editor, library: library) }
                }
            }
        }
    }
}

/// Everything here works from the start, so it says what there is and where to find it.
private struct PhoneAutomation: View {
    var body: some View {
        Section("Shortcuts and Siri") {
            Text("Play, pause, add Episodes to a Playlist, mark them, or open a View or Playlist.")
            ShortcutsLink()
        }
        Section("Widgets and controls") {
            Text("Add the PodList widget to the Home Screen or Lock Screen, or a PodList control to Control Center. They can resume, star the current Episode or switch Playlist.")
        }
        Section {
            Text("Show a View or Playlist during a Focus. Choose it in the Settings app, under Focus.")
        } header: {
            Text("Focus")
        } footer: {
            Text("There’s nothing to turn on in PodList.")
        }
    }
}

private struct PhoneFeedCheckInterval: View {
    let library: LibraryModel
    let editing: PlaylistEditingModel
    // Built once per view identity, not on every body pass, like the Mac's Check feeds field.
    @StateObject private var state: SheetState<GeneralSettingsEdits>
    private var draft: GeneralSettingsEdits { state.value }

    init(library: LibraryModel, editing: PlaylistEditingModel) {
        self.library = library; self.editing = editing
        _state = StateObject(wrappedValue: SheetState(GeneralSettingsEdits.feedCheck(library, drafts: editing.drafts)))
    }

    var body: some View {
        Picker(FeedCheckChoices.title, selection: Binding(get: { draft.feedRefreshMinutes }, set: { save($0) })) {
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

enum PhoneSidebar {
    static func symbol(_ kind: BrowseSection.Kind, active: Bool) -> String {
        switch kind {
        case .views: "line.3.horizontal.decrease.circle"
        case .playlists: active ? "play.circle.fill" : "list.bullet"
        case .subscriptions: "dot.radiowaves.left.and.right"
        }
    }
}

#endif
