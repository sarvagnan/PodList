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
    @State private var windowWidth: Double?
    @State private var sceneInspectorEnabled: Bool?
    @State private var inspectorExplicitlyOpened = false
    @SceneStorage("PodList.windowContext.v1") private var savedContext: Data?
    @State private var contextLoaded = false
    @State private var contextLibraryID: String?
    @AppStorage("PodList.inspectorVisible") private var defaultInspectorVisible = true
    @Environment(\.macTextScale) private var textScale
    @Environment(\.locale) private var locale
    @Environment(\.openWindow) private var openWindow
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
            windowWidth = width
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
        guard let library = app.library else { return }
        guard window.open(link, in: library) else {
            linkError = "This \(link.kindName) is no longer in this Library. It may have been removed or belong to another Library."
            return
        }
        window.nowPlaying.close()
        if case .playlist = link { window.showPlaylistTab(.entries) }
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
        if !visible || (windowWidth ?? .infinity) < LibraryPanes.threePaneWidth {
            updatePanes(.inspector(visible))
        }
        if preferenceChanged { defaultInspectorVisible = visible }
    }

    private var paneState: LibraryPanes {
        LibraryPanes(sidebar: sidebarVisible, inspector: inspectorExplicitlyOpened)
    }

    private func updatePanes(_ action: LibraryPanes.Action, requestedColumns: NavigationSplitViewVisibility? = nil) {
        let panes = paneState.applying(action, width: windowWidth ?? .infinity)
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
            guard let windowWidth else { return false }
            return paneState.presentsInspector(width: windowWidth, hasSelection: hasSelection, enabled: inspectorEnabled)
        }, set: { presented in
            // The framework can report a dismissal after selection or layout
            // has already hidden the pane. Only an open pane can be dismissed.
            guard !presented, let windowWidth,
                  paneState.presentsInspector(width: windowWidth, hasSelection: hasSelection, enabled: inspectorEnabled),
                  windowWidth < LibraryPanes.threePaneWidth || !window.selection.isEmpty else { return }
            setInspectorVisible(false)
        }))
    }

    private var isPlaylist: Bool {
        if case .playlist = window.destination { return !isPodcastPage }; return false
    }

    private func connected(_ library: LibraryModel) -> some SwiftUI.View {
        let showsEpisodeInspector = window.supportsEpisodeInspector
        let origin = editOrigin(in: library)
        let playbackInset = app.playback?.hasDisplay == true ? playbackBarHeight : 0
        let deletedPlaylist = deletedPlaylistBehindSettings(in: library)
        let storeRequest = app.database.flatMap {
            StoreEpisodeRequest.make(database: $0, destination: window.destination, search: window.search,
                                     podcastPage: window.isPodcastPage, textScale: textScale, library: library, storeViews: app.storeViews,
                                     playlistTab: window.playlistTab, isTrashed: deletedPlaylist != nil, podcastFeed: window.podcastFeed)
        }
        let sidebarInput = SidebarCounts.Input(library: library, database: app.storeViews ? app.database : nil)
        let stored = storeRequest == nil ? nil : storeRows
        let list = window.isPodcastPage || stored != nil ? EpisodeListProjection.empty
            : window.episodeList(in: library, trashedPlaylist: deletedPlaylist)
        let episodeSelection = LibraryEpisodeSelection(window: window, library: library, list: list,
                                                       deletedPlaylist: deletedPlaylist, podcastEpisodes: podcastEpisodes, stored: stored)
        let inspectorState = EpisodeInspectorState(width: windowWidth, enabled: inspectorEnabled,
                                                   presentation: inspectorPresentation, setVisible: setInspectorVisible)
        let followUp = window.followUpActions(in: library) { app.library }
        return NavigationSplitView(columnVisibility: sidebarPresentation) {
            librarySidebar(library, playbackInset: playbackInset)
                .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
        } detail: {
            libraryDetail(library, list: list, stored: stored, deletedPlaylist: deletedPlaylist, origin: origin,
                          episodeSelection: episodeSelection, inspectorState: inspectorState, followUp: followUp)
        }
        // Hiding each column's SwiftUI content leaves the native split group in the AX tree.
        .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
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
        .background(LibrarySearchShortcut(window: window))
        .onDrop(of: LibraryWindowDropTarget.types, delegate: LibraryWindowDropTarget(available: app.libraryEditing != nil && app.libraryEditing?.busy == false) { batch in
            await app.libraryEditing?.selectLibraryDrops(batch)
        })
        .modifier(PlaylistSheetHost(presentation: playlistPresentation, app: app, nowPlaying: window.nowPlaying, created: { window.navigate(to: .playlist($0)) }))
        .modifier(LibraryCommandFocus(app: app, selection: episodeSelection, inspector: inspectorState,
            presentation: playlistPresentation, origin: origin, sidebarVisible: sidebarVisible, locale: locale,
            availableMenuActions: { windowMenuAvailability(followUp: followUp) },
            callbacks: .init(add: { openWindow(id: "add-podcasts") }, newView: { newView() },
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
        .task(id: storeRequest) {
            guard let storeRequest else { storeRows.deactivate(); return }
            await storeRows.run(storeRequest.query(now: library.now), database: storeRequest.database,
                                window: window, ready: library.snapshot.isReady,
                                nextViewExpiry: library.nextViewExpiry)
        }
        .modifier(StoredEpisodeEditorBinding(rows: storeRows, editor: storeRequest == nil ? nil : app.editing))
        .modifier(StoredEpisodeSyncActivity(rows: storeRows, app: app))
        .onChange(of: library.snapshot.isReady) { _, ready in storeRows.setReady(ready) }
        .onChange(of: app.library?.snapshotIdentity) { _, _ in
            if let library = app.library {
                storeRows.updateClock(library.now, expiry: library.nextViewExpiry, syncing: app.syncing)
                reconcileSelection(library)
            }
        }
        .onChange(of: ObjectIdentifier(list), initial: true) { _, _ in
            // An In Progress View can gain or lose a row without a structural edit.
            reconcileSelection(library)
        }
        .onChange(of: app.libraryEditing?.showGettingStarted == true, initial: true) { _, offer in
            if offer { openWindow(id: "getting-started") }
        }
        .onChange(of: window.search) { _, text in
            if !isPodcastPage, window.destination == .search { app.libraryEditing?.setDraft(text, field: "librarySearch") }
            reconcileSelection(library)
        }
        .onChange(of: window.listID) { _, _ in reconcileSelection(library) }
        .onChange(of: showsEpisodeInspector) { _, _ in updatePanes(.layoutChanged) }
        .onChange(of: deletedPlaylist?.id) { _, _ in reconcileSelection(library) }
        .modifier(LibraryContextPersistence(context: { currentContext }) { context, data in
            if contextLoaded, context.libraryID == contextLibraryID { savedContext = data }
        })
        .environment(\.libraryEditOrigin, origin)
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
                addPodcasts: { openWindow(id: "add-podcasts") })
        }
        .contextMenu(forSelectionType: Destination.self) { targets in
            if let destination = targets.first { sidebarActions(destination, library: library) }
        }
        // Sidebar metrics belong to macOS; app Text Size scales content only.
        .environment(\.macTextScale, 1)
        .listStyle(.sidebar)
        // The native sidebar outline takes its scroll content inset from the safe area.
        .safeAreaPadding(.bottom, playbackInset)
        // Observe AppKit's divider from the background, without wrapping the column
        // root or feeding live measurements into its ideal width.
        .background(MacSidebarWidth { window.paneWidths.sidebar = $0 })
        .navigationTitle("PodList")
        .toolbar(removing: .sidebarToggle)
        // Keep the column width outside the toolbar modifier so the split view observes it.
        .navigationSplitViewColumnWidth(min: PaneWidths.sidebarMinimum, ideal: window.initialPaneWidths.sidebar, max: 320)
    }

    private func libraryDetail(_ library: LibraryModel, list: EpisodeListProjection, stored: StoreEpisodeRows?, deletedPlaylist: Playlist?, origin: EditOrigin,
                               episodeSelection: LibraryEpisodeSelection, inspectorState: EpisodeInspectorState,
                               followUp: MenuActionContext) -> some SwiftUI.View {
        let showsEpisodeInspector = window.supportsEpisodeInspector
        let playlist = toolbarPlaylist(library)
        let hasPlaylistSections = app.editing != nil && (playlist != nil || deletedPlaylist != nil)
        let sectionsBelowToolbar = hasPlaylistSections && (windowWidth ?? .infinity) <= 1_100
        let title = podcastFeed == nil ? deletedPlaylist?.name ?? library.title(window.destination) : "Podcast"
        return VStack(spacing: 0) {
            if sectionsBelowToolbar {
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
                    } else { content(library, list: list, stored: stored, deletedPlaylist: deletedPlaylist) }
                }
                .id(window.destination).id(podcastFeed)
                .frame(width: size.width, height: size.height)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .macContentFont(.body)
        .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
        .navigationTitle(title)
        .modifier(LibraryDetailSubtitle(text: {
            let summaryText = Self.subtitle(summary: isPodcastPage ? "" : summary(library, rowCount: stored?.totalCount ?? list.rows.count),
                                            playbackError: app.playback?.error)
            return deletedPlaylist == nil ? summaryText : "In the Trash · \(summaryText)"
        }))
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
            if hasPlaylistSections && !sectionsBelowToolbar {
                // A principal item recentres in the space left by the Inspector.
                // Keep the section picker in the same toolbar run as Play.
                ToolbarItem(placement: .primaryAction) {
                    playlistSections(isTrashed: deletedPlaylist != nil)
                }
                ToolbarSpacer(.fixed, placement: .primaryAction)
            }
            if let editing = app.editing, showsEpisodeInspector {
                EpisodeToolbar(selection: episodeSelection, editing: editing, presentation: playlistPresentation,
                               app: app, origin: origin, playlist: playlist,
                               editView: toolbarView(library).map { view in { editView(view) } })
            }
            ToolbarSpacer(.fixed, placement: .primaryAction)
            ToolbarItem(placement: .primaryAction) {
                if showsEpisodeInspector {
                    EpisodeInspectorToggle(selection: episodeSelection, inspector: inspectorState)
                }
            }
            ToolbarItem(placement: .primaryAction) {
                if let scope = toolbarSearchScope { LibraryToolbarSearch(text: $window.search, scope: scope) }
            }
        }
        .modifier(EpisodeInspectorHost(selection: episodeSelection, inspector: inspectorState) { selection in
            episodeInspector(row: selection.rows.first, library: library, selectedIDs: selection.inspectorIDs,
                             preview: selection.preview, stored: selection.stored)
        })
    }

    private func episodeInspector(row: EpisodeRow?, library: LibraryModel, selectedIDs: [String],
                                  preview: PodcastEpisodePreview?, stored: StoreEpisodeRows.Selection?) -> EpisodeInspector {
        var inspector = EpisodeInspector(row: row, library: library, app: app, playlistPresentation: playlistPresentation,
                                        selectedIDs: selectedIDs, podcastPreview: preview, storedSelection: stored)
        #if PODLIST_UI_TOUR
        if selectedIDs.count == 1 && TourResponseTiming.isActive && tourIsNewThisWeek(library) {
            inspector.timingKey = row?.id
        }
        #endif
        return inspector
    }

    private func playlistSections(isTrashed: Bool) -> some SwiftUI.View {
        PlaylistToolbar(selection: Binding(get: { window.playlistTab }, set: window.showPlaylistTab))
            .disabled(isTrashed)
    }

    private func editOrigin(in library: LibraryModel) -> EditOrigin {
        if let podcastFeed { return .podcast(podcastFeed) }
        if case let .subscription(id) = window.destination,
           let feed = library.subscriptions.first(where: { $0.id == id })?.feedUrl { return .podcast(feed) }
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

    private func restoredEntriesHandler(using editor: LibraryEditingModel) -> @MainActor ([RestoredEntries]) -> Void {
        let origin = window.restorationOrigin
        return { entries in
            if app.libraryEditing === editor, let library = app.library {
                window.revealRestoredEntries(entries, in: library, from: origin)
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

    @ViewBuilder private func content(_ library: LibraryModel, list: EpisodeListProjection, stored: StoreEpisodeRows?, deletedPlaylist: Playlist?) -> some SwiftUI.View {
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
                            Label(view.name, systemImage: "line.3.horizontal.decrease")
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
                PlaylistContentView(playlist: playlist, library: library, list: list, stored: stored, isTrashed: deletedPlaylist != nil,
                                    window: window, app: app, editing: editing, presentation: playlistPresentation)
            }
        case let .subscription(id):
            if let sub = library.subscription(id), let editor = app.libraryEditing {
                podcastPage(feed: sub.feedUrl, editor: editor, library: library, stored: stored)
            }
        case .view:
            episodeDestination(library, list: list, stored: stored)
        case .search:
            VStack(alignment: .leading) {
                if let editor = app.libraryEditing {
                    LibrarySearchCreation(library: library, window: window, editor: editor, app: app,
                                          legacyCount: list.rows.count, stored: stored)
                }
                episodeDestination(library, list: list, stored: stored)
            }
        case nil:
            PodListEmptyState("Choose a View, Playlist or Library", systemImage: "sidebar.left")
        }
    }

    @ViewBuilder private func episodeDestination(_ library: LibraryModel, list: EpisodeListProjection,
                                                   stored: StoreEpisodeRows?) -> some SwiftUI.View {
        if let stored {
            StoredEpisodeList(rows: stored, window: window, library: library, app: app,
                              presentation: playlistPresentation, origin: editOrigin(in: library),
                              editView: { editCurrentView(library) }, addPodcasts: { openWindow(id: "add-podcasts") })
        } else {
            episodeTable(library, list: list)
        }
    }

    private func podcastPage(feed: String, editor: LibraryEditingModel, library: LibraryModel, stored: StoreEpisodeRows?) -> some SwiftUI.View {
        let list = window.listID
        return PodcastPageScreen(feedURL: feed, app: app, editor: editor, library: library, stored: stored, window: window,
            selection: window.listBinding(\.selection), search: window.listBinding(\.search),
            scrollAnchor: window.listBinding(\.scrollAnchor),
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
                    Button("Add Podcasts…") { openWindow(id: "add-podcasts") }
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
                        selection: selection, anchor: window.listBinding(\.scrollAnchor))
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
                    app.library?.state.playlists.first { $0.id == id }?.clearOnPlayed ?? playlist.clearOnPlayed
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

    private func episodeTable(_ library: LibraryModel, list: EpisodeListProjection) -> some SwiftUI.View {
        let rows = list.rows
        let ids = list.ids
        let selection = window.episodeSelection(allowed: list.idSet)
        let activate: (Set<String>) -> Void = { selected in
            EpisodeRowActivation(orderedIDs: ids, selection: selected)?.start(using: app.editing, origin: editOrigin(in: library))
        }
        let contextMenu = EpisodeTableContextMenu(list: list, library: library, app: app,
                                                  presentation: playlistPresentation, activate: activate)
        return VStack(alignment: .leading, spacing: 0) {
            if case let .view(id) = window.destination, let view = library.savedView(id) {
                Text(ViewDescription.text(view, library: library)).macContentFont(.subheadline).foregroundStyle(MacReadableSecondaryStyle())
                    .padding(.horizontal, 16).padding(.vertical, 10)
            }
            if case let .subscription(id) = window.destination { DownloadRuleEditor(subscriptionID: id, library: library, app: app).padding(12) }
            if rows.isEmpty {
                switch library.emptyEpisodes(syncing: app.syncing) {
                case .loading: ProgressView("Loading Episodes…").frame(maxWidth: .infinity, maxHeight: .infinity)
                case .noSubscriptions:
                    PodListEmptyState("No Subscriptions", systemImage: "rectangle.stack",
                                      description: "Add podcasts to find Episodes.") { Button("Add Podcasts…") { openWindow(id: "add-podcasts") } }
                case .noMatches:
                    PodListEmptyState("No Matching Episodes", systemImage: "magnifyingglass",
                                      description: "Change this View or Search to find Episodes.") {
                        if case .view = window.destination { Button("Edit View…") { editCurrentView(library) } }
                        if !window.search.isEmpty { Button("Clear Search") { window.search = "" } }
                    }
                }
            } else {
                Group {
                    if textScale > 1 {
                        List(selection: selection) {
                            ForEach(rows) { row in
                                EpisodeSelectionCell(window: window, id: row.id) { selected in
                                    MacReadingRow(isSelected: selected) {
                                        episodeTitle(row, library: library, isSelected: selected)
                                    } metadata: {
                                        "Published \(row.episode == nil ? "—" : row.publishedDate.formatted(date: .abbreviated, time: .omitted)) · Length \(row.durationText) · \(row.stateText)"
                                    }
                                }.episodeDragSource(row.id).tag(row.id)
                            }
                        }
                        .modifier(contextMenu)
                        .playbackBarScrollClearance()
                        .dragContainer(for: EpisodeTransfer.self, itemID: \.dragID) { (ids: [String]) in
                            list.selectedRows(Set(ids)).map { EpisodeTransfer.local($0.id, library: library) }
                        }
                        .typeSelectingRows(list.keyboardRows, physicalIDs: list.physicalIDs,
                            selection: selection, anchor: window.listBinding(\.scrollAnchor),
                            reselect: { selection.wrappedValue = [$0] }, activate: activate)
                        .alternatingRowBackgrounds(.disabled)
                        .modifier(EpisodeTableSelectionActions(window: window, list: list, library: library))
                        .accessibilityLabel("Episodes")
                    } else {
                        EpisodeTableViewport { layout in
                            NativeEpisodeTable(rows: list, layout: layout,
                                selection: selection, anchor: window.listBinding(\.scrollAnchor),
                                activate: activate,
                                contextMenu: { contextMenu.nativeItems(for: $0, origin: editOrigin(in: library)) },
                                copy: { ids in
                                    list.selectedRows(ids).map {
                                        SelectionCopyContent(title: $0.title, url: library.episodeShareURL($0.id))
                                    }
                                },
                                drag: { EpisodeTransfer.local(list.rows[$0].id, library: library) },
                                rowAction: { index, action in
                                    guard let editing = app.editing else { return }
                                    let id = list.rows[index].id
                                    let origin = editOrigin(in: library)
                                    switch action {
                                    case .add: playlistPresentation.present(.add([id], false), from: origin)
                                    case .play: EditOrigin.start(origin) { await editing.add([id], placement: .now) }
                                    }
                                },
                                showsRowActions: app.editing != nil,
                                isDownloaded: { [app] in app.downloadStatuses[$0]?.phase == .stored })
                                .scrollEdgeEffectHidden(for: .top)
                        }
                    }
                }
                #if DEBUG || PODLIST_UI_TOUR
                .tourResponse(tourListResult(library, count: rows.count))
                #endif
            }
        }
    }

    #if DEBUG || PODLIST_UI_TOUR
    private func tourIsNewThisWeek(_ library: LibraryModel) -> Bool {
        if case .view = window.destination, !isPodcastPage { return library.title(window.destination) == "New this week" }
        return false
    }

    private func tourListResult(_ library: LibraryModel, count: Int) -> TourResponseTiming.Step? {
        guard tourIsNewThisWeek(library) else { return nil }
        if window.search.isEmpty { return .sidebar }
        return window.search == "rice" && count == 1 ? .filter : nil
    }
    #endif

    private func episodeTitle(_ row: EpisodeRow, library: LibraryModel,
                              isSelected: Bool, state: EpisodePlaybackMark? = nil) -> some SwiftUI.View {
        HStack(spacing: 8) {
            if let ordinal = row.ordinal { Text(ordinal, format: .number).foregroundStyle(MacReadableSecondaryStyle(isSelected: isSelected)).monospacedDigit() }
            MacEpisodeRowTitle(title: row.title, podcast: row.podcast, isSelected: isSelected, isCurrentEntry: row.isCursor)
            Spacer(minLength: 4)
            if let state { MacEpisodeStateMark(state: state, isSelected: isSelected) }
            // A status mark beside the row actions, never drawn over them.
            if app.downloadStatuses[row.id]?.phase == .stored {
                Image(systemName: "arrow.down.circle.fill").foregroundStyle(.primary).accessibilityLabel("Downloaded")
            }
            if let editing = app.editing {
                Button { playlistPresentation.present(.add([row.id], false), from: editOrigin(in: library)) } label: {
                    MacIconLabel(title: "Add to a Playlist", systemImage: "text.line.last.and.arrowtriangle.forward")
                }
                    .buttonStyle(.borderless).foregroundStyle(MacRowActionStyle()).accessibilityLabel("Add \(row.title) to a Playlist")
                    .help("Add to a playlist")
                Button { EditOrigin.start(editOrigin(in: library)) { await editing.add([row.id], placement: .now) } } label: {
                    MacIconLabel(title: "Play Now", systemImage: "play.fill")
                }
                    .buttonStyle(.borderless).foregroundStyle(MacRowActionStyle()).accessibilityLabel("Play Now: \(row.title)")
                    .help("Play now")
            }
        }
        .macRowActions(isSelected: isSelected)
        .accessibilityElement(children: .contain)
    }

    private func reconcileSelection(_ library: LibraryModel) {
        let interval = PerformanceSignposts.begin("WindowReconcileSelection")
        defer { PerformanceSignposts.end("WindowReconcileSelection", interval) }
        guard deletedPlaylistBehindSettings(in: library) == nil else { return }
        let current = currentContext
        guard !usesStore(for: current, in: library) else { return }
        let context = current.reconciled(in: library, searchProjection: window.displayedSearch(in: library))
        guard context != current else { return }
        window.restore(context)
    }

    private func deletedPlaylistBehindSettings(in library: LibraryModel) -> Playlist? {
        // Only the deleted Playlist preview needs to observe sheet presentation.
        // A New Playlist or Add sheet is otherwise owned by PlaylistSheetHost.
        guard !isPodcastPage, case let .playlist(id) = window.destination,
              let playlist = library.trash.first(where: { $0.playlist.id == id })?.playlist,
              case .settings(id) = playlistPresentation.sheet else { return nil }
        return playlist
    }

    private var currentContext: WindowContext {
        window.context(libraryID: app.origin ?? "standalone", columns: .init(columns), inspectorVisible: inspectorEnabled,
                       inspectorExplicitlyOpened: inspectorExplicitlyOpened)
    }

    private func usesStore(for context: WindowContext, in library: LibraryModel) -> Bool {
        if case .playlist = context.destination, context.playlistTab == .timeline { return app.database != nil }
        guard let database = app.database else { return false }
        return StoreEpisodeRequest.make(database: database, destination: context.destination, search: context.search,
            podcastPage: context.podcastFeed != nil, textScale: textScale, library: library, storeViews: app.storeViews, playlistTab: context.playlistTab,
            podcastFeed: context.podcastFeed) != nil
    }

    private func restoreContext(in library: LibraryModel) {
        let saved = WindowContext.decode(savedContext)
        let libraryID = app.origin ?? "standalone"
        let archived = saved.flatMap { $0.libraryID == libraryID ? $0 : nil }
            ?? WindowContext(libraryID: libraryID, destination: initialDestination ?? .subscriptions)
        let context = archived.reconciled(in: library, storeBacked: usesStore(for: archived, in: library))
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
    // Keep failures visible near the title even when the bottom player is off-screen.
    static func subtitle(summary: String, playbackError: String?) -> String {
        playbackError == nil ? summary : "Playback stopped"
    }

    private func summary(_ library: LibraryModel, rowCount: Int) -> String {
        switch window.destination {
        case .views: CountText.format(library.state.views.count, .view)
        case .subscriptions: CountText.format(library.subscriptions.count, .subscription)
        case .trash: CountText.format(library.trash.count, .playlist)
        case let .playlist(id):
            CountText.format(rowCount, .entry) + (id == library.state.activePlaylistId ? " · Active Playlist" : "") +
                (pastPlaylistEnd(id, library: library) ? " · No current Entry; past end" : "")
        default: CountText.format(rowCount, .episode) + (window.selection.isEmpty ? "" : " · \(window.selection.count) selected")
        }
    }
    private func pastPlaylistEnd(_ id: String, library: LibraryModel) -> Bool {
        guard let entries = library.playlistEntries(id), !entries.playlist.entries.isEmpty else { return false }
        return entries.playlist.cursor.flatMap(entries.index(of:)) == nil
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
        // Window shortcuts are resolved ahead of the app-wide Find menu.
        Button(PodListShortcut.searchLibrary.title, action: window.openLibrarySearch)
            .keyboardShortcut(PodListShortcut.searchLibrary.shortcut).focusable(false)
            .frame(width: 0, height: 0).opacity(0).accessibilityHidden(true)
            .disabled(!appearsActive)
    }
}

@MainActor @Observable
private final class PodcastEpisodeSelectionSource {
    var list: PodcastPageRows?
}

@MainActor
private struct LibraryEpisodeSelection {
    let window: WindowModel
    let library: LibraryModel
    let list: EpisodeListProjection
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

        var inspectorIDs: [String] {
            if let stored { return stored.ids }
            let rowIDs = rows.map(\.id)
            return rowIDs + ids.subtracting(Set(rowIDs)).sorted()
        }
    }

    func resolve() -> Selected {
        if let stored, podcastEpisodes.list == nil || !window.isPodcastPage {
            let selection = stored.selection
            let rows = selection.ids.count == 1 && selection.detail != nil
                ? selection.ids.first.map { [library.row($0, detail: selection.detail)] } ?? [] : []
            return Selected(ids: [], rows: rows, commandIDs: selection.ids,
                            hasInspectorSelection: !selection.ids.isEmpty, preview: nil, stored: selection)
        }
        let ids = window.selection
        let rows = ids.isEmpty ? [] : matchingRows(ids)
        let previews = window.isPodcastPage && !ids.isEmpty ? podcastEpisodes.list?.previews ?? [:] : [:]
        return Selected(ids: ids, rows: rows, commandIDs: deletedPlaylist == nil ? rows.map(\.id) : [],
                        hasInspectorSelection: !rows.isEmpty || ids.contains { previews[$0] != nil },
                        preview: ids.count == 1 ? ids.first.flatMap { previews[$0] } : nil)
    }

    private func matchingRows(_ selection: Set<String>) -> [EpisodeRow] {
        if window.isPodcastPage {
            return podcastEpisodes.list?.selectedEpisodes(selection).compactMap {
                let row = library.row($0.id)
                return row.episode == nil ? nil : row
            } ?? []
        }
        if case let .playlist(id) = window.destination, window.playlistTab == .history {
            return library.playlistHistory(id, isTrashed: deletedPlaylist != nil).episodes.selectedRows(selection)
        }
        return list.selectedRows(selection)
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
            .modifier(LibraryEpisodeFocus(selection: selection, inspector: inspector,
                                          presentation: presentation, target: target, origin: origin, playlistBusy: playlistBusy))
            .onChange(of: CallbackContext(app: ObjectIdentifier(app), window: ObjectIdentifier(window), locale: locale),
                      initial: true) { _, _ in
                target.callbacks = callbacks
            }
    }
}

private struct LibraryEpisodeFocus: ViewModifier {
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState
    let presentation: PlaylistPresentation
    let target: LibraryCommandTarget
    let origin: EditOrigin
    let playlistBusy: Bool?

    func body(content: Content) -> some SwiftUI.View {
        let window = selection.window
        let resolved = selection.resolve()
        let toggle = window.supportsEpisodeInspector && inspector.canToggle(hasSelection: resolved.hasInspectorSelection)
            ? inspector.toggle(hasSelection: resolved.hasInspectorSelection) : nil
        return content
            .focusedSceneValue(\.podListEpisodes, EpisodeCommandContext(ids: resolved.commandIDs, library: selection.library,
                window: window, presentation: presentation, target: target, editOrigin: origin, playlistBusy: playlistBusy, storedSelection: resolved.stored))
            .focusedSceneValue(\.podListInspector, toggle)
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
        EpisodeActionButtons(ids: resolved.commandIDs, library: selection.library, editing: editing,
                             presentation: presentation, app: app, origin: origin, playlist: playlist, editView: editView,
                             storedSelection: resolved.stored, covered: selection.window.nowPlaying.isOpen)
    }
}

private struct EpisodeInspectorToggle: SwiftUI.View {
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState

    var body: some SwiftUI.View {
        let hasSelection = selection.resolve().hasInspectorSelection
        let toggle = inspector.toggle(hasSelection: hasSelection)
        let title = toggle.wrappedValue ? "Hide Inspector" : "Show Inspector"
        Button(title, systemImage: "sidebar.right") { toggle.wrappedValue.toggle() }
            .disabled(!inspector.canToggle(hasSelection: hasSelection))
            .help("Show or hide Inspector (⌥⌘I)")
            .accessibilityLabel(title)
            .accessibilityIdentifier("library.inspector")
    }
}

private struct EpisodeInspectorHost: ViewModifier {
    let selection: LibraryEpisodeSelection
    let inspector: EpisodeInspectorState
    let makeInspector: (LibraryEpisodeSelection.Selected) -> EpisodeInspector

    func body(content: Content) -> some SwiftUI.View {
        let window = selection.window
        let resolved = selection.resolve()
        return content.inspector(isPresented: inspector.presentation(resolved.hasInspectorSelection)) {
            makeInspector(resolved)
                .modifier(NowPlayingBrowsingContent(presentation: window.nowPlaying))
                .inspectorColumnWidth(min: PaneWidths.inspectorMinimum,
                                      ideal: window.initialPaneWidths.inspector, max: PaneWidths.inspectorMaximum)
                .onGeometryChange(for: Double.self) { $0.size.width } action: { width in
                    if width != window.paneWidths.inspector,
                       (PaneWidths.inspectorMinimum...PaneWidths.inspectorMaximum).contains(width) {
                        window.paneWidths.inspector = width
                    }
                }
        }
    }
}

private struct LibraryDetailSubtitle: ViewModifier {
    let text: () -> String
    func body(content: Content) -> some SwiftUI.View {
        content.navigationSubtitle(text())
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

private struct LibrarySearchCreation: SwiftUI.View {
    let library: LibraryModel
    let window: WindowModel
    let editor: LibraryEditingModel
    let app: ApplicationModel
    let legacyCount: Int
    let stored: StoreEpisodeRows?

    var body: some SwiftUI.View {
        SearchViewCreation(editor: editor, library: library, window: window,
                           count: stored?.totalCount ?? legacyCount) { app.libraryEditing === editor }
    }
}

private struct EpisodeSelectionCell<Cell: SwiftUI.View>: SwiftUI.View {
    let window: WindowModel
    let id: String
    @ViewBuilder let cell: (Bool) -> Cell

    var body: some SwiftUI.View {
        cell(window.selection.contains(id))
    }
}

private struct EpisodeTableSelectionActions: ViewModifier {
    let window: WindowModel
    let list: EpisodeListProjection
    let library: LibraryModel

    func body(content: Content) -> some SwiftUI.View {
        let selection = window.selection
        let selected = list.selectedRows(selection).map(\.id)
        return content
            .dragContainerSelection(selected)
            .onCopyCommand(perform: selection.isEmpty ? nil : {
                SelectionCopyContent.episodeProviders(ids: list.selectedRows(window.selection).map(\.id), library: library)
            })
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

/// A SwiftUI toolbar field with an accessible scope independent of its prompt.
struct LibraryToolbarSearch: SwiftUI.View {
    enum Scope: String {
        case episodes = "Episodes", library = "Library", list = "this list"
        var title: String { "Search \(rawValue)" }
        var caption: String { self == .list ? "This list" : rawValue }
    }

    @Binding var text: String
    let scope: Scope
    @Environment(\.colorScheme) private var colorScheme
    @FocusState private var focused: Bool

    static let darkScopeGray = 196.0 / 255

    private var scopeInk: AnyShapeStyle {
        let gray = Self.darkScopeGray
        return colorScheme == .dark
            ? AnyShapeStyle(Color(red: gray, green: gray, blue: gray))
            : AnyShapeStyle(MacReadableSecondaryStyle())
    }

    var body: some SwiftUI.View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            Text(scope.caption)
                .font(.caption).foregroundStyle(scopeInk).fixedSize()
                .padding(.trailing, 5)
                .overlay(alignment: .trailing) { Divider().frame(height: 12) }
                .accessibilityHidden(true)
            TextField("", text: $text, prompt: Text("Search"))
                .textFieldStyle(.plain)
                .focused($focused)
                .accessibilityLabel(scope.title)
                .accessibilityAddTraits(.isSearchField)
                .accessibilityIdentifier("library.search")
                .onExitCommand { text = "" }
            if !text.isEmpty {
                Button {
                    text = ""
                    focused = true
                } label: {
                    MacIconLabel(title: "Clear Search", systemImage: "xmark.circle.fill")
                }
                .buttonStyle(.plain)
                .foregroundStyle(MacReadableSecondaryStyle())
                .help("Clear search")
                .accessibilityLabel("Clear Search")
                .accessibilityIdentifier("library.clearSearch")
            }
        }
        .frame(width: 168)
        .padding(.horizontal, 8)
    }
}

extension WindowModel {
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
        case .view, .search, .playlist: return true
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
