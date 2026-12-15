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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
import androidx.compose.ui.unit.dp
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
    val episode by remember(playback) { derivedStateOf { playback.value?.metadata?.episodeId } }
    val playbackError by remember(playback) { derivedStateOf { playback.value?.error == true } }
    val contextual = LocalContextualChrome.current?.hidden == true ||
        (compactHeight() && WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0)
    val peek by androidx.compose.animation.core.animateDpAsState(if (episode == null || contextual) 0.dp else 72.dp, label = "Player chrome")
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
    LaunchedEffect(episode) { if (episode == null) { pages = emptyList(); sheet.bottomSheetState.partialExpand() } }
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
    CompositionLocalProvider(LocalMediaDuration provides mediaDuration, LocalSheetFeedback provides feedback, LocalAppModel provides model, LocalAddEpisode provides addEpisodeAction, LocalPlaybackStarted provides playbackStartedAction) {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val height = (maxHeight - 8.dp).coerceAtLeast(72.dp)
            BottomSheetScaffold(
                scaffoldState = sheet,
                // The default 640dp sheet can straddle a book hinge even on a wide display.
                sheetMaxWidth = maxWidth,
                sheetPeekHeight = peek,
                sheetSwipeEnabled = episode != null && !contextual,
                sheetDragHandle = null,
                sheetContent = {
                    playback.value?.let { current ->
                        Column(Modifier.fillMaxWidth().height(height).then(if (expanded) Modifier.statusBarsPadding() else Modifier).graphicsLayer { translationY = predictiveProgress * 24.dp.toPx() }) {
                            if (!expanded && !contextual) MiniPlayer(current, session, model, expand = expandMiniPlayer, openPlaylist = openActivePlaylist)
                            else if (!contextual) {
                                Box(Modifier.fillMaxWidth().height(20.dp), contentAlignment = Alignment.Center) { HorizontalDivider(Modifier.width(32.dp), thickness = 4.dp, color = MaterialTheme.colorScheme.outline) }
                                val episode = page?.takeIf { it.startsWith("episode:") }?.substringAfter(':')
                                val episodeTitle = remember(episode) { CollapsingTitle() }
                                var episodeData by remember(episode) { mutableStateOf<ScreenData?>(null) }
                                LaunchedEffect(revision, episode) { episodeData = episode?.let { withContext(Dispatchers.IO) { ScreenData.read(session.db, "episode:$it") } } }
                                Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                                    if (page != null) ActionIcon(R.drawable.ic_back, stringResource(R.string.back)) { pages = pages.dropLast(1) }
                                    Text(if (page == null) stringResource(R.string.now_playing_playlist, current.playlistName) else if (page.startsWith("episode:")) (if (episodeTitle.headlineVisible) null else episodeData?.episodes?.firstOrNull()?.get("title") as? String) ?: stringResource(R.string.episode) else stringResource(if (page == "chapters") R.string.chapters else R.string.entries), Modifier.weight(1f).semantics { heading() }, maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis, style = MaterialTheme.typography.titleMedium)
                                    UndoAction()
                                    ActionIcon(R.drawable.ic_collapse, stringResource(R.string.collapse_player)) { pages = emptyList(); scope.launch { sheet.bottomSheetState.partialExpand() } }
                                    if (episodeData != null) EpisodeOverflow(episodeData!!, session)
                                }
                                when {
                                    page?.startsWith("episode:") == true -> DetailColumn {
                                        episodeData?.let { CompositionLocalProvider(LocalCollapsingTitle provides episodeTitle) { EpisodeDetail(it, session) } }
                                    }
                                    page == "chapters" -> DetailColumn {
                                        ChapterPage(current, session, model) { pages = emptyList() }
                                    }
                                    page == "entries" -> DetailColumn {
                                        PlayerEntries(current, session, model, revision, openEpisode = { pages = pages + "episode:$it" }) { pages = emptyList() }
                                    }
                                    else -> NowPlaying(current, session, model) { pages = listOf(if (it == "episode") "episode:${current.metadata.episodeId}" else it) }
                                }
                            }
                        }
                    }
                },
                snackbarHost = { if (feedback.openSheets == 0) FeedbackSnackbarHost(snackbar, Modifier.imePadding()) }
            ) { padding -> Box(Modifier.fillMaxSize().padding(bottom = padding.calculateBottomPadding())) { content() } }
            // Register on expansion, after the current tab’s stack handlers, including restored tabs.
            key(expanded) {
                PredictiveBackHandler(enabled = addEpisodes == null && expanded) { events ->
                    try {
                        events.collect { predictiveProgress = it.progress }
                        if (page != null) pages = pages.dropLast(1) else sheet.bottomSheetState.partialExpand()
                    } finally { predictiveProgress = 0f }
                }
            }
            addEpisodes?.let { episodes -> AddSheet(episodes, session, model, onDismiss = { addEpisodes = null }) }
        }
    }
}

