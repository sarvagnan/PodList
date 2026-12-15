@file:OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.material3.adaptive.currentWindowAdaptiveInfoV2
import androidx.compose.material3.adaptive.layout.calculatePaneScaffoldDirective
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.runtime.mutableFloatStateOf
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.adaptive.layout.AnimatedPane
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.layout.ThreePaneScaffoldDestinationItem
import androidx.compose.material3.adaptive.navigation.BackNavigationBehavior
import androidx.compose.material3.adaptive.navigation.NavigableListDetailPaneScaffold
import androidx.compose.material3.adaptive.navigation.ThreePaneScaffoldNavigator
import androidx.compose.material3.adaptive.navigation.rememberListDetailPaneScaffoldNavigator
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteDefaults
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffold
import androidx.compose.material3.adaptive.navigationsuite.NavigationSuiteScaffoldState
import androidx.compose.material3.adaptive.navigationsuite.rememberNavigationSuiteScaffoldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString

internal enum class Destination(val title: Int, val icon: Int, val selectedIcon: Int) {
    Views(R.string.views, R.drawable.ic_nav_views_outline, R.drawable.ic_nav_views_filled),
    Playlists(R.string.playlists, R.drawable.ic_nav_playlists_outline, R.drawable.ic_nav_playlists_filled),
    Library(R.string.library, R.drawable.ic_nav_library_outline, R.drawable.ic_nav_library_filled)
}

@Composable
internal fun compactHeight(): Boolean =
    LocalWindowInfo.current.containerSize.height < with(LocalDensity.current) { 480.dp.roundToPx() }

@Composable
internal fun useRail(): Boolean {
    val size = LocalWindowInfo.current.containerSize
    return with(LocalDensity.current) { size.width >= 600.dp.roundToPx() && size.height >= 320.dp.roundToPx() } &&
        !currentWindowAdaptiveInfoV2().windowPosture.isTabletop
}

@Composable
internal fun PodListNavigationSuite(selected: Destination, select: (Destination) -> Unit, state: NavigationSuiteScaffoldState = rememberNavigationSuiteScaffoldState(), content: @Composable () -> Unit) {
    val resources = LocalResources.current
    val itemColors = NavigationSuiteDefaults.itemColors(
        navigationBarItemColors = NavigationBarItemDefaults.colors(selectedTextColor = MaterialTheme.colorScheme.onSurface,
            selectedIconColor = MaterialTheme.colorScheme.onSecondaryContainer))
    val rail = useRail()
    val contextual = LocalContextualChrome.current?.hidden == true
    LaunchedEffect(contextual, rail) {
        if (contextual && !rail) state.hide() else state.show()
    }
    NavigationSuiteScaffold(layoutType = if (rail) NavigationSuiteType.NavigationRail else NavigationSuiteType.NavigationBar,
        state = state, navigationSuiteItems = {
        Destination.entries.forEach { target ->
            val label = resources.getString(target.title)
            item(enabled = !contextual, selected = selected == target, onClick = { select(target) },
                modifier = Modifier.keyboardOutline().semantics { text = AnnotatedString(label) },
                icon = { Icon(painterResource(if (selected == target) target.selectedIcon else target.icon), contentDescription = null) },
                colors = itemColors,
                label = { Text(label, Modifier.padding(horizontal = if (rail) 6.dp else 0.dp).clearAndSetSemantics {}, textAlign = TextAlign.Center) })
        }
    }) {
        // The bottom bar owns its own system inset. A rail leaves that edge to the content.
        Box(Modifier.fillMaxSize().then(if (rail || contextual) Modifier.navigationBarsPadding() else Modifier)) {
            content()
        }
    }
}

/** A Destination's list and detail routes. The navigator keeps the shown detail as the window
 * changes size, so folding or unfolding keeps the selected Episode. */
