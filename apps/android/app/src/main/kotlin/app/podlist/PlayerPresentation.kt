@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class, androidx.activity.ExperimentalActivityApi::class)

package app.podlist

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.traversalIndex
import android.os.SystemClock
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.progressSemantics
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.*
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.unit.dp
import app.podlist.data.playbackMetadata
import app.podlist.domain.*
import app.podlist.domain.State
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.collectLatest
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.clearAndSetSemantics
import kotlinx.coroutines.withContext

internal val LocalAppModel = staticCompositionLocalOf<AppModel> { error("No app model") }
internal val LocalAddEpisode = staticCompositionLocalOf<(String) -> Unit> { error("No Add action") }
internal val LocalPlaybackStarted = staticCompositionLocalOf<() -> Unit> { {} }

// A feed can report a different duration from the actual media. Only the loaded
// Episode uses the player's endpoint. Position remains specific to each Playlist.
internal data class MediaDuration(val episodeId: String, val seconds: Double) {
    fun forEpisode(id: String): Double? = seconds.takeIf { id == episodeId && it.isFinite() && it > 0 }
}
internal val LocalMediaDuration = compositionLocalOf<MediaDuration?> { null }

/** Lives inside NavigationSuiteScaffold's content bounds so navigation stays reachable. */
@Composable
internal fun PlayerContainer(model: AppModel, session: Session, openPlaylist: (String) -> Unit, collapseNavigation: Int, content: @Composable () -> Unit) {
    val playback = model.playback.collectAsStateWithLifecycle()
    val mediaDuration by remember(playback) {
        derivedStateOf {
            playback.value?.let { now ->
                now.duration?.let { MediaDuration(now.metadata.episodeId, it) }
            }
        }
    }
    val view by model.playing.view.collectAsStateWithLifecycle()
    val elsewhere = model.elsewhere.collectAsStateWithLifecycle()
    // Another Device has the player's place. Its Episode comes a moment after the view.
    val there = elsewhere.value?.takeIf { view.takesPlayer }
    val loaded by remember(playback) { derivedStateOf { playback.value?.metadata?.episodeId } }
    val episode = there?.metadata?.episodeId ?: loaded
    val playbackError by remember(playback) { derivedStateOf { playback.value?.error == true } }
    val contextual = LocalContextualChrome.current?.hidden == true || compactKeyboardVisible()
    var chromeHeight by remember { mutableStateOf(72.dp) }
    val hasChrome = episode != null || view.bar is uniffi.podlist_core_ffi.CorePlayingBar.RecentlyPlayed || view.moving
    val playerHeight by androidx.compose.animation.core.animateDpAsState(if (hasChrome) chromeHeight else 0.dp, label = "Player chrome")
    val peek = if (contextual) 0.dp else playerHeight
    val revision by model.revision.collectAsStateWithLifecycle()
    var addEpisodes by rememberSaveable { mutableStateOf<List<String>?>(null) }
    val restoredDraft by model.restorePlaylistDraft.collectAsStateWithLifecycle()
    LaunchedEffect(restoredDraft) { restoredDraft?.take()?.let { addEpisodes = it }; model.restorePlaylistDraft.compareAndSet(restoredDraft, null) }
    var pages by rememberSaveable { mutableStateOf(emptyList<String>()) }
    val page = pages.lastOrNull()
    var predictiveProgress by remember { mutableFloatStateOf(0f) }
    val sheet = rememberBottomSheetScaffoldState()
    val scope = rememberCoroutineScope()
    val snackbar = remember { SnackbarHostState() }
    val feedback = remember(snackbar, model) { SheetFeedback(snackbar) { model.feedbackSheet = it } }
    val status by model.status.collectAsStateWithLifecycle()
    val syncFailure by model.syncFailureResource.collectAsStateWithLifecycle()
    SyncFeedback(feedback, syncNoticeResource(status, syncFailure), model::fixSync)
    val resources = androidx.compose.ui.platform.LocalResources.current
    val expanded = sheet.bottomSheetState.currentValue == SheetValue.Expanded || sheet.bottomSheetState.targetValue == SheetValue.Expanded
    var lastCollapse by rememberSaveable { mutableIntStateOf(collapseNavigation) }
    LaunchedEffect(collapseNavigation) {
        if (lastCollapse != collapseNavigation) {
            lastCollapse = collapseNavigation
            pages = emptyList()
            sheet.bottomSheetState.partialExpand()
        }
    }
    LaunchedEffect(contextual) { if (contextual) { pages = emptyList(); sheet.bottomSheetState.partialExpand() } }
    LaunchedEffect(session) { model.restorePlayback() }
    LaunchedEffect(model) {
        model.messages.receiveAsFlow().collectLatest { message ->
            val text = message.quantity?.let { resources.getQuantityString(message.resource, it, *message.formatArgs.toTypedArray()) }
                ?: resources.getString(message.resource, *message.formatArgs.toTypedArray())
            val result = feedback.show(message, text, actionLabel = message.undo?.let { resources.getString(message.actionResource) })
            if (result == SnackbarResult.ActionPerformed) message.undo?.invoke()
        }
    }
    LaunchedEffect(playbackError, episode) {
        if (playbackError) model.messages.send(AppMessage(R.string.playback_error, R.string.retry_playback, undo = model::togglePlayback))
    }
    LaunchedEffect(there == null) { if (there != null) pages = emptyList() }
    LaunchedEffect(episode == null) { if (episode == null) { pages = emptyList(); sheet.bottomSheetState.partialExpand() } }
    val currentOpenPlaylist by rememberUpdatedState(openPlaylist)
    val expandMiniPlayer = remember(scope, sheet) {
        {
            pages = emptyList()
            scope.launch { sheet.bottomSheetState.expand() }
            Unit
        }
    }
    val openActivePlaylist = remember(scope, sheet, session) {
        {
            scope.launch {
                sheet.bottomSheetState.partialExpand()
                val active = withContext(Dispatchers.IO) { session.db.loadState().activePlaylistId }
                currentOpenPlaylist(active)
            }
            Unit
        }
    }
    val addEpisodeAction = remember { { episodeId: String -> addEpisodes = listOf(episodeId) } }
    val playbackStartedAction = remember { { pages = emptyList() } }
    // Registered after destination navigation so it receives Back before the normal stack.
    val detailPane = remember { mutableStateOf<SheetPane?>(null) }
    val playerPane = remember { mutableStateOf<SheetPane?>(null) }
    CompositionLocalProvider(LocalSheetPane provides detailPane, LocalMediaDuration provides mediaDuration, LocalSheetFeedback provides feedback, LocalAppModel provides model, LocalAddEpisode provides addEpisodeAction, LocalPlaybackStarted provides playbackStartedAction) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val height = (maxHeight - 8.dp).coerceAtLeast(72.dp)
            val splitEntries = page == "entries" && (maxWidth >= 1000.dp ||
                (maxWidth >= 760.dp && androidx.compose.ui.platform.LocalDensity.current.fontScale < 1.5f) ||
                androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2().windowPosture.hingeList.any { it.isSeparating })
            val density = androidx.compose.ui.platform.LocalDensity.current
            val heightPx = with(density) { height.toPx() }
            val peekPx = with(density) { peek.toPx() }
            val travelPx = (heightPx - peekPx).coerceAtLeast(1f)
            val expandProgress by remember(sheet, travelPx) {
                derivedStateOf {
                    val target = sheet.bottomSheetState.targetValue
                    val current = sheet.bottomSheetState.currentValue
                    val offset = runCatching { sheet.bottomSheetState.requireOffset() }.getOrNull()
                    when {
                        offset == null -> if (target == SheetValue.Expanded || current == SheetValue.Expanded) 1f else 0f
                        // BottomSheetScaffold offset is measured from top: 0 when expanded, travelPx when collapsed.
                        else -> (1f - (offset / travelPx)).coerceIn(0f, 1f)
                    }
                }
            }
            val sheetColor = androidx.compose.ui.graphics.lerp(
                MaterialTheme.colorScheme.surfaceContainerHigh,
                MaterialTheme.colorScheme.surfaceContainerLow,
                expandProgress,
            )
            BottomSheetScaffold(
                scaffoldState = sheet,
                // The default 640dp sheet can straddle a book hinge even on a wide display.
                sheetMaxWidth = maxWidth,
                sheetShape = androidx.compose.ui.graphics.RectangleShape,
                sheetPeekHeight = peek,
                sheetContainerColor = sheetColor,
                sheetShadowElevation = 0.dp,
                sheetSwipeEnabled = episode != null && !contextual,
                sheetDragHandle = null,
                sheetContent = {
                    CompositionLocalProvider(LocalSheetPane provides playerPane) {
                        val now = playback.value
                        if (!contextual && hasChrome) {
                            Box(Modifier.fillMaxWidth().height(height).graphicsLayer { translationY = predictiveProgress * 24.dp.toPx() }) {
                                val miniAlpha = (1f - expandProgress * 2.5f).coerceIn(0f, 1f)
                                val fullAlpha = ((expandProgress - 0.15f) / 0.35f).coerceIn(0f, 1f)
                                if (miniAlpha > 0.01f) {
                                    Box(Modifier.fillMaxWidth().graphicsLayer { alpha = miniAlpha }
                                        .onSizeChanged { chromeHeight = with(density) { it.height.toDp() } }) {
                                        PlayerChrome(now, there, view, session, model, expand = expandMiniPlayer, openPlaylist = openActivePlaylist)
                                    }
                                }
                                val current = there ?: now
                                if (current != null && (expanded || fullAlpha > 0.01f)) {
                                    Column(Modifier.fillMaxSize().safeTopPadding().graphicsLayer { alpha = fullAlpha }) {
                                        Box(Modifier.fillMaxWidth().height(20.dp), contentAlignment = Alignment.Center) { HorizontalDivider(Modifier.width(32.dp), thickness = 4.dp, color = MaterialTheme.colorScheme.outline) }
                                        val episode = page?.takeIf { it.startsWith("episode:") }?.substringAfter(':')
                                        val episodeTitle = remember(episode) { CollapsingTitle() }
                                        var episodeData by remember(episode) { mutableStateOf<ScreenData?>(null) }
                                        LaunchedEffect(revision, episode) { episodeData = episode?.let { withContext(Dispatchers.IO) { ScreenData.read(session.db, "episode:$it") } } }
                                        val header = if (page == null || splitEntries) Modifier else Modifier.widthIn(max = 592.dp)
                                        Row(header.align(Alignment.CenterHorizontally).fillMaxWidth().padding(start = 16.dp, end = 8.dp),
                                            verticalAlignment = Alignment.CenterVertically) {
                                            if (page != null) ActionIcon(R.drawable.ic_back, stringResource(R.string.back)) { pages = pages.dropLast(1) }
                                            Text(if (there != null) stringResource(R.string.now_playing) else if (page == null) stringResource(R.string.now_playing_playlist, current.playlistName) else if (page.startsWith("episode:")) (if (episodeTitle.headlineVisible) null else episodeData?.episodes?.firstOrNull()?.get("title") as? String) ?: stringResource(R.string.episode) else stringResource(if (page == "chapters") R.string.chapters else R.string.entries), Modifier.weight(1f).semantics { heading() }, maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMedium)
                                            UndoAction()
                                            ActionIcon(R.drawable.ic_collapse, stringResource(R.string.collapse_player)) { pages = emptyList(); scope.launch { sheet.bottomSheetState.partialExpand() } }
                                            episodeData?.let { ShareEpisodeAction(it) }
                                        }
                                        PlayingNotice(view, model)
                                        val entries: @Composable () -> Unit = {
                                            PlayerEntries(current, session, model, revision, openEpisode = { pages = pages + "episode:$it" }) { pages = emptyList() }
                                        }
                                        when {
                                            there != null -> OtherNowPlaying(there, view, session, model)
                                            page?.startsWith("episode:") == true -> DetailColumn {
                                                episodeData?.let { CompositionLocalProvider(LocalCollapsingTitle provides episodeTitle) { EpisodeDetail(it, session) } }
                                            }
                                            page == "chapters" -> DetailColumn {
                                                ChapterPage(current, session, model) { pages = emptyList() }
                                            }
                                            page == "entries" && !splitEntries -> DetailColumn {
                                                Column {
                                                    Box(Modifier.weight(1f)) { entries() }
                                                    EntriesTransport(current, model)
                                                }
                                            }
                                            else -> NowPlaying(current, session, model, if (splitEntries) entries else null) { target ->
                                                pages = when (target) {
                                                    "episode" -> pages + "episode:${current.metadata.episodeId}"
                                                    "entries" -> if (splitEntries) pages.dropLast(1) else pages + target
                                                    else -> pages + target
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
                snackbarHost = { if (feedback.windowOwnsFeedback) FeedbackSnackbarHost(snackbar, Modifier.imePadding()) }
            ) { padding -> PlayerContent(padding.calculateBottomPadding(), expanded, content) }
            // Register on expansion, after the current tab’s stack handlers, including restored tabs.
            key(expanded) {
                PredictiveBackHandler(enabled = addEpisodes == null && expanded) { events ->
                    try {
                        events.collect { predictiveProgress = it.progress }
                        if (page != null) pages = pages.dropLast(1) else sheet.bottomSheetState.partialExpand()
                    } finally { predictiveProgress = 0f }
                }
            }
            view.question?.let { PlayingQuestionSheet(it, view, session, model) }
            addEpisodes?.let { episodes ->
                CompositionLocalProvider(LocalSheetPane provides if (expanded) playerPane else detailPane) {
                    AddSheet(episodes, session, model, onDismiss = { addEpisodes = null })
                }
            }
        }
    }
}

@Composable
internal fun MiniPlayer(now: PlaybackUi, session: Session, model: AppModel, expand: () -> Unit, openPlaylist: () -> Unit) {
    val currentExpand by rememberUpdatedState(expand)
    val accessible = playbackIdentity(now, R.string.open_now_playing)
    // Keep taps on the player background, with one accessible Open Now Playing target.
    // A clickable parent would merge identity/transport descriptions into another focus stop.
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainerHigh).height(72.dp).pointerInput(Unit) { detectTapGestures(onTap = { currentExpand() }) }.semantics(mergeDescendants = false) { isTraversalGroup = true }) {
        BoxWithConstraints(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 840.dp).fillMaxWidth()) {
            // Compact phones keep the mini player controls-first; wide unfolded/tablet bars show titles.
            val showTitles = maxWidth >= 520.dp
            val inset = if (maxWidth < 352.dp) 4.dp else 16.dp
            val caption = (maxWidth - 240.dp - inset * 2).coerceIn(0.dp, 70.dp)
            Row(Modifier.fillMaxSize().padding(horizontal = inset), verticalAlignment = Alignment.CenterVertically) {
                Box(if (showTitles) Modifier.weight(1f) else Modifier) {
                    ActionTooltip(accessible) {
                        Row(Modifier.height(56.dp).then(if (showTitles) Modifier.fillMaxWidth() else Modifier).semantics { traversalIndex = 0f }.iconControlSemantics(accessible, action = expand)
                            .clickable(onClick = expand), verticalAlignment = Alignment.CenterVertically) {
                            ArtworkImage(session, now.artwork, 48.dp, placeholderTitle = now.metadata.podcast, subscriptionId = now.metadata.subscriptionId)
                            if (showTitles) {
                                Column(Modifier.weight(1f).padding(start = 12.dp, end = 8.dp).clearAndSetSemantics {}) {
                                    Text(now.metadata.title ?: stringResource(R.string.metadata_pending),
                                        style = MaterialTheme.typography.titleSmall, maxLines = 1,
                                        overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                                    (if (now.buffering) stringResource(R.string.buffering) else now.metadata.podcast?.takeIf { it.isNotBlank() })?.let { line ->
                                        Text(line, style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1,
                                            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                                    }
                                }
                            } else if (caption >= 24.dp) {
                                now.entryNumber?.let { QueuePosition(it, it + now.nextCount, Modifier.widthIn(max = caption).padding(start = 6.dp)) }
                            }
                        }
                    }
                }
                CompactTransport(now, model, (if (showTitles) Modifier.width(192.dp) else Modifier.weight(1f)).semantics { traversalIndex = 1f })
                ActionIcon(R.drawable.ic_open_playlist, pluralStringResource(R.plurals.active_playlist_next, now.activeNextCount, now.activePlaylistName, now.activeNextCount), modifier = Modifier.semantics { traversalIndex = 2f }, action = openPlaylist)
            }
        }
        MiniPlayerProgressBar(now.metadata.episodeId, now.position, now.duration, model)
    }
}

@Composable
internal fun EntriesTransport(now: PlaybackUi, model: AppModel) {
    val compact = compactHeight() || androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    Surface(color = MaterialTheme.colorScheme.surfaceContainer) {
        PlayerTransport(now, model, compact)
    }
}

@Composable
private fun PlayerTransport(now: PlaybackUi, model: AppModel, compact: Boolean) {
    Row(Modifier.fillMaxWidth().padding(vertical = if (compact) 0.dp else 12.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically) {
        SkipButton(false, true) { model.skip(-15.0) }
        val playLabel = stringResource(transportLabel(now))
        ActionTooltip(playLabel) {
            FilledIconButton(
                onClick = model::togglePlayback,
                modifier = Modifier.width(112.dp).height(if (compact) 64.dp else 88.dp)
                    .iconControlSemantics(playLabel, action = model::togglePlayback),
                shape = MaterialTheme.shapes.extraLarge,
            ) { TransportGlyph(now, if (now.buffering || now.waiting) 32.dp else 40.dp, 56.dp) }
        }
        SkipButton(true, true) { model.skip(30.0) }
    }
}

@Composable
private fun CompactTransport(now: PlaybackUi, model: AppModel, modifier: Modifier) {
    val seekBack = remember(model) { { model.skip(-15.0) } }
    val seekForward = remember(model) { { model.skip(30.0) } }
    Row(modifier.semantics { isTraversalGroup = true }, horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically) {
        SkipButton(false, false, seekBack)
        val actionLabel = stringResource(transportLabel(now))
        ActionTooltip(actionLabel) {
            FilledIconButton(
                onClick = model::togglePlayback,
                modifier = Modifier.size(48.dp).iconControlSemantics(actionLabel, action = model::togglePlayback),
                colors = if (now.error) IconButtonDefaults.filledIconButtonColors(
                    containerColor = MaterialTheme.colorScheme.errorContainer,
                    contentColor = MaterialTheme.colorScheme.onErrorContainer
                ) else IconButtonDefaults.filledIconButtonColors(),
            ) {
                TransportGlyph(now, 24.dp, 40.dp)
            }
        }
        SkipButton(true, false, seekForward)
    }
}

private fun transportLabel(now: PlaybackUi): Int = when {
    now.error -> R.string.retry_playback
    now.buffering -> R.string.pause_buffering
    now.playing -> R.string.pause
    else -> R.string.play
}

/** Waiting keeps Pause visible, because that is what the button still does. The ring says why it's quiet. */
@Composable
private fun TransportGlyph(now: PlaybackUi, icon: Dp, ring: Dp) {
    Box(contentAlignment = Alignment.Center) {
        if (now.buffering || now.waiting) CircularProgressIndicator(Modifier.size(ring).clearAndSetSemantics {}, color = LocalContentColor.current, strokeWidth = 3.dp)
        Icon(painterResource(if (now.error) R.drawable.ic_retry else if (now.active) R.drawable.ic_pause else R.drawable.ic_play), null, Modifier.size(icon))
    }
}

@Composable
private fun playbackIdentity(now: PlaybackUi, resource: Int): String {
    val name = stringResource(resource, now.metadata.podcast ?: stringResource(R.string.app_name),
        now.metadata.title ?: stringResource(R.string.metadata_pending))
    val number = now.entryNumber ?: return name
    return stringResource(R.string.playback_identity_position, name, number, number + now.nextCount)
}

@Composable
internal fun QueuePosition(number: Int, total: Int, modifier: Modifier = Modifier) {
    // The parent announces both numbers. On long queues show just the ordinal
    // when the fraction will not fit, preserving the system's text size.
    val fraction = stringResource(R.string.artwork_entry_fraction, number, total)
    val style = MaterialTheme.typography.labelMedium
    val measurer = androidx.compose.ui.text.rememberTextMeasurer()
    BoxWithConstraints(modifier.clearAndSetSemantics {}) {
        val fits = measurer.measure(fraction, style, softWrap = false).size.width <= constraints.maxWidth
        Text(if (fits) fraction else number.toString(), style = style, maxLines = 1, softWrap = false,
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    }
}

@Composable
private fun PlayerArtwork(session: Session, now: PlaybackUi, size: Dp) {
    Box(Modifier.size(size), contentAlignment = Alignment.BottomCenter) {
        ArtworkImage(session, now.artwork, size, placeholderTitle = now.metadata.podcast, subscriptionId = now.metadata.subscriptionId)
        now.entryNumber?.let { number ->
            Surface(Modifier.padding(bottom = 8.dp), shape = MaterialTheme.shapes.small,
                color = MaterialTheme.colorScheme.inverseSurface, contentColor = MaterialTheme.colorScheme.inverseOnSurface) {
                QueuePosition(number, number + now.nextCount, Modifier.padding(horizontal = 8.dp, vertical = 2.dp))
            }
        }
    }
}

internal val LocalPlayerExpanded = compositionLocalOf { false }

// The navigation suite and sheet have already reduced this viewport. Only the
// part of the keyboard that actually covers it should displace search results.
@Composable
internal fun PlayerContent(peek: Dp, expanded: Boolean = false, content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize().padding(bottom = peek).recalculateWindowInsets()) {
        CompositionLocalProvider(LocalPlayerExpanded provides expanded, content = content)
    }
}

/** One continuous track, including at the join between elapsed and remaining time. */
@Composable
internal fun PlaybackProgressLine(position: Double, total: Double, modifier: Modifier, selected: Boolean = false) {
    val fraction = (position / total).toFloat().coerceIn(0f, 1f)
    val colors = MaterialTheme.colorScheme
    val track = if (selected) androidx.compose.ui.graphics.lerp(colors.outline, colors.onSecondaryContainer, 0.16f) else colors.outline
    val label = stringResource(R.string.playback_position)
    // In the short tabletop viewport a sliver of a scrolled-off progress
    // line can otherwise look like an indicator on the pinned header.
    val fullyVisible = remember { mutableStateOf(true) }
    val trackBounds = if (LocalShortTabletop.current) Modifier.onGloballyPositioned {
        fullyVisible.value = it.boundsInWindow().height >= it.size.height - 0.5f
    } else Modifier
    val tabletop = LocalShortTabletop.current
    Canvas(modifier.then(trackBounds).progressSemantics(fraction).semantics {
        contentDescription = label
        stateDescription = duration(position)
    }) {
        if (tabletop && !fullyVisible.value) return@Canvas
        val end = size.width * fraction
        val radius = androidx.compose.ui.geometry.CornerRadius(size.height / 2f)
        drawRoundRect(track.copy(alpha = .45f), cornerRadius = radius)
        if (end > 0f) drawRoundRect(
            colors.primary,
            topLeft = if (layoutDirection == androidx.compose.ui.unit.LayoutDirection.Rtl) Offset(size.width - end, 0f) else Offset.Zero,
            size = androidx.compose.ui.geometry.Size(end, size.height),
            cornerRadius = radius,
        )
    }
}

@Composable
internal fun MiniPlayerProgressBar(episodeId: String, fallbackPosition: Double, fallbackDuration: Double?, model: AppModel) {
    val progress by model.playbackProgress.collectAsStateWithLifecycle()
    val position = if (progress.episodeId == episodeId) progress.position else fallbackPosition
    val total = if (progress.episodeId == episodeId) (progress.duration ?: fallbackDuration) else fallbackDuration
    PlaybackProgressLine(position, total?.takeIf { it > 0 } ?: Double.MAX_VALUE, Modifier.fillMaxWidth().height(2.dp))
}

@Composable
private fun NowPlaying(now: PlaybackUi, session: Session, model: AppModel, entries: (@Composable () -> Unit)?, open: (String) -> Unit) {
    var speed by rememberSaveable { mutableStateOf(false) }
    var sleep by rememberSaveable { mutableStateOf(false) }
    val identity = playbackIdentity(now, R.string.now_playing_identity)
    val compact = compactHeight() || androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    PlayerLayout(entries = entries, artwork = { size ->
        ActionTooltip(identity) { Box(Modifier.semantics { contentDescription = identity }) { PlayerArtwork(session, now, size) } }
    }) {
        Column(
            Modifier.fillMaxWidth().padding(horizontal = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                now.metadata.title ?: stringResource(R.string.metadata_pending),
                style = MaterialTheme.typography.titleMedium,
                maxLines = 2,
                overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            )
            now.metadata.podcast?.takeIf { it.isNotBlank() }?.let { show ->
                Text(
                    show,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                    textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                )
            }
        }
        if (now.metadata.chapters.isNotEmpty()) Box {
            Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                ActionIcon(R.drawable.ic_previous, stringResource(R.string.previous_chapter), enabled = now.chapterIndex > 0 || now.metadata.chapters.isNotEmpty()) {
                    val pos = model.currentPlaybackPosition(now.position)
                    val index = PlaybackPolicy.chapterIndex(now.metadata.chapters, pos)
                    val current = now.metadata.chapters.getOrNull(index)
                    val previous = if (current != null && pos - current.start > 3) current else now.metadata.chapters.getOrNull(index - 1) ?: now.metadata.chapters.firstOrNull()
                    previous?.let { model.seek(it.start) }
                }
                Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(now.metadata.chapters.getOrNull(now.chapterIndex)?.title ?: stringResource(R.string.no_chapters), style = MaterialTheme.typography.titleSmall, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                    if (now.chapterIndex >= 0) Text(stringResource(R.string.chapter_number, now.chapterIndex + 1, now.metadata.chapters.size), style = MaterialTheme.typography.bodySmall)
                }
                val hasNextChapter = now.metadata.chapters.isNotEmpty() && now.chapterIndex < now.metadata.chapters.lastIndex
                ActionIcon(R.drawable.ic_next, stringResource(R.string.next_chapter), enabled = hasNextChapter) {
                    val pos = model.currentPlaybackPosition(now.position)
                    now.metadata.chapters.firstOrNull { it.start > pos }?.let { model.seek(it.start) }
                }
            }
        }
        ChapterSeek(now, model)
        PlayerTransport(now, model, compact)
        PlayerActionGrid(compact) { inline ->
            val speedLabel = stringResource(R.string.speed_accessibility, speedSetting(now.speed.toDouble()))
            LabelledAction(R.drawable.ic_speed, speedSetting(now.speed.toDouble()), accessibilityLabel = speedLabel, inline = inline) { speed = true }
            SleepAction(now, model, inline) { sleep = true }
            EpisodePlayerAction(now.metadata.published?.takeIf { it > 0 }?.let { shortDate(it) },
                now.duration?.takeIf { it.isFinite() && it > 0 }?.let { duration(it) }, inline) { open("episode") }
            if (now.metadata.chapters.isNotEmpty()) LabelledAction(R.drawable.ic_chapters, stringResource(R.string.chapters), inline = inline) { open("chapters") }
            if (entries != null) LabelledAction(R.drawable.ic_close, stringResource(R.string.hide_entries), inline = inline) { open("entries") }
            else {
                val count = pluralStringResource(R.plurals.entries_up_next, now.nextCount, now.nextCount)
                LabelledAction(R.drawable.ic_entries,
                    stringResource(R.string.entries_next_stacked, count),
                    accessibilityLabel = stringResource(R.string.entries_accessibility, count), inline = inline) { open("entries") }
            }
            if (now.metadata.chapters.isNotEmpty()) Spacer(Modifier.weight(1f))
        }
    }
    if (speed) PlaybackSpeedSheet(now, session, model) { speed = false }
    if (sleep) SleepDialog(now, model) { sleep = false }
}

private val QuickPlaybackSpeeds = listOf(0.8, 1.0, 1.2, 1.25, 1.5, 1.75, 2.0, 2.5)

private enum class SpeedScope { AllPodcasts, ThisPodcast }

private fun snappedSpeed(raw: Double) = (kotlin.math.round(raw * 20.0) / 20.0).coerceIn(0.5, 3.0)

@Composable
internal fun PlaybackSpeedSheet(now: PlaybackUi, session: Session, model: AppModel, close: () -> Unit) {
    val revision by model.revision.collectAsStateWithLifecycle()
    val subscriptionId = now.metadata.subscriptionId
    val podcastName = now.metadata.podcast ?: stringResource(R.string.podcast)
    val speedState by produceState<Pair<Double, Double?>?>(null, session, subscriptionId, revision) {
        value = withContext(Dispatchers.IO) {
            val state = session.db.loadState()
            val override = subscriptionId?.let { id ->
                val meta = session.db.playbackMetadata(now.metadata.episodeId)
                if (meta.subscriptionId == id) meta.override.speed
                else session.db.subscriptionRows().firstOrNull { it["id"] == id }?.get("playback_settings")
                    ?.let { ProtocolJson.decodeFromString<PlaybackSettingsOverride>(it as String).speed }
            }
            state.playbackSettings.speed to override
        }
    }
    var scope by rememberSaveable { mutableStateOf(SpeedScope.AllPodcasts) }
    var globalSpeed by remember { mutableDoubleStateOf(now.speed.toDouble().coerceIn(0.5, 3.0)) }
    var podcastOverride by remember { mutableStateOf(now.metadata.override.speed) }
    LaunchedEffect(speedState) {
        speedState?.let { (global, override) ->
            globalSpeed = global.coerceIn(0.5, 3.0)
            podcastOverride = override?.coerceIn(0.5, 3.0)
        }
    }
    var draggingSpeed by remember(session, now.metadata.episodeId, scope) { mutableStateOf<Double?>(null) }
    // Another Device saves it the way a pick over there does, so only the speed goes there.
    val other = now.device
    val effective = podcastOverride ?: globalSpeed
    // What plays can differ from both settings: an Episode that moved here brought its speed along.
    var picked by remember(scope) { mutableStateOf<Double?>(null) }
    LaunchedEffect(now.speed) { picked = null }
    LaunchedEffect(picked) { if (picked != null) { kotlinx.coroutines.delay(6_000); picked = null } }
    val applies = other != null || scope == SpeedScope.ThisPodcast || podcastOverride == null
    val selectedSpeed = picked ?: if (applies) Math.round(now.speed * 1000.0) / 1000.0
        else if (scope == SpeedScope.AllPodcasts) globalSpeed else effective
    val shownSpeed = draggingSpeed ?: selectedSpeed
    val progress by model.playbackProgress.collectAsStateWithLifecycle()
    val position = if (progress.episodeId == now.metadata.episodeId) progress.position else now.position
    val total = if (progress.episodeId == now.metadata.episodeId) (progress.duration ?: now.duration) else now.duration
    val remaining = total?.takeIf { it.isFinite() && it > 0 }?.let { ((it - position).coerceAtLeast(0.0)) / shownSpeed }
    val trimmed = remember(now.metadata.episodeId, now.device) { if (now.device != null) 0 else model.playbackHost?.trimmedSeconds?.toInt() ?: 0 }

    fun applySpeed(raw: Double) {
        draggingSpeed = null
        val snapped = snappedSpeed(raw)
        if (kotlin.math.abs(snapped - selectedSpeed) < 0.001) return
        picked = snapped
        if (other != null) model.speed(snapped.toFloat())
        else if (scope == SpeedScope.AllPodcasts) {
            globalSpeed = snapped
            model.setGlobalSpeed(snapped, currentPodcastHasOverride = podcastOverride != null)
        } else if (subscriptionId != null) {
            val nextOverride = if (kotlin.math.abs(snapped - globalSpeed) < 0.005) null else snapped
            podcastOverride = nextOverride
            model.setPodcastSpeed(subscriptionId, nextOverride, globalFallback = globalSpeed)
        } else {
            model.speed(snapped.toFloat())
        }
    }

    FeedbackSheet(
        modifier = Modifier.historyShortcuts(model),
        onDismissRequest = close,
    ) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState())
                .padding(start = 20.dp, end = 20.dp, bottom = 20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    stringResource(R.string.playback_speed),
                    Modifier.weight(1f).semantics { heading() },
                    style = MaterialTheme.typography.titleLarge,
                )
                if (other == null) {
                val resetEnabled = if (scope == SpeedScope.AllPodcasts) kotlin.math.abs(globalSpeed - 1.0) >= 0.005 else podcastOverride != null
                val resetLabel = if (scope == SpeedScope.AllPodcasts) stringResource(R.string.speed_reset_default)
                    else stringResource(R.string.speed_use_default, speedSetting(globalSpeed))
                PodListTextButton(
                    enabled = resetEnabled,
                    onClick = {
                        if (scope == SpeedScope.AllPodcasts) {
                            globalSpeed = 1.0
                            model.setGlobalSpeed(1.0, currentPodcastHasOverride = podcastOverride != null)
                        } else if (subscriptionId != null) {
                            podcastOverride = null
                            model.setPodcastSpeed(subscriptionId, null, globalFallback = globalSpeed)
                        }
                    },
                ) { Text(resetLabel) }
                }
            }

            if (other != null) Text(stringResource(R.string.playing_on, other), style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
            else if (subscriptionId != null) {
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    SegmentedButton(
                        selected = scope == SpeedScope.AllPodcasts,
                        onClick = { scope = SpeedScope.AllPodcasts },
                        shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
                    ) { Text(stringResource(R.string.speed_scope_all), maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }
                    SegmentedButton(
                        selected = scope == SpeedScope.ThisPodcast,
                        onClick = { scope = SpeedScope.ThisPodcast },
                        shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
                    ) { Text(stringResource(R.string.speed_scope_podcast), maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }
                }
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (scope == SpeedScope.AllPodcasts) {
                        Text(
                            stringResource(R.string.speed_all_podcasts_caption),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                        )
                    } else if (podcastOverride != null) {
                        Text(podcastName, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
                        Surface(shape = MaterialTheme.shapes.small, color = MaterialTheme.colorScheme.primaryContainer, contentColor = MaterialTheme.colorScheme.onPrimaryContainer) {
                            Text(stringResource(R.string.speed_podcast_custom), Modifier.padding(horizontal = 8.dp, vertical = 2.dp), style = MaterialTheme.typography.labelSmall)
                        }
                    } else {
                        Text(
                            stringResource(R.string.speed_podcast_inheriting, podcastName, speedSetting(globalSpeed)),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                        )
                    }
                }
            }

            Row(
                Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                val decreaseLabel = stringResource(R.string.speed_decrease)
                val increaseLabel = stringResource(R.string.speed_increase)
                FilledTonalIconButton(
                    onClick = { applySpeed(shownSpeed - 0.05) },
                    enabled = shownSpeed > 0.501,
                    modifier = Modifier.size(48.dp).semantics { contentDescription = decreaseLabel },
                ) {
                    Text("−", style = MaterialTheme.typography.titleLarge, modifier = Modifier.clearAndSetSemantics {})
                }
                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(speedSetting(shownSpeed), style = MaterialTheme.typography.headlineLarge)
                    remaining?.let {
                        Text(
                            stringResource(R.string.speed_time_remaining, duration(it)),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                FilledTonalIconButton(
                    onClick = { applySpeed(shownSpeed + 0.05) },
                    enabled = shownSpeed < 2.999,
                    modifier = Modifier.size(48.dp).semantics { contentDescription = increaseLabel },
                ) {
                    Text("+", style = MaterialTheme.typography.titleLarge, modifier = Modifier.clearAndSetSemantics {})
                }
            }

            Column(Modifier.fillMaxWidth()) {
                val speedSlider = remember { SliderState(trackRange = 0.5f..3f) }
                speedSlider.value = shownSpeed.toFloat()
                Slider(
                    state = speedSlider,
                    // Reconfiguring Sonic drains its previous audio. Preview
                    // the number locally and change the stream once per drag.
                    onValueChange = { draggingSpeed = snappedSpeed(it.toDouble()) },
                    onValueChangeFinished = { draggingSpeed?.let(::applySpeed) },
                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp),
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    for (tick in listOf("0.5×", "1.0×", "1.5×", "2.0×", "2.5×", "3.0×")) {
                        Text(tick, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }

            Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (rowPresets in QuickPlaybackSpeeds.chunked(4)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (preset in rowPresets) {
                            val selected = kotlin.math.abs(preset - shownSpeed) < 0.005
                            FilterChip(
                                selected = selected,
                                onClick = { applySpeed(preset) },
                                label = {
                                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                                        Text(speedSetting(preset), maxLines = 1)
                                    }
                                },
                                modifier = Modifier.weight(1f).heightIn(min = 48.dp),
                            )
                        }
                    }
                }
            }

            val overrideNotice = if (other == null && scope == SpeedScope.AllPodcasts && podcastOverride != null) {
                stringResource(R.string.speed_podcast_override_notice, podcastName, speedSetting(podcastOverride!!))
            } else null
            val hintText = overrideNotice ?: if (trimmed > 0) pluralStringResource(R.plurals.trimmed_audio, trimmed, trimmed) else null
            hintText?.let { text ->
                Surface(
                    Modifier.fillMaxWidth(),
                    shape = MaterialTheme.shapes.medium,
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                ) {
                    Text(
                        text,
                        Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        textAlign = androidx.compose.ui.text.style.TextAlign.Center,
                    )
                }
            }
        }
    }
}

@Composable
internal fun RowScope.EpisodePlayerAction(date: String?, length: String?, inline: Boolean, open: () -> Unit) {
    val name = stringResource(R.string.show_notes)
    val metadata = if (date != null && length != null) stringResource(R.string.episode_with_duration, date, length)
        else date ?: length
    val label = listOfNotNull(name, metadata).joinToString("\n")
    val spoken = metadata?.let { stringResource(R.string.episode_with_duration, name, it) } ?: name
    LabelledAction(R.drawable.ic_episode, label, accessibilityLabel = spoken, inline = inline, action = open)
}

@Composable
internal fun PlayerActionGrid(compact: Boolean, actions: @Composable FlowRowScope.(Boolean) -> Unit) {
    // The rail and artwork use most of a landscape phone. Size the cells from
    // the remaining control pane, keeping two rows short with side-by-side icons.
    BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 8.dp)) {
        val fontScale = androidx.compose.ui.platform.LocalDensity.current.fontScale
        val minCell = 120.dp * fontScale.coerceAtLeast(1f)
        val columns = when {
            compact && maxWidth >= minCell * 4 -> 4
            maxWidth >= minOf(minCell, 144.dp) * 2 -> 2
            else -> 1
        }
        val inline = compact && columns == 2 && fontScale <= 1.15f
        // Let the scrollable player measure every row. FlowRow can otherwise
        // discard a whole row based on the intrinsic height of a wrapped label.
        FlowRow(Modifier.fillMaxWidth().wrapContentHeight(Alignment.Top, unbounded = true), maxItemsInEachRow = columns,
            verticalArrangement = Arrangement.spacedBy(if (inline) 4.dp else 8.dp)) { actions(inline) }
    }
}

/** Work in the player's coordinates. The navigation rail, status bar and sheet
 * header are outside this layout, but WindowManager reports the hinge in window pixels. */
@Composable
internal fun PlayerLayout(artwork: @Composable (Dp) -> Unit, entries: (@Composable () -> Unit)? = null, controls: @Composable () -> Unit) {
    val fold = androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2()
        .windowPosture.hingeList.firstOrNull { it.isSeparating }
    var origin by remember { mutableStateOf(Offset.Zero) }
    BoxWithConstraints(Modifier.fillMaxSize().then(if (fold == null) Modifier else
        Modifier.onGloballyPositioned { origin = it.positionInWindow() })) {
        val density = androidx.compose.ui.platform.LocalDensity.current
        val hinge = fold?.bounds?.translate(-origin)
        val vertical = hinge?.takeIf { fold.isVertical && it.left > 0 && it.right < constraints.maxWidth }
        val horizontal = hinge?.takeIf { !fold.isVertical && it.top > 0 && it.bottom < constraints.maxHeight }
        if (horizontal != null) {
            val above = with(density) { horizontal.top.toDp() }
            val below = with(density) { horizontal.bottom.toDp() }
            Column {
                val upper = Modifier.fillMaxWidth().height(above)
                if (entries != null) Box(upper) { DetailColumn(entries) }
                else ArtworkPane(upper, artwork)
                Spacer(Modifier.height(below - above))
                ControlPane(Modifier.fillMaxWidth().weight(1f), controls)
            }
        } else if (fold == null && maxWidth >= 1200.dp && density.fontScale < 1.5f) {
            // At 1200 dp this leaves 420 dp for Entries, 300 for art and 480 for controls.
            // Reserve the same transport width whether the queue is open or closed.
            val queueWidth = minOf(592.dp, maxWidth * .35f)
            val transportWidth = minOf(576.dp, maxWidth * .4f)
            Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                if (entries != null) Box(Modifier.width(queueWidth).fillMaxHeight()) { entries() }
                ArtworkPane(Modifier.weight(1f).fillMaxHeight(), artwork)
                ControlPane(Modifier.width(transportWidth).fillMaxHeight(), controls)
            }
        } else if (vertical != null || maxWidth >= 760.dp) {
            val left = vertical?.let { with(density) { it.left.toDp() } } ?: maxWidth / 2
            val right = vertical?.let { with(density) { it.right.toDp() } } ?: left
            // Use physical offsets for hinge coordinates, including in RTL windows.
            val controlsLeft = maxWidth - right < 320.dp && left > maxWidth - right
            val first = Modifier.align(androidx.compose.ui.AbsoluteAlignment.CenterLeft).width(left).fillMaxHeight()
            val second = Modifier.align(androidx.compose.ui.AbsoluteAlignment.CenterLeft).absoluteOffset(x = right).width(maxWidth - right).fillMaxHeight()
            // Keep transport fixed when a wide, flat tablet opens the queue.
            val leading = if (controlsLeft) second else first
            if (entries != null) Box(leading) { DetailColumn(entries) }
            else ArtworkPane(leading, artwork)
            ControlPane(if (controlsLeft) first else second, controls)
        } else {
            StackedPlayer(artwork, controls)
        }
    }
}

@Composable
private fun ArtworkPane(modifier: Modifier, artwork: @Composable (Dp) -> Unit) {
    BoxWithConstraints(modifier.padding(16.dp), contentAlignment = Alignment.Center) {
        artwork(minOf(maxWidth, maxHeight, 512.dp))
    }
}

@Composable
private fun ControlPane(modifier: Modifier, controls: @Composable () -> Unit) {
    BoxWithConstraints(modifier.sheetPane(), contentAlignment = Alignment.Center) {
        val gap = when {
            maxHeight < 360.dp -> 4.dp
            maxHeight >= 600.dp && maxWidth >= 440.dp && androidx.compose.ui.platform.LocalDensity.current.fontScale < 1.5f -> 32.dp
            else -> 16.dp
        }
        Column(Modifier.padding(horizontal = 8.dp).widthIn(max = 560.dp).fillMaxWidth()
            .verticalScroll(rememberScrollState()).padding(vertical = minOf(gap, 12.dp)),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(gap)) { controls() }
    }
}

@Composable
private fun StackedPlayer(artwork: @Composable (Dp) -> Unit, controls: @Composable () -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        val viewportHeight = maxHeight
        // A portrait tablet has room for the same cover as landscape. Preserve
        // the phone and inner Fold cap, and measure the controls before sizing it.
        val tallTablet = maxWidth >= 600.dp && viewportHeight >= 1000.dp
        val coverLimit = if (tallTablet) minOf(512.dp, maxWidth * (2f / 3f)) else 320.dp
        val spacing = if (tallTablet) 24.dp else 16.dp
        SubcomposeLayout(Modifier.widthIn(max = 560.dp).fillMaxSize().verticalScroll(rememberScrollState())) { constraints ->
            val width = constraints.maxWidth
            val viewport = viewportHeight.roundToPx()
            val inset = 12.dp.roundToPx()
            val gap = spacing.roundToPx()
            val controlGroup = subcompose("controls") {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(spacing)) { controls() }
            }.single().measure(Constraints(maxWidth = width))
            val cap = minOf((width - 32.dp.roundToPx()).coerceAtLeast(0), coverLimit.roundToPx(), (viewport * .45f).toInt())
            val artworkSize = (viewport - controlGroup.height - 2 * inset - gap)
                .coerceIn(minOf(80.dp.roundToPx(), cap), cap)
            val image = subcompose("artwork") { artwork(artworkSize.toDp()) }
                .single().measure(Constraints.fixed(artworkSize, artworkSize))
            val height = maxOf(viewport, controlGroup.height + artworkSize + 2 * inset + gap)
            layout(width, height) {
                val top = (height - controlGroup.height - artworkSize - gap) / 2
                image.placeRelative((width - artworkSize) / 2, top)
                controlGroup.placeRelative(0, top + artworkSize + gap)
            }
        }
    }
}

