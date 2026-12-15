package app.podlist

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.podlist.data.EpisodeSwipeAction
import app.podlist.data.EpisodeSwipeDirection
import app.podlist.data.EpisodeSwipeDirection.Left
import app.podlist.data.EpisodeSwipeDirection.Right
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

internal fun EpisodeSwipeAction.availableForRow(enabled: Boolean, selecting: Boolean, hasAudio: Boolean): Boolean =
    enabled && !selecting && when (this) {
        EpisodeSwipeAction.None -> false
        EpisodeSwipeAction.Play, EpisodeSwipeAction.Download -> hasAudio
        else -> true
    }

internal data class EpisodeActionDisplay(val label: Int, val icon: Int)

internal fun starActionDisplay(starred: Boolean) = if (starred) {
    EpisodeActionDisplay(R.string.unstar, R.drawable.ic_star_outline)
} else {
    EpisodeActionDisplay(R.string.star, R.drawable.ic_star)
}

internal fun playedActionDisplay(played: Boolean) = if (played) {
    EpisodeActionDisplay(R.string.mark_unplayed, R.drawable.ic_unplayed)
} else {
    EpisodeActionDisplay(R.string.mark_played, R.drawable.ic_played)
}

internal fun EpisodeSwipeAction.display(inPlaylist: Boolean, starred: Boolean, played: Boolean, phase: DownloadPhase?): EpisodeActionDisplay =
    when (this) {
        EpisodeSwipeAction.Play -> EpisodeActionDisplay(if (inPlaylist) R.string.play_from_here else R.string.play_now, R.drawable.ic_play)
        EpisodeSwipeAction.Star -> starActionDisplay(starred)
        EpisodeSwipeAction.MarkPlayed -> playedActionDisplay(played)
        EpisodeSwipeAction.AddToPlaylist -> EpisodeActionDisplay(R.string.add_to_playlist, R.drawable.ic_playlist_add)
        EpisodeSwipeAction.Download -> EpisodeActionDisplay(downloadActionLabel(phase), downloadActionIcon(phase))
        EpisodeSwipeAction.None -> error("None has no swipe action")
    }

internal fun episodeSwipeOffset(dx: Float, canSwipeRight: Boolean, canSwipeLeft: Boolean): Float =
    dx.coerceIn(if (canSwipeLeft) Float.NEGATIVE_INFINITY else 0f, if (canSwipeRight) Float.POSITIVE_INFINITY else 0f)

internal fun releasedEpisodeSwipe(dx: Float, threshold: Float, canSwipeRight: Boolean, canSwipeLeft: Boolean): EpisodeSwipeDirection? = when {
    canSwipeRight && dx >= threshold -> Right
    canSwipeLeft && dx <= -threshold -> Left
    else -> null
}

private class SwipeMotion {
    var offset by mutableFloatStateOf(0f)
        private set
    var reveal by mutableStateOf<EpisodeActionDisplay?>(null)
        private set
    var coordinates: LayoutCoordinates? = null
    private var animation: Job? = null

    fun start() { animation?.cancel() }

    fun moveTo(next: Float, right: EpisodeActionDisplay?, left: EpisodeActionDisplay?) {
        offset = next
        reveal = when {
            next > 0f -> right
            next < 0f -> left
            else -> null
        }
    }

    fun springBack(scope: CoroutineScope) {
        animation = scope.launch {
            animate(offset, 0f, animationSpec = spring(
                dampingRatio = Spring.DampingRatioNoBouncy, stiffness = Spring.StiffnessMediumLow
            )) { value, _ -> offset = value }
            reveal = null
        }
    }
}

