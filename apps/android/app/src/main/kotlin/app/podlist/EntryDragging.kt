package app.podlist

import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.zIndex
import androidx.compose.ui.semantics.*
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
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
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive

// Preserve the former 24 px per 16 ms maximum across display refresh rates.
// Limit a delayed frame to two old steps so a stall cannot skip several rows.
internal fun dragScrollPixels(fraction: Float, elapsedNanos: Long): Float =
    fraction.coerceIn(-1f, 1f) * 24f * (elapsedNanos.coerceIn(0L, 32_000_000L) / 16_000_000f)

@Stable
internal class EntryDragState(val list: LazyListState) {
    var viewportTop by mutableFloatStateOf(0f)
    var source by mutableStateOf<String?>(null)
    var pointer by mutableFloatStateOf(0f)
    var boundary by mutableIntStateOf(-1)
    var grabOffset by mutableFloatStateOf(0f)
    var sourceTop by mutableFloatStateOf(0f)
    var retained by mutableStateOf<String?>(null)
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
internal fun EntryList(playlist: Playlist, data: ScreenData, session: Session, openEpisode: (String) -> Unit, header: (@Composable () -> Unit)? = null, reveal: Reveal? = null, swipeSettings: EpisodeSwipeSettings? = null, revealConsumed: () -> Unit = {}) {
    val model = LocalAppModel.current
    val playback = model.playback.collectAsStateWithLifecycle()
    val playingEpisode by remember(playback, playlist.id) {
        derivedStateOf { playback.value?.takeIf { it.playing && it.playlistId == playlist.id }?.metadata?.episodeId }
    }
    val entryIds = remember(playlist.entries) { playlist.entries.map { it.episodeId } }
    val entryIdSet = remember(entryIds) { entryIds.toHashSet() }
    val list = rememberBrowsingListState("entries:${playlist.id}", if (header == null) entryIds else null)
    val drag = remember(list) { EntryDragState(list) }
    val episodesById = data.episodesById
    val entryIndexById = remember(playlist.entries) {
        HashMap<String, Int>(playlist.entries.size * 2).apply {
            playlist.entries.forEachIndexed { idx, entry -> put(entry.episodeId, idx) }
        }
    }
    drag.entryIndexById = entryIndexById
    val edge = with(androidx.compose.ui.platform.LocalDensity.current) { 64.dp.toPx() }
    var revealed by rememberSaveable { mutableStateOf<Long?>(null) }
    LaunchedEffect(reveal?.token, playlist.entries) {
        if (revealed == reveal?.token) return@LaunchedEffect
        val target = reveal?.takeIf { it.route == "playlist:${playlist.id}" }?.episode
        val index = target?.let { entryIndexById[it] } ?: -1
        if (index >= 0) {
            drag.retained = target
            revealed = reveal?.token
            list.scrollToItem(index + if (header == null) 0 else 1)
            revealConsumed()
        }
    }
    LaunchedEffect(drag.retained) {
        if (drag.retained != null) { delay(1800); drag.retained = null }
    }
    val dragged = drag.source
    val currentPlaylist by rememberUpdatedState(playlist)
    LaunchedEffect(dragged, edge) {
        if (dragged == null) return@LaunchedEffect
        var previous = withFrameNanos { it }
        while (drag.source == dragged) {
            val frame = withFrameNanos { it }
            if (drag.source != dragged) break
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
    val cursorLabelText = stringResource(if (playingEpisode != null && playlist.cursor == playingEpisode) R.string.cursor_now else R.string.cursor_here)
    CompositionLocalProvider(LocalEntryDrag provides drag) {
        LazyColumn(state = list, modifier = Modifier.fillMaxSize().listSelectionKeys(selection).onGloballyPositioned { drag.viewportTop = it.positionInWindow().y }) {
            if (header != null) item(key = "player-header", contentType = "section") { header() }
            if (playlist.entries.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(R.string.no_entries, R.string.find_episodes) { model.requestReveal(Reveal("search")) } }
            itemsIndexed(playlist.entries, key = { _, entry -> entry.episodeId }, contentType = { _, _ -> "entry" }) { index, entry ->
                val focus = remember { FocusRequester() }
                val moving by remember(drag, entry.episodeId) { derivedStateOf { drag.source == entry.episodeId } }
                val marked by remember(drag, entry.episodeId) { derivedStateOf { drag.retained == entry.episodeId } }
                val showTopDrop by remember(drag, index) { derivedStateOf { drag.source != null && drag.boundary == index } }
                val showBottomDrop by remember(drag, index, playlist.entries.size) {
                    derivedStateOf { drag.source != null && index == playlist.entries.lastIndex && drag.boundary == playlist.entries.size }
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
                Column(Modifier.animateItem().fillMaxWidth().zIndex(if (moving) 1f else 0f).graphicsLayer {
                    if (moving) {
                        val top = list.layoutInfo.visibleItemsInfo.find { it.key == entry.episodeId }?.offset?.toFloat() ?: drag.sourceTop
                        translationY = drag.pointer - drag.grabOffset - top
                        shadowElevation = 8.dp.toPx()
                    } else { translationY = 0f; shadowElevation = 0f }
                }.background(if (selected) MaterialTheme.colorScheme.secondaryContainer else if (current) MaterialTheme.colorScheme.surfaceTint.copy(alpha = .05f) else androidx.compose.ui.graphics.Color.Transparent)
                    .background(if (selected) androidx.compose.ui.graphics.Color.Transparent else highlight)
                    .drawBehind { if (current) drawRect(indicator, size = androidx.compose.ui.geometry.Size(3.dp.toPx(), size.height)) }
                    .semantics { if (current) stateDescription = cursorLabelText; if (marked) { stateDescription = movedLabel; liveRegion = LiveRegionMode.Polite } }) {
                    if (showTopDrop) HorizontalDivider(thickness = 3.dp, color = MaterialTheme.colorScheme.primary)
                    if (row == null) Hint(stringResource(R.string.metadata_pending))
                    else EpisodeRow(row, data, session, entry.position, playlist.id, entryLabel = cursorLabelText.takeIf { current },
                        pauseEntry = if (playingEpisode == entry.episodeId) ({ model.pauseEntry(playlist.id, entry.episodeId) }) else null,
                        rowModifier = Modifier.focusRequester(focus), entryIndex = index, entryPlaylistObj = playlist,
                        swipeSettings = swipeSettings, onClick = openRow)
                    if (showBottomDrop) HorizontalDivider(thickness = 3.dp, color = MaterialTheme.colorScheme.primary)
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
            drag.source = episode
            drag.pointer = handleTop - drag.viewportTop + offset.y
            drag.sourceTop = drag.list.layoutInfo.visibleItemsInfo.find { it.key == episode }?.offset?.toFloat() ?: drag.pointer
            drag.grabOffset = drag.pointer - drag.sourceTop
            drag.locate(currentPlaylist)
        }, onDrag = { change, amount -> change.consume(); drag.pointer += amount.y; drag.locate(currentPlaylist) }, onDragEnd = {
            val sourceIndex = drag.entryIndexById[episode] ?: currentPlaylist.entries.indexOfFirst { it.episodeId == episode }
            val boundary = drag.boundary
            if (sourceIndex < 0 || boundary !in 0..currentPlaylist.entries.size) {
                model.messages.trySend(AppMessage(R.string.entry_move_stale, feedbackSheet = model.feedbackSheet))
            } else {
                val destination = if (sourceIndex < boundary) boundary - 1 else boundary
                if (sourceIndex != destination) model.moveEntry(playlist.id, episode, destination) {
                    if (scope.isActive) {
                        haptic.performHapticFeedback(androidx.compose.ui.hapticfeedback.HapticFeedbackType.TextHandleMove)
                        drag.retained = episode
                    }
                }
            }
            drag.source = null; drag.boundary = -1; pin?.release(); pin = null
        }, onDragCancel = { drag.source = null; drag.boundary = -1; pin?.release(); pin = null })
    }
    val dragLabel = stringResource(R.string.drag_entry)
    val up = stringResource(R.string.move_up)
    val down = stringResource(R.string.move_down)
    Box(modifier.size(48.dp).semantics {
        contentDescription = dragLabel
        customActions = listOf(
            CustomAccessibilityAction(up) { val index = if (currentIndex >= 0) currentIndex else drag.entryIndexById[episode] ?: playlist.entries.indexOfFirst { it.episodeId == episode }; if (index > 0) { model.moveEntry(playlist.id, episode, index - 1); true } else false },
            CustomAccessibilityAction(down) { val index = if (currentIndex >= 0) currentIndex else drag.entryIndexById[episode] ?: playlist.entries.indexOfFirst { it.episodeId == episode }; if (index in 0 until playlist.entries.lastIndex) { model.moveEntry(playlist.id, episode, index + 1); true } else false }
        )
    }, contentAlignment = androidx.compose.ui.Alignment.Center) {
        Icon(androidx.compose.ui.res.painterResource(R.drawable.ic_drag), null)
    }
}