/** Hosts and feeds can both understate a length. Allow a second for rounding before saying so. */
internal fun playsPastLength(position: Double, duration: Double?): Boolean = duration != null && duration > 0 && position > duration + 1

@Composable internal fun ChapterSeek(now: PlaybackUi, model: AppModel) {
    val progress by model.playbackProgress.collectAsStateWithLifecycle()
    ChapterSeek(now, progress, model::seek)
}

@Composable internal fun ChapterSeek(now: PlaybackUi, progress: PlaybackProgress, seek: (Double, String) -> Unit) {
    val position = if (progress.episodeId == now.metadata.episodeId) progress.position else now.position
    val rawDuration = (if (progress.episodeId == now.metadata.episodeId) (progress.duration ?: now.duration) else now.duration)
        ?.takeIf { it.isFinite() && it > 0 }
    var dragging by remember { mutableStateOf<Float?>(null) }
    // The next Entry can start under a finger that is still on the slider.
    var draggedEpisode by remember { mutableStateOf<String?>(null) }
    val seekLabel = stringResource(R.string.seek)
    val preview = dragging?.takeIf { rawDuration != null && draggedEpisode == now.metadata.episodeId }?.toDouble() ?: position
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) {
        if (rawDuration == null) {
            // Retain the transport layout without implying a percentage or a seekable range.
            Box(Modifier.fillMaxWidth().height(48.dp), contentAlignment = Alignment.Center) {
                HorizontalDivider(thickness = 2.dp, color = MaterialTheme.colorScheme.outlineVariant)
            }
        } else Box {
            val duration = rawDuration.toFloat()
            val timeLabel = stringResource(R.string.seek_time, duration(preview), duration(rawDuration))
            val colors = SliderDefaults.colors(inactiveTrackColor = MaterialTheme.colorScheme.outline)
            val slider = remember(duration) { SliderState(trackRange = 0f..duration) }
            slider.value = preview.toFloat().coerceIn(0f, duration)
            Slider(
                state = slider,
                colors = colors,
                onValueChange = { if (draggedEpisode == null) draggedEpisode = now.metadata.episodeId; dragging = it },
                onValueChangeFinished = {
                    dragging?.takeIf { draggedEpisode == now.metadata.episodeId }?.let { seek(it.toDouble(), now.metadata.episodeId) }
                    dragging = null
                    draggedEpisode = null
                },
                track = { state ->
                    SliderDefaults.Track(
                        sliderState = state, colors = colors,
                        modifier = Modifier.height(6.dp)
                    )
                },
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).keyboardOutline().semantics {
                    contentDescription = seekLabel
                    stateDescription = timeLabel
                }
            )
            ChapterTickMarks(now.metadata.chapters, duration)
        }
        // The status shares this line so that waiting never moves the controls below it.
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(duration(preview), style = MaterialTheme.typography.bodySmall)
            Text(if (now.buffering) stringResource(R.string.buffering) else "",
                Modifier.weight(1f).semantics { liveRegion = LiveRegionMode.Polite },
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
                textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            Text(when {
                rawDuration == null -> stringResource(R.string.duration_unknown)
                playsPastLength(preview, rawDuration) -> stringResource(R.string.past_length)
                else -> stringResource(R.string.remaining, duration((rawDuration - preview).coerceAtLeast(0.0)))
            }, style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable private fun ChapterTickMarks(chapters: List<Chapter>, duration: Float) {
    if (chapters.isEmpty()) return
    val color = MaterialTheme.colorScheme.onSurfaceVariant
    Canvas(Modifier.fillMaxWidth().height(48.dp).padding(horizontal = 10.dp)) {
        chapters.forEach { chapter -> if (chapter.start > 0 && chapter.start < duration) {
            val x = (chapter.start / duration * size.width).toFloat()
            drawLine(color, androidx.compose.ui.geometry.Offset(x, size.height / 2 - 4.dp.toPx()), androidx.compose.ui.geometry.Offset(x, size.height / 2 + 4.dp.toPx()), 2.dp.toPx())
        } }
    }
}

@Composable private fun SkipButton(forward: Boolean, large: Boolean, action: () -> Unit) {
    val label = stringResource(if (forward) R.string.forward_30 else R.string.back_15)
    ActionTooltip(label) {
        IconButton(onClick = action, modifier = Modifier.size(if (large) 80.dp else 48.dp).iconControlSemantics(label, action = action)) {
            Box(contentAlignment = Alignment.Center) {
                Icon(painterResource(if (forward) R.drawable.ic_skip_forward else R.drawable.ic_skip_back), null, Modifier.size(if (large) 60.dp else 30.dp))
                val density = androidx.compose.ui.platform.LocalDensity.current
                // Numerals are part of the glyph: scale every dimension together, independent of text size.
                val type = MaterialTheme.typography.titleLarge
                val factor = if (large) 1f else .5f
                CompositionLocalProvider(androidx.compose.ui.platform.LocalDensity provides androidx.compose.ui.unit.Density(density.density, 1f)) {
                    Text(stringResource(R.string.skip_number, if (forward) 30 else 15),
                        style = type.copy(fontSize = type.fontSize * factor, lineHeight = type.lineHeight * factor),
                        modifier = Modifier.padding(top = if (large) 4.dp else 2.dp).clearAndSetSemantics {})
                }
            }
        }
    }
}

@Composable private fun RowScope.SleepAction(now: PlaybackUi, model: AppModel, inline: Boolean, onClick: () -> Unit) {
    val sleepText = sleepLabel(now, model)
    LabelledAction(
        R.drawable.ic_sleep,
        sleepText, inline = inline,
        accessibilityLabel = if (now.sleep == null) stringResource(R.string.sleep_off_accessibility) else sleepText,
        action = onClick
    )
}

@Composable private fun sleepLabel(now: PlaybackUi, model: AppModel): String {
    val timer = now.sleep ?: return stringResource(R.string.sleep)
    return when (timer) {
        is SleepTimer.Until -> {
            var clock by remember(timer) { mutableLongStateOf(SystemClock.elapsedRealtime()) }
            val lifecycle = LocalLifecycleOwner.current.lifecycle
            LaunchedEffect(timer, lifecycle) {
                lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
                    while (true) {
                        clock = SystemClock.elapsedRealtime()
                        kotlinx.coroutines.delay(1000)
                    }
                }
            }
            stringResource(R.string.sleep_remaining, duration(((timer.elapsedRealtimeMillis - clock) / 1000.0).coerceAtLeast(0.0)))
        }
        is SleepTimer.ChapterEnd -> {
            val progress by model.playbackProgress.collectAsStateWithLifecycle()
            val pos = if (progress.episodeId == now.metadata.episodeId) progress.position else now.position
            stringResource(R.string.sleep_remaining, duration(((timer.position - pos) / now.speed).coerceAtLeast(0.0)))
        }
        SleepTimer.EpisodeEnd -> {
            val progress by model.playbackProgress.collectAsStateWithLifecycle()
            val pos = if (progress.episodeId == now.metadata.episodeId) progress.position else now.position
            val total = if (progress.episodeId == now.metadata.episodeId) (progress.duration ?: now.duration) else now.duration
            total?.let { stringResource(R.string.sleep_remaining, duration(((it - pos) / now.speed).coerceAtLeast(0.0))) } ?: stringResource(R.string.end_episode)
        }
    }
}

@Composable
internal fun SleepPresets(start: (Int) -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        for (minutes in listOf(15, 30, 45, 60)) {
            PodListOutlinedButton(onClick = { start(minutes) }, modifier = Modifier.heightIn(min = 48.dp),
                border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                contentPadding = PaddingValues(horizontal = 12.dp)) {
                Text(stringResource(R.string.length_minutes, minutes))
            }
        }
    }
}

