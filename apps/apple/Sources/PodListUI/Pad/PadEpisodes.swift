#if os(iOS)
import enum PodListDomain.PlaylistPlay
import SwiftUI

/// The middle column: one View, Playlist, podcast or Search. A pointer or
/// keyboard selects without entering a mode: Shift and Command extend the
/// selection, and the arrow keys move it. Select or Edit adds touch checkmarks.
struct PadEpisodes: View {
    let app: ApplicationModel
    let tab: PhoneTab
    let sections: [BrowseSection]
    @Binding var trail: PhoneTrail
    let list: BrowseEpisodeList
    @Binding var selection: Set<String>
    @Binding var editMode: EditMode
    @Binding var searchPresented: Bool
    let subscribe: () -> Void
    let playlistPanel: (PhonePlaylistPanel) -> Void
    let editView: (String?, String?) -> Void
    let findEpisodes: () -> Void
    let showPodcast: (String) -> Void
    let perform: (BrowseEpisodeActions.Item, BrowseEpisode) -> Void

    @State private var summary = ""
    @State private var query = ""
    @State private var titles: [Destination: String] = [:]
    @State private var targets: [BrowseItem] = []
    @State private var dropping = false

    private struct Request: Equatable {
        let destination: Destination?
        let search: String
        let library: LibraryProjectionIdentity?
    }

