package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.ui.Modifier
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable

/** The same snackbar state follows the Settings pane. Measure feedback outside
 * the scrolling viewport so the last row can scroll entirely above it. */
@Composable
internal fun SettingsFeedbackColumn(content: @Composable () -> Unit) {
    val feedback = LocalSheetFeedback.current
    val owner = remember { Any() }
    val available = feedback != null && !LocalPlayerExpanded.current
    DisposableEffect(feedback, available) {
        if (available) feedback.settingsHosts.add(owner)
        onDispose { feedback?.settingsHosts?.remove(owner) }
    }
    Column(Modifier.fillMaxSize().imePadding()) {
        Box(Modifier.weight(1f)) { content() }
        if (feedback != null && feedback.settingsHosts.lastOrNull() === owner &&
            feedback.openSheets == 0 && feedback.snackbar.currentSnackbarData != null) {
            FeedbackSnackbarHost(feedback.snackbar)
        }
    }
}

/** Register scroll destinations alongside the lazy items. Optional rows and
 * variable-length imports then shift every later destination automatically. */
internal class SettingsRows {
    private val sections = mutableListOf<LazyListScope.() -> Unit>()
    private val positions = mutableMapOf<Any, Int>()
    private var count = 0

    fun item(key: Any? = null, content: @Composable () -> Unit) {
        if (key != null) positions[key] = count
        sections += { item(key = key) { content() } }
        count++
    }

    fun <T> items(group: String, values: List<T>, key: (T) -> String, content: @Composable (T) -> Unit) {
        sections += {
            items(count = values.size, key = { "$group:${key(values[it])}" }, contentType = { group }) { content(values[it]) }
        }
        count += values.size
    }

    fun indexOf(key: Any): Int? = positions[key]

    fun render(scope: LazyListScope) = sections.forEach { it(scope) }
}

@Composable
internal fun SettingsRows.RevealSetting(state: LazyListState, route: String, reveal: SettingReveal?) {
    var handled by rememberSaveable(route) { mutableStateOf<Long?>(null) }
    val target = reveal?.takeIf { it.route == route } ?: return
    val index = indexOf(target.key) ?: return
    LaunchedEffect(target.token, index) {
        if (target.token != handled) {
            // Let the confirmation take its space before checking the row bounds.
            withFrameNanos { }
            val viewport = state.layoutInfo
            val item = viewport.visibleItemsInfo.firstOrNull { it.key == target.key }
            if (item == null || item.offset < viewport.viewportStartOffset ||
                item.offset + item.size > viewport.viewportEndOffset) {
                state.animateScrollToItem(index)
            }
            handled = target.token
        }
    }
}
