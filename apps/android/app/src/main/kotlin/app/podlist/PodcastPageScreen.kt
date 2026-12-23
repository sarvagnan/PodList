@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
package app.podlist

import android.content.Context
import android.os.SystemClock
import android.view.ViewConfiguration
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.BackHandler
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.Alignment
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import app.podlist.domain.TwoTapConfirmation
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.selection.SelectionContainer
import app.podlist.domain.PodcastBrowsing
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import app.podlist.data.*
import app.podlist.domain.ProtocolJson
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.first
import kotlinx.serialization.encodeToString
import java.net.URLDecoder
import java.net.URLEncoder

@Composable
internal fun PodcastSearchField(search: TextFieldState, autofocus: Boolean = false, onFocus: () -> Unit = {}) {
    val activation = if (autofocus) Modifier.focusedInput() else Modifier.touchActivatedField(search)
    OutlinedTextField(
        state = search,
        keyboardOptions = KeyboardOptions(showKeyboardOnFocus = autofocus),
        lineLimits = TextFieldLineLimits.SingleLine, label = { Text(stringResource(R.string.podcast_search_episodes)) },
        trailingIcon = { SearchClearButton(search.text.toString()) { search.clearText() } },
        modifier = Modifier.fillMaxWidth().then(activation).onFocusChanged { if (it.isFocused) onFocus() }
    )
}

internal fun podcastRoute(result: DirectoryResult) = "podcast:" + URLEncoder.encode(ProtocolJson.encodeToString(result), "UTF-8")
internal fun podcastFromRoute(route: String): DirectoryResult = ProtocolJson.decodeFromString(URLDecoder.decode(route.substringAfter(':'), "UTF-8"))

@Immutable
internal data class PodcastEpisodeDisplay(
    val rows: List<Row>, val count: PodcastEpisodeCount, val keys: List<String>, val selectionOrder: List<String>,
)

/**
 * Pre-extracted episode search index built once per podcast episode snapshot.
 * Eliminates repeated Map lookups and per-keystroke `.lowercase()` string allocations,
 * and narrows progressive typing queries directly against the previous matching subset.
 */
internal class PodcastEpisodeIndex(private val allRows: List<Row>) {
    private val guids = Array(allRows.size) { i -> allRows[i]["guid"] as String }
    private val ids = Array(allRows.size) { i -> allRows[i]["id"] as String }
    private val titlesLower = Array(allRows.size) { i -> (allRows[i]["title"] as? String).orEmpty().lowercase(java.util.Locale.ROOT) }
    private val descriptionsLower = Array(allRows.size) { i -> (allRows[i]["description"] as? String).orEmpty().lowercase(java.util.Locale.ROOT) }

    val fullDisplay: PodcastEpisodeDisplay by lazy {
        val keys = ArrayList<String>(allRows.size + 1).apply {
            add("header")
            for (g in guids) add("ep:$g")
        }
        PodcastEpisodeDisplay(
            rows = allRows,
            count = PodcastEpisodeCount(allRows.size, allRows.size, false),
            keys = keys,
            selectionOrder = ids.asList(),
        )
    }

    private class SearchCache(
        val needle: String,
        val indices: IntArray,
        val display: PodcastEpisodeDisplay,
    )

    @Volatile
    private var lastCache: SearchCache? = null

    fun filter(query: String, checkActive: () -> Unit = {}): PodcastEpisodeDisplay {
        val needle = query.trim().lowercase(java.util.Locale.ROOT)
        if (needle.isEmpty()) return fullDisplay
        val cached = lastCache
        if (cached != null && needle == cached.needle) return cached.display

        val canRefine = cached != null && needle.contains(cached.needle)
        val matchedIdx = IntArray(if (canRefine) cached.indices.size else allRows.size)
        var matchCount = 0
        if (canRefine) {
            val source = cached.indices
            for (k in 0 until source.size) {
                val i = source[k]
                if (titlesLower[i].contains(needle) || descriptionsLower[i].contains(needle)) {
                    matchedIdx[matchCount++] = i
                }
            }
        } else {
            for (i in 0 until allRows.size) {
                if (titlesLower[i].contains(needle) || descriptionsLower[i].contains(needle)) {
                    matchedIdx[matchCount++] = i
                }
            }
        }

        val rowsOut = ArrayList<Row>(matchCount)
        val keysOut = ArrayList<String>(matchCount + 1).apply { add("header") }
        val orderOut = ArrayList<String>(matchCount)
        val compactIdx = IntArray(matchCount)
        for (k in 0 until matchCount) {
            val idx = matchedIdx[k]
            compactIdx[k] = idx
            rowsOut.add(allRows[idx])
            keysOut.add("ep:${guids[idx]}")
            orderOut.add(ids[idx])
        }
        val display = PodcastEpisodeDisplay(
            rows = rowsOut,
            count = PodcastEpisodeCount(matchCount, allRows.size, true),
            keys = keysOut,
            selectionOrder = orderOut,
        )
        checkActive()
        lastCache = SearchCache(needle, compactIdx, display)
        return display
    }
}

