@file:OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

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
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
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

/** The top-level Destinations. The suite picks the layout from the window: a bar when the width
 * or height is compact or in tabletop posture, a rail otherwise. */
@Composable
internal fun PodListNavigationSuite(selected: Destination, select: (Destination) -> Unit, state: NavigationSuiteScaffoldState = rememberNavigationSuiteScaffoldState(), content: @Composable () -> Unit) {
    val resources = LocalResources.current
    val itemColors = NavigationSuiteDefaults.itemColors(
        navigationBarItemColors = NavigationBarItemDefaults.colors(selectedTextColor = MaterialTheme.colorScheme.onSurface,
            selectedIconColor = MaterialTheme.colorScheme.onSecondaryContainer))
    NavigationSuiteScaffold(state = state, navigationSuiteItems = {
        Destination.entries.forEach { target ->
            val label = resources.getString(target.title)
            item(selected = selected == target, onClick = { select(target) },
                modifier = Modifier.semantics { text = AnnotatedString(label) },
                icon = { Icon(painterResource(if (selected == target) target.selectedIcon else target.icon), contentDescription = null) },
                colors = itemColors,
                label = { Text(label, Modifier.clearAndSetSemantics {}) })
        }
    }, content = content)
}

/** A Destination's list and detail routes. The navigator keeps the shown detail as the window
 * changes size, so folding or unfolding keeps the selected Episode. */
@Composable
internal fun rememberRouteNavigator(details: List<String>): ThreePaneScaffoldNavigator<String> =
    rememberListDetailPaneScaffoldNavigator(initialDestinationHistory = remember(details) {
        listOf(ThreePaneScaffoldDestinationItem<String>(ListDetailPaneScaffoldRole.List)) +
            details.map { ThreePaneScaffoldDestinationItem(ListDetailPaneScaffoldRole.Detail, it) }
    })

/** List and detail side by side when the window has room for two panes, else the latest one.
 * This wraps ListDetailPaneScaffold and provides gesture-driven predictive back transitions. */
@Composable
internal fun ListDetailPanes(navigator: ThreePaneScaffoldNavigator<String>, list: @Composable () -> Unit, detail: @Composable () -> Unit) {
    NavigableListDetailPaneScaffold(
        navigator = navigator,
        defaultBackBehavior = BackNavigationBehavior.PopLatest,
        listPane = { AnimatedPane { list() } },
        detailPane = { AnimatedPane { detail() } }
    )
}
