#if os(macOS)
import SwiftUI
import PodListData
import PodListDomain

public struct PodListWindow: SwiftUI.View {
    @Bindable private var app: ApplicationModel
    @State private var window = WindowModel()
    @State private var storeRows = StoreEpisodeRows()
    @State private var sidebarCounts = SidebarCounts()
    @State private var linkError: String?
    @State private var playlistPresentation = PlaylistPresentation()
    @State private var episodeNavigationActions = EpisodeNavigationActions()
    @FocusState private var viewsFocused: Bool
    @State private var editingView: ViewEditorDraft?
    @State private var focusViewName = false
    @SceneStorage("PodList.viewDraftWindowID") private var viewDraftWindowID = ""
    @State private var creatingView = false
    @State private var showBulkRules = false
    @State private var showSubscriptionSettings = false
    @State private var podcastEpisodes = PodcastEpisodeSelectionSource()
    @State private var playbackBarHeight: CGFloat = 0
    @State private var columns = NavigationSplitViewVisibility.all
    @State private var paneLayoutWidth: Double?
    @State private var sceneInspectorEnabled: Bool?
    @State private var inspectorExplicitlyOpened = false
    @SceneStorage("PodList.windowContext.v1") private var savedContext: Data?
    @State private var contextLoaded = false
    @State private var contextLibraryID: String?
    @AppStorage("PodList.inspectorVisible") private var defaultInspectorVisible = true
    @Environment(\.locale) private var locale
    @Environment(\.openWindow) private var openWindow
    @Environment(\.hostedOpenWindow) private var hostedOpenWindow
    private let initialDestination: Destination?

    public init(app: ApplicationModel, initialDestination: Destination? = nil) {
        self.app = app; self.initialDestination = initialDestination
    }

    init(app: ApplicationModel, initialDestination: Destination, window: WindowModel) {
        self.app = app; self.initialDestination = initialDestination
        _window = State(initialValue: window)
    }

    public var body: some SwiftUI.View {
        #if DEBUG
        let _ = app.libraryWindowBodyEvaluated?()
        #endif
        Group {
            if let library = app.library, contextLoaded {
                connected(library)
            } else if app.starting || app.library != nil {
                ProgressView("Opening Library…").accessibilityLabel("Opening Library")
            } else {
                WelcomeView(app: app)
            }
        }
        .frame(minWidth: 760, minHeight: 500)
        .onGeometryChange(for: Double.self) { $0.size.width } action: { width in
            guard width.isFinite, width > 0 else { return }
            // Leave per-pixel sizing to the table and split view during a resize.
            if let old = paneLayoutWidth,
               (old >= LibraryPanes.threePaneWidth) == (width >= LibraryPanes.threePaneWidth),
               LibraryToolbarLayout.widthBand(old) == LibraryToolbarLayout.widthBand(width),
               (old <= 1_100) == (width <= 1_100) { return }
            paneLayoutWidth = width
            if contextLoaded { updatePanes(.layoutChanged) }
        }
        .alert("Cannot Open PodList Link", isPresented: Binding(get: { linkError != nil }, set: { if !$0 { linkError = nil } })) {
            Button("OK", role: .cancel) { linkError = nil }
        } message: { Text(linkError ?? "") }
        .task { await app.start() }
        .modifier(LibrarySceneActivity(app: app))
        .onChange(of: app.library?.snapshotIdentity, initial: true) { _, _ in
            if !contextLoaded, let library = app.library { restoreContext(in: library) }
        }
        .onChange(of: app.origin) { _, _ in
            guard contextLoaded, contextLibraryID != (app.origin ?? "standalone") else { return }
            contextLoaded = false
            window.clearListMemory(); playlistPresentation.sheet = nil; editingView = nil
            if let library = app.library { restoreContext(in: library) }
        }
    }

    private func openLink(_ link: PodListLink) {
        let request = window.beginLinkRequest()
        linkError = nil
        Task {
            guard let library = app.library, let database = app.database else { return }
            let available = await link.exists(in: library, store: database.episodeStore)
            guard app.database === database,
                  let opened = window.finishLinkRequest(request, link: link, in: library, available: available) else { return }
            if !opened {
                linkError = "This \(link.kindName) is no longer in this Library. It may have been removed or belong to another Library."
            }
        }
    }

    private func openActivePlaylist() {
        guard let library = app.library else { return }
        window.nowPlaying.close()
        window.navigate(to: .playlist(library.state.activePlaylistId))
        window.showPlaylistTab(.entries)
    }

    private var podcastFeed: String? { window.podcastFeed }
    private var inspectorEnabled: Bool { sceneInspectorEnabled ?? defaultInspectorVisible }
    private var sidebarVisible: Bool { columns != .detailOnly }

    private var sidebarTitle: String { sidebarVisible ? "Hide Sidebar" : "Show Sidebar" }

    private func toggleSidebar() {
        sidebarPresentation.wrappedValue = sidebarVisible ? .detailOnly : .all
    }

    private var sidebarPresentation: Binding<NavigationSplitViewVisibility> {
        Binding(get: { columns }, set: { visibility in
            guard visibility != columns else { return }
            updatePanes(.sidebar(visibility != .detailOnly), requestedColumns: visibility)
        })
    }

    private func setInspectorVisible(_ visible: Bool) {
        let preferenceChanged = visible != inspectorEnabled
        sceneInspectorEnabled = visible
        if !visible || (paneLayoutWidth ?? .infinity) < LibraryPanes.threePaneWidth {
            updatePanes(.inspector(visible))
        }
        if preferenceChanged { defaultInspectorVisible = visible }
    }

    private func openInspectorForSelection() {
        guard window.supportsEpisodeInspector else { return }
        if !inspectorEnabled {
            sceneInspectorEnabled = true
            defaultInspectorVisible = true
        }
        updatePanes(.episodeSelected)
    }

    private func openPodcastInSubscriptions(_ subscriptionID: String) {
        guard app.library?.activeSubscription(subscriptionID) != nil else { return }
        window.nowPlaying.close()
        window.navigate(to: .subscription(subscriptionID))
    }

    private var paneState: LibraryPanes {
        LibraryPanes(sidebar: sidebarVisible, inspector: inspectorExplicitlyOpened)
    }

    private func updatePanes(_ action: LibraryPanes.Action, requestedColumns: NavigationSplitViewVisibility? = nil) {
        let panes = paneState.applying(action, width: paneLayoutWidth ?? .infinity)
        if !panes.inspector {
            if inspectorExplicitlyOpened, case .sidebar(true) = action {
                // Revealing the sidebar can widen the native window. Preserve the
                // narrow pane swap even if that resize crosses the wide breakpoint.
                sceneInspectorEnabled = false
            }
            inspectorExplicitlyOpened = false
        }
        if !panes.sidebar { columns = .detailOnly }
        else if let requestedColumns { columns = requestedColumns }
        if panes.inspector { inspectorExplicitlyOpened = true }
    }

    private func inspectorPresentation(hasSelection: Bool) -> Binding<Bool> {
        window.inspectorPresentation(Binding(get: {
            guard let paneLayoutWidth else { return false }
            return paneState.presentsInspector(width: paneLayoutWidth, hasSelection: hasSelection, enabled: inspectorEnabled)
        }, set: { presented in
            // The framework can report a dismissal after selection or layout
            // has already hidden the pane. Only an open pane can be dismissed.
            guard !presented, let paneLayoutWidth,
                  paneState.presentsInspector(width: paneLayoutWidth, hasSelection: hasSelection, enabled: inspectorEnabled),
                  paneLayoutWidth < LibraryPanes.threePaneWidth || !window.selection.isEmpty else { return }
            setInspectorVisible(false)
        }))
    }


    private struct StoreTaskIdentity: Equatable {
        let request: StoreEpisodeRequest?
        let origin: WindowModel.RestorationOrigin
    }

