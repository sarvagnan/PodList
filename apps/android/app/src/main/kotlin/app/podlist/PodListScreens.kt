@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class, androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

import app.podlist.data.noteChapters
import app.podlist.data.DirectoryLayout
import app.podlist.data.DirectoryPage
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isSecondaryPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.DpOffset
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.navigation.BackNavigationBehavior
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.Modifier
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.podlist.data.EpisodeSwipeAction
import app.podlist.data.EpisodeSwipeDirection
import app.podlist.data.EpisodeSwipeSettings
import app.podlist.data.Row
import app.podlist.data.browsesDuringImport
import app.podlist.data.isWaitingForImport
import app.podlist.data.loadBrowsingContext
import app.podlist.data.saveBrowsingContext
import app.podlist.domain.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle

@Composable
fun PodListShell(model: AppModel) {
    DownloadNotificationPermission(model)
    LocalNetworkPermission(model)
    val starting by model.starting.collectAsStateWithLifecycle()
    val session by model.session.collectAsStateWithLifecycle()
    val bringOver by model.bringOver.collectAsStateWithLifecycle()
    val bringOverVisible by model.bringOverVisible.collectAsStateWithLifecycle()
    Surface(Modifier.fillMaxSize()) {
        when {
            starting -> Loading()
            session == null -> SetupPane { WelcomeScreen(model) }
            bringOverVisible && bringOver != null -> SetupPane { BringOverScreen(model, bringOver!!) }
            else -> key(session!!.source.key) { ConnectedShell(model, session!!) }
        }
    }
}

@Composable
internal fun ConnectedShell(model: AppModel, session: Session) {
    val restored by produceState<BrowsingState?>(null, session) {
        value = BrowsingState(withContext(Dispatchers.IO) { session.db.loadBrowsingContext() })
    }
    val browsing = restored ?: return
    LaunchedEffect(browsing) {
        snapshotFlow { browsing.context }.collect { context -> withContext(Dispatchers.IO) { session.db.saveBrowsingContext(context) } }
    }
    val drafts by produceState<FormDraftState?>(null, session) {
        value = model.formDrafts(session)
    }
    val readyDrafts = drafts ?: return
    DisposableEffect(readyDrafts) { onDispose { readyDrafts.requestFlush() } }
    CompositionLocalProvider(LocalBrowsingState provides browsing, LocalFormDrafts provides readyDrafts) { ConnectedNavigation(model, session, browsing) }
}

@Composable
private fun ConnectedNavigation(model: AppModel, session: Session, browsing: BrowsingState) {
    var destination by rememberSaveable { mutableStateOf(Destination.valueOf(browsing.context.destination)) }
    var settingsPage by rememberSaveable { mutableStateOf(browsing.context.settingsPage) }
    LaunchedEffect(destination, settingsPage) {
        browsing.context = browsing.context.copy(destination = destination.name, settingsPage = settingsPage)
    }
    var collapseNavigation by rememberSaveable { mutableIntStateOf(0) }
    var requestedRoot by rememberSaveable { mutableStateOf<Destination?>(null) }
    val helpRequest by model.gettingStartedRequest.collectAsStateWithLifecycle()
    LaunchedEffect(helpRequest) { if (helpRequest?.take() != null) { settingsPage = null; destination = Destination.Views; requestedRoot = Destination.Views }; model.gettingStartedRequest.compareAndSet(helpRequest, null) }
    var incomingRoute by rememberSaveable { mutableStateOf<String?>(null) }
    val incoming by model.incoming.collectAsStateWithLifecycle()
    LaunchedEffect(incoming) { incoming?.take()?.let { request ->
        when (request) {
            is IncomingContent.Feed -> {
                settingsPage = null
                model.incomingFeed.value = request.address
                incomingRoute = "add-podcasts"
                destination = Destination.Library
            }
            is IncomingContent.Opml -> {
                model.opml(session).read(request.uri)
                settingsPage = SettingsPage.Playlists
            }
        }
        collapseNavigation++
        model.incoming.compareAndSet(incoming, null)
    } }
    val shortcut by model.shortcut.collectAsStateWithLifecycle()
    LaunchedEffect(shortcut) { shortcut?.let { value -> Destination.entries.find { it.name.equals(value, true) }?.let { settingsPage = null; destination = it; requestedRoot = it }; model.shortcut.value = null } }
    var revealRoute by rememberSaveable { mutableStateOf<String?>(null) }
    var revealEpisode by rememberSaveable { mutableStateOf<String?>(null) }
    var revealToken by rememberSaveable { mutableLongStateOf(0L) }
    val reveal by model.reveal.collectAsStateWithLifecycle()
    LaunchedEffect(reveal) { reveal?.take()?.let { target ->
        settingsPage = SettingsPage.fromRoute(target.route)
        revealRoute = target.route.takeIf { settingsPage == null }
        revealEpisode = target.episode
        revealToken = target.token
        model.reveal.compareAndSet(reveal, null)
        collapseNavigation++
        if (target.route.startsWith("view:") || target.route.startsWith("view-edit:") || target.route.startsWith("new-view:") || target.route == "views-root") destination = Destination.Views
        else if (target.route.startsWith("playlist:") || target.route.startsWith("playlist-settings:") || target.route == "playlists-root" || target.route == "new-playlist") destination = Destination.Playlists
        else if (target.route.startsWith("subscription:") || target.route == "search") destination = Destination.Library
    } }
    val cache = remember(session) { mutableStateMapOf<String, ScreenData>() }
    val tabs = rememberSaveableStateHolder()
    var requestedPlaylist by rememberSaveable { mutableStateOf<String?>(null) }
    val chrome = remember { ContextualChrome() }
    val openPlaylistAction = remember {
        { id: String ->
            settingsPage = null
            requestedPlaylist = id
            destination = Destination.Playlists
        }
    }
    val selectDestination = remember(destination) {
        { target: Destination ->
            // While Settings is open even the originating tab is a return, not a reselect.
            if (settingsPage == null && target == destination) requestedRoot = target
            settingsPage = null
            destination = target
            collapseNavigation++
            Unit
        }
    }
    CompositionLocalProvider(LocalContextualChrome provides chrome) {
        PodListNavigationSuite(selected = destination.takeIf { settingsPage == null }, select = selectDestination) {
            PlayerContainer(model, session, openPlaylist = openPlaylistAction, collapseNavigation = collapseNavigation) {
                val page = settingsPage
                if (page != null) {
                    SettingsFlow(page, model, session, navigate = { settingsPage = it })
                } else tabs.SaveableStateProvider(destination.name) {
                    DestinationStack(
                        destination, model, session, cache,
                        openSettings = { settingsPage = it },
                        incomingRoute = incomingRoute.takeIf { destination == Destination.Library },
                        incomingConsumed = { incomingRoute = null },
                        pendingReveal = revealRoute?.let { Reveal(it, revealEpisode, revealToken) },
                        revealConsumed = { revealRoute = null },
                        requestedPlaylist = requestedPlaylist.takeIf { destination == Destination.Playlists },
                        consumed = { requestedPlaylist = null },
                        resetRoot = requestedRoot == destination,
                        rootConsumed = { requestedRoot = null },
                        rootBack = { destination = Destination.Views }
                    )
                }
            }
        }
    }
}