@Composable internal fun SleepDialog(now: PlaybackUi, model: AppModel, close: () -> Unit) {
    val drafts = LocalFormDrafts.current
    var minutes by rememberDraftText("sleep/minutes", "30")
    val value = NumberInput.parse(minutes)
    val valid = value != null && value in 1.0..1440.0
    fun start(minutes: Double) {
        model.sleep(SleepTimer.Until(SystemClock.elapsedRealtime() + (minutes * 60_000).toLong()))
        drafts.clear("sleep/")
        close()
    }
    fun submit() { if (valid) start(value) }
    EditorSheet(stringResource(R.string.sleep), close, done = ::submit, doneEnabled = valid, doneLabel = R.string.sleep_duration_start) {
        if (now.sleep != null) Text(sleepLabel(now, model))
        Text(stringResource(R.string.sleep_immediate), style = MaterialTheme.typography.titleSmall)
        SleepPresets { start(it.toDouble()) }
        if (now.metadata.chapters.isNotEmpty()) ContentTextButton(onClick = { model.sleep(PlaybackPolicy.chapterSleep(now.metadata.chapters, model.currentPlaybackPosition(now.position))); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.end_chapter)) }
        ContentTextButton(onClick = { model.sleep(SleepTimer.EpisodeEnd); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.end_episode)) }
        if (now.sleep != null) ContentTextButton(onClick = { model.sleep(null); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.cancel_sleep)) }
        CustomSleepDuration(minutes, valid, { minutes = it }, ::submit)
    }
}