    private func connected(_ library: LibraryModel) -> some SwiftUI.View {
        let showsEpisodeInspector = window.supportsEpisodeInspector
        let origin = editOrigin(in: library)
        let playbackInset = app.playback?.hasDisplay == true ? playbackBarHeight : 0
        let deletedPlaylist = deletedPlaylistBehindSettings(in: library)
        let storeRequest = app.database.flatMap {
            StoreEpisodeRequest.make(database: $0, destination: window.destination, search: window.search,
                                     podcastPage: window.isPodcastPage, library: library,
                                     playlistTab: window.playlistTab, isTrashed: deletedPlaylist != nil, podcastFeed: window.podcastFeed,
                                     displaySort: window.displaySort)
        }
        let sidebarInput = SidebarCounts.Input(library: library, database: app.database)
        let stored = storeRequest == nil ? nil : storeRows
        let episodeSelection = LibraryEpisodeSelection(window: window, library: library,
                                                       deletedPlaylist: deletedPlaylist, podcastEpisodes: podcastEpisodes, stored: stored)
        let inspectorState = EpisodeInspectorState(width: paneLayoutWidth, enabled: inspectorEnabled,
                                                   presentation: inspectorPresentation, setVisible: setInspectorVisible)
        let followUp = window.followUpActions(in: library) { app.library }
        return NavigationSplitView(columnVisibility: sidebarPresentation) {
            librarySidebar(library, playbackInset: playbackInset)
                .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
        } detail: {
            libraryDetail(library, stored: stored, deletedPlaylist: deletedPlaylist, origin: origin,
                          episodeSelection: episodeSelection, inspectorState: inspectorState, followUp: followUp)
        }
        // Disable interaction on the individual panes only. Disabling hit testing
        // on the native split view removes its toolbar inset while the player is open.
        .accessibilityHidden(window.nowPlaying.isOpen)
        .modifier(PlaybackSeekHost(app: app))
        .overlay(alignment: .bottom) {
            if let playback = app.playback, playback.hasDisplay {
                NowPlayingSurface(presentation: window.nowPlaying, controller: playback, library: library, app: app,
                    playlistPresentation: playlistPresentation, openPlaylist: openActivePlaylist,
                    barHeightChanged: { playbackBarHeight = $0 })
                    .environment(\.podListRecoveryIndexed, true)
            }
        }
        .environment(\.libraryPlaybackBarInset, playbackInset)
        .environment(\.episodeSwipeSettings, app.episodeSwipePreferences.settings)
        .background(LibrarySearchShortcut(window: window))
        .onDrop(of: LibraryWindowDropTarget.types, delegate: LibraryWindowDropTarget(available: app.libraryEditing != nil && app.libraryEditing?.busy == false) { batch in
            await app.libraryEditing?.selectLibraryDrops(batch)
        })
        .modifier(PlaylistSheetHost(presentation: playlistPresentation, app: app, nowPlaying: window.nowPlaying, created: { window.navigate(to: .playlist($0)) }))
        .modifier(LibraryCommandFocus(app: app, selection: episodeSelection, inspector: inspectorState,
            presentation: playlistPresentation, origin: origin, sidebarVisible: sidebarVisible, locale: locale,
            availableMenuActions: { windowMenuAvailability(followUp: followUp) },
            callbacks: .init(add: { hostedOpenWindow?("add-podcasts") ?? openWindow(id: "add-podcasts") }, newView: { newView() },
                editView: { if let library = app.library { editCurrentView(library) } },
                openInNewWindow: { if let destination = window.openableInNewWindow { openDestinationInNewWindow(destination) } },
                renameView: { if let library = app.library { renameViewAction(library)?() } },
                deleteView: { if let library = app.library { deleteViewAction(library)?() } },
                toggleSidebar: toggleSidebar, showInspector: { setInspectorVisible(true) },
                performMenuAction: performWindowMenuAction)))
        .sheet(isPresented: Binding(get: { app.libraryEditing?.importPresented == true }, set: { app.libraryEditing?.importPresented = $0 })) {
            if let editor = app.libraryEditing {
                PodListSheet(title: editor.groupsDroppedImport ? "Import Podcasts" : "Import OPML", width: 600, actionTitle: editor.importReady ? "Import" : "Close",
                             actionEnabled: !editor.importReady || editor.importTotal > 0,
                             cancelTitle: editor.importReady ? "Cancel" : nil,
                             cancel: { editor.cancelImportSelection(); editor.importPresented = false },
                             action: {
                                 if editor.importReady { EditOrigin.$current.withValue(origin) { editor.startImport() } }
                                 else { editor.importPresented = false }
                             }) {
                    OPMLImportContent(editor: editor, choose: { LibraryFileActions.importOPML(app) }, inSheet: true)
                } status: {
                    LibraryFeedback(editor: editor)
                } secondary: {
                    if editor.importReady { Button("Choose a Different File…") { LibraryFileActions.importOPML(app) } }
                }
                .focusedSceneValue(\.podListPanelActions, MenuActionContext(actions: [.done: { editor.importPresented = false }]))
                .onExitCommand { editor.importPresented = false }
            }
        }
        .sheet(isPresented: Binding(get: { editingView != nil }, set: { if !$0 { editingView = nil } })) {
            if let view = editingView, let editor = app.libraryEditing {
                ViewEditorScreen(editor: editor, app: app, library: library, draft: view, creating: creatingView,
                                 windowID: viewDraftWindowID, focusName: focusViewName) { id in
                    editingView = nil
                    if let id { window.navigate(to: .view(id)) }
                }
            }
        }
        .focusedSceneValue(\.podListEditHistory, EditHistoryCommandContext(restoredEntriesHandler: restoredEntriesHandler))
        .background(LibraryNavigationHost(navigation: app.libraryNavigation, model: window, openPodcast: window.beginPodcastPage, openLink: openLink))
        .background(LibraryPlaybackSpaceHost(toggle: .init(controller: app.playback, library: library)))
        .focusedSceneValue(\.podListOpenPlaylist, openActivePlaylist)
        .focusedSceneValue(\.podListNowPlayingPresentation, window.nowPlaying)
        .focusedSceneValue(\.podListNowPlaying, { window.nowPlaying.open() })
        .onChange(of: app.playback?.hasDisplay) { _, hasDisplay in
            if hasDisplay != true { window.nowPlaying.close() }
        }
        .task(id: sidebarInput) { await sidebarCounts.run(sidebarInput, library: library, clock: app.episodeCountClock) }
        .task(id: StoreTaskIdentity(request: storeRequest, origin: window.restorationOrigin)) {
            guard let storeRequest else { storeRows.deactivate(); return }
            await storeRows.run(storeRequest.query(now: library.now), database: storeRequest.database,
                                window: window, ready: library.snapshot.isReady,
                                clock: app.episodeCountClock)
        }
        .modifier(StoredEpisodeEditorBinding(rows: storeRows, editor: storeRequest == nil ? nil : app.editing))
        .modifier(StoredEpisodeSyncActivity(rows: storeRows, app: app))
        .onChange(of: library.snapshot.isReady) { _, ready in storeRows.setReady(ready) }
        .onChange(of: app.library?.snapshotIdentity) { _, _ in
            if let library = app.library {
                reconcileSelection(library)
            }
        }
        .onChange(of: app.libraryEditing?.showGettingStarted == true, initial: true) { _, offer in
            if offer { hostedOpenWindow?("getting-started") ?? openWindow(id: "getting-started") }
        }
        .onChange(of: window.search) { _, text in
            if !isPodcastPage, window.destination == .search { app.libraryEditing?.setDraft(text, field: "librarySearch") }
            reconcileSelection(library)
        }
        .onChange(of: window.listID) { _, _ in reconcileSelection(library) }
        .onChange(of: window.inspectorSelection) { previous, current in
            if current.opensInspector(after: previous) { openInspectorForSelection() }
        }
        .onChange(of: showsEpisodeInspector) { _, _ in updatePanes(.layoutChanged) }
        .onChange(of: deletedPlaylist?.id) { _, _ in reconcileSelection(library) }
        .modifier(LibraryContextPersistence(context: { currentContext }) { context, data in
            if contextLoaded, context.libraryID == contextLibraryID { savedContext = data }
        })
        .environment(\.libraryEditOrigin, origin)
        .environment(\.episodeNavigationActions, episodeNavigationActions)
        .onAppear {
            episodeNavigationActions.openPodcast = openPodcastInSubscriptions
            episodeNavigationActions.openInspector = openInspectorForSelection
        }
    }

    private func librarySidebar(_ library: LibraryModel, playbackInset: CGFloat) -> some SwiftUI.View {
        let sidebar = library.sidebarOutline
        return List(selection: Binding(get: { podcastFeed == nil ? window.sidebarSelection : .subscriptions }, set: {
            if $0 == nil {
                if !sidebarVisible || deletedPlaylistBehindSettings(in: library) != nil { return }
                // The outline can deselect a hidden row while its detail remains open.
                if let selected = podcastFeed == nil ? window.sidebarSelection : .subscriptions,
                   sidebar.contains(where: { section in
                       window.collapsedSidebarSections.contains(section.id) && section.items.contains { $0.destination == selected }
                   }) { return }
            }
            window.navigate(to: $0)
        })) {
            MacSidebarSections(counts: sidebarCounts, app: app, window: window, isPodcastPage: isPodcastPage,
                newView: { newView() },
                newPlaylist: { playlistPresentation.present(.newPlaylist, from: editOrigin(in: library)) },
                addPodcasts: { hostedOpenWindow?("add-podcasts") ?? openWindow(id: "add-podcasts") })
        }
        .contextMenu(forSelectionType: Destination.self) { targets in
            if let destination = targets.first { sidebarActions(destination, library: library) }
        }
        // Sidebar metrics belong to macOS; app Text Size scales content only.
        .environment(\.macTextScale, 1)
        .listStyle(.sidebar)
        // The native sidebar outline takes its scroll content inset from the safe area.
        .safeAreaPadding(.bottom, playbackInset)
        .navigationTitle("PodList")
        .toolbar(removing: .sidebarToggle)
        // Keep the column width outside the toolbar modifier so the split view observes it.
        .navigationSplitViewColumnWidth(min: PaneWidths.sidebarMinimum, ideal: window.initialPaneWidths.sidebar, max: 320)
    }

