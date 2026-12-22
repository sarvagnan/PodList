package app.podlist

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.zIndex
import androidx.compose.ui.semantics.*
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.LocalPinnableContainer
import androidx.compose.ui.layout.PinnableContainer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.podlist.data.EpisodeSwipeSettings
import app.podlist.domain.Playlist
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.isActive

// Preserve the former 24 px per 16 ms maximum across display refresh rates.
// Limit a delayed frame to two old steps so a stall cannot skip several rows.
internal fun dragScrollPixels(fraction: Float, elapsedNanos: Long): Float =
    fraction.coerceIn(-1f, 1f) * 24f * (elapsedNanos.coerceIn(0L, 32_000_000L) / 16_000_000f)

/** The order shown from a drop until the database delivers it. It covers the orders it was dropped
 * on, including earlier drops still being saved. Any other order is news and wins. */
internal data class PendingOrder(val order: List<String>, val covers: Set<List<String>>) {
    companion object {
        fun drop(committed: List<String>, earlier: PendingOrder?, episode: String, destination: Int): PendingOrder {
            val shown = shown(committed, earlier)
            val order = shown.toMutableList().apply { remove(episode); add(destination.coerceIn(0, size), episode) }
            return PendingOrder(order, earlier?.takeIf { committed in it.covers }?.let { it.covers + setOf(it.order) }.orEmpty() + setOf(committed))
        }
        fun shown(committed: List<String>, pending: PendingOrder?): List<String> =
            if (pending != null && committed in pending.covers) pending.order else committed
    }
}

@Stable
internal class EntryDragState(val list: LazyListState, private val scope: CoroutineScope? = null) {
    var viewportTop by mutableFloatStateOf(0f)
    var source by mutableStateOf<String?>(null)
    var pointer by mutableFloatStateOf(0f)
    var boundary by mutableIntStateOf(-1)
    var grabOffset by mutableFloatStateOf(0f)
    var sourceTop by mutableFloatStateOf(0f)
    var retained by mutableStateOf<String?>(null)
    /** False while a released row settles into its place. */
    var held by mutableStateOf(false)
        private set
    /** How much of the distance between the pointer and the row's own place is still shown. */
    val lift = Animatable(1f)
    var pending by mutableStateOf<PendingOrder?>(null)
    var committed: List<String> = emptyList()
    private var settling: Job? = null

