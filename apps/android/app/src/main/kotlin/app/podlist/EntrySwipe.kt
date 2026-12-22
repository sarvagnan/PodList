package app.podlist

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/** Partial swipe opens one pair of actions. Only release beyond the red threshold removes. */
@Composable
internal fun EntrySwipeSurface(
    episode: String, add: () -> Unit, remove: () -> Unit,
    content: @Composable (Modifier) -> Unit
) {
    val drag = LocalEntryDrag.current ?: return content(Modifier)
    val open by remember(drag, episode) { derivedStateOf { drag.openActions == episode } }
    fun close() { if (drag.openActions == episode) drag.openActions = null }
    fun removeEntry() { close(); remove() }
    fun addEntry() { close(); add() }
    val latestRemove by rememberUpdatedState(::removeEntry)
    DisposableEffect(drag, episode) { onDispose { close() } }
    if (open) BackHandler { close() }

    val density = LocalDensity.current
    val layout = LocalLayoutDirection.current
    val leftEdge = WindowInsets.systemGestures.getLeft(density, layout)
    val rightEdge = WindowInsets.systemGestures.getRight(density, layout)
    val trayWidth = if (density.fontScale >= 1.5f) 208.dp else 176.dp
    val width = with(density) { trayWidth.toPx() }
    var finger by remember { mutableStateOf<Float?>(null) }
    var threshold by remember { mutableFloatStateOf(Float.POSITIVE_INFINITY) }
    val target = if (open) width else 0f
    val settled by animateFloatAsState(finger ?: target, if (finger == null) tween(155) else snap(), label = "Entry actions")
    val offset = finger ?: settled
    val currentOffset by rememberUpdatedState(offset)
    var rootLeft by remember { mutableFloatStateOf(0f) }
    var rootRight by remember { mutableFloatStateOf(0f) }
    val input = Modifier.onGloballyPositioned {
        rootLeft = it.positionInRoot().x
        rootRight = it.findRootCoordinates().size.width.toFloat()
    }.pointerInput(episode, width, leftEdge, rightEdge) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            val x = rootLeft + down.position.x
            if (x < leftEdge || x >= rootRight - rightEdge) return@awaitEachGesture
            val start = currentOffset
            // Leave a deliberate gap between revealing both actions and removing.
            threshold = maxOf(size.width * .72f, width + 48.dp.toPx()).coerceAtMost(size.width * .9f)
            val change = awaitHorizontalTouchSlopOrCancellation(down.id) { event, _ -> event.consume() }
                ?: return@awaitEachGesture
            var distance = start + down.position.x - change.position.x
            try {
                finger = distance.coerceIn(0f, size.width.toFloat())
                val released = horizontalDrag(change.id) { event ->
                    distance -= event.positionChange().x
                    finger = distance.coerceIn(0f, size.width.toFloat())
                    event.consume()
                }
                if (released) when {
                    distance >= threshold -> latestRemove()
                    distance >= width / 2 -> drag.openActions = episode
                    else -> close()
                }
            } finally { finger = null }
        }
    }
    val addLabel = stringResource(R.string.add_to_playlist)
    val removeLabel = stringResource(R.string.remove_from_playlist)
    val rowActions = Modifier.semantics {
        customActions = listOf(
            CustomAccessibilityAction(addLabel) { addEntry(); true },
            CustomAccessibilityAction(removeLabel) { removeEntry(); true },
        )
    }
    Box(Modifier.fillMaxWidth().clipToBounds().then(input).onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown || event.isCtrlPressed || event.isAltPressed || event.isMetaPressed) false
        else when (event.key) {
            Key.DirectionLeft -> { drag.openActions = episode; true }
            Key.DirectionRight, Key.Escape -> if (open) { close(); true } else false
            else -> false
        }
    }) {
        if (offset > 0f) Box(Modifier.matchParentSize(), contentAlignment = AbsoluteAlignment.CenterRight) {
            val armed = offset >= threshold
            val revealWidth = with(density) { maxOf(offset, width).toDp() }
            Row(Modifier.absoluteOffset { IntOffset((width - offset).coerceAtLeast(0f).roundToInt(), 0) }
                .width(revealWidth).fillMaxHeight()) {
                if (!armed) EntryAction(R.drawable.ic_playlist_add, addLabel, stringResource(R.string.add), action = ::addEntry)
                EntryAction(R.drawable.ic_playlist_remove, removeLabel, stringResource(R.string.remove_entry_short),
                    destructive = true, action = ::removeEntry)
            }
        }
        Box(Modifier.absoluteOffset { IntOffset(-offset.roundToInt(), 0) }) {
            content(rowActions)
            if (open) Box(Modifier.matchParentSize().pointerInput(drag, episode) {
                detectTapGestures { close() }
            })
        }
    }
}

@Composable
private fun RowScope.EntryAction(
    icon: Int, name: String, label: String,
    destructive: Boolean = false, action: () -> Unit
) {
    val colors = MaterialTheme.colorScheme
    val foreground = if (destructive) colors.onErrorContainer else colors.onSecondaryContainer
    Column(Modifier.weight(1f).fillMaxHeight()
        .background(if (destructive) colors.errorContainer else colors.secondaryContainer)
        .keyboardOutline().clickable(role = Role.Button, onClick = action)
        .semantics { contentDescription = name },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically)) {
        Icon(painterResource(icon), null, tint = foreground)
        Text(label, Modifier.clearAndSetSemantics {}, color = foreground, style = MaterialTheme.typography.labelMedium,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center)
    }
}