    var body: some View {
        Group {
            if tab == .search { search } else { episodes(trail.destination) }
        }
        .environment(\.editMode, $editMode)
        .onChange(of: sections, initial: true) {
            targets = sections.first { $0.kind == .playlists }?.items ?? []
            titles = Dictionary(uniqueKeysWithValues: sections.flatMap(\.items).map { ($0.destination, $0.title) })
        }
        .onChange(of: trail.search, initial: true) { query = trail.search.trimmingCharacters(in: .whitespacesAndNewlines) }
        .onChange(of: query) { editMode = .inactive }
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

    // MARK: Destinations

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
        .navigationTitle(PhoneTab.search.rawValue)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if !query.isEmpty {
                ToolbarItem(placement: .primaryAction) {
                    Button("Save as View", systemImage: "bookmark") { searchPresented = false; editView(nil, query) }
                }
            }
        }
        .searchable(text: $trail.search, isPresented: $searchPresented,
                    placement: .navigationBarDrawer(displayMode: .always), prompt: "Episodes or podcasts")
        .onChange(of: trail.search) {
            trail.anchor = nil
            trail.episodeID = nil
        }
    }

    @ViewBuilder private func episodes(_ destination: Destination?) -> some View {
        Group {
            if case let .subscription(id) = destination, let editor = app.libraryEditing {
                rows(.subscription(id))
                    .navigationTitle(app.library?.subscription(id)?.title ?? "Podcast")
                    .searchable(text: $trail.search, prompt: "Search this podcast")
                    .refreshable {
                        if app.library?.activeSubscription(id) != nil { await app.refreshFeeds(.subscription(id)) }
                    }
                    .toolbar { PhoneSubscriptionControls(app: app, id: id, editor: editor).id(id) }
                    .safeAreaInset(edge: .top) {
                        if let text = app.feedRefreshProgress ?? app.feedRefreshIssue?.message ?? app.feedRefreshStatus {
                            Text(text).font(.footnote).foregroundStyle(.secondary).padding(.horizontal)
                        }
                    }
            } else if let destination {
                rows(destination)
                    .navigationTitle(titles[destination] ?? tab.rawValue)
                    .toolbar {
                        if case let .playlist(id) = destination, let playlist = app.library?.playlist(id) {
                            Button("History and Timeline", systemImage: "clock.arrow.circlepath") { playlistPanel(.activity(id)) }
                            Button("Playlist Settings", systemImage: "gearshape") { playlistPanel(.settings(playlist)) }
                        }
                        if case let .view(id) = destination {
                            Button("Edit View", systemImage: "slider.horizontal.3") { editView(id, nil) }
                        }
                    }
            } else {
                ContentUnavailableView("Select a List", systemImage: "sidebar.left",
                                       description: Text("Choose a View, Playlist or podcast in the sidebar."))
            }
        }
        .navigationBarTitleDisplayMode(.inline)
    }

    private func rows(_ destination: Destination) -> some View {
        rowContent(destination)
            .toolbar {
                ToolbarItem(placement: .primaryAction) {
                    let reorders = tab == .playlists
                    // Reserve the button while the first page loads, so the toolbar doesn't shift.
                    Button(editMode.isEditing ? "Done" : reorders ? "Edit" : "Select",
                           systemImage: editMode.isEditing ? "checkmark" : reorders ? "arrow.up.arrow.down" : "checkmark.circle") {
                        searchPresented = false
                        withAnimation { editMode = editMode.isEditing ? .inactive : .active }
                    }
                    .disabled(!editMode.isEditing && (list.destination != destination || list.search != query || list.episodes.isEmpty))
                }
            }
    }

    @ViewBuilder private func rowContent(_ destination: Destination) -> some View {
        if list.destination != destination || list.search != query {
            ProgressView()
        } else if list.episodes.isEmpty {
            if list.loading { ProgressView() }
            else if list.failed { CompactPageFooter(app: app, list: list) }
            else if case let .playlist(id) = destination { emptyPlaylist(id) }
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

    private func emptyPlaylist(_ id: String) -> some View {
        VStack {
            playlistHeader(id).padding()
            ContentUnavailableView {
                Label("Empty Playlist", systemImage: "music.note.list")
            } description: {
                Text("Drag Episodes here, or use Add to Playlist on any Episode.")
            } actions: { Button("Find Episodes", action: findEpisodes) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(dropping ? Color.accentColor.opacity(0.12) : .clear)
        .dropDestination(for: PadEpisodeDrag.self) { drops, _ in
            insert(drops, at: 0, playlistID: id)
        } isTargeted: { dropping = $0 }
    }

    private func populated(_ destination: Destination) -> some View {
        ScrollViewReader { proxy in
            List(selection: $selection) {
                if case let .view(id) = destination, let view = app.library?.savedView(id) {
                    VStack(alignment: .leading) {
                        PhoneViewCount(app: app, filter: view.filter, limit: view.limit)
                        Text(summary).font(.footnote).foregroundStyle(.primary.opacity(0.8))
                    }
                } else if destination == .search {
                    PhoneViewCount(app: app, filter: .init(text: query), limit: nil)
                }
                if case let .subscription(id) = destination, let podcast = app.library?.subscription(id) {
                    DisclosureGroup("About This Podcast") {
                        HStack(alignment: .top) {
                            CompactArtwork(url: ShareLinks.web(podcast.artwork?.url), size: .standard).frame(width: 80)
                            Text(podcast.description ?? podcast.title).font(.callout)
                        }
                    }
                }
                if case let .playlist(id) = destination {
                    playlistHeader(id)
                    entries(id)
                } else {
                    ForEach(list.episodes) { row($0, playlistID: nil) }
                }
                CompactPageFooter(app: app, list: list)
            }
            .id(destination)
            .safeAreaInset(edge: .bottom) {
                if editMode.isEditing || selection.count > 1, let editing = app.editing {
                    PhoneSelectionBar(app: app, editing: editing, playlists: targets, rows: list.episodes,
                                      selection: selection, done: endSelection)
                }
            }
            .scrollDismissesKeyboard(.immediately)
            .onAppear { if let anchor = trail.anchor { proxy.scrollTo(anchor, anchor: .top) } }
            .onScrollTargetVisibilityChange(idType: String.self) { ids in
                if let first = ids.first, trail.anchor != first { trail.anchor = first }
            }
        }
    }

    private func entries(_ id: String) -> some View {
        ForEach(list.episodes) { row($0, playlistID: id) }
            .onMove { offsets, target in reorder(offsets, to: target, playlistID: id) }
            .dropDestination(for: PadEpisodeDrag.self) { drops, index in
                _ = insert(drops, at: index, playlistID: id)
            }
    }

    private func row(_ episode: BrowseEpisode, playlistID: String?) -> some View {
        PadEpisodeRow(app: app, episode: episode, swipes: app.episodeSwipePreferences.settings,
                      batch: batch(for: episode), drag: drag(for: episode, playlistID: playlistID)) { action in
            searchPresented = false
            perform(action, episode)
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

    // MARK: Selection, drags and drops

    /// The selected rows in list order, when this row belongs to a selection of several.
    private func batch(for episode: BrowseEpisode) -> [String]? {
        guard selection.count > 1, selection.contains(episode.id) else { return nil }
        return list.episodes.compactMap { selection.contains($0.id) ? $0.id : nil }
    }

    private func drag(for episode: BrowseEpisode, playlistID: String?) -> PadEpisodeDrag {
        let ids = batch(for: episode) ?? [episode.id]
        let title = ids.count == 1 ? episode.title : "\(ids.count) Episodes"
        return PadEpisodeDrag(ids: ids, sourcePlaylistID: playlistID, title: title)
    }

    private func endSelection() {
        editMode = .inactive
        selection = []
    }

    private func reorder(_ offsets: IndexSet, to boundary: Int, playlistID id: String) {
        guard let entries = app.library?.playlist(id)?.entries,
              boundary <= entries.count, offsets.allSatisfy({ list.episodes.indices.contains($0) }) else { return }
        let moved = Set(offsets.map { list.episodes[$0].id })
        // The boundary after a partial page is still before the next unloaded Entry.
        let before = boundary < list.episodes.count ? list.episodes[boundary].id
            : boundary < entries.count ? entries[boundary].episodeId : nil
        Task { await app.editing?.move(moved, playlistID: id, before: before) }
    }

    /// A drop inserts at the boundary. A drag within the same Playlist moves
    /// instead, so the system's reorder and a dragged selection agree.
    private func insert(_ drops: [PadEpisodeDrag], at boundary: Int, playlistID id: String) -> Bool {
        dropping = false
        let ids = PadEpisodeDrag(ids: drops.flatMap(\.ids), sourcePlaylistID: nil, title: "").ids
        guard let editing = app.editing, !editing.busy, !ids.isEmpty else { return false }
        let entries = app.library?.playlist(id)?.entries ?? []
        let before = boundary < list.episodes.count ? list.episodes[boundary].id
            : boundary < entries.count ? entries[boundary].episodeId : nil
        if drops.allSatisfy({ $0.sourcePlaylistID == id }) {
            let moved = Set(ids).subtracting(before.map { [$0] } ?? [])
            guard !moved.isEmpty else { return false }
            Task { await editing.move(moved, playlistID: id, before: before) }
            return true
        }
        let name = app.library?.playlist(id)?.name ?? "Playlist"
        let insertions = ids.map { DroppedEpisodeInsertion(episodeID: $0, beforeID: before, fallbackBeforeID: before) }
        Task { await editing.addDropped(insertions, to: id, name: "Add to \(name)") }
        return true
    }
}

/// A list row with its swipes, context menu and accessibility actions. In a
/// selection of several, the menu applies to the whole selection.
struct PadEpisodeRow: View {
    let app: ApplicationModel
    let episode: BrowseEpisode
    let swipes: EpisodeSwipeSettings
    let batch: [String]?
    let drag: PadEpisodeDrag
    let perform: (BrowseEpisodeActions.Item) -> Void
    @Environment(\.layoutDirection) private var layout
    private var playlistPlay: PlaylistPlay { app.playChoices.playlistPlay }
    @Environment(\.editMode) private var editMode

    private struct Input: Equatable {
        let episode: BrowseEpisode
        let swipes: EpisodeSwipeSettings
        let layout: LayoutDirection
        let playlistPlay: PlaylistPlay
    }

    private struct Availability: Equatable {
        let canEdit: Bool
        let canPlay: Bool
        let download: EpisodeDownloadAction?
    }

    @State private var resolved: (Input, BrowseEpisodeActions)?

    var body: some View {
        let input = Input(episode: episode, swipes: swipes, layout: layout, playlistPlay: playlistPlay)
        let actions = resolved?.0 == input ? resolved?.1 : nil
        HStack(spacing: 4) {
            VStack(alignment: .leading) {
                CompactEpisodeRow(episode: episode)
                if let id = episode.playlistID, let library = app.library,
                   let entry = library.memberships(episode.id).first(where: { $0.id == id }) {
                    HStack {
                        if library.playlist(id)?.cursor == episode.id {
                            Text(library.state.activePlaylistId == id ? "Current" : "Resume Here").bold()
                        }
                        Text("Position \(Presentation.time(entry.position))").monospacedDigit()
                    }.font(.caption).foregroundStyle(.secondary)
                }
            }
            if editMode?.wrappedValue.isEditing != true {
                Button {
                    perform(.init(id: .addToPlaylist, label: .add))
                } label: {
                    Image(systemName: "plus").font(.title3).frame(width: 44, height: 44).contentShape(Rectangle())
                }
                .buttonStyle(.borderless)
                .hoverEffect(.highlight)
                .accessibilityLabel("Add to Playlist, \(episode.title)")
                .disabled(app.editing?.busy != false)
            }
        }
        .frame(minHeight: 56)
        .contentShape(Rectangle())
        .swipeActions(edge: .leading) { swipeButton(actions?.leading) }
        .swipeActions(edge: .trailing) { swipeButton(actions?.trailing) }
        .contextMenu {
            if let batch { batchActions(batch) } else { actionButtons(actions?.items ?? []); entryActions }
        }
        .accessibilityActions { actionButtons(actions?.items ?? []); entryActions }
        .draggable(drag) {
            Label(drag.title, systemImage: drag.ids.count > 1 ? "square.stack" : "waveform")
                .padding(8).background(.regularMaterial, in: .rect(cornerRadius: 8))
        }
        .task(id: input) { await resolve(input) }
    }

    @ViewBuilder private func batchActions(_ ids: [String]) -> some View {
        if let editing = app.editing {
            Section("\(ids.count) Episodes") {
                Button("Star", systemImage: "star") { Task { await editing.setStar(ids, starred: true) } }
                Button("Unstar", systemImage: "star.slash") { Task { await editing.setStar(ids, starred: false) } }
                Button("Mark Played", systemImage: "checkmark.circle") { Task { await editing.markPlayed(ids, played: true) } }
                Button("Mark Unplayed", systemImage: "circle") { Task { await editing.markPlayed(ids, played: false) } }
                if let id = episode.playlistID {
                    Button("Remove from Playlist", systemImage: "minus.circle", role: .destructive) {
                        Task { await editing.remove(ids, playlistID: id) }
                    }
                }
            }
        }
    }

    @ViewBuilder private var entryActions: some View {
        if let id = episode.playlistID, let editing = app.editing, let lookup = app.library?.playlistEntries(id) {
            if playlistPlay != .keep, app.playback != nil {
                Button(EpisodeSwipeLabel.playFromHere.title, systemImage: EpisodeSwipeLabel.playFromHere.symbol) {
                    Task { await editing.playFromHere(playlistID: id, episodeID: episode.id) }
                }
            }
            if lookup.canMove([episode.id], down: false) {
                Button("Move Up", systemImage: "arrow.up") { Task { await editing.move([episode.id], playlistID: id, down: false) } }
            }
            if lookup.canMove([episode.id], down: true) {
                Button("Move Down", systemImage: "arrow.down") { Task { await editing.move([episode.id], playlistID: id, down: true) } }
            }
            Button("Remove from Playlist", systemImage: "minus.circle", role: .destructive) {
                Task { await editing.remove([episode.id], playlistID: id) }
            }
        }
    }

    private func resolve(_ input: Input) async {
        let changes = Observations {
            let commands = PhoneEpisodeCommands(editing: app.editing, playback: app.playback)
            let download: EpisodeDownloadAction? = commands.canEdit && app.supportsManualDownloads && !input.episode.isPlaceholder
                ? .primary(for: app.downloadStatus(for: input.episode.id)?.phase) : nil
            return Availability(canEdit: commands.canEdit, canPlay: commands.canPlay, download: download)
        }
        var previous: Availability?
        for await availability in changes {
            guard !Task.isCancelled else { return }
            guard availability != previous else { continue }
            previous = availability
            resolved = (input, BrowseEpisodeActions(episode: input.episode, settings: input.swipes, layout: input.layout,
                canEdit: availability.canEdit, canPlay: availability.canPlay, download: availability.download,
                playlistPlay: input.playlistPlay))
        }
    }

    @ViewBuilder private func swipeButton(_ item: BrowseEpisodeActions.Item?) -> some View {
        if let item {
            EpisodeSwipeButton(label: item.label) { perform(item) }
        }
    }

    private func actionButtons(_ items: [BrowseEpisodeActions.Item]) -> some View {
        ForEach(items) { item in
            Button { perform(item) } label: { Label(item.label.title, systemImage: item.label.symbol) }
        }
    }
}
#endif