@Composable
internal fun MiniPlayer(now: PlaybackUi, session: Session, model: AppModel, expand: () -> Unit, openPlaylist: () -> Unit) {
    val currentExpand by rememberUpdatedState(expand)
    val accessible = stringResource(R.string.open_now_playing, now.metadata.podcast ?: stringResource(R.string.app_name), now.metadata.title ?: stringResource(R.string.metadata_pending))
    val seekBack = remember(model, now.position) { { model.seek(model.currentPlaybackPosition(now.position) - 15) } }
    val seekForward = remember(model, now.position) { { model.seek(model.currentPlaybackPosition(now.position) + 30) } }
    // Keep taps on the player background, with one accessible Open Now Playing target.
    // A clickable parent would merge identity/transport descriptions into another focus stop.
    Column(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.surfaceContainerHigh).height(72.dp).pointerInput(Unit) { detectTapGestures(onTap = { currentExpand() }) }.semantics(mergeDescendants = false) { isTraversalGroup = true }) {
        Row(Modifier.weight(1f).align(Alignment.CenterHorizontally).widthIn(max = 560.dp).fillMaxWidth().padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            ActionTooltip(stringResource(R.string.open_player)) {
                Box(Modifier.size(48.dp).semantics { traversalIndex = 0f }.iconControlSemantics(accessible, action = expand).clickable(onClick = expand), contentAlignment = Alignment.Center) {
                    ArtworkImage(session, now.artwork, 48.dp, placeholderTitle = now.metadata.podcast)
                }
            }
            Row(Modifier.weight(1f).semantics { isTraversalGroup = true; traversalIndex = 1f }, horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
                SkipButton(false, false, seekBack)
                val actionLabel = stringResource(if (now.error) R.string.retry_playback else if (now.buffering) R.string.buffering else if (now.playing) R.string.pause else R.string.play)
                ActionTooltip(actionLabel) {
                    FilledTonalIconButton(onClick = model::togglePlayback, modifier = Modifier.size(48.dp).iconControlSemantics(actionLabel, action = model::togglePlayback), colors = if (now.error) IconButtonDefaults.filledTonalIconButtonColors(containerColor = MaterialTheme.colorScheme.errorContainer, contentColor = MaterialTheme.colorScheme.onErrorContainer) else IconButtonDefaults.filledTonalIconButtonColors()) {
                        if (now.buffering) CircularProgressIndicator(Modifier.size(24.dp).clearAndSetSemantics {}, strokeWidth = 2.dp)
                        else Icon(painterResource(if (now.error) R.drawable.ic_retry else if (now.playing) R.drawable.ic_pause else R.drawable.ic_play), null)
                    }
                }
                SkipButton(true, false, seekForward)
            }
            ActionIcon(R.drawable.ic_playlists, pluralStringResource(R.plurals.active_playlist_next, now.activeNextCount, now.activePlaylistName, now.activeNextCount), modifier = Modifier.semantics { traversalIndex = 2f }, action = openPlaylist)
        }
        MiniPlayerProgressBar(now.metadata.episodeId, now.position, now.duration, model)
    }
}