@Composable
private fun DestinationStack(
    destination: Destination,
    model: AppModel,
    session: Session,
    cache: MutableMap<String, ScreenData>,
    openSettings: (SettingsPage) -> Unit,
    incomingRoute: String?,
    incomingConsumed: () -> Unit,
    pendingReveal: Reveal?,
    revealConsumed: () -> Unit,
    requestedPlaylist: String?,
    consumed: () -> Unit,
    resetRoot: Boolean,
    rootConsumed: () -> Unit,
    rootBack: () -> Unit
) {
    val browsing = checkNotNull(LocalBrowsingState.current)
    val navigator = rememberRouteNavigator(destination, browsing)
    val drafts = LocalFormDrafts.current
    val scope = rememberCoroutineScope()
    val twoPanes = navigator.scaffoldDirective.maxHorizontalPartitions > 1
    val route = navigator.currentDestination?.contentKey
    // History belongs to the destination, including while a detail is open.
    val historyInList = twoPanes || route == null
    // A tabletop transition replaces both panes. Only entering a draft should
    // request its Name field, even when the entire detail pane is rebuilt.
    val nameFocusHandled = rememberSaveable(route) { mutableStateOf(false) }
    val stack = browsing.context.visiting(destination.name, route).stacks[destination.name].orEmpty()
    val parent = directorySelection(stack)
    val revision by model.revision.collectAsStateWithLifecycle()
    val status by model.status.collectAsStateWithLifecycle()
    var episodeLimit by remember(route) { mutableIntStateOf(DefaultEpisodePageSize) }
    var resumeTick by remember { mutableIntStateOf(0) }
    val lifecycle = androidx.lifecycle.compose.LocalLifecycleOwner.current.lifecycle
    DisposableEffect(lifecycle) {
        val observer = androidx.lifecycle.LifecycleEventObserver { _, event ->
            if (event == androidx.lifecycle.Lifecycle.Event.ON_RESUME) resumeTick++
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    val data = cache[route ?: "root"]
    // A detail query may still be running. Keep the directory mounted and scrollable.
    var directory by remember(session) { mutableStateOf(cache["root"]) }
    BackHandler(route == null && destination != Destination.Views, onBack = rootBack)
    // A busy sync or playback tick must not continually cancel the first local
    // read. Finish it, then catch up to the latest revision for this route.
    LaunchedEffect(session, route, episodeLimit, resumeTick) {
        snapshotFlow { revision }.collect {
            val data = cache[route ?: "root"]
            // Include the Add route's child Podcast pages until Back closes the flow.
            val adding = stack.contains("add-podcasts") || route == "add-podcasts" || route?.startsWith("podcast:") == true
            // The first rows are for a screen that is still empty. They must not replace a longer list.
            val loaded = readList<ScreenData>(early = { if (cache[route ?: "root"] == null) cache[route ?: "root"] = it }) { read, early ->
                // Compare here, before the route cache and directory both publish on Main.
                ScreenData.read(session.db, route, addFlowOpen = adding, episodeLimit = episodeLimit, read = read,
                    early = early.takeIf { data == null }).reuseIfUnchanged(data)
            }
            val id = route?.substringAfter(':')
            val available = when (route?.substringBefore(':')) {
                "view", "view-edit" -> id != null && id in loaded.viewsById
                "playlist", "playlist-settings" -> id != null && id in loaded.playlistsById
                "subscription" -> id != null && id in loaded.subscriptionsById
                "subscription-settings" -> id != null && loaded.subscriptionsById[id]?.get("unsubscribed_at") == null && id in loaded.subscriptionsById
                // A list can show an Episode before the first import brings its row.
                "episode" -> loaded.episodes.isNotEmpty() || withContext(Dispatchers.IO) { session.db.browsesDuringImport() }
                else -> true
            }
            if (!available) scope.closeMissingDetail(navigator, route)
            else {
                val activeKey = route ?: "root"
                // Bound cached screen snapshots so visiting many large Views doesn't pin RAM.
                val staleKeys = cache.keys.filter { it != "root" && it != activeKey }
                if (staleKeys.size > 2) staleKeys.dropLast(2).forEach { cache.remove(it) }
                cache[activeKey] = loaded
                directory = loaded
            }
        }
    }
    val pages = rememberSaveableStateHolder()
    suspend fun showRoot() {
        while (navigator.canNavigateBack(BackNavigationBehavior.PopLatest)) navigator.navigateBack(BackNavigationBehavior.PopLatest)
    }
    suspend fun showDetail(next: String) {
        if (navigator.currentDestination?.contentKey != next) {
            navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, next)
        }
    }
    val searchFocus = remember { mutableStateOf<Long?>(null) }
    val open: (String) -> Unit = { next ->
        if (next == "search") searchFocus.value = System.nanoTime()
        when (next) {
            route -> Unit
            "new-view" -> scope.launch { showDetail("new-view:${drafts.pendingNewViewId()}") }
            SettingsPage.Playlists.route -> openSettings(SettingsPage.Playlists)
            "directory" -> scope.launch { showRoot() }
            else -> scope.launch { showDetail(next) }
        }
    }
    LaunchedEffect(resetRoot) { if (resetRoot) { showRoot(); rootConsumed() } }
    val inputMode = LocalInputModeManager.current
    var focusNewPlaylist by remember { mutableStateOf(false) }
    LaunchedEffect(pendingReveal) { pendingReveal?.let { target ->
        if (target.route == "search") searchFocus.value = target.token
        val sameViewEditor = (route?.startsWith("view-edit:") == true || route?.startsWith("new-view:") == true) && route.substringAfter(':') == target.route.substringAfter(':')
        if (target.route.endsWith("-root")) {
            showRoot()
            // Undo can remove the focused detail while the directory stays mounted.
            // Only an explicit keyboard return should move focus out of the rail.
            focusNewPlaylist = target.route == "playlists-root" && inputMode.inputMode == InputMode.Keyboard
        }
        else if (!sameViewEditor) showDetail(target.route)
        if (target.route.startsWith("playlist:")) model.entryReveal.value = target
        revealConsumed()
    } }
    LaunchedEffect(incomingRoute) { incomingRoute?.let {
        showDetail(it)
        incomingConsumed()
    } }
    val back: () -> Unit = { scope.launch { navigator.navigateBack(BackNavigationBehavior.PopLatest) } }
    LaunchedEffect(requestedPlaylist) { requestedPlaylist?.let { showDetail("playlist:$it"); consumed() } }
    CompositionLocalProvider(LocalBrowsingRoute provides "${destination.name}/${route ?: "root"}") {
        SelectionProvider(route, data, session) {
            ListDetailPanes(navigator,
                list = {
                        val loaded = directory ?: data
                        val addFocus = remember { FocusRequester() }
                        if (focusNewPlaylist && route == null) LaunchedEffect(Unit) {
                            if (inputMode.inputMode == InputMode.Keyboard) addFocus.requestFocus()
                            focusNewPlaylist = false
                        }
                        ScreenFrame(stringResource(destination.title), addFocus = addFocus, showUndo = historyInList, addLabel = when (destination) { Destination.Views -> R.string.m4_new_view; Destination.Playlists -> R.string.new_playlist; Destination.Library -> R.string.add_podcasts }, settings = { openSettings(SettingsPage.Root) }, search = if (destination == Destination.Views || destination == Destination.Library) ({ open("search") }) else null, add = ({ when (destination) {
                            Destination.Library -> open("add-podcasts")
                            Destination.Playlists -> open("new-playlist")
                            Destination.Views -> open("new-view")
                        } }), feedRefreshSession = session.takeIf { destination == Destination.Library && loaded?.activeSubscriptions?.isNotEmpty() == true }) {
                            if (loaded == null) Loading()
                            else if (!directoryReady(destination, loaded.hasState, loaded.hasLibrary)) {
                                InitialSyncStatus(model, status)
                            }
                            else pages.SaveableStateProvider("root") {
                                CompositionLocalProvider(LocalBrowsingRoute provides "${destination.name}/root") { Directory(destination, loaded, session, parent, open, inlineGuide = !twoPanes) }
                            }
                        }
                },
                detail = detail@{
                        if (route == null) {
                            DirectoryPreview(destination, directory, session, open)
                            return@detail
                        }
                        val loaded = data
                        val title = when {
                            route == "new-playlist" -> stringResource(R.string.new_playlist)
                            route == "search" -> stringResource(R.string.m4_search_library)
                            route == "select-subscriptions" -> stringResource(R.string.m4_select_subscriptions)
                            route.startsWith("new-view:") -> stringResource(R.string.m4_new_view)
                            route.startsWith("view-edit:") -> stringResource(R.string.m4_edit_view)
                            route.startsWith("playlist-settings:") -> stringResource(R.string.playlist_settings_for, loaded?.playlistsById?.get(route.substringAfter(':'))?.name.orEmpty())
                            route.startsWith("subscription-settings:") -> stringResource(R.string.playlist_settings_for, loaded?.subscriptionsById?.get(route.substringAfter(':'))?.get("title") as? String ?: "")
                            route == "add-podcasts" -> stringResource(R.string.add_podcasts)
                            route == "trash" -> stringResource(R.string.trash)
                            route.startsWith("view:") -> loaded?.viewsById?.get(route.substringAfter(':'))?.name.orEmpty()
                            route.startsWith("playlist:") -> loaded?.playlistsById?.get(route.substringAfter(':'))?.name.orEmpty()
                            else -> loaded?.episodes?.firstOrNull()?.get("title") as? String ?: stringResource(R.string.episode)
                        }
                        if (route.startsWith("podcast:") || route.startsWith("subscription:")) {
                            val result = if (route.startsWith("podcast:")) remember(route) { podcastFromRoute(route) } else loaded?.subscriptionsById?.get(route.substringAfter(':'))?.let { row ->
                                app.podlist.data.DirectoryResult(title = row["title"] as String, author = row["author"] as? String, feedUrl = row["feed_url"] as String, artworkUrl = row["artwork_url"] as? String, source = "library")
                            }
                            if (result == null || loaded == null) Loading() else pages.SaveableStateProvider(route) {
                                PodcastPageScreen(result, loaded, session, showUndo = !historyInList, fromSearch = route.startsWith("podcast:"), open = open, back = back)
                            }
                        } else DetailPage(pages, route) {
                            ScreenFrame(title, showUndo = !historyInList, back = back, selectionData = loaded, selectionSession = session, route = route,
                                feedRefreshSession = session.takeIf { route == "select-subscriptions" }, edit = when {
                                route.startsWith("view:") -> ({ open("view-edit:${route.substringAfter(':')}") })
                                route.startsWith("playlist:") -> ({ open("playlist-settings:${route.substringAfter(':')}") })
                                else -> null
                            }) {
                                when {
                                    route == "add-podcasts" -> AddPodcastsScreen(model, session, open)
                                    route == "new-playlist" && loaded != null -> NewPlaylistScreen(model, loaded, nameFocusHandled) { id -> scope.launch { navigator.navigateBack(BackNavigationBehavior.PopLatest); navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, "playlist:$id") } }
                                    loaded == null -> Loading()
                                    route == "search" -> SearchScreen(loaded, session, open, searchFocus)
                                    else -> Detail(route, loaded, session, nameFocusHandled, open, back, onLoadMore = { episodeLimit += DefaultEpisodePageSize })
                                }
                            }
                        }
                }
            )
        }
    }
}