@Composable
internal fun EpisodeSwipeSurface(
    episode: String,
    right: EpisodeActionDisplay?,
    left: EpisodeActionDisplay?,
    onAction: (EpisodeSwipeDirection) -> Unit,
    content: @Composable (Modifier) -> Unit
) {
    // The list item owns its motion even if a Podcast Episode receives its Library ID mid-spring.
    val motion = remember { SwipeMotion() }
    val scope = rememberCoroutineScope()
    val latestAction by rememberUpdatedState(onAction)
    val latestRight by rememberUpdatedState(right)
    val latestLeft by rememberUpdatedState(left)
    val rightLabel = right?.let { stringResource(it.label) }
    val leftLabel = left?.let { stringResource(it.label) }
    val actions = remember(rightLabel, leftLabel) {
        buildList {
            if (rightLabel != null) add(CustomAccessibilityAction(rightLabel) { latestAction(Right); true })
            if (leftLabel != null && leftLabel != rightLabel) add(CustomAccessibilityAction(leftLabel) { latestAction(Left); true })
        }
    }
    val shownDirection by remember(motion) {
        derivedStateOf {
            when {
                motion.offset > 0f -> Right
                motion.offset < 0f -> Left
                else -> null
            }
        }
    }
    val density = LocalDensity.current
    val layoutDirection = LocalLayoutDirection.current
    val gestures = WindowInsets.systemGestures
    val leftEdge = gestures.getLeft(density, layoutDirection)
    val rightEdge = gestures.getRight(density, layoutDirection)
    // The row never settles at a dismissed position. Its distance at release alone decides the action.
    val swipeInput = if (right == null && left == null) Modifier else Modifier.onGloballyPositioned { motion.coordinates = it }
        .pointerInput(episode, right != null, left != null, leftEdge, rightEdge) {
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                // Freeze labels for this drag. A change on the other side must not
                // cancel it, and Cancel Download must never turn into Remove on release.
                val startRight = latestRight
                val startLeft = latestLeft
                val coordinates = motion.coordinates?.takeIf { it.isAttached }
                if (coordinates != null) {
                    val x = coordinates.localToRoot(down.position).x
                    if (x < leftEdge || x >= coordinates.findRootCoordinates().size.width - rightEdge) return@awaitEachGesture
                }
                val slop = viewConfiguration.touchSlop
                val threshold = minOf(96.dp.toPx(), size.width * 0.35f)
                var dragging = false
                var released: EpisodeSwipeDirection? = null
                try {
                    while (true) {
                        val change = awaitPointerEvent().changes.singleOrNull() ?: break
                        if (change.id != down.id || change.isConsumed) break
                        val delta = change.position - down.position
                        if (!change.pressed) {
                            if (dragging) {
                                change.consume()
                                released = releasedEpisodeSwipe(delta.x, threshold,
                                    startRight != null && startRight == latestRight,
                                    startLeft != null && startLeft == latestLeft)
                            }
                            break
                        }
                        if (!dragging) {
                            if (abs(delta.x) < slop && abs(delta.y) < slop) {
                                // Parent scrolling gets its chance to consume each undecided move.
                                if (awaitPointerEvent(PointerEventPass.Final).changes.any { it.isConsumed }) break
                                continue
                            }
                            if (abs(delta.y) >= abs(delta.x)) break
                            // Cancel the child's click even when this direction has no action.
                            if (episodeSwipeOffset(delta.x, startRight != null, startLeft != null) == 0f) {
                                change.consume()
                                break
                            }
                            motion.start()
                            dragging = true
                        }
                        motion.moveTo(episodeSwipeOffset(delta.x, startRight != null, startLeft != null), startRight, startLeft)
                        change.consume()
                    }
                } finally {
                    if (dragging) motion.springBack(scope)
                }
                released?.let(latestAction)
            }
        }
    Box(Modifier.fillMaxWidth().clipToBounds().then(swipeInput)) {
        val direction = shownDirection
        val revealed = motion.reveal
        if (direction != null && revealed != null) {
            val background = MaterialTheme.colorScheme.secondaryContainer
            Row(
                Modifier.matchParentSize().drawWithContent {
                    val offset = motion.offset.coerceIn(-size.width, size.width)
                    val from = if (direction == Right) 0f else size.width + offset
                    val to = if (direction == Right) offset else size.width
                    if (from < to) clipRect(left = from, right = to) { drawRect(background); this@drawWithContent.drawContent() }
                }.clearAndSetSemantics {}.padding(horizontal = 16.dp),
                horizontalArrangement = if (direction == Right) Arrangement.Absolute.Left else Arrangement.Absolute.Right,
                verticalAlignment = Alignment.CenterVertically
            ) {
                val color = MaterialTheme.colorScheme.onSecondaryContainer
                Icon(painterResource(revealed.icon), contentDescription = null, tint = color)
                Spacer(Modifier.width(8.dp))
                Text(stringResource(revealed.label), color = color, style = MaterialTheme.typography.labelLarge,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        Column(Modifier.fillMaxWidth().graphicsLayer { translationX = motion.offset }) {
            content(if (actions.isEmpty()) Modifier else Modifier.semantics { customActions = actions })
        }
    }
}