    fun start(episode: String, at: Float) {
        settling?.cancel()
        settling = scope?.launch { lift.snapTo(1f) }
        held = true
        source = episode
        pointer = at
        sourceTop = list.layoutInfo.visibleItemsInfo.find { it.key == episode }?.offset?.toFloat() ?: at
        grabOffset = at - sourceTop
    }
    /** Let go. The row slides from the pointer to its place in whatever order is now shown. */
    fun release() {
        held = false
        boundary = -1
        settling?.cancel()
        settling = scope?.launch {
            lift.animateTo(0f, spring(stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow))
            source = null
        }
        if (scope == null) source = null
    }
    fun reorder(episode: String, destination: Int): PendingOrder {
        // Lazy lists follow the first visible key. Hold the scroll position when that row is the one moving.
        list.requestScrollToItem(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
        return PendingOrder.drop(committed, pending, episode, destination).also { pending = it }
    }
    fun abandon() { settling?.cancel(); held = false; boundary = -1; source = null }
    fun shows(episode: String): Boolean = list.layoutInfo.let { layout ->
        layout.visibleItemsInfo.any { it.key == episode && it.offset >= layout.viewportStartOffset && it.offset + it.size <= layout.viewportEndOffset }
    }
    var entryIndexById: Map<String, Int> = emptyMap()
    fun locate(playlist: Playlist) {
        val indexMap = entryIndexById
        val rows = list.layoutInfo.visibleItemsInfo.filter { info -> (info.key as? String)?.let { it in indexMap } == true }
        val nearest = rows.minByOrNull { kotlin.math.abs(pointer - (it.offset + it.size / 2f)) } ?: return
        val index = indexMap[nearest.key as? String] ?: playlist.entries.indexOfFirst { it.episodeId == nearest.key }
        boundary = index + if (pointer > nearest.offset + nearest.size / 2f) 1 else 0
    }
}
internal val LocalEntryDrag = staticCompositionLocalOf<EntryDragState?> { null }

@Composable
internal fun EntryList(committed: Playlist, data: ScreenData, session: Session, openEpisode: (String) -> Unit, header: (@Composable () -> Unit)? = null, reveal: Reveal? = null, swipeSettings: EpisodeSwipeSettings? = null, revealConsumed: () -> Unit = {}) {
    val model = LocalAppModel.current
    val playback = model.playback.collectAsStateWithLifecycle()
    // Waiting audio is still this Entry playing, so its row keeps offering Pause.
    val playingEpisode by remember(playback, committed.id) {
        derivedStateOf { playback.value?.takeIf { it.active && it.playlistId == committed.id }?.metadata?.episodeId }
    }
    val buffering by remember(playback) { derivedStateOf { playback.value?.buffering == true } }
    val committedIds = remember(committed.entries) { committed.entries.map { it.episodeId } }
    val list = rememberBrowsingListState("entries:${committed.id}", if (header == null) committedIds else null)
    val scope = rememberCoroutineScope()
    val drag = remember(list) { EntryDragState(list, scope) }
    drag.committed = committedIds
    val pending = drag.pending
    val playlist = remember(committed, pending) {
        val order = PendingOrder.shown(committedIds, pending)
        if (order === committedIds) committed else {
            val entries = committed.entries.associateBy { it.episodeId }
            committed.copy(entries = order.mapNotNull(entries::get))
        }
    }
    LaunchedEffect(pending, committedIds) {
        if (pending == null) return@LaunchedEffect
        // A save that never reports back must not leave the wrong order on screen.
        if (committedIds in pending.covers) delay(5_000)
        drag.pending = null
    }
    val entryIds = remember(playlist.entries) { playlist.entries.map { it.episodeId } }
    val entryIdSet = remember(entryIds) { entryIds.toHashSet() }
    val episodesById = data.episodesById
    val entryIndexById = remember(playlist.entries) {
        HashMap<String, Int>(playlist.entries.size * 2).apply {
            playlist.entries.forEachIndexed { idx, entry -> put(entry.episodeId, idx) }
        }
    }
    drag.entryIndexById = entryIndexById
    LaunchedEffect(entryIndexById) { if (drag.source?.let { it !in entryIndexById } == true) drag.abandon() }
    val edge = with(androidx.compose.ui.platform.LocalDensity.current) { 64.dp.toPx() }
    var revealed by rememberSaveable { mutableStateOf<Long?>(null) }
    LaunchedEffect(reveal?.token, playlist.entries) {
        if (revealed == reveal?.token) return@LaunchedEffect
        val target = reveal?.takeIf { it.route == "playlist:${playlist.id}" }?.episode
        val index = target?.let { entryIndexById[it] } ?: -1
        if (index >= 0) {
            drag.retained = target
            revealed = reveal?.token
            if (!drag.shows(playlist.entries[index].episodeId)) list.scrollToItem(index + if (header == null) 0 else 1)
            revealConsumed()
        }
    }
    LaunchedEffect(drag.retained) {
        if (drag.retained != null) { delay(1800); drag.retained = null }
    }
    // A menu move can send the row out of view. Follow it here instead of leaving this list.
    LaunchedEffect(drag.retained, entryIds) {
        val moved = drag.retained ?: return@LaunchedEffect
        val index = entryIndexById[moved] ?: return@LaunchedEffect
        withFrameNanos { }
        if (drag.source == null && !drag.shows(moved)) list.animateScrollToItem(index + if (header == null) 0 else 1)
    }
    val dragged = drag.source.takeIf { drag.held }
    val currentPlaylist by rememberUpdatedState(playlist)
    LaunchedEffect(dragged, edge) {
        if (dragged == null) return@LaunchedEffect
        var previous = withFrameNanos { it }
        while (drag.held && drag.source == dragged) {
            val frame = withFrameNanos { it }
            if (!drag.held || drag.source != dragged) break
            val info = list.layoutInfo
            val fraction = when {
                drag.pointer < info.viewportStartOffset + edge -> (drag.pointer - info.viewportStartOffset - edge) / edge
                drag.pointer > info.viewportEndOffset - edge -> (drag.pointer - info.viewportEndOffset + edge) / edge
                else -> 0f
            }
            val distance = dragScrollPixels(fraction, frame - previous)
            previous = frame
            if (distance != 0f) {
                drag.sourceTop -= list.scrollBy(distance)
                drag.locate(currentPlaylist)
            }
        }
    }
    val selection = LocalEpisodeSelection.current
    SideEffect {
        if (selection != null) {
            if (selection.order != entryIds) selection.order = entryIds
            val pruned = selection.ids.intersect(entryIdSet)
            if (pruned != selection.ids) selection.ids = pruned
        }
    }
    val cursorLabelText = stringResource(when {
        playingEpisode == null || playlist.cursor != playingEpisode -> R.string.cursor_here
        buffering -> R.string.buffering
        else -> R.string.cursor_now
    })
    CompositionLocalProvider(LocalEntryDrag provides drag) {
        LazyColumn(state = list, modifier = Modifier.fillMaxSize().listSelectionKeys(selection).onGloballyPositioned { drag.viewportTop = it.positionInWindow().y }) {
            if (header != null) item(key = "player-header", contentType = "section") { header() }
            if (playlist.entries.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(R.string.no_entries, R.string.find_episodes) { model.requestReveal(Reveal("search")) } }
            itemsIndexed(playlist.entries, key = { _, entry -> entry.episodeId }, contentType = { _, _ -> "entry" }) { index, entry ->
                val focus = remember { FocusRequester() }
                val moving by remember(drag, entry.episodeId) { derivedStateOf { drag.source == entry.episodeId } }
                val marked by remember(drag, entry.episodeId) { derivedStateOf { drag.retained == entry.episodeId } }
                val showTopDrop by remember(drag, index) { derivedStateOf { drag.held && drag.boundary == index } }
                val showBottomDrop by remember(drag, index, playlist.entries.size) {
                    derivedStateOf { drag.held && index == playlist.entries.lastIndex && drag.boundary == playlist.entries.size }
                }
                val current = playlist.cursor == entry.episodeId
                val selected by remember(selection, entry.episodeId) { derivedStateOf { selection != null && entry.episodeId in selection.ids } }
                val highlight by animateColorAsState(if (marked || moving) MaterialTheme.colorScheme.secondaryContainer else androidx.compose.ui.graphics.Color.Transparent,
                    animationSpec = tween(if (marked || moving) 120 else 900), label = "Entry move highlight")
                val indicator = MaterialTheme.colorScheme.primary
                val movedLabel = if (marked) stringResource(R.string.entry_destination, index + 1, playlist.entries.size) else ""
                val row = episodesById[entry.episodeId]
                LaunchedEffect(marked, playlist.entries, row != null) { if (marked && drag.source == null && row != null) focus.requestFocus() }
                val openRow = remember(openEpisode, entry.episodeId) { { openEpisode(entry.episodeId) } }
                val placement = remember { spring(stiffness = androidx.compose.animation.core.Spring.StiffnessMediumLow, visibilityThreshold = androidx.compose.ui.unit.IntOffset(1, 1)) }
                // The held row places itself from the pointer. Animating it as well would replay the trip.
                Column(Modifier.animateItem(placementSpec = if (moving) null else placement).fillMaxWidth().zIndex(if (moving) 1f else 0f).graphicsLayer {
                    if (moving) {
                        val top = list.layoutInfo.visibleItemsInfo.find { it.key == entry.episodeId }?.offset?.toFloat() ?: drag.sourceTop
                        translationY = (drag.pointer - drag.grabOffset - top) * drag.lift.value
                        shadowElevation = 8.dp.toPx() * drag.lift.value.coerceIn(0f, 1f)
                    } else { translationY = 0f; shadowElevation = 0f }
                }.background(if (selected) MaterialTheme.colorScheme.secondaryContainer else if (current) MaterialTheme.colorScheme.surfaceTint.copy(alpha = .05f) else androidx.compose.ui.graphics.Color.Transparent)
                    .background(if (selected) androidx.compose.ui.graphics.Color.Transparent else highlight)
                    .drawBehind { if (current) drawRect(indicator, size = androidx.compose.ui.geometry.Size(3.dp.toPx(), size.height)) }
                    // Drawn over the rows. A divider in the layout moves everything below it as the target changes.
                    .drawWithContent {
                        drawContent()
                        val line = 3.dp.toPx()
                        if (showTopDrop) drawRect(indicator, size = Size(size.width, line))
                        if (showBottomDrop) drawRect(indicator, Offset(0f, size.height - line), Size(size.width, line))
                    }
                    .semantics { if (current) stateDescription = cursorLabelText; if (marked) { stateDescription = movedLabel; liveRegion = LiveRegionMode.Polite } }) {
                    if (row == null) Hint(stringResource(R.string.metadata_pending))
                    else EpisodeRow(row, data, session, position = entry.position, entryPlaylist = playlist.id, entryLabel = cursorLabelText.takeIf { current },
                        pauseEntry = if (playingEpisode == entry.episodeId) ({ model.pauseEntry(playlist.id, entry.episodeId) }) else null,
                        modifier = Modifier.focusRequester(focus), entryIndex = index, entryPlaylistObj = playlist,
                        swipeSettings = swipeSettings, onClick = openRow)
                }
            }
        }
    }
}

@Composable
internal fun EntryDragHandle(playlist: Playlist, episode: String, entryIndex: Int = -1) {
    val model = LocalAppModel.current
    val haptic = androidx.compose.ui.platform.LocalHapticFeedback.current
    val drag = LocalEntryDrag.current ?: return
    val scope = rememberCoroutineScope()
    val currentPlaylist by rememberUpdatedState(playlist)
    val currentIndex by rememberUpdatedState(entryIndex)
    val container = LocalPinnableContainer.current
    var pin by remember { mutableStateOf<PinnableContainer.PinnedHandle?>(null) }
    var handleTop by remember { mutableFloatStateOf(0f) }
    DisposableEffect(Unit) { onDispose { pin?.release() } }
    val modifier = Modifier.onGloballyPositioned { handleTop = it.positionInWindow().y }.pointerInput(episode, drag) {
        detectDragGestures(onDragStart = { offset ->
            haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
            pin = container?.pin()
            drag.start(episode, handleTop - drag.viewportTop + offset.y)
            drag.locate(currentPlaylist)
        }, onDrag = { change, amount -> change.consume(); drag.pointer += amount.y; drag.locate(currentPlaylist) }, onDragEnd = {
            val sourceIndex = drag.entryIndexById[episode] ?: currentPlaylist.entries.indexOfFirst { it.episodeId == episode }
            val boundary = drag.boundary
            if (sourceIndex < 0 || boundary !in 0..currentPlaylist.entries.size) {
                model.messages.trySend(AppMessage(R.string.entry_move_stale, feedbackSheet = model.feedbackSheet))
            } else {
                val destination = if (sourceIndex < boundary) boundary - 1 else boundary
                if (sourceIndex != destination) {
                    val dropped = drag.reorder(episode, destination)
                    model.moveEntry(playlist.id, episode, destination, failed = { if (drag.pending === dropped) drag.pending = null }) {
                        if (scope.isActive) {
                            haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                            drag.retained = episode
                        }
                    }
                }
            }
            drag.release(); pin?.release(); pin = null
        }, onDragCancel = { drag.release(); pin?.release(); pin = null })
    }
    val dragLabel = stringResource(R.string.drag_entry)
    val up = stringResource(R.string.move_up)
    val down = stringResource(R.string.move_down)
    Box(modifier.size(48.dp).semantics {
        contentDescription = dragLabel
        customActions = listOf(
            CustomAccessibilityAction(up) { val index = if (currentIndex >= 0) currentIndex else drag.entryIndexById[episode] ?: playlist.entries.indexOfFirst { it.episodeId == episode }; if (index > 0) { model.moveEntry(playlist.id, episode, index - 1) { drag.retained = episode }; true } else false },
            CustomAccessibilityAction(down) { val index = if (currentIndex >= 0) currentIndex else drag.entryIndexById[episode] ?: playlist.entries.indexOfFirst { it.episodeId == episode }; if (index in 0 until playlist.entries.lastIndex) { model.moveEntry(playlist.id, episode, index + 1) { drag.retained = episode }; true } else false }
        )
    }, contentAlignment = androidx.compose.ui.Alignment.Center) {
        Icon(androidx.compose.ui.res.painterResource(R.drawable.ic_drag), null)
    }
}