    private func libraryDetail(_ library: LibraryModel, stored: StoreEpisodeRows?, deletedPlaylist: Playlist?, origin: EditOrigin,
                               episodeSelection: LibraryEpisodeSelection, inspectorState: EpisodeInspectorState,
                               followUp: MenuActionContext) -> some SwiftUI.View {
        let showsEpisodeInspector = window.supportsEpisodeInspector
        let playlist = toolbarPlaylist(library)
        let hasPlaylistSections = app.editing != nil && (playlist != nil || deletedPlaylist != nil)
        let toolbar = LibraryToolbarLayout(width: paneLayoutWidth ?? .infinity,
                                           sidebar: sidebarVisible ? window.paneWidths.sidebar : nil,
                                           playlist: hasPlaylistSections, podcast: isPodcastPage)
        let title = podcastFeed == nil ? deletedPlaylist?.name ?? library.title(window.destination) : "Podcast"
        return VStack(spacing: 0) {
            if toolbar.sectionsBelowToolbar {
                playlistSections(isTrashed: deletedPlaylist != nil)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 14).padding(.top, 8)
            }
            if let editor = app.libraryEditing {
                LibraryFeedback(editor: editor, surface: .library, origin: origin, sync: app,
                                reverse: { reverseEdit(using: editor, redo: $0) },
                                followUp: followUp)
                    .id(window.destination).id(podcastFeed)
                if editor.busy { VStack {
                    OPMLImportProgress(editor: editor)
                    Text("Closing the import window does not stop the import. Unfinished imports resume on next launch unless you cancel.").macContentFont(.caption)
                    Button("Show Import Results") { editor.importPresented = true }
                } }
                if editor.importPaused && !editor.busy {
                    Button("Show Cancelled Import Results") { editor.importPresented = true }
                }
                if !editor.importFailed.isEmpty { Button("Retry Failed Imports") { EditOrigin.start(origin) { await editor.retryImport() } } }
            } else if let editing = app.editing {
                EditingFeedback(editing: editing, surface: .library, origin: origin, sync: app, reservesSpace: true).id(window.destination).id(podcastFeed)
            } else {
                LibrarySyncStatus(app: app).macContentFont(.caption).padding(.horizontal, 14).frame(height: 32)
                    .accessibilityElement(children: .contain).accessibilityIdentifier("library.status")
            }
            // Lists and AppKit tables must fit the space left by window feedback.
            GeometryReader { viewport in
                let size = EpisodeTableLayout.viewportSize(viewport.size)
                Group {
                    if let podcastFeed, let editor = app.libraryEditing {
                        podcastPage(feed: podcastFeed, editor: editor, library: library, stored: stored)
                    } else { content(library, stored: stored, deletedPlaylist: deletedPlaylist) }
                }
                .id(window.destination).id(podcastFeed)
                .frame(width: size.width, height: size.height)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        // Keep the native sidebar policy and divider observer attached when the sidebar is collapsed.
        .background(MacSidebarWidth { window.paneWidths.sidebar = $0 })
        .macContentFont(.body)
        .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
        .navigationTitle(title)
        .modifier(LibraryDetailSubtitle(library: library, window: window, rows: stored,
                                        isTrashed: deletedPlaylist != nil, playback: app.playback))
        .toolbar {
            ToolbarItem(placement: .navigation) {
                Button(sidebarTitle, systemImage: "sidebar.left", action: toggleSidebar)
                    .labelStyle(.iconOnly)
                    .help(sidebarTitle)
                    .accessibilityLabel(sidebarTitle)
                    .accessibilityIdentifier("library.sidebar")
            }
            ToolbarItem(placement: .navigation) {
                if isPodcastPage {
                    Button("Back to Library", systemImage: "chevron.left", action: backToLibrary)
                        .help("Back to the Library (⌘[)")
                        .accessibilityLabel("Back to Library")
                }
            }
            if hasPlaylistSections && !toolbar.sectionsBelowToolbar {
                // A principal item recentres in the space left by the Inspector.
                // Keep the section picker in the same toolbar run as Play.
                ToolbarItem(placement: .primaryAction) {
                    playlistSections(isTrashed: deletedPlaylist != nil)
                }
                ToolbarSpacer(.fixed, placement: .primaryAction)
            }
            if let editing = app.editing, showsEpisodeInspector || hasPlaylistSections {
                EpisodeToolbar(selection: episodeSelection, editing: editing, presentation: playlistPresentation,
                               app: app, origin: origin, playlist: playlist,
                               editView: toolbarView(library).map { view in { editView(view) } })
            }
            ToolbarSpacer(.fixed, placement: .primaryAction)
            ToolbarItem(placement: .primaryAction) {
                // Keep the section picker and Play under the pointer in History and Timeline.
                if let scope = toolbarSearchScope {
                    LibraryToolbarSearch(text: $window.search, scope: scope, available: toolbar.searchWidth)
                } else {
                    Color.clear.frame(width: toolbar.searchWidth + 20, height: 1)
                        .accessibilityHidden(true).allowsHitTesting(false)
                }
            }
            .sharedBackgroundVisibility(.hidden)
            if showsEpisodeInspector || hasPlaylistSections {
                // Keep Play and the section picker in place on the Timeline.
                ToolbarSpacer(.fixed, placement: .primaryAction)
                ToolbarItem(placement: .primaryAction) {
                    EpisodeInspectorToggle(selection: episodeSelection, inspector: inspectorState)
                }
            }
        }
        .modifier(EpisodeInspectorHost(selection: episodeSelection, inspector: inspectorState,
                                       app: app, playlistPresentation: playlistPresentation))
    }

    private func playlistSections(isTrashed: Bool) -> some SwiftUI.View {
        PlaylistToolbar(selection: Binding(get: { window.playlistTab }, set: window.showPlaylistTab))
            .disabled(isTrashed)
    }

    private func editOrigin(in library: LibraryModel) -> EditOrigin {
        if let podcastFeed { return .podcast(podcastFeed) }
        if case let .subscription(id) = window.destination,
           let feed = library.activeSubscription(id)?.feedUrl { return .podcast(feed) }
        return .library(window.destination)
    }

    private func backToLibrary() {
        window.backFromPodcast()
        if let library = app.library { reconcileSelection(library) }
    }
    private func reverseEdit(using editor: LibraryEditingModel, redo: Bool) {
        let restored = restoredEntriesHandler(using: editor)
        #if PODLIST_UI_TOUR
        if !redo { editor.edits.prepareTourEntryUndoIfRequested() }
        #endif
        Task { await editor.reverse(redo: redo, restored: restored) }
    }

    private func restoredEntriesHandler(using editor: LibraryEditingModel) -> @MainActor ([RestoredEntries]) async -> Void {
        let origin = window.restorationOrigin
        return { entries in
            if app.libraryEditing === editor, let library = app.library, let database = app.database {
                await window.revealRestoredEntries(entries, in: library, store: database.episodeStore, from: origin)
            }
        }
    }

    private func windowMenuAvailability(followUp: MenuActionContext) -> Set<MenuAction> {
        var actions = app.editing?.busy == false ? followUp.enabledActions : []
        if !window.search.isEmpty { actions.insert(.clearSearch) }
        if isPodcastPage { actions.insert(.backToLibrary) }
        if let editor = app.libraryEditing {
            if editor.busy || !editor.importFeeds.isEmpty || editor.importReady { actions.insert(.showImport) }
            if !editor.busy && !editor.importFailed.isEmpty { actions.insert(.retryImport) }
        }
        return actions
    }

    private func performWindowMenuAction(_ action: MenuAction) {
        guard let library = app.library else { return }
        let followUp = window.followUpActions(in: library) { app.library }
        guard windowMenuAvailability(followUp: followUp).contains(action) else { return }
        switch action {
        case .clearSearch: window.search = ""
        case .backToLibrary: backToLibrary()
        case .showImport: app.libraryEditing?.importPresented = true
        case .retryImport:
            if let editor = app.libraryEditing { EditOrigin.start(editOrigin(in: library)) { await editor.retryImport() } }
        default: followUp[action]?()
        }
    }

    @ViewBuilder private func content(_ library: LibraryModel, stored: StoreEpisodeRows?, deletedPlaylist: Playlist?) -> some SwiftUI.View {
        switch window.destination {
        case .views:
            let views = library.savedViews(search: window.search)
            VStack(spacing: 0) {
                if library.state.views.isEmpty {
                    PodListEmptyState("No Views", systemImage: "line.3.horizontal.decrease",
                                      description: "Create a View to find Episodes.") { Button("New View…") { newView() } }
                } else if views.isEmpty {
                    PodListEmptyState("No Matching Views", systemImage: "magnifyingglass",
                                      description: "Try a different View name.") {
                        Button("Clear Search") { window.search = "" }
                    }
                } else {
                    let ids = window.listBinding(\.selection)
                    let selection = Binding<String?>(get: {
                        ids.wrappedValue.count == 1 ? ids.wrappedValue.first : nil
                    }, set: { ids.wrappedValue = $0.map { [$0] } ?? [] })
                    List(views, id: \.id, selection: selection) { view in
                        HStack(spacing: 10) {
                            Label {
                                Text(view.name)
                            } icon: {
                                Image(systemName: "line.3.horizontal.decrease")
                                    .foregroundStyle(MacRowAccentStyle())
                            }
                            Spacer()
                            SavedViewCountLabel(counts: sidebarCounts, id: view.id, selected: window.selection.contains(view.id))
                        }.frame(minHeight: 44).padding(.vertical, 4)
                            .accessibilityElement(children: .combine)
                            .tag(view.id)
                    }
                    .playbackBarScrollClearance()
                    .accessibilityIdentifier("views.list")
                    .focused($viewsFocused)
                    .contextMenu(forSelectionType: String.self) { ids in
                        if let id = ids.first {
                            Button("Open") { window.navigate(to: .view(id)) }
                            sidebarActions(.view(id), library: library)
                        }
                    } primaryAction: { ids in
                        if let id = ids.first { window.navigate(to: .view(id)) }
                    }
                    .onCopyCommand(perform: selection.wrappedValue.map { id in
                        {
                            let url = PodListLink.view(id).url
                            return [SelectionCopyContent(text: url.absoluteString, url: url).itemProvider()]
                        }
                    })
                    .typeSelectingRows(views.map { TypeSelectionRow(id: $0.id, title: $0.name) },
                        selection: selection, anchor: window.listBinding(\.scrollAnchor))
                }
            }
            .onAppear { if window.search.isEmpty { viewsFocused = true } }
        case .subscriptions:
            subscriptions(library)
        case .trash:
            if let editing = app.editing {
                PlaylistTrashView(library: library, editing: editing, search: window.search,
                                  selectedIDs: window.listBinding(\.selection), scrollAnchor: window.listBinding(\.scrollAnchor))
            }
        case let .playlist(id):
            if let playlist = deletedPlaylist ?? library.playlist(id), let editing = app.editing {
                PlaylistContentView(playlist: playlist, library: library, stored: stored, isTrashed: deletedPlaylist != nil,
                                    window: window, app: app, editing: editing, presentation: playlistPresentation)
            }
        case let .subscription(id):
            if let sub = library.subscription(id), let editor = app.libraryEditing {
                podcastPage(feed: sub.feedUrl, editor: editor, library: library, stored: stored)
            }
        case .view:
            episodeDestination(library, stored: stored)
        case .search:
            VStack(alignment: .leading) {
                if let editor = app.libraryEditing {
                    LibrarySearchCreation(library: library, window: window, editor: editor, app: app,
                                          stored: stored)
                }
                PodcastMatches(query: window.search, subscriptions: library.subscriptions) {
                    window.navigate(to: $0)
                }
                episodeDestination(library, stored: stored)
            }
        case nil:
            PodListEmptyState("Choose a View, Playlist or Library", systemImage: "sidebar.left")
        }
    }

    @ViewBuilder private func episodeDestination(_ library: LibraryModel,
                                                   stored: StoreEpisodeRows?) -> some SwiftUI.View {
        if let stored {
            StoredEpisodeList(rows: stored, window: window, library: library, app: app,
                              presentation: playlistPresentation, origin: editOrigin(in: library),
                              editView: { editCurrentView(library) }, addPodcasts: { hostedOpenWindow?("add-podcasts") ?? openWindow(id: "add-podcasts") })
        }
    }

    private func podcastPage(feed: String, editor: LibraryEditingModel, library: LibraryModel, stored: StoreEpisodeRows?) -> some SwiftUI.View {
        let list = window.listID
        return PodcastPageScreen(feedURL: feed, app: app, editor: editor, library: library, stored: stored, window: window,
            selection: window.listBinding(\.selection), search: window.listBinding(\.search),
            scrollAnchor: window.listBinding(\.scrollAnchor),
            selectedPublisher: { selected in
                if window.listID == list { podcastEpisodes.selection = selected }
            },
            displayed: { episodes in
                guard window.listID == list, podcastEpisodes.list !== episodes else { return }
                podcastEpisodes.list = episodes
            }).id(feed)
    }

    private func subscriptions(_ library: LibraryModel) -> some SwiftUI.View {
        let list = library.subscriptionList(search: window.search)
        let groups = list.groups
        let selection = window.listBinding(\.subscriptionSelection)
        let selected = selection.wrappedValue.intersection(list.ids)
        return Group {
            if groups.isEmpty {
                PodListEmptyState(window.search.isEmpty ? "No Subscriptions" : "No Matching Subscriptions", systemImage: "rectangle.stack",
                                  description: window.search.isEmpty ? "Add podcasts to see them here." : "Search by name or feed address, or clear Search.") {
                    Button("Add Podcasts…") { hostedOpenWindow?("add-podcasts") ?? openWindow(id: "add-podcasts") }
                    if !window.search.isEmpty { Button("Clear Search") { window.search = "" } }
                }
            } else {
                VStack(alignment: .leading) {
                    HStack {
                        Text("Grouped by Download Rule").foregroundStyle(MacReadableSecondaryStyle())
                        Spacer()
                        Button(selected.isEmpty ? "Edit Download Rules…" : "Edit Download Rules for \(CountText.format(selected.count, .subscription))…") { showBulkRules = true }
                            .disabled(selected.isEmpty)
                    }.padding(.horizontal)
                    List(selection: selection) {
                        ForEach(groups) { group in
                            Section {
                                ForEach(group.subscriptions, id: \.id) { subscription in
                                    HStack(spacing: 12) {
                                        ArtworkView(url: subscription.artwork.flatMap { URL(string: $0.url) }, title: subscription.title, size: 44)
                                        Text(subscription.title).macContentFont(.headline).fixedSize(horizontal: false, vertical: true)
                                        Spacer()
                                        Button { window.navigate(to: .subscription(subscription.id)) } label: {
                                            MacIconLabel(title: "Open", systemImage: "chevron.right")
                                        }
                                            .labelStyle(.iconOnly).buttonStyle(.borderless).foregroundStyle(MacRowAccentStyle())
                                            .help("Open podcast page").accessibilityLabel("Open \(subscription.title), Subscription")
                                    }.padding(.vertical, 5).contentShape(Rectangle()).tag(subscription.id)
                                }
                            } header: { Text(group.name).foregroundStyle(MacReadableSecondaryStyle()) }
                        }
                    }.listStyle(.inset)
                    .playbackBarScrollClearance()
                    .typeSelectingRows(list.keyboardRows, physicalIDs: list.physicalIDs,
                        selection: selection, anchor: window.listBinding(\.scrollAnchor), feedPullApp: app)
                    .accessibilityIdentifier("subscriptions.list")
                    .contextMenu(forSelectionType: String.self) { ids in
                        subscriptionActions(library, ids: ids)
                    } primaryAction: { ids in
                        if let id = ids.first { window.navigate(to: .subscription(id)) }
                    }
                    .onCopyCommand(perform: selected.isEmpty ? nil : {
                        groups.flatMap(\.subscriptions).filter { selected.contains($0.id) }.map {
                            SelectionCopyContent(title: $0.title, url: ShareLinks.web($0.feedUrl)).itemProvider()
                        }
                    })
                }
                .sheet(isPresented: $showBulkRules) {
                    BulkDownloadRuleSheet(ids: groups.flatMap { $0.subscriptions.map(\.id) }.filter { selected.contains($0) }, app: app)
                }
            }
        }
        .focusedSceneValue(\.podListPodcast, subscriptionCommands(library))
        .sheet(isPresented: $showSubscriptionSettings) {
            if let subscription = selectedSubscription(library), let editor = app.libraryEditing {
                SubscriptionSettingsScreen(subscription: subscription, library: library, app: app, editor: editor)
            }
        }
    }

    @ViewBuilder private func sidebarActions(_ destination: Destination, library: LibraryModel) -> some SwiftUI.View {
        let origin = editOrigin(in: library)
        switch destination {
        case let .playlist(id):
            Button("Copy PodList Link") { ShareLinks.copy(PodListLink.playlist(id).url) }
            Button("Open in New Window") { openDestinationInNewWindow(destination) }
            if let playlist = library.playlist(id), let editing = app.editing {
                Button("Play") {
                    EditOrigin.start(origin) { await editing.playFromHere(playlistID: id, episodeID: playlist.cursor ?? playlist.entries.first?.episodeId) }
                }
                    .disabled(editing.busy)
                Button("Playlist Settings…") { playlistPresentation.present(.settings(id), from: origin) }
                if !playlist.isDefault {
                    Button("Rename…") {
                        if PlaylistRenameAction.prepare(playlist, editing: editing) { playlistPresentation.present(.settings(id), from: origin) }
                    }.disabled(editing.busy)
                }
                Toggle("Clear on Played", isOn: Binding(get: {
                    app.library?.playlist(id)?.clearOnPlayed ?? playlist.clearOnPlayed
                }, set: { value in
                    EditOrigin.start(origin) { await editing.edit([.setClearOnPlayed(playlistId: id, clearOnPlayed: value)], name: "Clear on Played") }
                })).disabled(editing.busy)
                if !playlist.isDefault {
                    Divider()
                    Button("Delete Playlist", role: .destructive) { EditOrigin.start(origin) { _ = await editing.delete(playlist) } }
                        .disabled(editing.busy)
                }
            }
        case let .view(id):
            Button("Copy PodList Link") { ShareLinks.copy(PodListLink.view(id).url) }
            Button("Open in New Window") { openDestinationInNewWindow(destination) }
            if let view = library.savedView(id), let editor = app.libraryEditing {
                Button("Edit View…") { editView(view) }.disabled(editor.busy || app.editing?.busy == true)
                Button("Rename…") {
                    renameView(view)
                }.disabled(editor.busy || app.editing?.busy == true)
                Divider()
                Button("Delete View", role: .destructive) {
                    editor.run(origin: origin) { try await editor.deleteView(view) }
                }.disabled(editor.busy || app.editing?.busy == true)
            }
        default: EmptyView()
        }
    }

    @ViewBuilder private func subscriptionActions(_ library: LibraryModel, ids: Set<String>) -> some SwiftUI.View {
        let commands = subscriptionCommands(library, selection: ids)
        if let open = commands.open { Button("Open", action: open) }
        if commands.subscribed {
            Button(PodcastCommandContext.refreshTitle) { commands.refresh?() }.disabled(commands.refresh == nil)
        }
        if let unsubscribe = commands.subscriptionAction { Button("Unsubscribe", action: unsubscribe) }
        if let markAllPlayed = commands.markAllPlayed { Button("Mark All Played", action: markAllPlayed) }
        if let settings = commands.settings { Button("Subscription Settings…", action: settings) }
        if let downloadRules = commands.downloadRules { Button("Edit Download Rules…", action: downloadRules) }
        if commands.feedURL != nil || commands.shareURL != nil { Divider() }
        if let url = commands.feedURL {
            Button("Copy PodList Link") { ShareLinks.copy(PodListLink.podcast(url.absoluteString).url) }
        }
        if let url = commands.feedURL { Button("Copy Feed Address") { ShareLinks.copy(url) } }
        if let url = commands.shareURL { ShareLink(item: url) { Text("Share Podcast…") } }
    }

    private func selectedSubscription(_ library: LibraryModel) -> Subscription? {
        let visible = library.subscriptionList(search: window.search).ids
        let ids = window.subscriptionSelection.intersection(visible)
        guard ids.count == 1 else { return nil }
        return ids.first.flatMap(library.subscription)
    }
    private func subscriptionCommands(_ library: LibraryModel, selection: Set<String>? = nil) -> PodcastCommandContext {
        let visible = library.subscriptionList(search: window.search).ids
        let ids = (selection ?? window.subscriptionSelection).intersection(visible)
        let subscription = ids.count == 1 ? ids.first.flatMap(library.subscription) : nil
        let hasSelection = !ids.isEmpty
        let available = app.libraryEditing != nil && app.libraryEditing?.busy == false && app.editing?.busy == false
        let origin = editOrigin(in: library)
        return PodcastCommandContext(
            open: subscription.map { sub in { window.navigate(to: .subscription(sub.id)) } },
            subscribed: subscription != nil,
            subscriptionAction: subscription != nil && available ? {
                guard let subscription, let editor = app.libraryEditing else { return }
                editor.run(origin: origin) { try await editor.unsubscribe(subscription) }
            } : nil,
            settings: subscription != nil && available ? { window.subscriptionSelection = ids; showSubscriptionSettings = true } : nil,
            downloadRules: hasSelection && available ? { window.subscriptionSelection = ids; showBulkRules = true } : nil,
            markAllPlayed: app.libraryEditing.flatMap { SubscriptionPlayedAction.action(subscription, editor: $0, origin: origin) },
            refresh: subscription.flatMap { app.feedRefreshAction(.subscription($0.id)) },
            shareURL: subscription.flatMap { ShareLinks.podcast(page: library.snapshot.podcastLinks[$0.id], feed: $0.feedUrl) },
            feedURL: subscription.flatMap { ShareLinks.web($0.feedUrl) })
    }

    private func reconcileSelection(_ library: LibraryModel) {
        let interval = PerformanceSignposts.begin("WindowReconcileSelection")
        defer { PerformanceSignposts.end("WindowReconcileSelection", interval) }
        guard deletedPlaylistBehindSettings(in: library) == nil else { return }
        let current = currentContext
        let context = current.reconciled(in: library)
        guard context != current else { return }
        window.restore(context)
    }

    private func deletedPlaylistBehindSettings(in library: LibraryModel) -> Playlist? {
        // Only the deleted Playlist preview needs to observe sheet presentation.
        // A New Playlist or Add sheet is otherwise owned by PlaylistSheetHost.
        guard !isPodcastPage, case let .playlist(id) = window.destination,
              let playlist = library.trashedPlaylist(id),
              case .settings(id) = playlistPresentation.sheet else { return nil }
        return playlist
    }

    private var currentContext: WindowContext {
        window.context(libraryID: app.origin ?? "standalone", columns: .init(columns), inspectorVisible: inspectorEnabled,
                       inspectorExplicitlyOpened: inspectorExplicitlyOpened)
    }

    private func restoreContext(in library: LibraryModel) {
        let saved = WindowContext.decode(savedContext)
        let libraryID = app.origin ?? "standalone"
        let archived = saved.flatMap { $0.libraryID == libraryID ? $0 : nil }
            ?? WindowContext(libraryID: libraryID, destination: initialDestination ?? .subscriptions)
        let context = archived.reconciled(in: library)
        window.restore(context)
        columns = context.columns.visibility
        sceneInspectorEnabled = context.inspectorVisible ?? defaultInspectorVisible
        // Older archives only recorded one flag. A hidden sidebar is the
        // available indication that a legacy narrow Inspector was open.
        inspectorExplicitlyOpened = context.inspectorExplicitlyOpened ??
            (context.inspectorVisible == true && context.columns == .detailOnly)
        updatePanes(.layoutChanged)
        contextLibraryID = libraryID
        contextLoaded = true
        savedContext = currentContext.encoded
    }

    private var toolbarSearchScope: LibraryToolbarSearch.Scope? {
        if isPodcastPage { return .episodes }
        if window.destination == .search { return .library }
        if case .playlist = window.destination, window.playlistTab != .entries { return nil }
        return .list
    }

    private var isPodcastPage: Bool { window.isPodcastPage }
    private func editCurrentView(_ library: LibraryModel) {
        guard let view = selectedView(library) else { return }
        editView(view)
    }
    private func selectedView(_ library: LibraryModel) -> PodListDomain.View? {
        guard !isPodcastPage else { return nil }
        let destination = window.destination
        return ViewSelectionAction.view(in: library, destination: destination,
                                        selection: destination == .views ? window.selection : [])
    }
    private func deleteViewAction(_ library: LibraryModel) -> (() -> Void)? {
        guard let view = selectedView(library), let editor = app.libraryEditing,
              !editor.busy, app.editing?.busy == false else { return nil }
        let origin = editOrigin(in: library)
        return { editor.run(origin: origin) { try await editor.deleteView(view) } }
    }
    private func renameViewAction(_ library: LibraryModel) -> (() -> Void)? {
        guard let view = selectedView(library),
              app.libraryEditing != nil, app.libraryEditing?.busy == false, app.editing?.busy == false else { return nil }
        return { renameView(view) }
    }
    private func renameView(_ view: PodListDomain.View) {
        guard app.libraryEditing?.busy == false, app.editing?.busy == false else { return }
        editView(view, focusName: true)
    }
    private func editView(_ view: PodListDomain.View, focusName: Bool = false) {
        guard let editor = app.libraryEditing else { return }
        if viewDraftWindowID.isEmpty { viewDraftWindowID = UUID().uuidString }
        creatingView = false
        focusViewName = focusName
        editingView = editor.viewDraft(for: view, in: viewDraftWindowID, creating: false, locale: locale)
    }
    private func newView(text: String? = nil) {
        guard let editor = app.libraryEditing else { return }
        if viewDraftWindowID.isEmpty { viewDraftWindowID = UUID().uuidString }
        let field = "newViewID.\(viewDraftWindowID)"
        let existing = editor.draft(field)
        let legacy = editor.draft("newViewID")
        let id = !existing.isEmpty ? existing : !legacy.isEmpty ? legacy : UUID().uuidString
        editor.setDraft(id, field: field)
        creatingView = true
        focusViewName = true
        let view = PodListDomain.View(id: id, name: "", filter: .init(text: text), sort: .publishedDesc, limit: nil)
        editingView = editor.viewDraft(for: view, in: viewDraftWindowID, creating: true, locale: locale)
    }
    private func toolbarPlaylist(_ library: LibraryModel) -> Playlist? {
        guard !isPodcastPage, case let .playlist(id) = window.destination else { return nil }
        return library.playlist(id)
    }
    private func toolbarView(_ library: LibraryModel) -> PodListDomain.View? {
        guard !isPodcastPage, case let .view(id) = window.destination else { return nil }
        return library.savedView(id)
    }
    private func openDestinationInNewWindow(_ destination: Destination) {
        openWindow(id: "library", value: LibraryWindowTarget(destination: destination))
    }


}

private struct MacSidebarSections: SwiftUI.View {
    let counts: SidebarCounts
    let app: ApplicationModel
    let window: WindowModel
    let isPodcastPage: Bool
    let newView: () -> Void
    let newPlaylist: () -> Void
    let addPodcasts: () -> Void