@Composable
internal fun CustomSleepDuration(minutes: String, valid: Boolean, change: (String) -> Unit, submit: () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.sleep_duration), style = MaterialTheme.typography.titleSmall)
        OutlinedTextField(value = minutes, onValueChange = change, label = { Text(stringResource(R.string.sleep_minutes)) }, singleLine = true,
            isError = !valid, supportingText = if (!valid) ({ InlineError(stringResource(R.string.sleep_duration_error)) }) else null,
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal, imeAction = androidx.compose.ui.text.input.ImeAction.Done),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onDone = { submit() }), modifier = Modifier.widthIn(max = 280.dp).fillMaxWidth())
    }
}

@Composable private fun ChapterPage(now: PlaybackUi, session: Session, model: AppModel, started: () -> Unit) {
    LazyColumn {
        if (now.metadata.chapters.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(R.string.no_chapters) }
        // Publishers may give multiple chapters the same start time.
        itemsIndexed(now.metadata.chapters, key = { index, chapter -> "chapter:$index:${chapter.start}" },
            contentType = { _, _ -> "chapter" }) { _, chapter ->
            ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), modifier = Modifier.clickable { model.seek(chapter.start); started() }, content = { Text(chapter.title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }, supportingContent = { Text(duration(chapter.start)) }, leadingContent = { ArtworkImage(session, chapter.artwork?.url ?: now.metadata.episodeArtwork ?: now.metadata.podcastArtwork, placeholderTitle = now.metadata.podcast, subscriptionId = now.metadata.subscriptionId) })
        }
    }
}

