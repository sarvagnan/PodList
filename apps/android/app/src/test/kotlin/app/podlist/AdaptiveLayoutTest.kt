@file:OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.WindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.window.layout.FoldingFeature
import androidx.window.testing.layout.WindowLayoutInfoPublisherRule
import androidx.window.testing.layout.FoldingFeature as testFold
import androidx.window.testing.layout.TestWindowLayoutInfo
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The app's own adaptive pieces (PodListNavigationSuite, rememberRouteNavigator with ListDetailPanes,
 * PlayerLayout) at phone, foldable and tablet window sizes. The window size reaches them the way a
 * device's does, through LocalWindowInfo, and folds through WindowInfoTracker. mdpi: 1 px is 1 dp.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1600dp-h1400dp-mdpi")
class AdaptiveLayoutTest {
    private val compose = createComposeRule()
    private val folds = WindowLayoutInfoPublisherRule()
    @get:Rule val rules: RuleChain = RuleChain.outerRule(folds).around(compose)

    private val rects = mutableMapOf<String, Rect>()
    private fun Modifier.track(name: String) = testTag(name).onGloballyPositioned { rects[name] = it.boundsInWindow() }

    /** A window of [size]: what currentWindowAdaptiveInfo sees, and the space laid out. */
    @Composable
    private fun Window(size: DpSize, content: @Composable () -> Unit) {
        val pixels = with(LocalDensity.current) { IntSize(size.width.roundToPx(), size.height.roundToPx()) }
        val real = LocalWindowInfo.current
        val window = remember(pixels, real) {
            object : WindowInfo {
                override val isWindowFocused get() = real.isWindowFocused
                override val containerSize get() = pixels
            }
        }
        CompositionLocalProvider(LocalWindowInfo provides window) {
            Box(Modifier.size(size).track("window")) { content() }
        }
    }

