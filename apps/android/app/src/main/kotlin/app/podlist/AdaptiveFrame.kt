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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.key
import androidx.compose.runtime.SideEffect
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRailItemDefaults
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
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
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

// On a cutout display the visible status bar can be shallower than the camera.
@Composable
internal fun Modifier.safeTopPadding(): Modifier =
    windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))

@Composable
internal fun compactHeight(): Boolean =
    LocalWindowInfo.current.containerSize.height < with(LocalDensity.current) { 480.dp.roundToPx() }

@Composable
internal fun compactKeyboardVisible() = compactHeight() && keyboardVisible()

// During rotation the system can report a visible IME before delivering its new bounds.
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun keyboardVisible() = WindowInsets.isImeVisible || WindowInsets.ime.getBottom(LocalDensity.current) > 0

@Composable
internal fun useRail(): Boolean {
    val size = LocalWindowInfo.current.containerSize
    val posture = currentWindowAdaptiveInfoV2().windowPosture
    val density = LocalDensity.current
    return with(density) {
        if (size.width < 600.dp.roundToPx() || size.height < 320.dp.roundToPx()) return false
        if (!posture.isTabletop) return true
        // Keep all three rail destinations on the upper display, clear of the fold.
        val hinge = posture.hingeList.firstOrNull { it.isSeparating && !it.isVertical }
        size.width >= 840.dp.roundToPx() && fontScale <= 1.3f && hinge != null &&
            hinge.bounds.top - WindowInsets.safeDrawing.getTop(density) >= 320.dp.toPx()
    }
}

@Composable
internal fun PodListNavigationSuite(selected: Destination?, select: (Destination) -> Unit, content: @Composable () -> Unit) {
    val resources = LocalResources.current
    val itemColors = NavigationSuiteDefaults.itemColors(
        navigationRailItemColors = NavigationRailItemDefaults.colors(selectedTextColor = MaterialTheme.colorScheme.onSurface,
            selectedIconColor = MaterialTheme.colorScheme.onSecondaryContainer),
        navigationBarItemColors = NavigationBarItemDefaults.colors(selectedTextColor = MaterialTheme.colorScheme.onSurface,
            selectedIconColor = MaterialTheme.colorScheme.onSecondaryContainer))
    val rail = useRail()
    val insetRail = rail && !compactHeight()
    val enlarged = LocalDensity.current.fontScale >= 1.5f
    val chrome = LocalContextualChrome.current
    val contextual = chrome?.hidden == true
    val hidden = selected == null || compactKeyboardVisible() || (contextual && !rail)
    // Resolve navigation with the window. Carrying a hidden bottom bar's
    // animation onto the new rail moves the editor another 80 dp after opening.
    val layout = when {
        hidden -> NavigationSuiteType.None
        rail -> NavigationSuiteType.NavigationRail
        else -> NavigationSuiteType.NavigationBar
    }
    NavigationSuiteScaffold(layoutType = layout, navigationSuiteItems = {
        Destination.entries.forEach { target ->
            val label = resources.getString(target.title)
            item(enabled = rail || !contextual, selected = selected == target, onClick = { select(target) },
                modifier = Modifier.padding(top = if (insetRail && target == Destination.entries.first()) 12.dp else 0.dp)
                    .then(if (!rail && enlarged) Modifier.heightIn(min = 96.dp) else Modifier)
                    .keyboardOutline().semantics { text = AnnotatedString(label) },
                icon = { Icon(painterResource(if (selected == target) target.selectedIcon else target.icon), contentDescription = null) },
                colors = itemColors,
                label = { Text(label, Modifier.padding(horizontal = if (rail && enlarged) 12.dp else if (rail) 6.dp else 0.dp).clearAndSetSemantics {}, textAlign = TextAlign.Center) })
        }
    }) {
        // The bottom bar owns its own system inset. A rail leaves that edge to the content.
        Box(Modifier.fillMaxSize().then(if (rail || hidden) Modifier.navigationBarsPadding() else Modifier)) {
            content()
        }
    }
}

/** Recreate only the navigator when changing pane count. Adaptive 1.3 otherwise
 * measures the old panes in the new window before it updates the scaffold state.
 * Keep the route stack, pane content and focus outside that key. */