@Composable private fun PlayerEntries(now: PlaybackUi, session: Session, model: AppModel, revision: Long, openEpisode: (String) -> Unit, started: () -> Unit) {
    var data by remember { mutableStateOf<ScreenData?>(null) }
    LaunchedEffect(revision, now.playlistId) { data = withContext(Dispatchers.IO) { ScreenData.read(session.db, "playlist:${now.playlistId}") } }
    val loaded = data ?: return
    val playlist = loaded.playlistsById[now.playlistId] ?: return
    EntryList(playlist, loaded, session, openEpisode, header = {
        PlayerPlaylistHeader(playlist, loaded.state.playlists) { id ->
            model.switchPlaylist(id)
            started()
        }
    })
}

@Composable
internal fun PlayerPlaylistHeader(playlist: Playlist, playlists: List<Playlist>, switchTo: (String) -> Unit) {
    var expanded by remember(playlist.id) { mutableStateOf(false) }
    FlowRow(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Column(Modifier.padding(end = 16.dp).align(Alignment.CenterVertically)) {
            Text(stringResource(R.string.m4_active_target, playlist.name),
                Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium)
            Text(pluralStringResource(R.plurals.entry_count, playlist.entries.size, playlist.entries.size),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        if (playlists.size > 1) Box(Modifier.align(Alignment.CenterVertically)) {
            ContentTextButton(onClick = { expanded = true }) { Text(stringResource(R.string.switch_playlist)) }
            PodListDropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                val targets = playlists.filterNot { it.id == playlist.id }
                val allPlayable = targets.all { it.entries.isNotEmpty() }
                if (allPlayable) {
                    Text(stringResource(R.string.switch_and_play), Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
                        .semantics { heading() }, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                for (target in targets) {
                    val playable = target.entries.isNotEmpty()
                    val label = stringResource(if (playable) R.string.switch_and_play_playlist else R.string.switch_to_playlist, target.name)
                    DropdownMenuItem(
                        text = {
                            Column(Modifier.padding(vertical = 8.dp)) {
                                Text(target.name, style = MaterialTheme.typography.titleMedium)
                                if (playable && !allPlayable) Text(stringResource(R.string.switch_and_play),
                                    style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                Text(pluralStringResource(R.plurals.entry_count, target.entries.size, target.entries.size),
                                    style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        },
                        modifier = Modifier.semantics { contentDescription = label },
                        onClick = { expanded = false; switchTo(target.id) }
                    )
                }
            }
        }
    }
}

@Composable private fun AddSheet(episodes: List<String>, session: Session, model: AppModel, onDismiss: () -> Unit) {
    val revision by model.revision.collectAsStateWithLifecycle()
    val context by produceState<Pair<State, String?>?>(null, session, episodes, revision) {
        value = withContext(Dispatchers.IO) {
            val title = episodes.singleOrNull()?.let { id ->
                session.db.query("SELECT title FROM episode WHERE id = ?", listOf(id)).firstOrNull()?.get("title") as? String
            }
            session.db.loadState() to title
        }
    }
    context?.let { (state, title) -> PlaylistAddSheet(episodes, state, model, title, onDismiss, onDismiss) }
}

@Composable
internal fun PlaylistAddSheet(ids: List<String>, state: State, model: AppModel, episodeTitle: String?, dismiss: () -> Unit, added: () -> Unit) {
    var target by rememberSaveable { mutableStateOf<String?>(state.activePlaylistId) }
    val drafts = LocalFormDrafts.current
    val draftPrefix = "add-playlist:${ids.joinToString(":")}/"
    var name by rememberDraftText(draftPrefix + "name")
    LaunchedEffect(Unit) { if (name.isNotEmpty()) target = null }
    var rejected by remember { mutableStateOf<Names.Problem?>(null) }
    var interacted by rememberDraftText(draftPrefix + "interacted", if (name.isNotEmpty()) "true" else "false")
    val problem = if (target == null) PlaylistNames.validate(name, state.playlists) ?: rejected else null
    val shownProblem = problem.takeIf { interacted == "true" || rejected != null }
    var submitting by remember { mutableStateOf(false) }
    FeedbackSheet(modifier = Modifier.historyShortcuts(model), onDismissRequest = { if (!submitting) dismiss() }) {
        val screen = androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.height
        val density = androidx.compose.ui.platform.LocalDensity.current
        val height = with(density) { screen.toDp() * 0.75f } - 24.dp - WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
        Column(Modifier.fillMaxWidth().heightIn(max = height.coerceAtLeast(200.dp)).padding(horizontal = 16.dp)) {
            Text(stringResource(R.string.add_to_playlist), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            Text(episodeTitle ?: pluralStringResource(R.plurals.episode_count, ids.size, ids.size),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            val requested = remember(ids) { ids.toHashSet() }
            LazyColumn(Modifier.weight(1f, fill = false)) {
                items(state.playlists, key = { it.id }, contentType = { "playlist" }) { playlist ->
                    val count = remember(playlist.entries, requested) { playlist.entries.count { it.episodeId in requested } }
                    val existing = if (count > 0) pluralStringResource(R.plurals.reposition_existing_entries, count, count) else null
                    val label = if (playlist.id == state.activePlaylistId) stringResource(R.string.m4_active_target, playlist.name) else playlist.name
                    ChoiceRows(listOf(playlist.id as String? to label), target,
                        supporting = existing?.let { text -> { _ -> text } }, enabled = !submitting) {
                        target = it
                        rejected = null
                    }
                }
                item(key = "new-playlist", contentType = "new-playlist") { ChoiceRows(listOf(null to stringResource(R.string.new_playlist)), target, enabled = !submitting) { target = null; rejected = null } }
                if (target == null) item(key = "new-playlist-name", contentType = "input") {
                    var fieldValue by rememberDraftFieldValue(draftPrefix + "name", name)
                    OutlinedTextField(fieldValue, { if (!submitting) { fieldValue = it; name = it.text; interacted = "true"; rejected = null } }, label = { Text(stringResource(R.string.m4_name)) }, readOnly = submitting, isError = shownProblem != null,
                    supportingText = shownProblem?.let { error -> ({ InlineError(playlistProblem(error, name, state.playlists.map { it.name })) }) }, modifier = Modifier.fillMaxWidth().focusedInput(), singleLine = true) }
            }
            val owner = LocalSheetSnackbar.current?.id
            CommitActions(Modifier.padding(vertical = 16.dp), gap = 24.dp) {
                if (target == null && name.isNotEmpty()) PodListTextButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !submitting, onClick = {
                    // Keep this sheet open so its Undo remains in the reserved feedback region.
                    model.discardDraft(drafts, draftPrefix, feedbackSheet = owner, restored = {
                        if (model.feedbackSheet != owner) model.restorePlaylistDraft.value = OneShotEvent(ids)
                    })
                }) { Text(stringResource(R.string.discard_draft)) }
                fun submit(placement: Placement) {
                    val submittedDraft = drafts.snapshot(draftPrefix)
                    submitting = true
                    model.addSeveral(ids, target, name.takeIf { target == null }, placement) { success, error ->
                        submitting = false
                        if (success) { if (drafts.clearIfUnchanged(draftPrefix, submittedDraft)) added() }
                        else rejected = error
                    }
                }
                // Neither place is the usual one, so both buttons look the same.
                val canSubmit = !submitting && problem == null
                PodListFilledTonalButton(onClick = { submit(Placement.Next) }, modifier = Modifier.heightIn(min = 48.dp),
                    enabled = canSubmit) { Text(stringResource(R.string.play_next)) }
                PodListFilledTonalButton(onClick = { submit(Placement.Last) }, modifier = Modifier.heightIn(min = 48.dp),
                    enabled = canSubmit) { Text(stringResource(R.string.play_last)) }
            }
        }
    }
}