    /** A half-opened fold across the middle of the window: horizontal is tabletop, vertical is book. */
    private fun fold(orientation: FoldingFeature.Orientation): Float {
        compose.waitForIdle()
        val window = rects.getValue("window")
        val bounds = android.graphics.Rect(window.left.toInt(), window.top.toInt(), window.right.toInt(), window.bottom.toInt())
        val center = if (orientation == FoldingFeature.Orientation.HORIZONTAL) bounds.centerY() else bounds.centerX()
        folds.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(
            testFold(bounds, center, 0, FoldingFeature.State.HALF_OPENED, orientation))))
        compose.waitForIdle()
        return center.toFloat()
    }

    // Navigation: a bar or a rail.

    private fun navigation(size: DpSize, posture: FoldingFeature.Orientation? = null): String {
        compose.setContent { Window(size) { PodListNavigationSuite(Destination.Views, select = {}) { Text("Destination content") } } }
        posture?.let(::fold)
        val views = compose.onNodeWithText("Views").getUnclippedBoundsInRoot()
        val library = compose.onNodeWithText("Library").getUnclippedBoundsInRoot()
        return when {
            views.top == library.top && views.left < library.left -> "bar"
            views.left == library.left && views.top < library.top -> "rail"
            else -> error("Navigation items are neither in a row nor a column: $views, $library")
        }
    }

    @Test fun compactPhoneUsesTheBar() = assertEquals("bar", navigation(Phone))
    @Test fun phoneLandscapeUsesTheBarForItsCompactHeight() = assertEquals("bar", navigation(PhoneLandscape))
    @Test fun foldableInnerPortraitUsesTheRail() = assertEquals("rail", navigation(FoldableInnerPortrait))
    @Test fun smallTabletPortraitUsesTheRail() = assertEquals("rail", navigation(SmallTabletPortrait))
    @Test fun tabletLandscapeUsesTheRail() = assertEquals("rail", navigation(TabletLandscape))
    @Test fun unfoldedFoldableLandscapeUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape))
    @Test fun bookPostureUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape, FoldingFeature.Orientation.VERTICAL))
    @Test fun tabletopPostureUsesTheBar() = assertEquals("bar", navigation(FoldableInnerPortrait, FoldingFeature.Orientation.HORIZONTAL))

    // List and detail.

    @Composable
    private fun Panes() {
        val navigator = rememberRouteNavigator(emptyList())
        val scope = rememberCoroutineScope()
        ListDetailPanes(navigator,
            list = {
                Column(Modifier.fillMaxSize().track("list")) {
                    listOf("e1", "e2").forEach { id ->
                        TextButton(onClick = { scope.launch { navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, "episode:$id") } }) { Text("Open $id") }
                    }
                }
            },
            detail = { Box(Modifier.fillMaxSize().track("detail")) { Text(navigator.currentDestination?.contentKey ?: "Nothing selected") } })
    }

    private fun shown(tag: String): Boolean {
        compose.waitForIdle()
        return compose.onAllNodesWithTag(tag).fetchSemanticsNodes().isNotEmpty() && runCatching { compose.onNodeWithTag(tag).assertIsDisplayed() }.isSuccess
    }
    private fun select(episode: String) = compose.onNodeWithText("Open $episode").performClick()
    private fun showsDetail(episode: String) = shown("detail") &&
        compose.onAllNodesWithText("episode:$episode").fetchSemanticsNodes().isNotEmpty() && runCatching { compose.onNodeWithText("episode:$episode").assertIsDisplayed() }.isSuccess

    private fun assertOnePane(size: DpSize) {
        compose.setContent { Window(size) { Panes() } }
        assertTrue(shown("list")); assertFalse(shown("detail"))
        select("e1")
        assertTrue(showsDetail("e1")); assertFalse(shown("list"))
    }

    private fun assertSideBySide(size: DpSize) {
        compose.setContent { Window(size) { Panes() } }
        assertTrue(shown("list")); assertTrue(shown("detail"))
        select("e2")
        assertTrue(shown("list")); assertTrue(showsDetail("e2"))
        assertTrue("list is left of detail", rects.getValue("list").right <= rects.getValue("detail").left)
    }

    @Test fun compactPhoneShowsOnePane() = assertOnePane(Phone)
    @Test fun foldableInnerPortraitShowsOnePane() = assertOnePane(FoldableInnerPortrait)
    @Test fun smallTabletPortraitShowsOnePane() = assertOnePane(SmallTabletPortrait)
    @Test fun tabletLandscapeShowsListAndDetailSideBySide() = assertSideBySide(TabletLandscape)
    @Test fun unfoldedFoldableLandscapeShowsListAndDetailSideBySide() = assertSideBySide(FoldableUnfoldedLandscape)

    @Test fun bookPostureSplitsListAndDetailAtTheFold() {
        compose.setContent { Window(FoldableUnfoldedLandscape) { Panes() } }
        val hinge = fold(FoldingFeature.Orientation.VERTICAL)
        select("e1")
        assertTrue(shown("list")); assertTrue(showsDetail("e1"))
        assertTrue("list ends at the fold: ${rects["list"]}", rects.getValue("list").right <= hinge)
        assertTrue("detail starts at the fold: ${rects["detail"]}", rects.getValue("detail").left >= hinge)
    }

    @Test fun tabletopPostureShowsOnePane() {
        compose.setContent { Window(FoldableInnerPortrait) { Panes() } }
        fold(FoldingFeature.Orientation.HORIZONTAL)
        select("e1")
        assertTrue(showsDetail("e1")); assertFalse(shown("list"))
    }

    /** Folding or unfolding recreates MainActivity, which does not handle size changes itself.
     * The navigator's saved history brings the selected Episode back at the new size. (In adaptive
     * 1.3.0 a live resize without recreation would keep the old panes until the next navigation.) */
    private fun refold(from: DpSize, to: DpSize, episode: String) {
        var size by mutableStateOf(from)
        val restoration = StateRestorationTester(compose)
        restoration.setContent { Window(size) { Panes() } }
        select(episode)
        size = to
        restoration.emulateSavedInstanceStateRestore()
    }

    @Test fun foldingKeepsTheSelectedEpisode() {
        refold(FoldableUnfoldedLandscape, Phone, "e2")
        assertTrue(showsDetail("e2")); assertFalse(shown("list"))
    }

    @Test fun unfoldingKeepsTheSelectedEpisodeAndShowsTheListBesideIt() {
        refold(Phone, FoldableUnfoldedLandscape, "e1")
        assertTrue(shown("list")); assertTrue(showsDetail("e1"))
    }

    @Test fun rotatingATabletKeepsTheSelectedEpisode() {
        refold(TabletLandscape, SmallTabletPortrait, "e2")
        assertTrue(showsDetail("e2")); assertFalse(shown("list"))
    }

    // Now Playing.

    private fun player(size: DpSize, posture: FoldingFeature.Orientation? = null): Float? {
        compose.setContent {
            Window(size) {
                Column {
                    // The expanded player's title row sits above the layout, as in PlayerContainer.
                    Spacer(Modifier.height(68.dp))
                    PlayerLayout(artwork = { Box(Modifier.size(it).track("artwork")) },
                        controls = { Box(Modifier.fillMaxWidth().height(240.dp).track("controls")) })
                }
            }
        }
        return posture?.let(::fold).also { compose.waitForIdle() }
    }

    @Test fun nowPlayingStacksArtworkOverControlsWhenFlat() {
        player(FoldableInnerPortrait)
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertEquals(320f, artwork.width)
        assertTrue(artwork.bottom <= controls.top)
        assertTrue("flat layout centres across the middle", artwork.top < FoldableInnerPortrait.height.value / 2 && artwork.bottom > FoldableInnerPortrait.height.value / 2)
    }

    @Test fun tabletopNowPlayingPutsArtworkAboveTheFoldAndControlsBelow() {
        val hinge = player(FoldableInnerPortrait, FoldingFeature.Orientation.HORIZONTAL)!!
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertTrue("artwork above the fold: $artwork", artwork.bottom <= hinge)
        assertTrue("controls below the fold: $controls", controls.top >= hinge)
        assertTrue(artwork.width >= 80f)
    }

    @Test fun bookPostureNowPlayingKeepsTheStackedLayout() {
        player(FoldableUnfoldedLandscape, FoldingFeature.Orientation.VERTICAL)
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertTrue(artwork.bottom <= controls.top)
    }

    private companion object {
        val Phone = DpSize(412.dp, 915.dp)
        val PhoneLandscape = DpSize(915.dp, 412.dp)
        val FoldableInnerPortrait = DpSize(701.dp, 841.dp)
        val SmallTabletPortrait = DpSize(800.dp, 1280.dp)
        val TabletLandscape = DpSize(1280.dp, 800.dp)
        val FoldableUnfoldedLandscape = DpSize(841.dp, 701.dp)
    }
}