// Keep the app bar and list in the same saved page. Transient forms already
// own their drafts and must start fresh after completion or dismissal.
@Composable
internal fun DetailPage(pages: androidx.compose.runtime.saveable.SaveableStateHolder, route: String, content: @Composable () -> Unit) {
    when (route) {
        "new-playlist", "add-podcasts", "server" -> key(route) { content() }
        else -> pages.SaveableStateProvider(route, content)
    }
}

// A tabletop keyboard can leave less than one row below the hinge even in a tall window.
@Composable
private fun hideEditorBar(): Boolean {
    val tabletop = androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    return (compactHeight() || tabletop) && keyboardVisible()
}

@Composable
internal fun ScreenFrame(title: String, addFocus: FocusRequester? = null, addLabel: Int = R.string.create_view, showUndo: Boolean = true, back: (() -> Unit)? = null, settings: (() -> Unit)? = null, add: (() -> Unit)? = null, edit: (() -> Unit)? = null, search: (() -> Unit)? = null, selectionData: ScreenData? = null, selectionSession: Session? = null, route: String? = null, feedRefreshSession: Session? = null, content: @Composable () -> Unit) {
    val selection = LocalEpisodeSelection.current
    val selecting = selection != null && selection.ids.isNotEmpty() && selectionData != null && selectionSession != null
    val refreshState = feedRefreshSession?.feedRefresh?.state?.collectAsStateWithLifecycle()?.value
    val refreshing = (refreshState as? FeedRefreshState.Refreshing)?.target
    val refreshAll = feedRefreshSession?.let { session ->
        val model = LocalAppModel.current
        { model.refreshFeeds(session, FeedRefreshTarget.All) }
    }
    // Restoring a compact editor into portrait must not restore its old scroll tint.
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior(
        state = remember(route, compactHeight()) { TopAppBarState(-Float.MAX_VALUE, 0f, 0f) })
    val collapsingTitle = remember(route) { CollapsingTitle() }
    val hasPageActions = edit != null || search != null || add != null || settings != null || refreshAll != null || route == "select-subscriptions" || route?.startsWith("episode:") == true
    val editor = route == "new-playlist" || route?.substringBefore(':') in setOf("new-view", "view-edit")
    val barTitle = if (route?.startsWith("episode:") == true && collapsingTitle.headlineVisible) "" else title
    Scaffold(modifier = Modifier.nestedScroll(scrollBehavior.nestedScrollConnection), topBar = {
        // Observe the IME in the bar only. Replacing the scaffold content during
        // dismissal reruns the draft's initial focus request and opens it again.
        if (editor && hideEditorBar()) Spacer(Modifier.safeTopPadding())
        else if (selection != null && selection.ids.isNotEmpty() && selectionData != null && selectionSession != null) {
            SelectionToolbar(selection)
        }
        else {
            val slots = (if (showUndo) 1 else 0) + listOf(back, refreshAll, edit, search, add, settings).count { it != null } +
                (if (route == "select-subscriptions" || route?.startsWith("episode:") == true) 1 else 0)
            PodListTopAppBar(scrollBehavior = scrollBehavior, separateActions = hasPageActions,
                titleText = barTitle, buttonSlots = slots, titleVisible = barTitle.isNotEmpty(), title = { Text(barTitle, Modifier.semantics { heading() }, maxLines = 2, overflow = TextOverflow.Ellipsis) }, navigationIcon = {
                if (back != null) ActionIcon(R.drawable.ic_back, stringResource(R.string.back), action = back)
            }, actions = {
                // UndoAction reserves its own space when the history is empty.
                if (showUndo) UndoAction()
                if (refreshAll != null) ActionIcon(R.drawable.ic_retry, stringResource(R.string.refresh_all_feeds),
                    enabled = refreshing == null, action = refreshAll)
                if (route == "select-subscriptions" && selection != null) SelectAllAction(selection)
                if (edit != null) ActionIcon(R.drawable.ic_edit,
                    stringResource(if (route?.startsWith("playlist:") == true) R.string.playlist_settings else R.string.m4_edit_view), action = edit)
                if (search != null) ActionIcon(R.drawable.ic_search, stringResource(R.string.m4_search_library), action = search)
                if (add != null) ActionIcon(R.drawable.ic_add, stringResource(addLabel), modifier = if (addFocus == null) Modifier else Modifier.focusRequester(addFocus), action = add)
                if (settings != null) ActionIcon(R.drawable.ic_settings, stringResource(R.string.settings), action = settings)
                if (route?.startsWith("episode:") == true && selectionData != null) ShareEpisodeAction(selectionData)

            })
        }
    }, bottomBar = {
        if (selection != null && selection.ids.isNotEmpty() && selectionData != null && selectionSession != null) {
            if (route == "select-subscriptions") SubscriptionSelectionActionBar(selection, selectionData, selectionSession)
            else SelectionActionBar(selection, selectionData, selectionSession, route)
        }
    }, contentWindowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)) { padding ->
        CompositionLocalProvider(LocalCollapsingTitle provides collapsingTitle) {
            val body = Modifier.fillMaxSize().padding(padding).then(if (editor) Modifier else Modifier.paneContent())
            if (refreshAll == null) Box(body) { content() }
            else {
                val result = (refreshState as? FeedRefreshState.Finished)?.takeIf { it.target == FeedRefreshTarget.All && !it.succeeded }
                Column(body) {
                    if (result != null && !selecting) {
                        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
                            FeedRefreshErrors(result)
                            ContentTextButton(onClick = refreshAll) { Text(stringResource(R.string.retry_refresh)) }
                        }
                    }
                    RefreshableFeedList(
                        isRefreshing = refreshing == FeedRefreshTarget.All,
                        enabled = !selecting && refreshing !is FeedRefreshTarget.Podcast,
                        onRefresh = refreshAll,
                        content = content
                    )
                }
            }
        }
    }

}

@Composable
private fun RefreshableFeedList(isRefreshing: Boolean, enabled: Boolean, onRefresh: () -> Unit, content: @Composable () -> Unit) {
    val state = rememberPullToRefreshState()
    val label = stringResource(R.string.refreshing_feeds)
    Box(Modifier.fillMaxSize().pullToRefresh(isRefreshing = isRefreshing, state = state, enabled = enabled, onRefresh = onRefresh)) {
        content()
        PullToRefreshDefaults.Indicator(state = state, isRefreshing = isRefreshing,
            modifier = Modifier.align(androidx.compose.ui.Alignment.TopCenter).semantics {
                if (isRefreshing) {
                    contentDescription = label
                    liveRegion = LiveRegionMode.Polite
                }
            })
    }
}

/** An Episode belongs to the nearest directory page, unless opened from a different flow. */
internal fun directorySelection(stack: List<String>): String? {
    val page = stack.lastOrNull { !it.startsWith("episode:") } ?: return null
    return when (page.substringBefore(':')) {
        "view-edit" -> "view:" + page.substringAfter(':')
        "playlist-settings" -> "playlist:" + page.substringAfter(':')
        "subscription-settings" -> "subscription:" + page.substringAfter(':')
        else -> page
    }
}

internal fun directoryReady(destination: Destination, hasState: Boolean, hasLibrary: Boolean): Boolean =
    when (destination) {
        Destination.Views -> hasState && hasLibrary
        Destination.Library -> hasLibrary
        Destination.Playlists -> hasState
    }

@Composable
private fun InitialSyncStatus(model: AppModel, status: SyncStatus) {
    val count by model.initialEpisodes.collectAsStateWithLifecycle()
    val failure by model.syncFailureResource.collectAsStateWithLifecycle()
    InitialSyncPanel(status, count, failure, model::fixSync)
}