@Composable
internal fun podcastCountLabel(result: PodcastEpisodeCount?, pending: Boolean): String {
    // Keep the line reserved while LoadingLine announces progress. Only a finished
    // result can announce an empty feed or an empty search.
    if (pending || result == null) return ""
    val count = result
    return if (count.filtered) pluralStringResource(R.plurals.podcast_filtered_count, count.total, count.shown, count.total)
        else pluralStringResource(R.plurals.episode_count, count.total, count.total)
}

@Composable
internal fun PodcastPageScreen(result: DirectoryResult, data: ScreenData, session: Session, showUndo: Boolean, fromSearch: Boolean, open: (String) -> Unit, back: () -> Unit) {
    val model = LocalAppModel.current
    val context = LocalContext.current
    var moreMenu by remember { mutableStateOf(false) }
    val scrollBehavior = TopAppBarDefaults.pinnedScrollBehavior()
    val scope = rememberCoroutineScope()
    val add = LocalAddEpisode.current
    val started = LocalPlaybackStarted.current
    val subscription = data.subscriptionsByFeedUrl[result.feedUrl]
    val subscribed = podcastIsSubscribed(subscription)
    val id = subscription?.get("id") as? String
    val refreshTarget = id?.let { FeedRefreshTarget.Podcast(it) }
    val feedRefresh by session.feedRefresh.state.collectAsStateWithLifecycle()
    val refreshing = (feedRefresh as? FeedRefreshState.Refreshing)?.target
    val refreshingPodcast = refreshing != null && refreshing == refreshTarget
    val revision by model.revision.collectAsStateWithLifecycle()
    var localRows by remember { mutableStateOf<List<Row>>(emptyList()) }
    var localLoaded by remember { mutableStateOf(false) }
    var feed by remember { mutableStateOf<ParsedFeed?>(null) }
    var loading by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<LookupError?>(null) }
    var actionFailure by remember { mutableStateOf<LookupError?>(null) }
    var retryAction by remember { mutableStateOf<(() -> Unit)?>(null) }
    val episodeFailures = remember(result.feedUrl) { mutableStateMapOf<String, Pair<LookupError, () -> Unit>>() }
    var revealGuid by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val subscriptionFailures by model.subscriptionFailures.collectAsStateWithLifecycle()
    val subscriptionFailure = subscriptionFailures[result.feedUrl]
    val transitions by model.subscriptionTransitions.collectAsStateWithLifecycle()
    val transition = transitions[result.feedUrl]
    val changingSubscription = transition?.pending == true
    val shownSubscribed = transition?.target ?: subscribed
    LaunchedEffect(subscribed, transition) {
        if (transition?.pending == false && transition.target == subscribed) model.subscriptionTransitions.value -= result.feedUrl
    }
    var confirmation by remember(result.feedUrl) { mutableStateOf(TwoTapConfirmation()) }
    val armed = confirmation.isArmed
    val accessibility = LocalContext.current.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(confirmation) {
        if (confirmation.isArmed) {
            delay((confirmation.expiresAtMillis - SystemClock.uptimeMillis()).coerceAtLeast(0))
            confirmation = confirmation.disarm()
        }
    }
    LaunchedEffect(subscribed) { if (!subscribed) confirmation = confirmation.disarm() }
    DisposableEffect(lifecycle, result.feedUrl) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_STOP) confirmation = confirmation.disarm()
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer); confirmation = confirmation.disarm() }
    }
    var controlBounds by remember { mutableStateOf(Rect.Zero) }
    var backBounds by remember { mutableStateOf(Rect.Zero) }
    var pageOrigin by remember { mutableStateOf(Offset.Zero) }
    // Observe downs before descendants consume them, without consuming or delaying their gestures.
    val disarmOnOtherTap = Modifier.onGloballyPositioned { pageOrigin = it.positionInWindow() }
        .pointerInput(result.feedUrl) {
            awaitPointerEventScope {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    if (confirmation.isArmed && event.changes.any {
                        it.pressed && !it.previousPressed && !controlBounds.contains(it.position + pageOrigin)
                            && !backBounds.contains(it.position + pageOrigin)
                    }) confirmation = confirmation.disarm()
                }
            }
        }
    fun pageBack() { if (confirmation.isArmed) confirmation = confirmation.disarm() else back() }
    fun openPage(route: String) { confirmation = confirmation.disarm(); open(route) }
    fun refreshPodcast() {
        confirmation = confirmation.disarm()
        if (refreshTarget != null) model.refreshFeeds(session, refreshTarget)
    }
    val browsing = LocalBrowsingState.current
    val initialBrowsing = remember(result.feedUrl) { browsing?.context?.podcasts?.get(result.feedUrl) ?: PodcastBrowsing() }
    val search = rememberSaveable(result.feedUrl, saver = TextFieldState.Saver) { TextFieldState(initialBrowsing.query) }
    val query = search.text.toString()
    var expanded by rememberSaveable(result.feedUrl) { mutableStateOf(initialBrowsing.expanded) }
    LaunchedEffect(query, expanded) {
        confirmation = confirmation.disarm()
        if (browsing != null) browsing.context = browsing.context.copy(podcasts = browsing.context.podcasts + (result.feedUrl to PodcastBrowsing(query, expanded)))
    }
    var inspectingGuid by rememberSaveable { mutableStateOf<String?>(null) }
    var resolvingGuid by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(session, id) {
        // Finish a read before starting the next, or an import that keeps reporting pages would never show one.
        snapshotFlow { revision }.collect {
            localRows = id?.let { readList { read -> session.db.withPlaybackDurations(session.db.listPodcast(it, read)) } }.orEmpty()
            localLoaded = true
        }
    }
    fun load() {
        confirmation = confirmation.disarm()
        scope.launch {
            loading = true; failure = null
            try { feed = withContext(Dispatchers.IO) { session.source.readPodcast(result.feedUrl) } }
            catch (error: CancellationException) { throw error }
            catch (error: Exception) { failure = classifyLookup(error) }
            finally { loading = false }
        }
    }
    // Library opens read local data, including retained rows after Unsubscribe. Search may need a feed.
    LaunchedEffect(result.feedUrl) { if (fromSearch && !subscribed) load() }
    LaunchedEffect(localLoaded, subscribed, localRows.isEmpty()) {
        if (localLoaded && !subscribed && localRows.isEmpty() && feed == null && !loading && failure == null) load()
    }
    val remote by produceState<List<Row>?>(null, feed, result.feedUrl) {
        val currentFeed = feed
        value = withContext(Dispatchers.Default) {
            currentFeed?.let { parsed -> podcastEpisodeRows(parsed).map { it + ("feed_url" to result.feedUrl) } }
        }
    }
    val rows by produceState<List<Row>?>(null, remote, localRows, localLoaded, subscribed) {
        val stored = localRows
        val fetched = remote
        // An unsubscribed feed without local rows still needs its remote snapshot.
        if (localLoaded && (subscribed || stored.isNotEmpty() || fetched != null)) {
            value = withContext(Dispatchers.Default) { mergePodcastEpisodeRows(stored, fetched) }
        }
    }
    val localByGuid = remember(localRows) {
        HashMap<String, Row>(localRows.size * 2).apply {
            for (row in localRows) (row["guid"] as? String)?.let { put(it, row) }
        }
    }
    val localIds = remember(localRows) {
        localRows.mapNotNullTo(HashSet(localRows.size * 2)) { it["id"] as? String }
    }
    val episodeIndex by produceState<PodcastEpisodeIndex?>(null, rows) {
        val all = rows ?: return@produceState
        value = withContext(Dispatchers.Default) { PodcastEpisodeIndex(all) }
    }
    // A new query must not inherit the previous result while filtering in the background.
    val shown by key(query) {
        produceState<PodcastEpisodeDisplay?>(null, episodeIndex) {
            val index = episodeIndex ?: return@produceState
            value = if (query.isBlank()) index.fullDisplay else withContext(Dispatchers.Default) {
                val ctx = currentCoroutineContext()
                index.filter(query) { ctx.ensureActive() }
            }
        }
    }
    val filtered = shown?.rows.orEmpty()
    val preparingRows = loading || !localLoaded || feed != null && remote == null || shown == null
    val list = rememberBrowsingListState("podcast:${result.feedUrl}", shown?.keys.orEmpty(),
        ready = !preparingRows && (subscribed || remote != null || localRows.isNotEmpty()))
    LaunchedEffect(list) {
        snapshotFlow { list.isScrollInProgress }.collect { if (it) confirmation = confirmation.disarm() }
    }
    LaunchedEffect(revealGuid, filtered) {
        val guid = revealGuid ?: return@LaunchedEffect
        val index = filtered.indexOfFirst { it["guid"] == guid }
        if (index >= 0) { list.animateScrollToItem(index + 1); revealGuid = null }
    }
    val title = feed?.title ?: subscription?.get("title") as? String ?: result.title
    val author = feed?.author ?: subscription?.get("author") as? String ?: result.author
    val artwork = feed?.artworkUrl ?: subscription?.get("artwork_url") as? String ?: result.artworkUrl
    val description = feed?.description ?: subscription?.get("description") as? String
    fun resolve(row: Row, action: (String) -> Unit) {
        confirmation = confirmation.disarm()
        if (busy) return
        scope.launch {
            busy = true; resolvingGuid = row["guid"] as String
            try {
                val episode = withContext(Dispatchers.IO) {
                    localByGuid[row["guid"] as String]?.get("id") as? String
                        ?: session.source.bringEpisode(result.feedUrl, row["guid"] as String)
                }
                model.requestSync()
                action(episode)
                episodeFailures.remove(row["guid"] as String)
            } catch (error: CancellationException) { throw error }
            catch (error: Exception) {
                val guid = row["guid"] as String
                val retry = { resolve(row, action) }
                episodeFailures[guid] = classifyLookup(error) to retry
                if (inspectingGuid != guid && list.layoutInfo.visibleItemsInfo.none { it.key == "ep:$guid" }) {
                    model.messages.trySend(AppMessage(R.string.podcast_episode_add_failed, R.string.retry_episode_action,
                        formatArgs = listOf(row["title"] as String), undo = {
                            if (filterPodcastEpisodes(listOf(row), search.text.toString()).isEmpty()) search.clearText()
                            inspectingGuid = null
                            revealGuid = guid
                            scope.launch {
                                snapshotFlow { busy }.first { !it }
                                if (episodeFailures.containsKey(guid)) retry()
                            }
                        }))
                }
            }
            finally { busy = false; resolvingGuid = null }
        }
    }
    fun changeSubscription(remove: Boolean) {
        confirmation = confirmation.disarm()
        if (busy || model.subscriptionTransitions.value[result.feedUrl]?.pending == true) return
        model.subscriptionFailures.value -= result.feedUrl
        model.subscriptionTransitions.value += result.feedUrl to AppModel.SubscriptionTransition(!remove)
        scope.launch {
            busy = true; actionFailure = null
            try {
                withContext(Dispatchers.IO) {
                    if (remove) session.source.unsubscribe(requireNotNull(id)) else session.source.subscribe(result.feedUrl)
                }
                model.subscriptionTransitions.value += result.feedUrl to AppModel.SubscriptionTransition(!remove, pending = false)
                model.requestSync()
                model.offerSubscriptionHistory(session, listOf(result.feedUrl), subscribe = remove,
                    AppMessage(if (remove) R.string.unsubscribed_message else R.string.subscribed_message, formatArgs = listOf(title)), reveal = false)
            } catch (error: CancellationException) { throw error }
            catch (error: Exception) {
                model.subscriptionTransitions.value -= result.feedUrl
                actionFailure = classifyLookup(error)
                retryAction = { changeSubscription(remove) }
            }
            finally {
                busy = false
                if (model.subscriptionTransitions.value[result.feedUrl]?.pending == true) model.subscriptionTransitions.value -= result.feedUrl
            }
        }
    }
    val collapsingTitle = remember(result.feedUrl) { CollapsingTitle() }
    val inspected = remember(rows, inspectingGuid) { inspectingGuid?.let { guid -> rows?.find { it["guid"] == guid } } }
    if (inspected != null) {
        BackHandler { inspectingGuid = null }
        val resolvePreview = if (inspected["id"] in localIds) null else ::resolve
        val detail = data.copy(episodes = listOf(inspected))
        val episodeScroll = TopAppBarDefaults.pinnedScrollBehavior()
        val episodeTitle = remember(inspectingGuid) { CollapsingTitle() }
        Scaffold(modifier = Modifier.nestedScroll(episodeScroll.nestedScrollConnection), topBar = {
            PodListTopAppBar(scrollBehavior = episodeScroll, titleVisible = !episodeTitle.headlineVisible, title = { Text(if (episodeTitle.headlineVisible) "" else inspected["title"] as? String ?: "", maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }, navigationIcon = {
                ActionIcon(R.drawable.ic_back, stringResource(R.string.back)) { inspectingGuid = null }
            }, actions = { ShareEpisodeAction(detail) })
        }) { padding ->
            Box(Modifier.fillMaxSize().padding(padding).paneContent()) {
                CompositionLocalProvider(LocalCollapsingTitle provides episodeTitle) {
                    EpisodeDetail(detail, session, resolve = resolvePreview,
                        actionsEnabled = !busy, actionBusy = resolvingGuid == inspected["guid"], actionError = {
                            episodeFailures[inspected["guid"]]?.let { (error, retry) ->
                                EpisodeActionFailure(inspected["title"] as String, error, !busy, retry)
                            }
                        })
                }
            }
        }
        return
    }
    BackHandler(enabled = armed) { confirmation = confirmation.disarm() }
    val selection = LocalEpisodeSelection.current.takeIf { feed == null }
    val swipeSettings by model.episodeSwipes.collectAsStateWithLifecycle()
    val resolveSwipeEpisode: (Row, (String, Boolean) -> Unit) -> Unit = { row, action ->
        val episode = row["id"] as String
        if (episode in localIds) action(episode, false) else resolve(row) { action(it, true) }
    }
    LaunchedEffect(selection?.ids) {
        if (selection?.ids?.isNotEmpty() == true) confirmation = confirmation.disarm()
    }
    val selectionOrder = shown?.selectionOrder.orEmpty()
    val selectionOrderSet = remember(selectionOrder) { selectionOrder.toHashSet() }
    SideEffect {
        if (selection != null) {
            if (selection.order != selectionOrder) selection.order = selectionOrder
            val pruned = selection.ids.intersect(selectionOrderSet)
            if (pruned != selection.ids) selection.ids = pruned
        }
    }
    val pullThreshold = with(LocalDensity.current) { 64.dp.toPx() }
    val pull = remember(list, pullThreshold) {
        object : NestedScrollConnection {
            var distance = 0f
            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput && available != Offset.Zero) confirmation = confirmation.disarm()
                if (available.y < 0) distance = 0f
                return Offset.Zero
            }
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (source == NestedScrollSource.UserInput && !list.canScrollBackward && available.y > 0) {
                    distance += available.y
                    if (distance > pullThreshold) expanded = true
                }
                return Offset.Zero
            }
        }
    }
    val detailsLabel = stringResource(R.string.podcast_show_details)
    fun toggleDetails() {
        confirmation = confirmation.disarm()
        expanded = !expanded
        if (expanded) scope.launch { list.animateScrollToItem(0) }
    }
    // Give the list the reading column at large text. Search and details stay
    // available in the same toolbar used by compact landscape and tabletop.
    val short = compactHeight() || LocalShortTabletop.current || LocalDensity.current.fontScale >= 1.8f
    val episodeCount = podcastCountLabel(shown?.count, preparingRows || failure != null)
    val headerCount = LocalShortTabletop.current && LocalDensity.current.fontScale <= 1.1f &&
        query.isBlank() && selection?.ids.isNullOrEmpty()
    var searchOpen by rememberSaveable(result.feedUrl) { mutableStateOf(false) }
    // Keep the search editor above the IME even if the keyboard covers the entire lower pane.
    if (searchOpen) {
        AlertDialog(
            onDismissRequest = { searchOpen = false },
            text = { PodcastSearchField(search, autofocus = true) },
            confirmButton = { ContentTextButton(onClick = { searchOpen = false }) { Text(stringResource(R.string.m4_done)) } }
        )
    }
    Scaffold(modifier = disarmOnOtherTap.nestedScroll(scrollBehavior.nestedScrollConnection), topBar = {
        Column {
            if (selection != null && selection.ids.isNotEmpty()) SelectionToolbar(selection)
            else PodListTopAppBar(scrollBehavior = scrollBehavior, compactTitle = LocalShortTabletop.current && LocalDensity.current.fontScale <= 1.1f, titleVisible = short || !collapsingTitle.headlineVisible, title = {
                Column {
                    Text(if (!short && collapsingTitle.headlineVisible) "" else title, Modifier.semantics { heading() },
                        maxLines = if (headerCount) 1 else 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                    if (headerCount) Text(episodeCount, Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }, navigationIcon = {
                ActionIcon(R.drawable.ic_back, stringResource(R.string.back), modifier = Modifier.onGloballyPositioned { backBounds = it.boundsInWindow() }, action = ::pageBack)
            }, actions = {
                if (showUndo && !armed) UndoAction()
                if (short && !armed) {
                    ActionIcon(R.drawable.ic_search, stringResource(R.string.podcast_search_episodes)) {
                        searchOpen = true
                        scope.launch { list.scrollToItem(0) }
                    }
                }
                if (shownSubscribed) {
                    if (!armed) ActionIcon(R.drawable.ic_subscription_settings, stringResource(R.string.m4_subscription_settings), enabled = !busy && !changingSubscription && id != null) { openPage("subscription-settings:$id") }
                    val label = if (changingSubscription) stringResource(R.string.subscribing) else if (armed) stringResource(R.string.unsubscribe) else stringResource(R.string.podcast_subscribed_unsubscribe, title)
                    val armedAnnouncement = stringResource(R.string.podcast_unsubscribe_armed, title)
                    val subscriptionEnabled = !busy && !changingSubscription
                    val subscriptionAction: () -> Unit = {
                        val now = SystemClock.uptimeMillis()
                        if (confirmation.canConfirm(now, ViewConfiguration.getDoubleTapTimeout().toLong())) {
                            confirmation = confirmation.disarm()
                            changeSubscription(true)
                        } else if (!confirmation.isArmedAt(now)) {
                            val timeout = accessibility.getRecommendedTimeoutMillis(5_000,
                                AccessibilityManager.FLAG_CONTENT_CONTROLS or AccessibilityManager.FLAG_CONTENT_TEXT)
                            confirmation = confirmation.arm(now, timeout.toLong())
                        }
                    }
                    // The check and pending spinner share a 48 dp slot. Only the deliberate armed action expands.
                    ActionTooltip(label) {
                        PodListTextButton(onClick = subscriptionAction, enabled = subscriptionEnabled, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error),
                            contentPadding = PaddingValues(horizontal = if (armed) 12.dp else 0.dp),
                            modifier = Modifier.widthIn(min = if (armed) 96.dp else 48.dp).then(if (armed) Modifier else Modifier.width(48.dp))
                                .heightIn(min = 48.dp).onGloballyPositioned { controlBounds = it.boundsInWindow() }.flowSlot("podcast-subscription")
                                .semantics {
                                    if (armed) stateDescription = armedAnnouncement
                                    liveRegion = LiveRegionMode.Polite
                                }.iconControlSemantics(label, subscriptionEnabled, subscriptionAction)) {
                            Box(contentAlignment = Alignment.Center) {
                                // The right edge stays anchored beside overflow; the armed label grows left over the hidden gear.
                                if (armed && !changingSubscription) Text(stringResource(R.string.unsubscribe), Modifier.clearAndSetSemantics {})
                                if (changingSubscription) CircularProgressIndicator(Modifier.size(24.dp).progressLabel(R.string.subscribing), strokeWidth = 2.dp)
                                else if (!armed) Box(Modifier.clearAndSetSemantics {}) { SubscribedIndicator() }
                            }
                        }
                    }
                } else PodListButton(onClick = { changeSubscription(false) }, enabled = !busy && !changingSubscription, modifier = Modifier.padding(end = 12.dp).heightIn(min = 48.dp).flowSlot("podcast-subscription")) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(stringResource(R.string.subscribe), if (changingSubscription) Modifier.graphicsLayer { alpha = 0f }.clearAndSetSemantics {} else Modifier)
                        if (changingSubscription) CircularProgressIndicator(Modifier.size(24.dp).progressLabel(R.string.unsubscribing), strokeWidth = 2.dp)
                    }
                }
                Box {
                    ActionIcon(R.drawable.ic_entry_actions, stringResource(R.string.podcast_actions), enabled = !armed) { confirmation = confirmation.disarm(); moreMenu = true }
                    PodListDropdownMenu(moreMenu, onDismissRequest = { moreMenu = false }) {
                        if (short) DropdownMenuItem(
                            text = { Text(stringResource(if (expanded) R.string.hide_podcast_details else R.string.show_podcast_details)) },
                            onClick = { moreMenu = false; toggleDetails() }
                        )
                        if (subscribed) DropdownMenuItem(text = { Text(stringResource(R.string.refresh_podcast)) },
                            enabled = refreshing == null && !busy && !changingSubscription, onClick = {
                                moreMenu = false
                                refreshPodcast()
                            })
                        DropdownMenuItem(text = { Text(stringResource(R.string.share_podcast)) }, onClick = {
                            moreMenu = false
                            shareText(context, title, app.podlist.domain.ShareLinks.podcast(feed?.link ?: subscription?.get("website_url") as? String, result.feedUrl))
                        })
                        DropdownMenuItem(text = { Text(stringResource(R.string.copy_feed_address)) }, onClick = {
                            moreMenu = false
                            (context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager)
                                .setPrimaryClip(android.content.ClipData.newPlainText(title, result.feedUrl))
                            model.messages.trySend(AppMessage(R.string.feed_address_copied, formatArgs = listOf(title)))
                        })
                    }
                }
            })
            // A fixed 4 dp slot: the bar appears and goes without moving the page under the person's typing
            // (FLOW-01). The status is announced from the same slot instead of a line of text that comes and goes.
            val progressLabel = when {
                changingSubscription -> if (shownSubscribed) R.string.subscribing else R.string.unsubscribing
                refreshingPodcast -> R.string.refreshing_podcast
                busy -> R.string.podcast_bringing_episode
                else -> null
            }
            val status = progressLabel?.let { stringResource(it) }
            Box(Modifier.fillMaxWidth().height(4.dp).semantics { if (status != null) { liveRegion = LiveRegionMode.Polite; contentDescription = status } }) {
                if (progressLabel != null) LinearProgressIndicator(Modifier.fillMaxWidth().progressLabel(progressLabel))
            }
            subscriptionFailure?.let { error ->
                Column(Modifier.padding(horizontal = 16.dp)) {
                    InlineError(appMessageText(error))
                    ContentTextButton(onClick = { error.undo?.invoke() }, enabled = !changingSubscription) { Text(stringResource(R.string.retry_action)) }
                }
            }
            actionFailure?.let {
                Column(Modifier.padding(horizontal = 16.dp)) {
                    InlineError(stringResource(podcastErrorResource(it)))
                    ContentTextButton(onClick = { retryAction?.invoke() }, enabled = !busy) { Text(stringResource(R.string.podcast_try_again)) }
                }
            }
        }
    }, bottomBar = {
        if (selection != null && selection.ids.isNotEmpty()) SelectionActionBar(selection, data.copy(episodes = rows.orEmpty()), session, "subscription:$id")
    }, contentWindowInsets = WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal)) { padding ->
        LazyColumn(state = list, modifier = Modifier.fillMaxSize().padding(padding).paneContent().titleViewport(collapsingTitle).imePadding().listSelectionKeys(selection).nestedScroll(pull).semantics {
            customActions = listOf(CustomAccessibilityAction(detailsLabel) { toggleDetails(); true })
        }) {
            item(key = "header", contentType = "header") {
                Column(Modifier.padding(start = 16.dp, end = 16.dp, top = if (short) 0.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(if (short) 0.dp else 12.dp)) {
                    if (!short) Text(title, Modifier.headlineVisibility(collapsingTitle).semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                    if (!short || expanded) author?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                    if (expanded) Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                        ArtworkImage(session, artwork, size = 120.dp, direct = !subscribed, placeholderTitle = title, subscriptionId = id)
                        description?.let { SelectionContainer { Text(showNotes(it)) } }
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(0.dp)) {
                        if (!short || expanded) ContentTextButton(onClick = ::toggleDetails) { Text(stringResource(if (expanded) R.string.hide_podcast_details else R.string.show_podcast_details)) }
                        if (subscribed && subscription != null) SubscriptionRefreshStatus(subscription, session, onRefresh = { confirmation = confirmation.disarm() })
                        if (!short) {
                            PodcastSearchField(search) { confirmation = confirmation.disarm() }
                            Spacer(Modifier.height(16.dp))
                        } else if (query.isNotEmpty()) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(query, Modifier.weight(1f), maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                                SearchClearButton(query) { search.clearText() }
                            }
                        }
                        if (!headerCount) Text(episodeCount, style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                        Box(Modifier.fillMaxWidth().height(ListHeaderGap), contentAlignment = Alignment.Center) {
                            LoadingLine(preparingRows && failure == null, R.string.podcast_loading)
                        }
                    }
                    failure?.let {
                        InlineError(stringResource(R.string.podcast_load_failed), Modifier)
                        InlineError(stringResource(podcastErrorResource(it)))
                        ContentTextButton(onClick = ::load, enabled = !loading) { Text(stringResource(R.string.podcast_try_again)) }
                    }
                }
            }
            if (!preparingRows && filtered.isEmpty() && failure == null) item(key = "empty", contentType = "empty") {
                EmptyState(if (query.isBlank()) R.string.no_episodes else R.string.no_search_matches,
                    if (query.isBlank()) R.string.refresh_podcast else R.string.clear_search,
                    actionEnabled = query.isNotBlank() || !subscribed || (refreshing == null && !busy && !changingSubscription),
                    onAction = when {
                        query.isNotBlank() -> ({ search.clearText() })
                        subscribed -> ::refreshPodcast
                        else -> ::load
                    })
            }
            items(filtered, key = { "ep:${it["guid"] as String}" }, contentType = { "episode" }) { row ->
                val guid = row["guid"] as String
                CompositionLocalProvider(LocalEpisodeSelection provides selection) {
                    EpisodeRow(row, data, session, showArtwork = false, showPodcast = false, actionsEnabled = !busy, actionBusy = resolvingGuid == guid, reserveBusySlot = true,
                        swipeSettings = swipeSettings,
                        resolveSwipeEpisode = resolveSwipeEpisode,
                        addAction = { resolve(row, add) },
                        playAction = { resolve(row) { model.playNow(it); started() } },
                        actionError = {
                            episodeFailures[guid]?.let { (error, retry) ->
                                EpisodeActionFailure(row["title"] as String, error, !busy, retry)
                            }
                        }) {
                        val stored = localByGuid[guid]
                        confirmation = confirmation.disarm()
                        if (stored != null) openPage("episode:${stored["id"]}") else inspectingGuid = guid
                    }
                }
            }
        }
    }
}

private fun podcastErrorResource(error: LookupError): Int = when (error) {
    LookupError.Feed -> R.string.podcast_invalid_feed
    LookupError.Response -> R.string.podcast_invalid_response
    else -> lookupErrorResource(error)
}

@Composable
private fun EpisodeActionFailure(title: String, error: LookupError, enabled: Boolean, retry: () -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        InlineError(stringResource(R.string.podcast_episode_add_error, title, stringResource(podcastErrorResource(error))))
        ContentTextButton(onClick = retry, enabled = enabled) { Text(stringResource(R.string.retry_episode_named, title)) }
    }
}