@Composable
internal fun MiniPlayerProgressBar(episodeId: String, fallbackPosition: Double, fallbackDuration: Double?, model: AppModel) {
    val progress by model.playbackProgress.collectAsStateWithLifecycle()
    val position = if (progress.episodeId == episodeId) progress.position else fallbackPosition
    val total = if (progress.episodeId == episodeId) (progress.duration ?: fallbackDuration) else fallbackDuration
    val progressLabel = stringResource(R.string.playback_position)
    LinearProgressIndicator(
        trackColor = MaterialTheme.colorScheme.outline,
        progress = { (position / (total ?: Double.MAX_VALUE)).toFloat().coerceIn(0f, 1f) },
        modifier = Modifier.fillMaxWidth().height(2.dp).semantics { contentDescription = progressLabel; stateDescription = duration(position) }
    )
}

@Composable
private fun NowPlaying(now: PlaybackUi, session: Session, model: AppModel, open: (String) -> Unit) {
    var speed by rememberSaveable { mutableStateOf(false) }
    var sleep by rememberSaveable { mutableStateOf(false) }
    val identity = stringResource(R.string.now_playing_identity, now.metadata.podcast ?: stringResource(R.string.app_name), now.metadata.title ?: stringResource(R.string.metadata_pending))
    val compact = compactHeight() || androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2().windowPosture.isTabletop
    PlayerLayout(artwork = { size ->
        Box(Modifier.semantics { contentDescription = identity }) { ArtworkImage(session, now.artwork, size, placeholderTitle = now.metadata.podcast) }
    }) {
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
        Box {
            Row(Modifier.fillMaxWidth().padding(vertical = if (compact) 0.dp else 12.dp), horizontalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically) {
                SkipButton(false, true) { model.seek(model.currentPlaybackPosition(now.position) - 15) }
                val playLabel = stringResource(if (now.error) R.string.retry_playback else if (now.playing) R.string.pause else R.string.play)
                ActionTooltip(playLabel) { FilledIconButton(onClick = model::togglePlayback, modifier = Modifier.width(112.dp).height(if (compact) 64.dp else 88.dp).iconControlSemantics(playLabel, action = model::togglePlayback), shape = MaterialTheme.shapes.extraLarge) { Icon(painterResource(if (now.error) R.drawable.ic_retry else if (now.playing) R.drawable.ic_pause else R.drawable.ic_play), null, Modifier.size(40.dp)) } }
                SkipButton(true, true) { model.seek(model.currentPlaybackPosition(now.position) + 30) }
            }
        }
        if (now.buffering) Box { Text(stringResource(R.string.buffering), style = MaterialTheme.typography.bodySmall) }
        FlowRow(Modifier.fillMaxWidth().padding(horizontal = 8.dp), maxItemsInEachRow = if (compact && androidx.compose.ui.platform.LocalDensity.current.fontScale < 1.5f) 4 else 2,
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val speedLabel = stringResource(R.string.speed_accessibility, speedSetting(now.speed.toDouble()))
            LabelledAction(R.drawable.ic_speed, speedSetting(now.speed.toDouble()), accessibilityLabel = speedLabel) { speed = true }
            SleepAction(now, model) { sleep = true }
            LabelledAction(R.drawable.ic_episode, stringResource(R.string.episode)) { open("episode") }
            if (now.metadata.chapters.isNotEmpty()) LabelledAction(R.drawable.ic_chapters, stringResource(R.string.chapters)) { open("chapters") }
            LabelledAction(R.drawable.ic_entries, stringResource(R.string.entries_next, now.nextCount),
                accessibilityLabel = stringResource(R.string.entries_accessibility, now.nextCount)) { open("entries") }
            if (now.metadata.chapters.isNotEmpty()) Spacer(Modifier.weight(1f))
        }
    }
    if (speed) EditorSheet(stringResource(R.string.episode_speed), { speed = false }) {
        ChoiceRows(PlaybackSpeeds.map { it to speedSetting(it) }, PlaybackSpeeds.firstOrNull { kotlin.math.abs(it - now.speed) < .001 } ?: now.speed.toDouble()) { model.speed(it.toFloat()) }
    }
    if (sleep) SleepDialog(now, model) { sleep = false }
}