    var body: some SwiftUI.View {
        ForEach(counts.sections) { section in
            Section(isExpanded: Binding(get: {
                !window.collapsedSidebarSections.contains(section.id)
            }, set: { expanded in
                if expanded { window.collapsedSidebarSections.remove(section.id) }
                else { window.collapsedSidebarSections.insert(section.id) }
            })) {
                switch section.name {
                case "Views": sidebarCommand("New View…", help: "Create a view", action: newView)
                case "Playlists": sidebarCommand("New Playlist…", help: "Create a playlist", action: newPlaylist)
                case "Library": sidebarCommand("Add Podcasts…", help: "Find and add podcasts", action: addPodcasts)
                default: EmptyView()
                }
                if section.rows.isEmpty {
                    Text("No \(section.name)").foregroundStyle(MacReadableSecondaryStyle())
                }
                ForEach(section.rows) { row in
                    MacSidebarRow(row: row, app: app, window: window)
                        .tag(row.id)
                        .simultaneousGesture(TapGesture().onEnded {
                            // A click on the selected parent still opens the Subscriptions list.
                            if row.id == .subscriptions, isPodcastPage { window.navigate(to: .subscriptions) }
                        })
                        .modifier(PlaylistEpisodeDropTarget(destination: row.id, app: app, window: window))
                }
            } header: { MacSidebarSectionHeader(section.name) }
        }
    }