@Composable
internal fun rememberRouteNavigator(details: List<String>): ThreePaneScaffoldNavigator<String> {
    val directive = calculatePaneScaffoldDirective(currentWindowAdaptiveInfoV2())
    return rememberListDetailPaneScaffoldNavigator(
        scaffoldDirective = if (compactHeight()) directive.copy(maxHorizontalPartitions = 1) else directive,
        initialDestinationHistory = remember(details) {
        listOf(ThreePaneScaffoldDestinationItem<String>(ListDetailPaneScaffoldRole.List)) +
            details.map { ThreePaneScaffoldDestinationItem(ListDetailPaneScaffoldRole.Detail, it) }
    })
}

/** List and detail side by side when the window has room for two panes, else the latest one.
 * This wraps ListDetailPaneScaffold and provides gesture-driven predictive back transitions. */
@Composable
internal fun ListDetailPanes(navigator: ThreePaneScaffoldNavigator<String>, list: @Composable () -> Unit, detail: @Composable () -> Unit) {
    // Adaptive 1.3 recalculates scaffoldValue on live resize, but only drives the
    // transition on navigation. A zero-progress seek settles at the same destination
    // without adding history, replacing the navigator or discarding pane state.
    LaunchedEffect(navigator, navigator.scaffoldDirective.maxHorizontalPartitions) {
        if (navigator.scaffoldState.targetState != navigator.scaffoldValue) {
            navigator.seekBack(BackNavigationBehavior.PopLatest, 0f)
        }
    }
    val hinge = currentWindowAdaptiveInfoV2().windowPosture.hingeList.firstOrNull { it.isSeparating && !it.isVertical }
    if (hinge != null && navigator.scaffoldDirective.maxHorizontalPartitions > 1) {
        // Measure from the window, since system insets and the player shrink this viewport.
        val top = remember { mutableFloatStateOf(0f) }
        val scope = rememberCoroutineScope()
        BackHandler(navigator.canNavigateBack(BackNavigationBehavior.PopLatest)) {
            scope.launch { navigator.navigateBack(BackNavigationBehavior.PopLatest) }
        }
        Column(Modifier.fillMaxSize().onGloballyPositioned { top.floatValue = it.positionInWindow().y }) {
            val above = with(LocalDensity.current) { (hinge.bounds.top - top.floatValue).coerceAtLeast(0f).toDp() }
            // Stacked panes share a reading column, including the app bars when scrolled.
            Box(Modifier.fillMaxWidth().height(above)) { DetailColumn(list) }
            Spacer(Modifier.height(with(LocalDensity.current) { hinge.bounds.height.toDp() }))
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().consumeWindowInsets(WindowInsets.statusBars)) {
                CompositionLocalProvider(LocalShortTabletop provides (maxHeight < 320.dp)) { DetailColumn(detail) }
            }
        }
        return
    }
    NavigableListDetailPaneScaffold(
        navigator = navigator,
        defaultBackBehavior = BackNavigationBehavior.PopLatest,
        listPane = { AnimatedPane { list() } },
        detailPane = { AnimatedPane { DetailColumn(detail) } }
    )
}

// Only the lower pane can be this short in an otherwise tall, unfolded window.
internal val LocalShortTabletop = compositionLocalOf { false }

/** Keep related actions and labels together without narrowing the directory or the transport. */
@Composable
internal fun DetailColumn(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = 592.dp).fillMaxSize()) { content() }
    }
}

/** Keep sign-in and migration forms readable on a wide window. */
@Composable
internal fun SetupPane(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Box(Modifier.widthIn(max = 560.dp).fillMaxSize()) { content() }
    }
}

@Composable
internal fun DirectoryPrompt(destination: Destination, data: ScreenData? = null) {
    if (data != null && when (destination) {
            Destination.Views -> data.state.views.isEmpty()
            Destination.Playlists -> data.state.playlists.isEmpty()
            Destination.Library -> data.activeSubscriptions.isEmpty()
        }) return
    val prompt = when (destination) {
        Destination.Views -> R.string.choose_view_detail
        Destination.Playlists -> R.string.choose_playlist_detail
        Destination.Library -> R.string.choose_podcast_detail
    }
    Box(Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp), contentAlignment = Alignment.Center) {
        Text(stringResource(prompt), style = MaterialTheme.typography.titleMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
    }
}