@Composable
internal fun InitialSyncPanel(status: SyncStatus, count: Int, failure: Int, retry: () -> Unit) {
    Column(Modifier.fillMaxSize().padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        when (status) {
            SyncStatus.Loading -> {
                var slow by remember(count) { mutableStateOf(false) }
                LaunchedEffect(count) {
                    kotlinx.coroutines.delay(8_000)
                    slow = true
                }
                LinearProgressIndicator(Modifier.fillMaxWidth())
                Text(if (count == 0) stringResource(R.string.initial_sync)
                     else pluralStringResource(R.plurals.initial_sync_progress, count, count))
                if (slow) Text(stringResource(R.string.initial_sync_waiting))
            }
            SyncStatus.Ready -> Text(stringResource(R.string.no_synced_data))
            else -> {
                val notice = syncNoticeResource(status, failure) ?: failure
                Text(stringResource(notice))
                ContentTextButton(onClick = retry) { Text(stringResource(syncActionResource(notice, R.string.retry_sync))) }
            }
        }
    }
}

@Composable
private fun Directory(destination: Destination, data: ScreenData, session: Session, route: String?, open: (String) -> Unit, inlineGuide: Boolean) {
    val opml by LocalAppModel.current.opml(session).state.collectAsStateWithLifecycle()
    val subscriptions = data.activeSubscriptions
    val groupedSubscriptions = remember(data, session.deviceId) { data.subscriptionsByDownloadMode(session.deviceId) }
    val hasOpmlProgress = opml.progress != null
    // In tabletop the download-rule group headings already identify the list.
    val tabletop = LocalTabletopDirectory.current
    val showHeader = subscriptions.isNotEmpty() && !tabletop
    val layouts by LocalAppModel.current.directoryLayouts.collectAsStateWithLifecycle()
    val page = when (destination) { Destination.Views -> DirectoryPage.Views; Destination.Playlists -> DirectoryPage.Playlists; Destination.Library -> null }
    val layout = page?.let(layouts::getValue) ?: DirectoryLayout.Default
    val directory = page?.let { directoryItems(it, data, layout.order, route) }.orEmpty()
    val trashCount = rememberAvailableTrash(data.state).size
    BoxWithConstraints(Modifier.fillMaxSize()) {
    val columns = directoryColumns(layout.style, maxWidth, LocalDensity.current.fontScale)
    val directoryRows = remember(directory, columns) { directoryRows(directory, columns) }
    val keys = remember(destination, data, session.deviceId, hasOpmlProgress, inlineGuide, showHeader, directoryRows) {
        buildList {
            when (destination) {
                Destination.Views -> {
                    if (inlineGuide) add("getting-started")
                    if (data.state.views.isEmpty()) add("no-views")
                    for (row in directoryRows) add(row.first().key)
                }
                Destination.Playlists -> {
                    if (data.state.playlists.isEmpty()) add("no-playlists")
                    for (row in directoryRows) add(row.first().key)
                    add("trash")
                }
                Destination.Library -> {
                    if (hasOpmlProgress) add("opml-progress")
                    if (showHeader) add("subscriptions")
                    if (subscriptions.isEmpty()) add("no-subscriptions")
                    for (mode in DownloadMode.entries) {
                        val rows = groupedSubscriptions[mode].orEmpty()
                        if (rows.isNotEmpty()) add("rule:$mode")
                        for (sub in rows) add("subscription:${sub["id"]}")
                    }
                    if (subscriptions.isNotEmpty()) add("select-subscriptions")
                }
            }
            if (inlineGuide && destination != Destination.Library) add("preview")
            add("end")
        }
    }
    LazyColumn(state = rememberBrowsingListState(keys = keys), modifier = Modifier.fillMaxSize()) {
        when (destination) {
            Destination.Views -> {
                if (inlineGuide) item(key = "getting-started", contentType = "getting-started") { GettingStarted(data, session, open) }
                if (data.state.views.isEmpty()) item(key = "no-views", contentType = "empty") { EmptyState(R.string.no_views, R.string.m4_new_view) { open("new-view") } }
                directoryRows(directoryRows, layout.style, columns, route, open)
            }
            Destination.Playlists -> {
                if (data.state.playlists.isEmpty()) item(key = "no-playlists", contentType = "empty") { EmptyState(R.string.no_playlists, R.string.new_playlist) { open("new-playlist") } }
                directoryRows(directoryRows, layout.style, columns, route, open)
                item(key = "trash", contentType = "trash") { NameRow(stringResource(R.string.trash), pluralStringResource(R.plurals.playlist_count, trashCount, trashCount), selected = route == "trash") { open("trash") } }
            }
            Destination.Library -> {
                opml.progress?.let { progress -> item(key = "opml-progress", contentType = "opml") {
                    ValueRow(stringResource(if (opml.busy) R.string.opml_library_progress else R.string.opml_library_finished, progress.processed, progress.total), stringResource(R.string.opml_lifecycle)) { open(SettingsPage.Playlists.route) }
                } }
                if (showHeader) item(key = "subscriptions", contentType = "header") {
                    Text(stringResource(R.string.subscriptions), Modifier.padding(start = 16.dp, end = 16.dp, top = 20.dp, bottom = 8.dp).semantics { heading() },
                        style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
                    Text(stringResource(R.string.library_grouped_by_rule), Modifier.padding(horizontal = 16.dp),
                        style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                if (subscriptions.isEmpty()) item(key = "no-subscriptions", contentType = "empty") {
                    EmptyState(R.string.empty_library, R.string.add_podcasts) { open("add-podcasts") }
                }
                for ((mode, title) in DownloadModeTitles) {
                    val group = groupedSubscriptions[mode].orEmpty()
                    if (group.isNotEmpty()) item(key = "rule:$mode", contentType = "rule-header") {
                        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = if (tabletop) 4.dp else 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(stringResource(title), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.onSurface)
                        }
                    }
                    items(group, key = { "subscription:${it["id"]}" }, contentType = { "subscription" }) { subscription ->
                        val subId = subscription["id"] as String
                        val count = (subscription["episode_count"] as Number).toInt()
                        NameRow(subscription["title"] as String, pluralStringResource(R.plurals.episode_count, count, count),
                            artwork = subscription["artwork_url"] as? String, session = session, subscriptionId = subId, selected = route == "subscription:$subId") { open("subscription:$subId") }
                        SubscriptionRefreshStatus(subscription, session)
                    }
                }
                if (subscriptions.isNotEmpty()) item(key = "select-subscriptions", contentType = "action") {
                    SubscriptionSelectionRow(tabletop, route == "select-subscriptions") { open("select-subscriptions") }
                }
            }
        }
        if (inlineGuide && destination != Destination.Library) item(key = "preview", contentType = "preview") {
            CompactDirectoryPreview(destination, data, session, open)
        }
        item(key = "end", contentType = "spacer") { Spacer(Modifier.height(16.dp)) }
    }
    }
}

private val DownloadModeTitles = listOf(
    DownloadMode.Never to R.string.stream,
    DownloadMode.OnEntry to R.string.on_entry,
    DownloadMode.AllNew to R.string.all_new,
)

@Composable
private fun Detail(route: String?, data: ScreenData, session: Session, nameFocusHandled: MutableState<Boolean>, open: (String) -> Unit, back: () -> Unit, onLoadMore: (() -> Unit)? = null) {
    val id = route?.substringAfter(':')
    val model = LocalAppModel.current
    when {
        route == "trash" -> TrashScreen(data) { model.requestReveal(Reveal("playlists-root")) }
        route == "select-subscriptions" -> SelectSubscriptionsScreen(data, session) { open("add-podcasts") }
        route?.startsWith("view-edit:") == true || route?.startsWith("new-view:") == true -> {
            val view = id?.let { data.viewsById[it] } ?: if (route.startsWith("new-view:")) View(id!!, stringResource(R.string.m4_new_view), ViewFilter(), ViewSort.PublishedDesc, null) else null
            if (view == null) EmptyState(R.string.missing_view) else key(LocalFormDrafts.current.restoreRevision) { ViewEditor(view, data, session, nameFocusHandled, done = back, deleted = { open("directory") }) }
        }
        route?.startsWith("playlist-settings:") == true -> {
            val playlist = id?.let { data.playlistsById[it] }
            if (playlist == null) EmptyState(R.string.missing_playlist) else PlaylistSettingsScreen(playlist, data) { open("directory") }
        }
        route?.startsWith("subscription-settings:") == true -> {
            val subscription = id?.let { data.subscriptionsById[it] }
            if (subscription == null) EmptyState(R.string.missing_subscription) else SubscriptionSettingsScreen(subscription, data, session)
        }
        route?.startsWith("view:") == true -> {
            val view = id?.let { data.viewsById[it] }
            if (view == null) EmptyState(R.string.missing_view, R.string.views) { open("directory") }
            else if (data.episodes.isEmpty() && data.activeSubscriptions.isEmpty()) EmptyState(R.string.no_subscriptions, R.string.add_podcasts) { open("add-podcasts") }
            else if (data.episodes.isEmpty()) EmptyState(R.string.no_matches, R.string.edit_conditions) { open("view-edit:$id") }
            else EpisodeList(
                data.episodes,
                data,
                session,
                open,
                empty = R.string.no_matches,
                hasMore = data.episodes.size < data.totalEpisodeCount,
                onLoadMore = onLoadMore,
                partial = data.partial,
                summary = {
                    Text(episodeCountLabel(data.totalEpisodeCount, data.partial), style = MaterialTheme.typography.titleSmall)
                    Text(viewDescription(view, data, compact = false), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            )
        }
        route?.startsWith("playlist:") == true -> {
            val playlist = id?.let { data.playlistsById[it] }
            if (playlist == null) EmptyState(R.string.missing_playlist)
            else PlaylistPage(playlist, data, session, open)
        }

        route?.startsWith("episode:") == true -> EpisodeDetail(data, session)
    }
}

internal val ListHeaderGap = 8.dp

/** A list that is still being read has no count to show yet. */
@Composable
internal fun episodeCountLabel(count: Int, partial: Boolean) =
    if (partial) stringResource(R.string.podcast_loading) else pluralStringResource(R.plurals.episode_count, count, count)

@Composable
internal fun EpisodeList(
    rows: List<Row>,
    data: ScreenData,
    session: Session,
    open: (String) -> Unit,
    empty: Int,
    hasMore: Boolean = false,
    onLoadMore: (() -> Unit)? = null,
    /** [rows] are the first of a list that is still being read. */
    partial: Boolean = false,
    summary: (@Composable () -> Unit)? = null,
) {
    val selection = LocalEpisodeSelection.current
    val swipeSettings by LocalAppModel.current.episodeSwipes.collectAsStateWithLifecycle()
    val rowIds = remember(rows) { rows.map { it["id"] as String } }
    val rowIdSet = remember(rowIds) { rowIds.toHashSet() }
    val hasSummary = summary != null
    val listKeys = remember(rowIds, hasSummary) { if (hasSummary) listOf("summary") + rowIds else rowIds }
    SideEffect {
        if (selection != null) {
            if (selection.order != rowIds) selection.order = rowIds
            // A selected Episode can still come with the rest.
            val pruned = if (partial) selection.ids else selection.ids.intersect(rowIdSet)
            if (pruned != selection.ids) selection.ids = pruned
        }
    }
    val list = rememberBrowsingListState(keys = listKeys, partial = partial)
    val loadMoreCallback by rememberUpdatedState(onLoadMore)
    if (hasMore && !partial && onLoadMore != null) {
        val shouldLoadMore by remember(list, rows.size) {
            derivedStateOf {
                val lastVisible = list.layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: 0
                rows.isNotEmpty() && lastVisible >= rows.size - 20
            }
        }
        LaunchedEffect(shouldLoadMore, rows.size) {
            if (shouldLoadMore) loadMoreCallback?.invoke()
        }
    }
    EpisodeResults(list, listKeys, Modifier.fillMaxSize().listSelectionKeys(selection)) {
        if (summary != null) item(key = "summary", contentType = "summary") { Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 16.dp, bottom = ListHeaderGap), verticalArrangement = Arrangement.spacedBy(8.dp)) { summary() } }
        if (rows.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(empty) }
        items(rows, key = { it["id"] as String }, contentType = { "episode" }) { row ->
            val episodeId = row["id"] as String
            val onClick = remember(open, episodeId) { { open("episode:$episodeId") } }
            EpisodeRow(row, data, session, swipeSettings = swipeSettings, onClick = onClick)
        }
    }
}

@Composable
internal fun EpisodeRow(
    row: Row,
    data: ScreenData,
    session: Session,
    modifier: Modifier = Modifier,
    position: Double? = null,
    entryPlaylist: String? = null,
    entryLabel: String? = null,
    showActions: Boolean = true,
    showArtwork: Boolean = true,
    showPodcast: Boolean = true,
    detail: Boolean = false,
    actionsEnabled: Boolean = true,
    actionBusy: Boolean = false,
    reserveBusySlot: Boolean = false,
    addAction: (() -> Unit)? = null,
    playAction: (() -> Unit)? = null,
    actionError: @Composable () -> Unit = {},
    pauseEntry: (() -> Unit)? = null,
    entryIndex: Int = -1,
    entryPlaylistObj: Playlist? = null,
    previewEntry: Boolean = false,
    swipeSettings: EpisodeSwipeSettings? = null,
    resolveSwipeEpisode: ((Row, (episode: String, requiredResolution: Boolean) -> Unit) -> Unit)? = null,
    onClick: (() -> Unit)? = null
) {
    val model = LocalAppModel.current
    val add = LocalAddEpisode.current
    val started = LocalPlaybackStarted.current
    val selection = LocalEpisodeSelection.current.takeIf { onClick != null }
    val id = row["id"] as String
    val selecting by remember(selection) { derivedStateOf { selection != null && selection.ids.isNotEmpty() } }
    val isSelected by remember(selection, id) { derivedStateOf { selection != null && id in selection.ids } }
    val progress = position ?: data.episodePositions[id] ?: 0.0
    val duration = LocalMediaDuration.current?.forEpisode(id)
        ?: (row["duration"] as? Number)?.toDouble()
    val fontScale = LocalDensity.current.fontScale
    val stacked = fontScale >= 1.5f && entryPlaylist == null
    val denseRow = entryPlaylist != null || stacked || compactHeight() || LocalShortTabletop.current
    val resolvedPlaylist = if (previewEntry) null else entryPlaylistObj ?: entryPlaylist?.let { pid -> data.playlistsById[pid] }
    fun addEpisode() { if (addAction != null) addAction() else add(id) }
    val playable = !row.isWaitingForImport
    fun playEpisode() {
        if (!playable) return
        if (playAction != null) playAction() else {
            if (entryPlaylist == null) model.playNow(id) else model.playRow(entryPlaylist, id)
            started()
        }
    }
    val playlistPlay by model.playlistPlay.collectAsStateWithLifecycle()
    val playLabel = if (entryPlaylist == null) R.string.play_now else entryPlayLabel(playlistPlay)
    val transportLabel = if (previewEntry) {
        stringResource(if (pauseEntry != null) R.string.preview_pause else R.string.preview_play, row["title"] as String)
    } else stringResource(when {
        pauseEntry != null -> R.string.pause_episode
        else -> playLabel
    })
    val transport = pauseEntry ?: ::playEpisode
    val actions: @Composable () -> Unit = {
        if (entryPlaylist == null) ActionIcon(R.drawable.ic_playlist_add, stringResource(R.string.add_to_playlist), enabled = actionsEnabled, action = ::addEpisode)
        ActionIcon(if (pauseEntry != null) R.drawable.ic_pause else R.drawable.ic_play, transportLabel, enabled = actionsEnabled && playable, action = transport)
    }
    val downloads = model.downloads(session)
    val downloadsState = downloads.status.collectAsStateWithLifecycle()
    val showsDownload = swipeSettings?.right == EpisodeSwipeAction.Download || swipeSettings?.left == EpisodeSwipeAction.Download
    val downloadPhase by remember(downloadsState, id, showsDownload) {
        derivedStateOf { downloadsState.value[id]?.phase?.takeIf { showsDownload || it == DownloadPhase.Stored } }
    }
    val played = row["played_at"] != null
    val starred = (row["starred"] as? Number)?.toInt() == 1
    val hasAudio = (row["has_audio"] as? Number)?.let { it.toInt() != 0 } ?: !(row["audio_url"] as? String).isNullOrBlank()
    val swipesEnabled = showActions && actionsEnabled && !actionBusy && onClick != null
    fun display(action: EpisodeSwipeAction?): EpisodeActionDisplay? =
        action?.takeIf { it.availableForRow(swipesEnabled, selecting, hasAudio) }
            ?.display(playLabel, starred, played, downloadPhase)
    fun runSwipe(direction: EpisodeSwipeDirection) {
        val action = swipeSettings?.get(direction) ?: return
        if (!action.availableForRow(swipesEnabled, selection?.ids?.isNotEmpty() == true, hasAudio)) return
        fun withEpisode(run: (String, Boolean) -> Unit) {
            if (resolveSwipeEpisode == null) run(id, false) else resolveSwipeEpisode(row, run)
        }
        when (action) {
            EpisodeSwipeAction.Play -> playEpisode()
            EpisodeSwipeAction.AddToPlaylist -> addEpisode()
            EpisodeSwipeAction.Star -> withEpisode { episode, _ -> model.edit(Change.SetStar(episode, !starred)) }
            EpisodeSwipeAction.MarkPlayed -> withEpisode { episode, _ ->
                model.edit(if (played) Change.MarkUnplayed(episode) else Change.MarkPlayed(episode, PlayedSource.User))
            }
            EpisodeSwipeAction.Download -> withEpisode { episode, requiredResolution ->
                val phase = downloads.status.value[episode]?.phase
                // An unresolved row offered Download. It never offered cancellation or removal.
                if (!requiredResolution || phase == null || phase == DownloadPhase.Failed) {
                    performDownloadAction(downloads, episode, phase)
                }
            }
            EpisodeSwipeAction.None -> Unit
        }
    }
    val playState = when {
        played -> stringResource(R.string.played)
        progress > 0 -> stringResource(R.string.episode_in_progress, if (duration != null) "${duration(progress)} / ${duration(duration)}" else duration(progress))
        else -> null
    }
    val starredLabel = if (starred) stringResource(R.string.starred) else null
    val downloadedLabel = if (downloadPhase == DownloadPhase.Stored) stringResource(R.string.download_stored) else null
    val progressStateLabel = stringResource(R.string.in_progress_condition)
    val unplayedLabel = if (playState == null) stringResource(R.string.unplayed) else null
    val accessibleState = remember(playState, unplayedLabel, starredLabel, downloadedLabel) {
        buildString {
            append(playState ?: unplayedLabel.orEmpty())
            if (starredLabel != null) { append(" · "); append(starredLabel) }
            if (downloadedLabel != null) { append(" · "); append(downloadedLabel) }
        }
    }
    val publishedMillis = (row["published"] as Number).toLong()
    val published = shortDate(publishedMillis)
    val entryPodcast = (row["podcast"] as? String).takeIf { showPodcast && entryPlaylist != null }
    val podcastName = (row["podcast"] as? String).takeIf { showPodcast && entryPlaylist == null }
    // The current Entry has a position even before the first tick. Keep the same
    // time format and track at zero so playback cannot move the adjacent controls.
    val currentTimeline = entryLabel != null && duration != null && duration > 0
    val lengthText = when {
        currentTimeline -> "${duration(progress)} / ${duration(duration)}"
        progress > 0 && !played -> null // In progress already includes elapsed and total.
        else -> duration?.let { lengthLabel(it) }
    }
    val visibleState = if (currentTimeline && !played) null else playState
    val subtitleLine = remember(podcastName, published, lengthText, visibleState, progressStateLabel, starredLabel, downloadedLabel) {
        val nbspProgress = progressStateLabel.replace(' ', '\u00a0')
        buildString {
            fun addPart(part: String?) {
                if (part == null) return
                if (isNotEmpty()) append(" · ")
                append(part)
            }
            addPart(podcastName)
            addPart(published)
            addPart(lengthText?.replace(" / ", "\u00a0/\u00a0"))
            addPart(visibleState?.replace(progressStateLabel, nbspProgress)?.replace(" / ", "\u00a0/\u00a0"))
            addPart(starredLabel?.replace(progressStateLabel, nbspProgress))
            addPart(downloadedLabel?.replace(progressStateLabel, nbspProgress))
        }
    }
    var menuOffset by remember(id) { mutableStateOf<DpOffset?>(null) }
    // Observe the initial pass so the row and its trailing buttons cannot also
    // handle a secondary click. Leave touch, primary clicks and swipes untouched.
    val contextMenu = if (selecting || onClick == null) Modifier else Modifier.pointerInput(id) {
        awaitEachGesture {
            val down = awaitPointerEvent(PointerEventPass.Initial)
            if (down.type == PointerEventType.Press && down.buttons.isSecondaryPressed) {
                val point = down.changes.first().position
                down.changes.forEach { it.consume() }
                do {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    event.changes.forEach { it.consume() }
                } while (event.changes.any { it.pressed })
                menuOffset = DpOffset(point.x.toDp(), point.y.toDp())
            }
        }
    }
    Column(contextMenu.background(if (selecting && isSelected) MaterialTheme.colorScheme.secondaryContainer else androidx.compose.ui.graphics.Color.Transparent)) {
        menuOffset?.let { offset ->
            Box {
                PodListDropdownMenu(expanded = true, onDismissRequest = { menuOffset = null }, offset = offset) {
                    DropdownMenuItem(text = { Text(transportLabel) },
                        enabled = actionsEnabled, onClick = { menuOffset = null; transport() })
                    if (entryPlaylist != null && playlistPlay != PlaylistPlay.Keep && pauseEntry == null) {
                        DropdownMenuItem(text = { Text(stringResource(R.string.play_from_here)) }, enabled = actionsEnabled && playable,
                            onClick = { menuOffset = null; model.playEntry(entryPlaylist, id); started() })
                    }
                    DropdownMenuItem(text = { Text(stringResource(R.string.add_to_playlist)) },
                        enabled = actionsEnabled, onClick = { menuOffset = null; addEpisode() })
                    if (selection != null) DropdownMenuItem(text = { Text(stringResource(R.string.select_episode)) },
                        onClick = { menuOffset = null; selection.toggle(id) })
                }
            }
        }
        val content: @Composable (Modifier) -> Unit = { swipeSemantics ->
            val interaction = when {
                selecting -> Modifier.toggleable(isSelected, role = Role.Checkbox) { selection?.toggle(id) }.semantics(mergeDescendants = true) {}
                onClick != null && selection != null -> Modifier.combinedClickable(onClick = onClick, onLongClickLabel = stringResource(R.string.select_episode), onLongClick = { selection.toggle(id) })
                onClick != null -> Modifier.clickable(onClick = onClick)
                else -> Modifier
            }
            Row(modifier.fillMaxWidth().keyboardOutline().then(swipeSemantics).semantics { stateDescription = accessibleState }.then(interaction)
                .padding(horizontal = 16.dp, vertical = when { stacked && !detail -> 4.dp; denseRow -> 8.dp; else -> 14.dp }),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                // Anchor controls independently of wrapped titles and metadata.
                verticalAlignment = if (entryPlaylist != null && !selecting) androidx.compose.ui.Alignment.Top
                    else androidx.compose.ui.Alignment.CenterVertically) {
                if (selecting) Checkbox(isSelected, null)
                else if (resolvedPlaylist != null) EntryDragHandle(resolvedPlaylist, id, entryIndex = entryIndex)
                else if (showArtwork) ArtworkImage(session, row["artwork_url"] as? String ?: row["podcast_artwork_url"] as? String, placeholderTitle = row["podcast"] as? String, subscriptionId = row["subscription_id"] as? String)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (entryPodcast != null || entryLabel != null) {
                        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            entryLabel?.let { Text(it, color = MaterialTheme.colorScheme.primary, style = MaterialTheme.typography.labelLarge) }
                            entryPodcast?.let { Text(it, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.labelLarge) }
                        }
                    }
                    Text(row["title"] as String, modifier = if (detail) Modifier.headlineVisibility(LocalCollapsingTitle.current) else Modifier, style = if (detail) MaterialTheme.typography.headlineSmall else MaterialTheme.typography.titleMedium, maxLines = if (detail || (entryPlaylist != null && fontScale >= 1.5f)) Int.MAX_VALUE else 3, overflow = TextOverflow.Ellipsis)
                    Text(subtitleLine, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if ((progress > 0 || currentTimeline) && duration != null && duration > 0) {
                        PlaybackProgressLine(progress, duration,
                            Modifier.fillMaxWidth().height(4.dp), selected = isSelected)
                    } else if (entryPlaylist != null) {
                        // Keep the following Play target still when the first tick arrives.
                        Spacer(Modifier.height(4.dp))
                    }
                    if (reserveBusySlot) LoadingLine(actionBusy, R.string.podcast_bringing_episode)
                }
                if (showActions && !selecting && !stacked) {
                    Row { actions() }
                }
            }
            if (showActions && !selecting && stacked) Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp), horizontalArrangement = Arrangement.End) { actions() }
        }
        if (resolvedPlaylist != null && swipesEnabled && !selecting) {
            EntrySwipeSurface(id, ::addEpisode, { model.removeEntry(resolvedPlaylist.id, id) }, content)
        } else if (swipeSettings == null) content(Modifier)
        else EpisodeSwipeSurface(id, display(swipeSettings.right), display(swipeSettings.left), ::runSwipe, content)

        actionError()
        if (!detail) ContentDivider()
    }
}

