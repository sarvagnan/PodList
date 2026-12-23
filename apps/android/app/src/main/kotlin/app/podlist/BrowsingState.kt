package app.podlist

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import app.podlist.domain.BrowsingContext
import app.podlist.domain.ScrollAnchor
import app.podlist.domain.restoredScrollIndex
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.first

@Stable
internal class BrowsingState(initial: BrowsingContext) {
    var context by mutableStateOf(initial)
    val focusedRoutes = initial.stacks.flatMap { (destination, stack) -> stack.map { "$destination/$it" } }.toMutableSet()
}

internal val LocalBrowsingState = staticCompositionLocalOf<BrowsingState?> { null }
internal val LocalBrowsingRoute = staticCompositionLocalOf { "" }

// A taller viewport can pull earlier rows into view at the end of the list.
// Keep one return position until a scroll or a change of results supersedes it.
private data class EpisodePosition(val viewport: IntSize, val index: Int, val offset: Int)

@Composable
internal fun EpisodeResults(
    list: LazyListState, keys: List<String>, modifier: Modifier, content: LazyListScope.() -> Unit,
) {
    BoxWithConstraints(modifier, propagateMinConstraints = true) {
        // Absorb small increases in height below the last row. Otherwise the list
        // pulls earlier rows into view, then jumps again as the insets settle.
        val density = LocalDensity.current
        val bottom = remember(list, keys, constraints.maxHeight, density) {
            val previous = list.layoutInfo
            val last = previous.visibleItemsInfo.lastOrNull()
            if (last == null || last.index != keys.lastIndex || !list.canScrollBackward ||
                previous.viewportSize.height == constraints.maxHeight) 0.dp
            else {
                val excess = constraints.maxHeight - (last.offset + last.size)
                with(density) { excess.toDp().coerceIn(0.dp, 64.dp) }
            }
        }
        LazyColumn(state = list, contentPadding = PaddingValues(bottom = bottom), content = content)
    }
    // On larger resizes, avoid leaving a large blank area. Restore the earlier
    // offset on return if the reader hasn't scrolled in the meantime.
    LaunchedEffect(list, keys) {
        var previous: EpisodePosition? = null
        var beforeClamp: EpisodePosition? = null
        // The window can change before the navigation bar and keyboard insets
        // settle. Follow actual list measurements through those intermediate sizes.
        snapshotFlow {
            val layout = list.layoutInfo
            if (list.isScrollInProgress || layout.totalItemsCount == 0) null
            else EpisodePosition(layout.viewportSize, list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
        }.collect { current ->
            val last = previous
            previous = current
            if (current == null) {
                beforeClamp = null
                return@collect
            }
            if (beforeClamp == null && last != null && current.viewport.height > last.viewport.height &&
                !list.canScrollForward && (current.index < last.index ||
                    (current.index == last.index && current.offset < last.offset))) {
                beforeClamp = last
            }
            val saved = beforeClamp
            if (saved != null && current.viewport == saved.viewport) {
                beforeClamp = null
                list.scrollToItem(saved.index, saved.offset)
            }
        }
    }
}

/** [partial] keys are the first of a list that is still being read, which may not reach the saved place yet. */
@Composable
internal fun rememberBrowsingListState(name: String = "list", keys: List<String>? = null, ready: Boolean = true, partial: Boolean = false): LazyListState {
    val browsing = LocalBrowsingState.current
    val route = LocalBrowsingRoute.current
    val key = "$route/$name"
    val anchor = remember(key) { browsing?.context?.scrolls?.get(key) ?: ScrollAnchor() }
    val list = rememberLazyListState(anchor.index, anchor.offset)
    // LazyListState already saves the live anchor across Activity recreation.
    // Appearance is handled in place, so it retains this very same list and measured viewport.
    // Do not replay the older database anchor over that saved position.
    var restored by rememberSaveable(key) { mutableStateOf(false) }
    LaunchedEffect(list, key, ready, partial) {
        if (!ready || restored) return@LaunchedEffect
        if (partial) {
            // Someone who scrolls the first rows has chosen a place of their own.
            snapshotFlow { list.isScrollInProgress }.first { it }
            restored = true
            return@LaunchedEffect
        }
        val index = if (keys == null) anchor.index else restoredScrollIndex(anchor, keys)
        list.scrollToItem(index, anchor.offset)
        restored = true
    }
    LaunchedEffect(list, key, restored) {
        if (!restored) return@LaunchedEffect
        snapshotFlow {
            val first = list.firstVisibleItemIndex
            val itemKey = list.layoutInfo.visibleItemsInfo.firstOrNull { it.index == first }?.key as? String
            if (list.isScrollInProgress) null else Triple(first, list.firstVisibleItemScrollOffset, itemKey)
        }.filterNotNull().collect { (first, offset, itemKey) ->
            if (list.layoutInfo.totalItemsCount > 0 && browsing != null) {
                browsing.context = browsing.context.copy(scrolls = browsing.context.scrolls + (key to ScrollAnchor(itemKey, first, offset)))
            }
        }
    }
    return list
}

@Composable
internal fun rememberPlaylistTab(playlist: String): MutableIntState {
    val browsing = LocalBrowsingState.current
    val tab = rememberSaveable(playlist) { mutableIntStateOf(browsing?.context?.playlistTabs?.get(playlist) ?: 0) }
    LaunchedEffect(tab.intValue) {
        if (browsing != null) browsing.context = browsing.context.copy(playlistTabs = browsing.context.playlistTabs + (playlist to tab.intValue))
    }
    return tab
}
