#if os(iOS)
import enum PodListDomain.PlaylistPlay
import SwiftUI

/// The iPad Library: the sidebar, the chosen list and Episode details side by
/// side. A narrow window collapses the same split view into one stack, so a
/// resize keeps every sheet, draft, selection and the one player.
struct PadLibrary: View {
    let app: ApplicationModel
    let sections: [BrowseSection]
    @Binding var linkedDestination: Destination?
    let settings: () -> Void
    let subscribe: () -> Void
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    @SceneStorage("pad.navigation") private var saved: Data?
    @SceneStorage("pad.windowLink") private var appliedLink = ""
    @AppStorage("pad.lastNavigation") private var lastNavigation: Data?
    @AppStorage("PodList.focus") private var focusData: Data?
    @Environment(\.padWindowLink) private var windowLink
    @Environment(\.scenePhase) private var phase
    @Environment(\.openWindow) private var openWindow
    @Environment(\.supportsMultipleWindows) private var multipleWindows

    @State private var navigation = PhoneNavigation()
    @State private var focus = PhoneFocusHistory()
    @State private var columns = NavigationSplitViewVisibility.all
    @State private var restored = false
    @State private var list = BrowseEpisodeList()
    @State private var selection: Set<String> = []
    @State private var editMode = EditMode.inactive
    @State private var held: BrowseEpisode?
    @State private var searchPresented = false
    @State private var nowPlaying = false
    @State private var playlist: BrowseItem?
    @State private var playerChoices: [BrowseItem] = []
    @State private var panel: PhonePlaylistPanel?
    @State private var viewRequest: PhoneViewRequest?

    private struct Snapshot: Codable {
        let device: String
        let navigation: PhoneNavigation
        var focus: PhoneFocusHistory?
        var columns: NavigationSplitViewVisibility?
    }

    private struct SnapshotState: Equatable {
        let navigation: PhoneNavigation
        let focus: PhoneFocusHistory
        let columns: NavigationSplitViewVisibility
    }

    private var trail: PhoneTrail { navigation[navigation.tab] }