@Composable
internal fun ShareEpisodeAction(data: ScreenData) {
    val row = data.episodes.firstOrNull() ?: return
    val context = LocalContext.current
    val link = ShareLinks.episode(row["website_url"] as? String, row["podcast_website_url"] as? String,
        row["feed_url"] as? String, row["audio_url"] as? String) ?: return
    ActionIcon(R.drawable.ic_share, stringResource(R.string.share_episode)) {
        shareText(context, row["title"] as String, link, includeTitle = true)
    }
}

@Composable
internal fun EpisodeDetail(data: ScreenData, session: Session,
    returnToPodcast: (() -> Unit)? = null, resolve: ((Row, (String) -> Unit) -> Unit)? = null, actionsEnabled: Boolean = true,
    actionBusy: Boolean = false, actionError: @Composable () -> Unit = {}) {
    val row = data.episodes.firstOrNull()
    if (row == null) { EmptyState(R.string.metadata_pending); return }
    val model = LocalAppModel.current
    val add = LocalAddEpisode.current
    val started = LocalPlaybackStarted.current
    val id = row["id"] as String
    fun act(action: (String) -> Unit) { if (resolve != null) resolve(row, action) else action(id) }
    val entries = data.playlistEntriesByEpisodeId[id].orEmpty()
    val active = entries.firstOrNull { it.first.id == data.state.activePlaylistId }
    val resume = active?.second?.position?.let { it > 0.0 } == true
    val chapterJson = row["chapters"] as? String
    val description = row["description"] as? String ?: ""
    val length = (row["duration"] as? Number)?.toDouble()
    val chapters = remember(chapterJson, description, length) {
        chapterJson?.let { ProtocolJson.decodeFromString<List<Chapter>>(it) }.orEmpty()
            .ifEmpty { noteChapters(description, length) }
    }
    fun jump(seconds: Double) {
        if (!actionsEnabled) return
        act { episode ->
            if (model.playback.value?.metadata?.episodeId == episode) model.seek(seconds, episode)
            else model.playNow(episode, seconds)
            started()
        }
    }
    val notes = timedNotes(showNotes(description), length, ::jump)
    val subscription = (row["subscription_id"] as? String)?.takeIf { it in data.subscriptionsById }
    val openPodcast = returnToPodcast ?: subscription?.let { { model.requestReveal(Reveal("subscription:$it")) } }
    val collapsingTitle = LocalCollapsingTitle.current
    LazyColumn(state = rememberBrowsingListState(), modifier = Modifier.fillMaxSize().titleViewport(collapsingTitle)) {
        item {
            Column(Modifier.fillMaxWidth().padding(16.dp), horizontalAlignment = androidx.compose.ui.Alignment.Start) {
                val label = stringResource(R.string.open_episode_podcast, row["podcast"] as? String ?: "")
                Box(if (openPodcast == null) Modifier else Modifier.keyboardOutline()
                    .clickable(role = Role.Button, onClick = openPodcast).semantics { contentDescription = label }) {
                    ArtworkImage(session, row["artwork_url"] as? String ?: row["podcast_artwork_url"] as? String,
                        112.dp, direct = resolve != null, placeholderTitle = row["podcast"] as? String, subscriptionId = subscription)
                }
            }
            EpisodeRow(row, data, session, showActions = false, showArtwork = false, detail = true, actionBusy = actionBusy, reserveBusySlot = resolve != null)
            Column(Modifier.fillMaxWidth().padding(bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                PodListButton(onClick = {
                    act { episode ->
                        // Continuing an existing Entry must preserve its place in the queue.
                        if (resume && active.first.cursor != episode) model.playEntry(active.first.id, episode)
                        else model.playNow(episode)
                        started()
                    }
                }, enabled = actionsEnabled, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = 16.dp)) {
                    Icon(painterResource(R.drawable.ic_play), null)
                    Spacer(Modifier.width(8.dp))
                    Text(stringResource(if (resume) R.string.resume else R.string.play_now))
                }
                ActionGrid {
                    LabelledAction(R.drawable.ic_playlist_add, stringResource(R.string.add), accessibilityLabel = stringResource(R.string.add_to_playlist), enabled = actionsEnabled) { act(add) }
                    val played = data.state.episodeStates[id]?.played != null
                    LabelledAction(if (played) R.drawable.ic_unplayed else R.drawable.ic_played, stringResource(if (played) R.string.mark_unplayed else R.string.mark_played), enabled = actionsEnabled) {
                        act { model.edit(if (played) Change.MarkUnplayed(it) else Change.MarkPlayed(it, PlayedSource.User)) }
                    }
                    val starred = data.state.episodeStates[id]?.starred == true
                    LabelledAction(if (starred) R.drawable.ic_star else R.drawable.ic_star_outline, stringResource(if (starred) R.string.unstar else R.string.star), enabled = actionsEnabled) {
                        act { model.edit(Change.SetStar(it, !starred)) }
                    }
                    if (resolve == null) DownloadAction(id, session)
                    else LabelledAction(R.drawable.ic_download, stringResource(R.string.download), enabled = actionsEnabled) {
                        act { performDownloadAction(model.downloads(session), it, null) }
                    }
                }
                if (resolve == null) DownloadStatus(id, session, Modifier.padding(horizontal = 16.dp))
                actionError()

            }

        }
        if (notes.isNotBlank()) {
            item(key = "notes-header", contentType = "section") { Section(stringResource(R.string.show_notes)) }
            item(key = "notes-body", contentType = "notes") { SelectionContainer { Text(notes, Modifier.padding(16.dp), style = MaterialTheme.typography.bodyLarge) } }
        }
        item(key = "playlists-header", contentType = "section") { Section(stringResource(R.string.in_playlists)) }
        if (entries.isEmpty()) item(key = "no-playlists", contentType = "hint") { Hint(stringResource(R.string.not_in_playlist)) }
        items(entries, key = { it.first.id }, contentType = { "playlist-entry" }) { (playlist, entry) ->
            ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), content = { Text(playlist.name, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis) }, supportingContent = { Text(stringResource(R.string.playlist_position, duration(entry.position))) }, trailingContent = {
                if (playlist.id == data.state.activePlaylistId) {
                    Text(stringResource(R.string.active), style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                } else {
                    ContentTextButton(onClick = { model.playEntry(playlist.id, id); started() }) {
                        Text(stringResource(if (entry.position > 0) R.string.resume else R.string.play))
                    }
                }
            })
        }
        if (chapters.isNotEmpty()) item(key = "chapters-header", contentType = "section") { Section(stringResource(R.string.chapters)) }
        // Publishers may give multiple chapters the same start time.
        itemsIndexed(chapters, key = { index, chapter -> "chapter:$index:${chapter.start}" },
            contentType = { _, _ -> "chapter" }) { _, chapter ->
            ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), content = { Text(chapter.title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis) }, supportingContent = { Text(duration(chapter.start)) }, leadingContent = { ArtworkImage(session, chapter.artwork?.url ?: row["artwork_url"] as? String ?: row["podcast_artwork_url"] as? String, placeholderTitle = row["podcast"] as? String, subscriptionId = row["subscription_id"] as? String) }, trailingContent = {
                ContentTextButton(onClick = { jump(chapter.start) }) { Text(stringResource(R.string.play)) }
            })
        }

    }
}