    private func sidebarCommand(_ title: String, help: String, action: @escaping () -> Void) -> some SwiftUI.View {
        SidebarCommandButton(title: title, help: help, action: action)
    }
}

private struct MacSidebarRow: SwiftUI.View {
    let row: SidebarCounts.Row
    let app: ApplicationModel
    let window: WindowModel

    var body: some SwiftUI.View {
        let item = row.item
        #if DEBUG
        let _ = app.sidebarRowBodyEvaluated?(row.id)
        #endif
        let count = row.count == nil ? item.count : row.count?.value?.number
        let accessibilityLabel = if let count, row.includesCount {
            Text("\(item.name), \(count)\(row.accessibilitySuffix)")
        } else {
            Text("\(item.name)\(row.accessibilitySuffix)")
        }
        HStack(spacing: 8) {
            Label { Text(item.name) } icon: {
                Image(systemName: row.symbol).foregroundStyle(MacRowAccentStyle())
            }
            .lineLimit(nil).fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 4)
            if item.active {
                Image(systemName: "speaker.wave.2.fill")
                    .foregroundStyle(MacRowAccentStyle()).accessibilityLabel("Active Playlist").help("Active playlist")
            }
            if let count, row.includesCount {
                Text(count, format: .number)
                    .foregroundStyle(MacReadableSecondaryStyle(isSelected: window.sidebarSelection == item.destination))
                    .monospacedDigit()
            }
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("sidebar.\(item.name)")
        .accessibilityLabel(accessibilityLabel)
    }
}

private struct LibrarySceneActivity: ViewModifier {
    @Environment(\.scenePhase) private var scenePhase
    let app: ApplicationModel