/** Work in the player's coordinates. The navigation rail, status bar and sheet
 * header are outside this layout, but WindowManager reports the hinge in window pixels. */
@Composable
internal fun PlayerLayout(artwork: @Composable (Dp) -> Unit, controls: @Composable () -> Unit) {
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
                ArtworkPane(Modifier.fillMaxWidth().height(above), artwork)
                Spacer(Modifier.height(below - above))
                ControlPane(Modifier.fillMaxWidth().weight(1f), controls)
            }
        } else if (vertical != null || maxWidth >= 760.dp) {
            val left = vertical?.let { with(density) { it.left.toDp() } } ?: maxWidth / 2
            val right = vertical?.let { with(density) { it.right.toDp() } } ?: left
            // Use physical offsets for hinge coordinates, including in RTL windows.
            val controlsLeft = maxWidth - right < 320.dp && left > maxWidth - right
            val first = Modifier.align(androidx.compose.ui.AbsoluteAlignment.CenterLeft).width(left).fillMaxHeight()
            val second = Modifier.align(androidx.compose.ui.AbsoluteAlignment.CenterLeft).absoluteOffset(x = right).width(maxWidth - right).fillMaxHeight()
            ArtworkPane(if (controlsLeft) second else first, artwork)
            ControlPane(if (controlsLeft) first else second, controls)
        } else {
            StackedPlayer(artwork, controls)
        }
    }
}

@Composable
private fun ArtworkPane(modifier: Modifier, artwork: @Composable (Dp) -> Unit) {
    BoxWithConstraints(modifier.padding(16.dp), contentAlignment = Alignment.Center) {
        artwork(minOf(maxWidth, maxHeight, 400.dp))
    }
}