@Composable
internal fun rememberRouteNavigator(
    destination: Destination,
    browsing: BrowsingState,
): ThreePaneScaffoldNavigator<String> {
    val window = currentWindowAdaptiveInfoV2()
    val directive = calculatePaneScaffoldDirective(window)
    // At double text size a flat inner display leaves only ~274 dp for titles
    // after the rail, directory and Entry controls. Keep real hinge partitions.
    val enlargedSingle = with(LocalDensity.current) {
        fontScale >= 1.8f && LocalWindowInfo.current.containerSize.width < 960.dp.roundToPx() &&
            window.windowPosture.hingeList.none { it.isSeparating }
    }
    val layout = if (compactHeight() || enlargedSingle) directive.copy(maxHorizontalPartitions = 1) else directive
    val current = remember { mutableStateOf<ThreePaneScaffoldNavigator<String>?>(null) }
    val navigator = key(layout.maxHorizontalPartitions) {
        val history = remember {
            // A tap followed immediately by a fold can change the destination
            // before SideEffect has written the new route into browsing history.
            val previous = current.value
            val history = if (previous == null) browsing.context else
                browsing.context.visiting(destination.name, previous.currentDestination?.contentKey)
            val routes = history.stacks[destination.name].orEmpty()
            listOf(ThreePaneScaffoldDestinationItem<String>(ListDetailPaneScaffoldRole.List)) +
                routes.map { ThreePaneScaffoldDestinationItem(ListDetailPaneScaffoldRole.Detail, it) }
        }
        rememberListDetailPaneScaffoldNavigator(scaffoldDirective = layout, initialDestinationHistory = history)
    }
    val route = navigator.currentDestination?.contentKey
    SideEffect {
        current.value = navigator
        if (browsing.context.stacks[destination.name]?.lastOrNull() != route) {
            browsing.context = browsing.context.visiting(destination.name, route)
        }
    }
    return navigator
}

// Removing the current item changes the route before the pane animation finishes.
// Keep that animation in the destination's scope so a new query cannot cancel it.
internal fun CoroutineScope.closeMissingDetail(
    navigator: ThreePaneScaffoldNavigator<String>, route: String?
) {
    launch {
        if (route != null && navigator.currentDestination?.contentKey == route &&
            navigator.canNavigateBack(BackNavigationBehavior.PopLatest)) {
            navigator.navigateBack(BackNavigationBehavior.PopLatest)
        }
    }
}

/** List and detail side by side when the window has room for two panes, else the latest one.
 * This wraps ListDetailPaneScaffold and provides gesture-driven predictive back transitions. */
@Composable
internal fun ListDetailPanes(navigator: ThreePaneScaffoldNavigator<String>, list: @Composable () -> Unit, detail: @Composable () -> Unit) {
    PaneScaffold(navigator, list, detail)
    // Android can dispatch Back to the new pane navigator before the restored
    // keyboard receives it. Keep the draft open on that first press.
    val keyboard = LocalSoftwareKeyboardController.current
    key(navigator) {
        BackHandler(enabled = keyboard != null && keyboardVisible()) { keyboard?.hide() }
    }
}

@Composable
private fun PaneScaffold(navigator: ThreePaneScaffoldNavigator<String>, list: @Composable () -> Unit, detail: @Composable () -> Unit) {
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
            Box(Modifier.fillMaxWidth().height(above)) {
                CompositionLocalProvider(LocalTabletopDirectory provides true) { list() }
                // A zero-width crease leaves adjacent lists with no visible boundary.
                HorizontalDivider(Modifier.align(Alignment.BottomCenter), color = MaterialTheme.colorScheme.outline)
            }
            Spacer(Modifier.height(with(LocalDensity.current) { hinge.bounds.height.toDp() }))
            BoxWithConstraints(Modifier.weight(1f).fillMaxWidth().consumeWindowInsets(WindowInsets.safeDrawing.only(WindowInsetsSides.Top))) {
                CompositionLocalProvider(LocalShortTabletop provides (maxHeight < 360.dp)) { detail() }
            }
        }
        return
    }
    // A flat inner display has less room for Episode titles than a full tablet.
    // Leave the physical partition widths to WindowManager when a hinge separates them.
    val narrowDirectory = with(LocalDensity.current) {
        LocalWindowInfo.current.containerSize.width < 960.dp.roundToPx()
    } && navigator.scaffoldDirective.maxHorizontalPartitions > 1 &&
        currentWindowAdaptiveInfoV2().windowPosture.hingeList.none { it.isSeparating }
    val directoryWidth = if (LocalDensity.current.fontScale >= 1.5f) 288.dp else 328.dp
    NavigableListDetailPaneScaffold(
        navigator = navigator,
        defaultBackBehavior = BackNavigationBehavior.PopLatest,
        listPane = { AnimatedPane(if (narrowDirectory) Modifier.preferredWidth(directoryWidth) else Modifier) { list() } },
        detailPane = { AnimatedPane(Modifier.sheetPane()) { detail() } }
    )
}

// Only the lower pane can be this short in an otherwise tall, unfolded window.
internal val LocalShortTabletop = compositionLocalOf { false }

internal val LocalTabletopDirectory = compositionLocalOf { false }

// Keep full-width surfaces and center the reading column within its own pane.
internal fun Modifier.paneContent(): Modifier =
    fillMaxWidth().wrapContentWidth(Alignment.CenterHorizontally).widthIn(max = 592.dp).fillMaxWidth()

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
