package app.podlist

import androidx.activity.BackEventCompat
import androidx.activity.compose.BackHandler
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.foundation.layout.*
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.VerticalDivider
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.AbsoluteAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.podlist.domain.SettingsPage
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Settings owns its Back path. The shared player sits above both this screen and the tabs. */
@Composable
internal fun SettingsFlow(page: SettingsPage, model: AppModel, session: Session, navigate: (SettingsPage?) -> Unit) {
    val pages = rememberSaveableStateHolder()
    // Reuse the last snapshot on Back while refreshing it off the UI thread.
    val snapshots = remember(session) { mutableStateMapOf<SettingsPage, ScreenData>() }
    val back = { navigate(if (page == SettingsPage.Root) null else SettingsPage.Root) }
    var offset by remember(page) { mutableFloatStateOf(0f) }
    val expanded = LocalPlayerExpanded.current
    PredictiveBackHandler(enabled = !expanded) { events ->
        try {
            events.collect { event ->
                offset = if (event.swipeEdge == BackEventCompat.EDGE_RIGHT) -event.progress else event.progress
            }
            back()
        } finally {
            offset = 0f
        }
    }
    val keyboard = LocalSoftwareKeyboardController.current
    BackHandler(!expanded && keyboard != null && keyboardVisible()) { keyboard?.hide() }

    SettingsPanes(page, Modifier.graphicsLayer { translationX = offset * 24.dp.toPx() }) { visible, active ->
        val title = when (visible) {
            SettingsPage.Root -> R.string.settings
            SettingsPage.Server -> R.string.server
            SettingsPage.ListeningStats -> R.string.m4_listening_stats
        }
        val data = snapshots[visible]
        if (visible != SettingsPage.Server) {
            val revision by model.revision.collectAsStateWithLifecycle()
            LaunchedEffect(session, visible) {
                snapshotFlow { revision }.collect {
                    val previous = snapshots[visible]
                    snapshots[visible] = withContext(Dispatchers.IO) {
                        ScreenData.read(session.db, visible.route, addFlowOpen = false).reuseIfUnchanged(previous)
                    }
                }
            }
        }
        CompositionLocalProvider(LocalBrowsingRoute provides "Settings/${visible.route}") {
            key(visible) {
                ScreenFrame(stringResource(title), route = visible.route, showUndo = active, back = back.takeIf { active }) {
                    when {
                        visible == SettingsPage.Server -> ServerScreen(model, session.source.server?.origin, back)
                        data == null -> Loading()
                        // Mount saved list state only once its rows are ready.
                        else -> pages.SaveableStateProvider(visible.route) {
                            if (visible == SettingsPage.Root) SettingsScreen(data, session, navigate)
                            else ListeningStatsScreen(data, session) { model.requestReveal(Reveal("views-root")) }
                        }
                    }
                }
            }
        }
    }
}

// The Settings list is the only directory in this flow. Keep it beside a nested
// page when space allows, or above it in tabletop posture.
@Composable
internal fun SettingsPanes(
    page: SettingsPage,
    modifier: Modifier = Modifier,
    content: @Composable (SettingsPage, active: Boolean) -> Unit
) {
    val fold = currentWindowAdaptiveInfoV2().windowPosture.hingeList.firstOrNull { it.isSeparating }
    var origin by remember { mutableStateOf(Offset.Zero) }
    val density = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize().then(if (fold == null) modifier else
        Modifier.onGloballyPositioned { origin = it.positionInWindow() })) {
        val hinge = fold?.bounds?.translate(-origin)
        val across = hinge?.takeIf { !fold.isVertical && it.top > 0 && it.bottom < constraints.maxHeight }
        val down = hinge?.takeIf { fold.isVertical && it.left > 0 && it.right < constraints.maxWidth }
        val nested = page != SettingsPage.Root
        val split = across != null || down != null ||
            (nested && maxWidth >= 840.dp && maxHeight >= 480.dp && (density.fontScale < 1.8f || maxWidth >= 960.dp))
        val left = Modifier.align(AbsoluteAlignment.TopLeft)
        val list = when {
            across != null -> Modifier.fillMaxWidth().height(with(density) { across.top.toDp() })
            down != null -> left.fillMaxHeight().width(with(density) { down.left.toDp() })
            split -> Modifier.fillMaxHeight().fillMaxWidth(.5f)
            else -> Modifier.fillMaxSize()
        }
        if (!nested || split) Box(list.sheetPane()) { content(SettingsPage.Root, !nested) }
        if (nested) {
            val detail = when {
                across != null -> Modifier.padding(top = with(density) { across.bottom.toDp() })
                    .consumeWindowInsets(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))
                down != null -> Modifier.absolutePadding(left = with(density) { down.right.toDp() })
                split -> Modifier.padding(start = maxWidth / 2)
                else -> Modifier
            }
            Box(detail.fillMaxSize()) {
                content(page, true)
                if (across != null) HorizontalDivider() else if (split) VerticalDivider()
            }
        }
    }
}