@Composable
internal fun SubscriptionSelectionRow(tabletop: Boolean, selected: Boolean, open: () -> Unit) {
    val help = stringResource(R.string.m4_select_subscriptions_help)
    // Keep the action above the horizontal hinge. The selection page also shows the full hint.
    NameRow(stringResource(R.string.m4_select_subscriptions), if (tabletop) "" else help,
        icon = R.drawable.ic_checklist, selected = selected, actionLabel = help.takeIf { tabletop }, onClick = open)
}

@Composable
internal fun NameRow(title: String, subtitle: String, artwork: String? = null, session: Session? = null, subscriptionId: String? = null, icon: Int? = null, selected: Boolean = false, actionLabel: String? = null, trailing: (@Composable () -> Unit)? = null, onClick: (() -> Unit)?) {
    val background = if (selected) MaterialTheme.colorScheme.secondaryContainer else androidx.compose.ui.graphics.Color.Transparent
    ListItem(colors = ListItemDefaults.colors(containerColor = background),
        modifier = Modifier.keyboardOutline().selectionMark(selected).clickable(enabled = onClick != null, onClickLabel = actionLabel) { onClick?.invoke() }.semantics { this.selected = selected }, content = { Text(title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = TextOverflow.Ellipsis) }, supportingContent = subtitle.takeIf { it.isNotBlank() }?.let { { Text(it) } },
        trailingContent = trailing,
        leadingContent = if (session != null) { { ArtworkImage(session, artwork, placeholderTitle = title, subscriptionId = subscriptionId) } } else icon?.let { { Box(Modifier.size(40.dp), contentAlignment = androidx.compose.ui.Alignment.Center) { Icon(painterResource(it), null) } } })
    ContentDivider()
}