@Composable
private fun ControlPane(modifier: Modifier, controls: @Composable () -> Unit) {
    BoxWithConstraints(modifier, contentAlignment = Alignment.Center) {
        val gap = if (maxHeight < 360.dp) 4.dp else 16.dp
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
        SubcomposeLayout(Modifier.widthIn(max = 560.dp).fillMaxSize().verticalScroll(rememberScrollState())) { constraints ->
            val width = constraints.maxWidth
            val viewport = viewportHeight.roundToPx()
            val inset = 12.dp.roundToPx()
            val gap = 16.dp.roundToPx()
            val controlGroup = subcompose("controls") {
                Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(16.dp)) { controls() }
            }.single().measure(Constraints(maxWidth = width))
            val cap = minOf((width - 32.dp.roundToPx()).coerceAtLeast(0), 320.dp.roundToPx(), (viewport * .45f).toInt())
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

@Composable private fun ChapterSeek(now: PlaybackUi, model: AppModel) {
    val progress by model.playbackProgress.collectAsStateWithLifecycle()
    val position = if (progress.episodeId == now.metadata.episodeId) progress.position else now.position
    val rawDuration = if (progress.episodeId == now.metadata.episodeId) (progress.duration ?: now.duration) else now.duration
    var dragging by remember { mutableStateOf<Float?>(null) }
    val seekLabel = stringResource(R.string.seek)
    val duration = (rawDuration ?: 1.0).coerceAtLeast(1.0).toFloat()
    val timeLabel = stringResource(R.string.seek_time, duration((dragging ?: position.toFloat()).toDouble()), duration(duration.toDouble()))
    Column(Modifier.fillMaxWidth().padding(horizontal = 24.dp)) {
        Box {
            val colors = SliderDefaults.colors(inactiveTrackColor = MaterialTheme.colorScheme.outline)
            Slider(
                colors = colors,
                value = dragging ?: position.toFloat().coerceIn(0f, duration),
                onValueChange = { dragging = it },
                onValueChangeFinished = { dragging?.let { model.seek(it.toDouble()) }; dragging = null },
                valueRange = 0f..duration,
                enabled = rawDuration != null,
                track = { state ->
                    SliderDefaults.Track(
                        sliderState = state, colors = colors, enabled = rawDuration != null,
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
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(duration(position), style = MaterialTheme.typography.bodySmall)
            Text(stringResource(R.string.remaining, duration(((rawDuration ?: position) - position).coerceAtLeast(0.0))), style = MaterialTheme.typography.bodySmall)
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

@Composable private fun RowScope.SleepAction(now: PlaybackUi, model: AppModel, onClick: () -> Unit) {
    val sleepText = sleepLabel(now, model)
    LabelledAction(
        R.drawable.ic_sleep,
        sleepText,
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

@Composable private fun SleepDialog(now: PlaybackUi, model: AppModel, close: () -> Unit) {
    val drafts = LocalFormDrafts.current
    var minutes by rememberDraftText("sleep/minutes", "30")
    val value = NumberInput.parse(minutes)
    val valid = value != null && value in 1.0..1440.0
    fun submit() { if (valid) { model.sleep(SleepTimer.Until(SystemClock.elapsedRealtime() + (value * 60_000).toLong())); drafts.clear("sleep/"); close() } }
    EditorSheet(stringResource(R.string.sleep), close, done = ::submit, doneEnabled = valid, doneLabel = R.string.sleep_duration_start) {
        if (now.sleep != null) Text(sleepLabel(now, model))
        OutlinedTextField(value = minutes, onValueChange = { minutes = it }, label = { Text(stringResource(R.string.sleep_duration)) }, singleLine = true,
            isError = !valid, supportingText = if (!valid) ({ InlineError(stringResource(R.string.sleep_duration_error)) }) else null,
            keyboardOptions = androidx.compose.foundation.text.KeyboardOptions(keyboardType = androidx.compose.ui.text.input.KeyboardType.Decimal, imeAction = androidx.compose.ui.text.input.ImeAction.Done),
            keyboardActions = androidx.compose.foundation.text.KeyboardActions(onDone = { submit() }), modifier = Modifier.widthIn(max = 280.dp).fillMaxWidth())
        if (now.metadata.chapters.isNotEmpty()) ContentTextButton(onClick = { model.sleep(PlaybackPolicy.chapterSleep(now.metadata.chapters, model.currentPlaybackPosition(now.position))); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.end_chapter)) }
        ContentTextButton(onClick = { model.sleep(SleepTimer.EpisodeEnd); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.end_episode)) }
        if (now.sleep != null) ContentTextButton(onClick = { model.sleep(null); drafts.clear("sleep/"); close() }) { Text(stringResource(R.string.cancel_sleep)) }
    }
}

@Composable private fun ChapterPage(now: PlaybackUi, session: Session, model: AppModel, started: () -> Unit) {
    LazyColumn {
        if (now.metadata.chapters.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(R.string.no_chapters) }
        items(now.metadata.chapters, key = { it.start }, contentType = { "chapter" }) { chapter ->
            ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), modifier = Modifier.clickable { model.seek(chapter.start); started() }, headlineContent = { Text(chapter.title, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }, supportingContent = { Text(duration(chapter.start)) }, leadingContent = { ArtworkImage(session, chapter.artwork?.url ?: now.metadata.episodeArtwork ?: now.metadata.podcastArtwork, placeholderTitle = now.metadata.podcast) })
        }
    }
}

@Composable private fun PlayerEntries(now: PlaybackUi, session: Session, model: AppModel, revision: Long, openEpisode: (String) -> Unit, started: () -> Unit) {
    var data by remember { mutableStateOf<ScreenData?>(null) }
    LaunchedEffect(revision, now.playlistId) { data = withContext(Dispatchers.IO) { ScreenData.read(session.db, "playlist:${now.playlistId}") } }
    val loaded = data ?: return
    val playlist = loaded.playlistsById[now.playlistId] ?: return
    EntryList(playlist, loaded, session, openEpisode, header = {
        item(key = "switch-header", contentType = "section") { Section(stringResource(R.string.switch_playlist)) }
        items(loaded.state.playlists, key = { "playlist:${it.id}" }, contentType = { "playlist" }) { target ->
            ListItem(
                colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
                headlineContent = { Text(target.name, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) },
                supportingContent = { Text(pluralStringResource(R.plurals.entry_count, target.entries.size, target.entries.size)) },
                trailingContent = {
                    if (target.id != loaded.state.activePlaylistId) {
                        val label = stringResource(R.string.switch_to_playlist, target.name)
                        ContentTextButton(
                            onClick = { model.switchPlaylist(target.id); started() },
                            modifier = Modifier.semantics { contentDescription = label }
                        ) { Text(stringResource(R.string.switch_playlist)) }
                    } else Text(stringResource(R.string.active), style = MaterialTheme.typography.bodyMedium)
                }
            )
        }
        item(key = "entries-header", contentType = "section") { Section(stringResource(R.string.entries)) }
    })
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
    FeedbackSheet(modifier = historyShortcuts(model), onDismissRequest = { if (!submitting) dismiss() }, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        val screen = androidx.compose.ui.platform.LocalWindowInfo.current.containerSize.height
        val density = androidx.compose.ui.platform.LocalDensity.current
        val height = with(density) { screen.toDp() * 0.75f } - 24.dp - WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
        Column(Modifier.fillMaxWidth().heightIn(max = height.coerceAtLeast(200.dp)).padding(horizontal = 16.dp)) {
            Text(stringResource(R.string.add_to_playlist), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            Text(episodeTitle ?: pluralStringResource(R.plurals.episode_count, ids.size, ids.size),
                style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
            LazyColumn(Modifier.weight(1f, fill = false)) {
                items(state.playlists, key = { it.id }, contentType = { "playlist" }) { playlist ->
                    ChoiceRows(listOf(playlist.id as String? to if (playlist.id == state.activePlaylistId) stringResource(R.string.m4_active_target, playlist.name) else playlist.name), target, enabled = !submitting) { target = it; rejected = null }
                }
                item(key = "new-playlist", contentType = "new-playlist") { ChoiceRows(listOf(null to stringResource(R.string.new_playlist)), target, enabled = !submitting) { target = null; rejected = null } }
                if (target == null) item(key = "new-playlist-name", contentType = "input") {
                    var fieldValue by rememberDraftFieldValue(draftPrefix + "name", name)
                    OutlinedTextField(fieldValue, { if (!submitting) { fieldValue = it; name = it.text; interacted = "true"; rejected = null } }, label = { Text(stringResource(R.string.m4_name)) }, readOnly = submitting, isError = shownProblem != null,
                    supportingText = shownProblem?.let { error -> ({ InlineError(playlistProblem(error, name, state.playlists.map { it.name })) }) }, modifier = Modifier.fillMaxWidth().then(FocusedInputModifier()), singleLine = true) }
            }
            val owner = LocalSheetSnackbar.current?.id
            CommitActions(Modifier.padding(vertical = 16.dp), gap = 24.dp) {
                if (target == null && name.isNotEmpty()) TextButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !submitting, onClick = {
                    // Keep this sheet open so its Undo remains in the reserved feedback region.
                    model.discardDraft(drafts, draftPrefix, feedbackSheet = owner, restored = {
                        if (model.feedbackSheet != owner) model.restorePlaylistDraft.value = OneShotEvent(ids)
                    })
                }) { Text(stringResource(R.string.discard_draft)) }
                for ((placement, label) in listOf(Placement.Next to R.string.play_next, Placement.Last to R.string.play_last)) FilledTonalButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !submitting && problem == null, onClick = {
                    val submittedDraft = drafts.snapshot(draftPrefix)
                    submitting = true
                    model.addSeveral(ids, target, name.takeIf { target == null }, placement) { success, error ->
                        submitting = false
                        if (success) { if (drafts.clearIfUnchanged(draftPrefix, submittedDraft)) added() }
                        else rejected = error
                    }
                }) { Text(stringResource(label)) }
            }
        }
    }
}