    func body(content: Content) -> some SwiftUI.View {
        content.onChange(of: scenePhase) { _, phase in
            if phase == .active { app.requestSync() } else { app.playback?.flush() }
        }
    }
}

private struct LibrarySearchShortcut: SwiftUI.View {
    @Environment(\.appearsActive) private var appearsActive
    let window: WindowModel

    var body: some SwiftUI.View {
        Button(PodListShortcut.searchLibrary.title) {
            // A single-line field editor (including the list filter) has no
            // Find panel. Preserve native Find inside selectable document text.
            if let text = NSApp.keyWindow?.firstResponder as? NSTextView, !text.isFieldEditor {
                let find = NSMenuItem(title: "Find…", action: #selector(NSTextView.performFindPanelAction(_:)), keyEquivalent: "f")
                find.tag = Int(NSFindPanelAction.showFindPanel.rawValue)
                if text.validateMenuItem(find) {
                    text.performFindPanelAction(find)
                    return
                }
            }
            window.openLibrarySearch()
        }
            .keyboardShortcut(PodListShortcut.searchLibrary.shortcut).focusable(false)
            .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
            .disabled(!appearsActive)
    }
}

@MainActor @Observable
final class PodcastEpisodeSelectionSource {
    var list: PodcastPageRows?
    var selection: PodcastPageSelection?
}

@MainActor
struct LibraryEpisodeSelection {
    let window: WindowModel
    let library: LibraryModel
    let deletedPlaylist: Playlist?
    let podcastEpisodes: PodcastEpisodeSelectionSource
    let stored: StoreEpisodeRows?

    struct Selected {
        let ids: Set<String>
        let rows: [EpisodeRow]
        let commandIDs: [String]
        let hasInspectorSelection: Bool
        let preview: PodcastEpisodePreview?
        var stored: StoreEpisodeRows.Selection? = nil
        var preparedInspectorIDs: [String]? = nil
        var commandMetadata: EpisodeCommandMetadata? = nil

        var inspectorIDs: [String] {
            if let stored { return stored.ids }
            if let preparedInspectorIDs { return preparedInspectorIDs }
            let rowIDs = rows.map(\.id)
            return rowIDs + ids.subtracting(Set(rowIDs)).sorted()
        }
    }

    /// The stored list, when it holds this window's selection. Its binding to the window isn't observed, so
    /// callers read the stored property they use first: its next write then re-runs them once the list binds.
    private var storedSource: StoreEpisodeRows? {
        guard let stored, deletedPlaylist == nil, stored.matches(window),
              podcastEpisodes.list == nil || !window.isPodcastPage else { return nil }
        return stored
    }

    /// Whether the Inspector has an Episode to show. A stored selection is read only for whether it is empty,
    /// so its later detail and facts don't re-run the Inspector pane, its toggles or their bindings.
    var hasInspectorSelection: Bool {
        let hasStoredSelection = stored?.hasInspectorSelection
        if storedSource != nil, let hasStoredSelection { return hasStoredSelection }
        // SwiftUI can evaluate the pane before the replacement query starts.
        if let stored, deletedPlaylist == nil, !window.isPodcastPage,
           stored.keepsInspectorDuringFilterChange(in: window) { return true }
        return resolve().hasInspectorSelection
    }

    /// Only the Inspector reads `rows` from a stored selection, so other callers skip building them.
    func resolve(includingStoredRow: Bool = false) -> Selected {
        let storedSelection = stored?.selection
        if storedSource != nil, let selection = storedSelection {
            let rows = includingStoredRow ? Self.inspectorRow(selection, library: library).map { [$0] } ?? [] : []
            return Selected(ids: [], rows: rows, commandIDs: selection.ids,
                            hasInspectorSelection: !selection.ids.isEmpty, preview: nil, stored: selection)
        }
        let ids = window.selection
        let prepared = window.isPodcastPage ? podcastEpisodes.selection : nil
        let selection = prepared?.ids == ids ? prepared : nil
        let rows = selection?.rows ?? []
        return Selected(ids: ids, rows: rows, commandIDs: selection?.commandIDs ?? [],
                        hasInspectorSelection: selection?.commandIDs.isEmpty == false || selection?.preview != nil, preview: selection?.preview,
                        preparedInspectorIDs: selection?.inspectorIDs, commandMetadata: selection?.commandMetadata)
    }

    /// The Inspector row for one stored Episode. The pinned summary renders the heading and summary fields
    /// in the selection's own transaction; show notes and chapters fill in when this Episode's detail arrives.
    static func inspectorRow(_ selection: StoreEpisodeRows.Selection, library: LibraryModel) -> EpisodeRow? {
        guard selection.ids.count == 1, let id = selection.ids.first else { return nil }
        let detail = selection.detail.flatMap { $0.episode.id == id ? $0 : nil }
        let summary = selection.summary.flatMap { $0.id == id ? $0 : nil }
        guard detail != nil || summary != nil || selection.playlistID != nil else { return nil }
        return library.row(id, detail: detail, entry: summary, playlistID: selection.playlistID)
    }
}

@MainActor
private struct EpisodeInspectorState {
    let width: Double?
    let enabled: Bool
    let presentation: (Bool) -> Binding<Bool>
    let setVisible: (Bool) -> Void

    func canToggle(hasSelection: Bool) -> Bool {
        (width ?? 0) < LibraryPanes.threePaneWidth || hasSelection || !enabled
    }

    func toggle(hasSelection: Bool) -> Binding<Bool> {
        let isPresented = presentation(hasSelection)
        return Binding(get: { isPresented.wrappedValue }, set: { setVisible($0) })
    }
}

private struct LibraryCommandFocus: ViewModifier {
    @State private var target = LibraryCommandTarget()
    let app: ApplicationModel
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState
    let presentation: PlaylistPresentation
    let origin: EditOrigin
    let sidebarVisible: Bool
    let locale: Locale
    let availableMenuActions: () -> Set<MenuAction>
    let callbacks: LibraryCommandTarget.Callbacks

    private struct CallbackContext: Equatable {
        let app: ObjectIdentifier
        let window: ObjectIdentifier
        let locale: Locale
    }