@Composable internal fun Hint(text: String) { Text(text, Modifier.padding(horizontal = 16.dp, vertical = 12.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
@Composable internal fun Section(text: String, inset: androidx.compose.ui.unit.Dp = 16.dp) { Text(text, Modifier.padding(start = inset, end = inset, top = 20.dp, bottom = 8.dp).semantics { heading() }, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.titleSmall.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold)) }
@Composable
internal fun EmptyState(resource: Int, actionLabel: Int? = null, actionEnabled: Boolean = true, message: String = stringResource(resource), onAction: (() -> Unit)? = null) {
    Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Text(message, style = MaterialTheme.typography.bodyLarge)
        if (actionLabel != null && onAction != null) PodListFilledTonalButton(onClick = onAction, enabled = actionEnabled, modifier = Modifier.heightIn(min = 48.dp)) {
            Text(stringResource(actionLabel))
        }
    }
}
@Composable internal fun Loading() { Column(Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) { CircularProgressIndicator(Modifier.progressLabel(R.string.loading)); Text(stringResource(R.string.loading)) } }

private val localizedDateFormatters = java.util.concurrent.ConcurrentHashMap<Pair<java.util.Locale, ZoneId>, DateTimeFormatter>()
private val shortDateFormatters = java.util.concurrent.ConcurrentHashMap<Pair<java.util.Locale, String>, DateTimeFormatter>()

private data class DateCacheKey(val locale: java.util.Locale, val zone: ZoneId, val localEpochDay: Long)
private data class ShortDateCacheKey(val locale: java.util.Locale, val zone: ZoneId, val currentYear: Int, val localEpochDay: Long)

private val dateCache = android.util.LruCache<DateCacheKey, String>(1024)
private val shortDateCache = android.util.LruCache<ShortDateCacheKey, String>(1024)

@Volatile private var cachedYearMinute = -1L
@Volatile private var cachedYearZone: ZoneId? = null
@Volatile private var cachedYearValue = 0

internal fun currentYearFor(zone: ZoneId): Int {
    val minute = System.currentTimeMillis() / 60_000L
    if (minute == cachedYearMinute && zone == cachedYearZone) return cachedYearValue
    val year = java.time.Year.now(zone).value
    cachedYearZone = zone
    cachedYearValue = year
    cachedYearMinute = minute
    return year
}

private val zoneOffsetCache = android.util.LruCache<Pair<ZoneId, Long>, Int>(1024)

private fun localEpochDay(millis: Long, zone: ZoneId): Long {
    val epochSeconds = Math.floorDiv(millis, 1000L)
    val halfHour = Math.floorDiv(epochSeconds, 1800L)
    val offsetSeconds = zoneOffsetCache.get(zone to halfHour) ?: zone.rules
        .getOffset(Instant.ofEpochSecond(epochSeconds)).totalSeconds
        .also { zoneOffsetCache.put(zone to halfHour, it) }
    return Math.floorDiv(epochSeconds + offsetSeconds, 86_400L)
}

internal fun date(millis: Long): String {
    val locale = java.util.Locale.getDefault()
    val zone = ZoneId.systemDefault()
    val day = localEpochDay(millis, zone)
    val cacheKey = DateCacheKey(locale, zone, day)
    dateCache.get(cacheKey)?.let { return it }
    val formatter = localizedDateFormatters.computeIfAbsent(locale to zone) { (loc, z) ->
        DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(loc).withZone(z)
    }
    return formatter.format(Instant.ofEpochMilli(millis)).also { dateCache.put(cacheKey, it) }
}
@Composable internal fun lengthLabel(seconds: Double): String {
    if (seconds > 0 && seconds < 60) {
        val wholeSeconds = seconds.toInt().coerceAtLeast(1)
        return pluralStringResource(R.plurals.m4_seconds, wholeSeconds, wholeSeconds)
    }
    val minutes = ((seconds + 30) / 60).toLong()
    return if (minutes >= 60) stringResource(R.string.length_hours, minutes / 60, minutes % 60) else stringResource(R.string.length_minutes, minutes)
}

internal fun shortDate(millis: Long): String {
    val zone = ZoneId.systemDefault()
    return shortDate(millis, currentYearFor(zone))
}

internal fun shortDate(millis: Long, currentYear: Int): String {
    val zone = ZoneId.systemDefault()
    val locale = java.util.Locale.getDefault()
    val day = localEpochDay(millis, zone)
    val cacheKey = ShortDateCacheKey(locale, zone, currentYear, day)
    shortDateCache.get(cacheKey)?.let { return it }
    val at = Instant.ofEpochMilli(millis).atZone(zone)
    val skeleton = if (at.year == currentYear) "MMMd" else "yMMMd"
    val formatter = shortDateFormatters.computeIfAbsent(locale to skeleton) { (loc, skel) ->
        val pattern = android.text.format.DateFormat.getBestDateTimePattern(loc, skel)
        DateTimeFormatter.ofPattern(pattern, loc)
    }
    return formatter.format(at).replace(' ', '\u00a0').also { shortDateCache.put(cacheKey, it) }
}

private val asciiDigitsByLocale = java.util.concurrent.ConcurrentHashMap<java.util.Locale, Boolean>()
@Volatile private var lastDurationLocale: java.util.Locale? = null
@Volatile private var lastDurationAscii = true

internal fun duration(seconds: Double): String {
    val s = seconds.toLong()
    val locale = java.util.Locale.getDefault()
    val ascii = if (locale === lastDurationLocale) {
        lastDurationAscii
    } else {
        asciiDigitsByLocale.computeIfAbsent(locale) {
            java.text.DecimalFormatSymbols.getInstance(it).zeroDigit == '0'
        }.also {
            lastDurationLocale = locale
            lastDurationAscii = it
        }
    }
    if (!ascii || s < 0L) {
        return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
    }
    val hours = s / 3600L
    val mins = (s / 60L) % 60L
    val secs = s % 60L
    val sb = StringBuilder(8)
    if (hours > 0L) {
        sb.append(hours).append(':')
        if (mins < 10L) sb.append('0')
        sb.append(mins).append(':')
    } else {
        sb.append(mins).append(':')
    }
    if (secs < 10L) sb.append('0')
    sb.append(secs)
    return sb.toString()
}

@Composable internal fun sortLabel(sort: ViewSort): String = stringResource(when (sort) {
    ViewSort.PublishedDesc -> R.string.newest_first; ViewSort.PublishedAsc -> R.string.oldest_first
    ViewSort.DurationAsc -> R.string.shortest_first; ViewSort.DurationDesc -> R.string.longest_first
})

@Composable
internal fun viewDescription(view: View, data: ScreenData, compact: Boolean = true): String {
    val conditions = mutableListOf<String>()
    when (val published = view.filter.published) {
        is PublishedFilter.LastDays -> conditions += pluralStringResource(R.plurals.published_days, published.days.toInt(), published.days)
        is PublishedFilter.Between -> conditions += stringResource(R.string.published_between, published.from?.let(::date) ?: stringResource(R.string.any), published.to?.let(::date) ?: stringResource(R.string.any))
        null -> Unit
    }
    view.filter.podcasts?.let { filter ->
        val names = filter.subscriptionIds.map { id -> data.subscriptionsById[id]?.get("title") as? String ?: stringResource(R.string.unavailable) }
        conditions += stringResource(if (filter.mode == PodcastMode.Include) R.string.podcasts_include else R.string.podcasts_exclude, names.joinToString(", "))
    }
    view.filter.text?.let { conditions += stringResource(R.string.mentions, it) }
    ViewSummary.statuses(view.filter).forEach { status ->
        conditions += stringResource(when (status) {
            ViewSummary.Status.Unplayed -> R.string.unplayed
            ViewSummary.Status.Played -> R.string.played
            ViewSummary.Status.InProgress -> R.string.in_progress_condition
            ViewSummary.Status.Starred -> R.string.starred
            ViewSummary.Status.NotStarred -> R.string.m4_not_starred
        })
    }
    if (view.filter.notInAnyPlaylist == true) conditions += stringResource(R.string.not_in_playlist)
    view.filter.minDuration?.let { conditions += stringResource(R.string.min_duration, lengthLabel(it)) }
    view.filter.maxDuration?.let { conditions += stringResource(R.string.max_duration, lengthLabel(it)) }
    if (conditions.isEmpty()) conditions += stringResource(R.string.all_episodes)
    if (view.sort != ViewSort.PublishedDesc) conditions += sortLabel(view.sort)
    view.limit?.let { conditions += pluralStringResource(R.plurals.show_limit, it.toInt(), it) }
    if (!compact) return conditions.joinToString(" · ")
    val remaining = (conditions.size - 3).coerceAtLeast(0)
    val more = pluralStringResource(R.plurals.more_conditions, remaining, remaining)
    return ViewSummary.compact(conditions) { more }
}
