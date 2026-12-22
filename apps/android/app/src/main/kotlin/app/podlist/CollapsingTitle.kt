package app.podlist

import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot

@Stable
internal class CollapsingTitle {
    var viewportTop by mutableFloatStateOf(0f)
    var headlineTop by mutableFloatStateOf(Float.POSITIVE_INFINITY)
    val headlineVisible: Boolean get() = headlineTop >= viewportTop - 1f
}
internal val LocalCollapsingTitle = staticCompositionLocalOf<CollapsingTitle?> { null }

internal fun Modifier.titleViewport(title: CollapsingTitle?): Modifier =
    if (title == null) this else onGloballyPositioned { title.viewportTop = it.positionInRoot().y }

@Composable
internal fun Modifier.headlineVisibility(title: CollapsingTitle?): Modifier {
    DisposableEffect(title) { onDispose { title?.headlineTop = Float.NEGATIVE_INFINITY } }
    // Keep measuring the inline title while its pinned copy owns the text and heading.
    val measured = onGloballyPositioned { title?.headlineTop = it.positionInRoot().y }
    return if (title?.headlineVisible == false) measured.alpha(0f).clearAndSetSemantics {} else measured
}