    func body(content: Content) -> some SwiftUI.View {
        let window = selection.window
        let library = selection.library
        let destination = window.destination
        let view = window.isPodcastPage ? nil : ViewSelectionAction.view(in: library, destination: destination,
            selection: destination == .views ? window.selection : [])
        let playlistBusy = app.editing?.busy
        let actions = LibraryWindowActions(target: target, window: window, library: library, presentation: presentation,
            origin: origin, openDestination: window.openableInNewWindow, selectedViewID: view?.id,
            libraryBusy: app.libraryEditing?.busy, playlistBusy: playlistBusy)
        return content
            .focusedSceneValue(\.podListSidebar, LibrarySidebarContext(visible: sidebarVisible, target: target))
            .focusedSceneValue(\.podListWindowActions,
                MenuActionContext(enabledActions: availableMenuActions(), source: target.menuActions))
            .focusedSceneValue(\.podListLibraryActions, actions)
            .modifier(LibraryEpisodeFocus(selection: selection, presentation: presentation, target: target,
                                          origin: origin, playlistBusy: playlistBusy))
            .modifier(LibraryInspectorFocus(selection: selection, inspector: inspector))
            .onChange(of: CallbackContext(app: ObjectIdentifier(app), window: ObjectIdentifier(window), locale: locale),
                      initial: true) { _, _ in
                target.callbacks = callbacks
            }
    }
}

private struct LibraryEpisodeFocus: ViewModifier {
    let selection: LibraryEpisodeSelection
    let presentation: PlaylistPresentation
    let target: LibraryCommandTarget
    let origin: EditOrigin
    let playlistBusy: Bool?

    func body(content: Content) -> some SwiftUI.View {
        let window = selection.window
        let resolved = selection.resolve()
        #if DEBUG
        let _ = window.selectionReaderEvaluated?(.commands, resolved.stored)
        #endif
        return content
            .focusedSceneValue(\.podListEpisodes, EpisodeCommandContext(ids: resolved.commandIDs, library: selection.library,
                window: window, presentation: presentation, target: target, editOrigin: origin, playlistBusy: playlistBusy,
                storedSelection: resolved.stored, commandMetadata: resolved.commandMetadata))
    }
}

/// Kept apart from the Episode commands: its toggle binding is new on every run, so it re-runs only when the
/// selection is emptied or filled.
private struct LibraryInspectorFocus: ViewModifier {
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState

    func body(content: Content) -> some SwiftUI.View {
        let hasSelection = selection.hasInspectorSelection
        #if DEBUG
        let _ = selection.window.selectionReaderEvaluated?(.inspectorFocus, nil)
        #endif
        let toggle = selection.window.supportsEpisodeInspector && inspector.canToggle(hasSelection: hasSelection)
            ? inspector.toggle(hasSelection: hasSelection) : nil
        return content.focusedSceneValue(\.podListInspector, toggle)
    }
}

private struct EpisodeToolbar: ToolbarContent {
    let selection: LibraryEpisodeSelection
    let editing: PlaylistEditingModel
    let presentation: PlaylistPresentation
    let app: ApplicationModel
    let origin: EditOrigin
    let playlist: Playlist?
    let editView: (() -> Void)?

    var body: some ToolbarContent {
        let resolved = selection.resolve()
        #if DEBUG
        let _ = selection.window.selectionReaderEvaluated?(.toolbar, resolved.stored)
        #endif
        EpisodeActionButtons(ids: resolved.commandIDs, library: selection.library, editing: editing,
                             presentation: presentation, app: app, origin: origin, playlist: playlist, editView: editView,
                             storedSelection: resolved.stored, commandMetadata: resolved.commandMetadata, covered: selection.window.nowPlaying.isOpen)
    }
}

private struct EpisodeInspectorToggle: SwiftUI.View {
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState

    var body: some SwiftUI.View {
        let hasSelection = selection.hasInspectorSelection
        #if DEBUG
        let _ = selection.window.selectionReaderEvaluated?(.inspectorToggle, nil)
        #endif
        let toggle = inspector.toggle(hasSelection: hasSelection)
        let title = toggle.wrappedValue ? "Hide Inspector" : "Show Inspector"
        Button(title, systemImage: "sidebar.right") { toggle.wrappedValue.toggle() }
            .disabled(!selection.window.supportsEpisodeInspector || !inspector.canToggle(hasSelection: hasSelection))
            .help("Show or hide Inspector (⌥⌘I)")
            .accessibilityLabel(title)
            .accessibilityIdentifier("library.inspector")
    }
}

private struct EpisodeInspectorHost: ViewModifier {
    @State private var recorder = PaneWidthRecorder(range: PaneWidths.inspectorMinimum...PaneWidths.inspectorMaximum)
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation

    func body(content: Content) -> some SwiftUI.View {
        let window = selection.window
        #if DEBUG
        let _ = window.selectionReaderEvaluated?(.inspectorPane, nil)
        #endif
        return content.inspector(isPresented: inspector.presentation(selection.hasInspectorSelection)) {
            EpisodeInspectorContent(selection: selection, app: app, playlistPresentation: playlistPresentation)
                .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
                .inspectorColumnWidth(min: PaneWidths.inspectorMinimum,
                                      ideal: window.initialPaneWidths.inspector, max: PaneWidths.inspectorMaximum)
                .onGeometryChange(for: Double.self) { $0.size.width } action: { width in
                    recorder.changed = { value in
                        if window.paneWidths.inspector != value { window.paneWidths.inspector = value }
                    }
                    recorder.record(width)
                }
                .onDisappear { recorder.flush() }
        }
    }
}

/// Reads the selection inside the pane, so its detail updates the Inspector without re-running the pane.
private struct EpisodeInspectorContent: SwiftUI.View {
    let selection: LibraryEpisodeSelection
    let app: ApplicationModel
    let playlistPresentation: PlaylistPresentation

    var body: some SwiftUI.View {
        let resolved = selection.resolve(includingStoredRow: true)
        #if DEBUG
        let _ = selection.window.selectionReaderEvaluated?(.inspectorContent, resolved.stored)
        #endif
        let library = selection.library
        let selectedIDs = resolved.inspectorIDs
        var inspector = EpisodeInspector(row: resolved.rows.first, library: library, app: app,
                                         playlistPresentation: playlistPresentation, selectedIDs: selectedIDs,
                                         podcastPreview: resolved.preview, storedSelection: resolved.stored)
        #if PODLIST_UI_TOUR
        let window = selection.window
        if selectedIDs.count == 1, TourResponseTiming.isActive, case .view = window.destination,
           !window.isPodcastPage, library.title(window.destination) == "New this week" {
            inspector.timingKey = resolved.rows.first?.id
        }
        #endif
        return inspector
    }
}

private struct LibraryDetailSubtitle: ViewModifier {
    let library: LibraryModel
    let window: WindowModel
    let rows: StoreEpisodeRows?
    let isTrashed: Bool
    let playback: PlaybackController?
    @State private var text = ""

    private struct Input: Equatable, Sendable {
        let snapshot: LibraryProjectionIdentity
        let destination: Destination?
        let isPodcast: Bool
        let tab: PlaylistTab
        let count: Int
        let selected: Int
        let isTrashed: Bool
        let stopped: Bool
    }

    func body(content: Content) -> some SwiftUI.View {
        let input = Input(snapshot: library.snapshotIdentity, destination: window.destination,
                          isPodcast: window.isPodcastPage, tab: window.playlistTab,
                          count: rows?.totalCount ?? 0, selected: window.selection.count,
                          isTrashed: isTrashed, stopped: playback?.error != nil)
        content.navigationSubtitle(text).task(id: input) {
            let next = await Self.prepare(input, library: library)
            if !Task.isCancelled { text = next }
        }
    }

    @concurrent private static func prepare(_ input: Input, library: LibraryModel) async -> String {
        let summary: String
        if input.stopped {
            summary = "Playback stopped"
        } else if input.isPodcast {
            summary = ""
        } else {
            switch input.destination {
            case .views:
                summary = CountText.format(library.state.views.count, .view)
            case .subscriptions:
                summary = CountText.format(library.subscriptions.count, .subscription)
            case .trash:
                summary = CountText.format(library.trash.count, .playlist)
            case let .playlist(id):
                let entries = library.playlistEntries(id)
                let actual = entries?.playlist.entries.count ?? 0
                let count = input.tab == .entries ? input.count : actual
                let active = id == library.state.activePlaylistId ? " · Active Playlist" : ""
                let pastEnd = actual > 0 && entries?.playlist.cursor.flatMap { entries?.index(of: $0) } == nil
                summary = CountText.format(count, .entry) + active + (pastEnd ? " · No current Entry; past end" : "")
            default:
                summary = CountText.format(input.count, .episode) + (input.selected == 0 ? "" : " · \(input.selected) selected")
            }
        }
        return input.isTrashed ? "In the Trash · \(summary)" : summary
    }
}

private struct LibraryContextPersistence: ViewModifier {
    let context: () -> WindowContext
    let save: (WindowContext, Data?) -> Void

    func body(content: Content) -> some SwiftUI.View {
        let latest = context()
        return content.task(id: latest) {
            let data = await Self.encode(latest)
            if !Task.isCancelled { save(latest, data) }
        }
    }