    var body: some View {
        // Below the split view, not an inset of it: insets don't reach its columns, so the player covered
        // the bar for selected Episodes.
        VStack(spacing: 0) {
            NavigationSplitView(columnVisibility: $columns, preferredCompactColumn: compactColumn) {
                PadSidebar(app: app, sections: sections, selection: sidebarSelection, subscribe: subscribe,
                           settings: settings, newPlaylist: { panel = .create }, newView: { editView(nil, nil) },
                           playlistPanel: { panel = $0 }, editView: { editView($0, nil) },
                           openInNewWindow: multipleWindows ? { open($0) } : nil)
            } content: {
                PadEpisodes(app: app, tab: navigation.tab, sections: sections, trail: $navigation[navigation.tab],
                            list: list, selection: $selection, editMode: $editMode, searchPresented: $searchPresented,
                            subscribe: subscribe, playlistPanel: { panel = $0 }, editView: editView,
                            findEpisodes: showSearch, showPodcast: { show(.subscription($0)) }, perform: perform)
            } detail: {
                NavigationStack { details }
            }
            if let editing = app.editing { PhoneEpisodeEditStatus(app: app, editing: editing) }
            PhoneJumpOffer(playback: app.playback)
            if let playback = app.playback, playback.hasDisplay {
                PhonePlayerBar(playback: playback, playlist: playlist?.title) { nowPlaying = true }
                    .padding(.vertical, 4)
                    .background(.bar)
            }
        }
        .modifier(PhoneUndoBridge(editing: app.editing))
        .focusedSceneValue(\.padActions, actions)
        .focusedSceneValue(\.padPlayback, app.playback)
        .sheet(item: $panel) { panel in
            if let editing = app.editing {
                NavigationStack {
                    switch panel {
                    case .create:
                        PhonePlaylistEditor(app: app, editing: editing, playlist: nil) { show(.playlist($0)) }
                    case .settings(let playlist):
                        PhonePlaylistEditor(app: app, editing: editing, playlist: playlist) { show(.playlist($0)) }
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
                    if let id { show(.view(id)) }
                    else if case .view = trail.destination, navigation.tab == .views {
                        // A deleted View leaves the sidebar with nothing selected.
                        navigation[.views] = PhoneTrail()
                    }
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
            if !restored { restore() }
            playerChoices = sections.first { $0.kind == .playlists }?.items ?? []
            reconcile()
            applyFocus()
            updatePlaylist()
        }
        .onChange(of: linkedDestination, initial: true) {
            guard let value = linkedDestination else { return }
            linkedDestination = nil
            show(value)
        }
        .onChange(of: windowLink) { applyWindowLink() }
        .onChange(of: app.playback?.queueTarget) { updatePlaylist() }
        .onChange(of: focusData) { applyFocus() }
        .onChange(of: navigation.tab) { matchSelection() }
        .onChange(of: trail.destination) {
            editMode = .inactive
            matchSelection()
        }
        .onChange(of: trail.episodeID, initial: true) {
            if let id = trail.episodeID { if selection != [id] { selection = [id] } }
            else if selection.count == 1, !editMode.isEditing { selection = [] }
            updateDetails()
        }
        .onChange(of: selection) {
            guard !editMode.isEditing else { return }
            let id = selection.count == 1 ? selection.first : nil
            if navigation[navigation.tab].episodeID != id { navigation[navigation.tab].episodeID = id }
        }
        .onChange(of: editMode) {
            if editMode.isEditing { navigation[navigation.tab].episodeID = nil }
            else if selection.count > 1 || navigation[navigation.tab].episodeID == nil { selection = [] }
        }
        .onChange(of: list.episodes) {
            updateDetails()
            if !list.loading, list.destination == trail.destination || navigation.tab == .search {
                let visible = Set(list.episodes.map(\.id))
                let kept = selection.filter { visible.contains($0) || $0 == trail.episodeID }
                if kept != selection { selection = kept }
            }
        }
        .onChange(of: SnapshotState(navigation: navigation, focus: focus, columns: columns)) {
            guard restored, let device = app.library?.deviceID else { return }
            saved = try? JSONEncoder().encode(Snapshot(device: device, navigation: navigation, focus: focus, columns: columns))
        }
        // A window opened after a cold launch may have no restoration data.
        // Coalesce scroll and search changes before writing the fallback.
        .task(id: saved) {
            guard let saved, restored else { return }
            do { try await Task.sleep(for: .milliseconds(350)) } catch { return }
            lastNavigation = saved
        }
        .onChange(of: phase) {
            if phase == .background, restored, let saved { lastNavigation = saved }
        }
    }

    // MARK: Columns and selection

    /// The sidebar selects a place in one of the four phone sections, so each
    /// keeps its own list, search, scroll position and Episode.
    private var sidebarSelection: Binding<Destination?> {
        Binding {
            trail.destination
        } set: { value in
            guard let value else {
                // A narrow window went back to the sidebar.
                navigation[navigation.tab].destination = nil
                navigation[navigation.tab].episodeID = nil
                return
            }
            show(value)
        }
    }

    private var compactColumn: Binding<NavigationSplitViewColumn> {
        Binding {
            if trail.episodeID != nil { .detail }
            else if trail.destination != nil { .content }
            else { .sidebar }
        } set: { column in
            switch column {
            case .sidebar:
                navigation[navigation.tab].destination = nil
                navigation[navigation.tab].episodeID = nil
            case .content:
                navigation[navigation.tab].episodeID = nil
            default:
                break
            }
        }
    }

    private func show(_ destination: Destination) {
        guard let tab = PhoneTab(destination) else { return }
        navigation.tab = tab
        // Returning to a place restores its Episode, search and position.
        if navigation[tab].destination != destination { navigation[tab].open(destination) }
    }

    private func show(_ tab: PhoneTab) {
        if tab == .search { showSearch(); return }
        if navigation[tab].destination == nil, let first = sections.first(where: { $0.kind == tab.section })?.items.first {
            navigation[tab].open(first.destination)
        }
        navigation.tab = tab
    }

    private func showSearch() {
        show(Destination.search)
        searchPresented = true
    }

    private func matchSelection() {
        let wanted: Set<String> = trail.episodeID.map { [$0] } ?? []
        if selection != wanted { selection = wanted }
        updateDetails()
    }

    private func editView(_ id: String?, _ search: String?) {
        guard let editor = app.libraryEditing else { return }
        viewRequest = .make(editor: editor, existing: id.flatMap { app.library?.savedView($0) }, search: search)
    }

    private func open(_ destination: Destination) {
        guard let link = PadLibrary.link(destination, library: app.library) else { return }
        openWindow(id: PadWindow.library, value: link)
    }

    static func link(_ destination: Destination, library: LibraryModel?) -> URL? {
        switch destination {
        case let .view(id): PodListLink.view(id).url
        case let .playlist(id): PodListLink.playlist(id).url
        case let .subscription(id): library?.subscription(id).map { PodListLink.podcast($0.feedUrl).url }
        default: nil
        }
    }

    // MARK: Restoration

    private func restore() {
        if let saved = saved ?? lastNavigation, let snapshot = try? JSONDecoder().decode(Snapshot.self, from: saved),
           snapshot.device == app.library?.deviceID {
            navigation = snapshot.navigation
            focus = snapshot.focus ?? PhoneFocusHistory()
            if let value = snapshot.columns { columns = value }
        }
        restored = true
        applyWindowLink()
        matchSelection()
    }

    /// Search is a place of its own, so it survives the sidebar's reconciliation.
    private func reconcile() {
        let search = navigation[.search]
        navigation.reconcile(sections) { app.library?.subscription($0) != nil }
        navigation[.search] = search
    }

    private func applyWindowLink() {
        guard restored, let url = windowLink, url.absoluteString != appliedLink else { return }
        appliedLink = url.absoluteString
        let destination: Destination? = switch PodListLink(url: url) {
        case let .view(id): .view(id)
        case let .playlist(id): .playlist(id)
        case let .podcast(feed): app.library?.subscriptionForFeed(feed).map { .subscription($0.id) }
        case .episode, nil: nil
        }
        if let destination, LibraryBrowse.item(destination, in: sections) != nil || PhoneTab(destination) == .library {
            show(destination)
        }
    }

    private func applyFocus() {
        guard restored, let device = app.library?.deviceID else { return }
        let request = focusData.flatMap { try? JSONDecoder().decode(PhoneFocus.self, from: $0) }
        focus.apply(request, device: device, sections: sections, navigation: &navigation)
    }

    private func updatePlaylist() {
        playlist = app.playback?.queueTarget.flatMap { LibraryBrowse.item(.playlist($0.playlistID), in: sections) }
    }

    // MARK: Details

    private func updateDetails() {
        guard let id = trail.episodeID else { held = nil; return }
        if let row = list.episodes.first(where: { $0.id == id }) { held = row }
        else if held?.id != id { held = nil }
    }

    @ViewBuilder private var details: some View {
        if editMode.isEditing || selection.count > 1 {
            ContentUnavailableView {
                Label(selection.isEmpty ? "Select Episodes" : "\(selection.count) Episodes Selected", systemImage: "checklist")
            } description: {
                Text("Use the bar below the list, or drag the selection to a Playlist in the sidebar.")
            }
        } else if let held, held.id == trail.episodeID {
            PhoneEpisodeDetails(app: app, episode: held, add: {
                perform(.init(id: .addToPlaylist, label: .add), held)
            }, showPodcast: { show(.subscription($0)) }) {
                perform(.init(id: .play, label: held.playlistID == nil ? .playNow : .playFromHere), held)
            }
            .id(held.id)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Close Details", systemImage: "xmark") { navigation[navigation.tab].episodeID = nil }
                }
            }
        } else if trail.episodeID != nil && list.loading {
            ProgressView()
        } else if trail.episodeID != nil {
            ContentUnavailableView("Episode Unavailable", systemImage: "waveform")
        } else {
            ContentUnavailableView("No Episode Selected", systemImage: "waveform",
                                   description: Text("Choose an Episode to see its details."))
        }
    }

    // MARK: Commands

    private var actions: PadCommandActions {
        let editing = app.editing != nil
        return PadCommandActions(
            show: { show($0) },
            search: showSearch,
            newPlaylist: editing ? { panel = .create } : nil,
            newView: app.libraryEditing != nil ? { editView(nil, nil) } : nil,
            addPodcast: subscribe,
            settings: settings,
            nowPlaying: app.playback?.hasDisplay == true ? { nowPlaying = true } : nil,
            playSelected: held.flatMap { row in
                guard row.id == trail.episodeID, !editMode.isEditing else { return nil }
                return { perform(.init(id: .play, label: row.playlistID == nil ? .playNow : app.playChoices.playlistPlay.rowLabel), row) }
            },
            openInNewWindow: multipleWindows ? trail.destination.flatMap { destination in
                PadLibrary.link(destination, library: app.library).map { _ in { open(destination) } }
            } : nil,
            refresh: {
                Task { if app.isStandalone { await app.refreshFeeds(.all) } else { await app.sync() } }
            })
    }
}

/// The scene identifier of Library windows opened from a View, Playlist or podcast.
public enum PadWindow {
    public static let library = "library"
}
#endif