    @concurrent private static func encode(_ context: WindowContext) async -> Data? { context.encoded }
}

private struct PodcastMatches: SwiftUI.View {
    let query: String
    let subscriptions: [Subscription]
    let open: (Destination) -> Void
    @State private var matches: [BrowseItem] = []

    private struct Input: Equatable {
        let query: String
        let subscriptions: [Subscription]
    }

    var body: some SwiftUI.View {
        VStack(alignment: .leading, spacing: 4) {
            if !matches.isEmpty {
                Text("Podcasts").macContentFont(.headline)
                ScrollView {
                    LazyVStack(alignment: .leading) {
                        ForEach(matches) { item in
                            Button { open(item.destination) } label: {
                                Label(item.title, systemImage: "dot.radiowaves.left.and.right")
                                    .lineLimit(1).frame(maxWidth: .infinity, minHeight: 26, alignment: .leading)
                                    .contentShape(Rectangle())
                            }.buttonStyle(.plain)
                        }
                    }
                }.frame(height: CGFloat(min(matches.count, 3)) * 34)
                Divider()
            }
        }.padding(.horizontal)
        .task(id: Input(query: query, subscriptions: subscriptions)) {
            matches = []
            guard !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
            let result = await Self.search(query, subscriptions)
            if !Task.isCancelled { matches = result }
        }
    }

    @concurrent private static func search(_ query: String, _ subscriptions: [Subscription]) async -> [BrowseItem] {
        subscriptions.map { BrowseItem(destination: .subscription($0.id), title: $0.title, active: false) }
            .matchingPodcasts(query)
    }
}

private struct LibrarySearchCreation: SwiftUI.View {
    let library: LibraryModel
    let window: WindowModel
    let editor: LibraryEditingModel
    let app: ApplicationModel
    let stored: StoreEpisodeRows?

    var body: some SwiftUI.View {
        SearchViewCreation(editor: editor, library: library, window: window,
                           count: stored?.totalCount ?? 0) { app.libraryEditing === editor }
    }
}

private struct SidebarCommandButton: SwiftUI.View {
    let title: String
    let help: String
    let action: () -> Void
    @State private var hovered = false

    var body: some SwiftUI.View {
        Button(action: action) {
            Label(title, systemImage: "plus").foregroundStyle(MacReadableSecondaryStyle())
                .frame(minHeight: 20).contentShape(Rectangle())
        }
            .buttonStyle(.borderless)
            .modifier(MacButtonShape(cornerRadius: 5, outset: 3))
            .background {
                if hovered {
                    RoundedRectangle(cornerRadius: 5).fill(.primary.opacity(0.07))
                        .padding(-3).allowsHitTesting(false)
                }
            }
            .onHover { hovered = $0 }
            .help(help).selectionDisabled()
    }
}

/// AppKit sends a focused Search field into overflow before it compresses the item.
/// Budget the full focused width up front, including the two trailing spacers.
struct LibraryToolbarLayout {
    let sectionsBelowToolbar: Bool
    let searchWidth: CGFloat

    static func widthBand(_ width: CGFloat) -> CGFloat {
        // At 1,344 pt even the widest sidebar and Playlist picker fit with expanded Search.
        (min(width, 1_344) / 16).rounded(.down) * 16
    }

    init(width: CGFloat, sidebar: CGFloat?, playlist: Bool, podcast: Bool) {
        let navigation = (sidebar ?? 88) + 48 + (podcast ? 44 : 0)
        // 160 title, 152 Episode actions, 40 Inspector, 16 spacers, 20 Search padding, 8 margin.
        let room = Self.widthBand(width) - navigation - 396
        let picker: CGFloat = 270
        sectionsBelowToolbar = playlist && (width <= 1_100 || room - picker < 140)
        let remaining = room - (playlist && !sectionsBelowToolbar ? picker : 0)
        searchWidth = min(260, max(90, remaining))
    }
}

struct LibraryToolbarSearch: SwiftUI.View {
    enum Scope: String {
        case episodes = "Episodes", library = "Library", list = "this list"
        var title: String { "Search \(rawValue)" }
        var caption: String { self == .list ? "This list" : rawValue }
        var prompt: String {
            switch self {
            case .episodes: "Search Episodes"
            case .library: "Search Library"
            case .list: "Search This List"
            }
        }
    }

    @Binding var text: String
    let scope: Scope
    let available: CGFloat
    @FocusState private var focused: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var isExpanded: Bool { focused || !text.isEmpty }

    var body: some SwiftUI.View {
        let compact = available < 140
        HStack(spacing: compact ? 4 : 6) {
            if !compact || text.isEmpty {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                    .accessibilityHidden(true)
            }
            if !text.isEmpty {
                Text(compact && scope == .list ? "List" : scope.caption)
                    .font(compact ? .caption2 : .caption)
                    .foregroundStyle(.primary)
                    .fixedSize().accessibilityHidden(true)
            }
            TextField("", text: $text, prompt: Text(compact ? scope.caption : scope.prompt)
                .foregroundStyle(.primary))
                .textFieldStyle(.plain)
                .focused($focused)
                .accessibilityLabel(scope.title)
                .accessibilityAddTraits(.isSearchField)
                .accessibilityIdentifier("library.search")
                .onExitCommand {
                    text = ""
                    focused = false
                }
            if !text.isEmpty {
                Button {
                    text = ""
                    focused = true
                } label: {
                    if compact {
                        Image(systemName: "xmark.circle.fill").frame(width: 20, height: 24)
                            .contentShape(Rectangle()).modifier(MacButtonShape(cornerRadius: 5))
                    } else {
                        MacIconLabel(title: "Clear Search", systemImage: "xmark.circle.fill")
                    }
                }
                .buttonStyle(.plain)
                .foregroundStyle(MacReadableSecondaryStyle())
                .help("Clear search")
                .accessibilityLabel("Clear Search")
                .accessibilityIdentifier("library.clearSearch")
            }
        }
        .frame(width: isExpanded ? available : min(200, available), height: 34)
        .padding(.horizontal, 10)
        .glassEffect(.regular, in: .capsule)
        .frame(width: available + 20, alignment: .trailing)
        .help(scope.title)
        .animation(reduceMotion ? nil : .easeInOut(duration: 0.18), value: isExpanded)
    }
}

extension WindowModel {
    struct InspectorSelection: Equatable {
        let list: ListID
        let ids: Set<String>

        func opensInspector(after previous: Self) -> Bool {
            // Navigation restores the destination's selection along with its scroll position.
            list == previous.list && !ids.isEmpty && ids != previous.ids
        }
    }

    var inspectorSelection: InspectorSelection { InspectorSelection(list: listID, ids: selection) }

    var openableInNewWindow: Destination? {
        guard !isPodcastPage else { return nil }
        switch destination {
        case .playlist, .view: return destination
        default: return nil
        }
    }

    var supportsEpisodeInspector: Bool {
        if isPodcastPage { return true }
        switch destination {
        case .view, .search: return true
        case .playlist: return playlistTab != .timeline
        default: return false
        }
    }

    func inspectorPresentation(_ preference: Binding<Bool>) -> Binding<Bool> {
        let list = listID
        return Binding(get: { self.supportsEpisodeInspector && preference.wrappedValue }, set: { presented in
            // SwiftUI can write back a dismissal as an outgoing destination loses its pane.
            guard self.listID == list, self.supportsEpisodeInspector else { return }
            preference.wrappedValue = presented
        })
    }
}

private struct NowPlayingKey: FocusedValueKey { typealias Value = () -> Void }
private struct OpenPlaylistKey: FocusedValueKey { typealias Value = () -> Void }
private struct InspectorKey: FocusedValueKey { typealias Value = Binding<Bool> }
public extension FocusedValues {
    var podListNowPlaying: (() -> Void)? {
        get { self[NowPlayingKey.self] }
        set { self[NowPlayingKey.self] = newValue }
    }
    var podListOpenPlaylist: (() -> Void)? {
        get { self[OpenPlaylistKey.self] }
        set { self[OpenPlaylistKey.self] = newValue }
    }
    var podListInspector: Binding<Bool>? {
        get { self[InspectorKey.self] }
        set { self[InspectorKey.self] = newValue }
    }
}

public struct PodListCommands: Commands {
    @FocusedValue(\.podListInspector) private var inspector
    public init() {}
    public var body: some Commands {
        CommandGroup(after: .sidebar) {
            Button(inspector?.wrappedValue == true ? "Hide Inspector" : "Show Inspector") {
                Self.toggleInspector(inspector)
            }
            .keyboardShortcut("i", modifiers: [.command, .option])
            .disabled(inspector == nil)
        }
    }

    static func toggleInspector(_ inspector: Binding<Bool>?) {
        guard let inspector else { return }
        inspector.wrappedValue.toggle()
    }
}
private extension WindowContext.Columns {
    init(_ visibility: NavigationSplitViewVisibility) {
        switch visibility {
        case .all: self = .all
        case .doubleColumn: self = .doubleColumn
        case .detailOnly: self = .detailOnly
        default: self = .automatic
        }
    }
    var visibility: NavigationSplitViewVisibility {
        switch self {
        case .automatic: .automatic
        case .all: .all
        case .doubleColumn: .doubleColumn
        case .detailOnly: .detailOnly
        }
    }
}
#endif
