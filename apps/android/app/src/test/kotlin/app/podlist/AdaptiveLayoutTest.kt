@file:OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.unit.Density
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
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
    @Test fun foldableInnerPortraitUsesTheRail() = assertEquals("rail", navigation(FoldableInnerPortrait))
    @Test fun tabletLandscapeUsesTheRail() = assertEquals("rail", navigation(TabletLandscape))
    @Test fun unfoldedFoldableLandscapeUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape))
    @Test fun bookPostureUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape, FoldingFeature.Orientation.VERTICAL))
    @Test fun tabletopPostureUsesTheBar() = assertEquals("bar", navigation(FoldableInnerPortrait, FoldingFeature.Orientation.HORIZONTAL))

    @Test fun contextualSelectionReservesTheRailEvenWithLargeType() {
        val chrome = ContextualChrome()
        val owner = Any()
        compose.setContent {
            Window(TabletLandscape) {
                CompositionLocalProvider(LocalContextualChrome provides chrome, LocalDensity provides Density(1f, 2f)) {
                    PodListNavigationSuite(Destination.Library, select = {}) {
                        Box(Modifier.fillMaxSize().track("content"))
                    }
                }
            }
        }
        compose.waitForIdle()
        val before = rects.getValue("content")
        val playlists = compose.onNodeWithText("Playlists")
        playlists.assertIsEnabled()
        assertTrue(playlists.getUnclippedBoundsInRoot().right.value <= before.left)
        compose.runOnIdle { chrome.set(owner, true) }
        playlists.assertIsNotEnabled()
        compose.runOnIdle { assertEquals(before, rects.getValue("content")) }
        compose.runOnIdle { chrome.remove(owner) }
        playlists.assertIsEnabled()
        compose.runOnIdle { assertEquals(before, rects.getValue("content")) }
    }

    @Test fun landscapeDraftFitsTheViewportAboveTheKeyboard() {
        // Pixel 7 landscape, after the status bar, rail and keyboard.
        compose.setContent {
            Window(DpSize(592.dp, 122.dp)) {
                PlaylistDraftLayout(field = {
                    OutlinedTextField("Weekend", {}, Modifier.fillMaxWidth().testTag("field"),
                        label = { Text("Name") }, singleLine = true)
                }) {
                    TextButton(onClick = {}) { Text("Discard draft") }
                    CommitButton(onClick = {}) { Text("Create Playlist") }
                }
            }
        }
        val field = compose.onNodeWithTag("field").getUnclippedBoundsInRoot()
        val viewport = compose.onNodeWithTag("window").getUnclippedBoundsInRoot()
        assertTrue("Field $field starts above $viewport", field.top >= viewport.top)
        assertTrue(field.bottom <= viewport.bottom)
        assertTrue(field.right - field.left >= 240.dp)
        for (label in listOf("Discard draft", "Create Playlist")) {
            val button = compose.onNodeWithText(label).getUnclippedBoundsInRoot()
            assertTrue(button.left >= field.right)
            assertTrue(button.right <= viewport.right)
            assertTrue("$label $button below $viewport, field $field", button.bottom <= viewport.bottom)
            assertTrue(button.bottom - button.top >= 48.dp)
        }
    }

    @Test fun enlargedDraftCanScrollPastValidationToBothActions() {
        compose.setContent {
            Window(DpSize(360.dp, 122.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PlaylistDraftLayout(field = {
                        OutlinedTextField("Weekend", {}, Modifier.fillMaxWidth().testTag("field"),
                            label = { Text("Name") }, singleLine = true, isError = true,
                            supportingText = { Text("Choose another name") })
                    }) {
                        TextButton(onClick = {}) { Text("Discard draft") }
                        CommitButton(onClick = {}) { Text("Create Playlist") }
                    }
                }
            }
        }
        for (label in listOf("Discard draft", "Create Playlist")) {
            compose.onNodeWithText(label).performScrollTo().assertIsDisplayed()
        }
        compose.onNodeWithTag("field").performScrollTo().assertIsDisplayed()
    }

    @Test fun enlargedEntryActionsSaveWidthWithoutShrinkingTargets() {
        var scale by mutableStateOf(1f)
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                EntryActions {
                    ActionIcon(R.drawable.ic_play, "Play from here") {}
                    ActionIcon(R.drawable.ic_entry_actions, "Entry actions") {}
                }
            }
        }
        val play = compose.onNodeWithContentDescription("Play from here")
        val menu = compose.onNodeWithContentDescription("Entry actions")
        assertEquals(play.getUnclippedBoundsInRoot().right, menu.getUnclippedBoundsInRoot().left)
        compose.runOnIdle { scale = 2f }
        val first = play.getUnclippedBoundsInRoot()
        val second = menu.getUnclippedBoundsInRoot()
        assertEquals(first.left, second.left)
        assertEquals(first.bottom, second.top)
        for (target in listOf(first, second)) {
            assertEquals(48.dp, target.right - target.left)
            assertEquals(48.dp, target.bottom - target.top)
        }
    }

    @Test fun playerListsStayCentredAndBoundedOnTablet() {
        compose.setContent { Window(TabletLandscape) { DetailColumn { Box(Modifier.fillMaxSize().track("entries")) } } }
        compose.waitForIdle()
        val entries = rects.getValue("entries")
        assertEquals(592f, entries.width, 1f)
        assertEquals(rects.getValue("window").center.x, entries.center.x, 1f)
    }

    @Test fun tabletDetailsStayReadableWhenExtraSpaceIsAvailable() {
        compose.setContent { Window(TabletLandscape) { Panes() } }
        select("e2")
        assertTrue(showsDetail("e2"))
        val detail = rects.getValue("detail")
        assertEquals(592f, detail.width, 1f)
        assertTrue(rects.getValue("list").right <= detail.left)
    }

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

    @Test fun landscapePhoneKeepsOnePaneAndMovesNavigationToTheSide() =
        assertOnePane(DpSize(914.dp, 411.dp))

    @Test fun landscapePhoneUsesRail() = assertEquals("rail", navigation(DpSize(914.dp, 411.dp)))

    @Test fun directoryFollowsParentAcrossDrillInAndSettings() {
        for (root in listOf("view", "playlist", "subscription")) {
            val parent = "$root:id"
            assertEquals(parent, directorySelection(listOf("view:old", parent, "episode:e1", "episode:e2")))
            val settings = if (root == "view") "view-edit" else "$root-settings"
            assertEquals(parent, directorySelection(listOf(parent, "$settings:id")))
        }
        assertEquals("search", directorySelection(listOf("subscription:s", "search", "episode:e")))
        assertEquals(null, directorySelection(emptyList()))
    }

    @Test fun compactPhoneShowsOnePane() = assertOnePane(Phone)
    @Test fun foldableInnerPortraitShowsOnePane() = assertOnePane(FoldableInnerPortrait)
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

    @Test fun tabletopHeaderRespondsToAvailableLowerPaneHeight() {
        var available by mutableStateOf(644.dp)
        compose.setContent {
            Window(DpSize(884.dp, 852.dp)) {
                Box(Modifier.height(available)) {
                    val navigator = rememberRouteNavigator(listOf("subscription:1"))
                    ListDetailPanes(navigator, list = {}, detail = {
                        Text(if (LocalShortTabletop.current) "Short header" else "Full header")
                    })
                }
            }
        }
        fold(FoldingFeature.Orientation.HORIZONTAL)
        compose.onNodeWithText("Short header").assertIsDisplayed()
        compose.runOnIdle { available = 852.dp }
        compose.onNodeWithText("Full header").assertIsDisplayed()
    }

    @Test fun wideTabletopKeepsDetailBelowOffCentreFold() {
        compose.setContent { Window(DpSize(884.dp, 852.dp)) { Panes() } }
        compose.waitForIdle()
        val bounds = android.graphics.Rect(0, 0, 884, 852)
        folds.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(
            testFold(bounds, 382, 12, FoldingFeature.State.HALF_OPENED, FoldingFeature.Orientation.HORIZONTAL))))
        select("e1")
        assertTrue(showsDetail("e1"))
        assertTrue(rects.getValue("list").bottom <= 376f)
        assertTrue(rects.getValue("detail").top >= 388f)
        assertEquals(rects.getValue("list").left, rects.getValue("detail").left, 1f)
        assertEquals(rects.getValue("list").right, rects.getValue("detail").right, 1f)
    }

    @Test fun tabletopPostureShowsOnePane() {
        compose.setContent { Window(FoldableInnerPortrait) { Panes() } }
        fold(FoldingFeature.Orientation.HORIZONTAL)
        select("e1")
        assertTrue(showsDetail("e1")); assertFalse(shown("list"))
    }

    @Test fun liveResizeKeepsDetailAndUpdatesPanesWithoutAnotherTap() {
        var size by mutableStateOf(Phone)
        compose.setContent { Window(size) { Panes() } }
        select("e2")
        size = TabletLandscape
        assertTrue(shown("list")); assertTrue(showsDetail("e2"))
        size = SmallTabletPortrait
        assertFalse(shown("list")); assertTrue(showsDetail("e2"))
        size = FoldableUnfoldedLandscape
        assertTrue(shown("list")); assertTrue(showsDetail("e2"))
    }

    @Test fun liveResizeAtRootNeverInventsASelection() {
        var size by mutableStateOf(TabletLandscape)
        compose.setContent { Window(size) { Panes() } }
        compose.onNodeWithText("Nothing selected").assertIsDisplayed()
        size = Phone
        assertTrue(shown("list")); assertFalse(shown("detail"))
        size = TabletLandscape
        compose.onNodeWithText("Nothing selected").assertIsDisplayed()
    }

    /** Full Activity recreation restores the navigator's saved history at the new size. */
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

    @Test fun bookPostureNowPlayingKeepsTransportOffTheHinge() {
        val hinge = player(FoldableUnfoldedLandscape, FoldingFeature.Orientation.VERTICAL)!!
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertTrue(artwork.right < hinge)
        assertTrue(controls.left > hinge)
        assertTrue(controls.width >= 304f)
    }

    @Test fun tabletNowPlayingUsesTwoColumnsWithBoundedControls() {
        player(TabletLandscape)
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertTrue(artwork.right < controls.left)
        assertTrue(controls.width in 304f..560f)
        assertTrue(artwork.top < controls.bottom && controls.top < artwork.bottom)
    }

    @Test fun tabletopScrollingKeepsArtworkAndActionsOnTheirOwnSide() {
        compose.setContent {
            Window(FoldableInnerPortrait) {
                PlayerLayout(artwork = { Box(Modifier.size(it).track("artwork")) }) {
                    Spacer(Modifier.height(720.dp))
                    Text("Last action", Modifier.track("last"))
                }
            }
        }
        val hinge = fold(FoldingFeature.Orientation.HORIZONTAL)
        val initial = rects.getValue("artwork")
        compose.onNodeWithText("Last action").performScrollTo().assertIsDisplayed()
        compose.waitForIdle()
        assertEquals(initial, rects.getValue("artwork"))
        assertTrue(rects.getValue("last").top > hinge)
    }

    private companion object {
        val Phone = DpSize(412.dp, 915.dp)
        val FoldableInnerPortrait = DpSize(701.dp, 841.dp)
        val SmallTabletPortrait = DpSize(800.dp, 1280.dp)
        val TabletLandscape = DpSize(1280.dp, 800.dp)
        val FoldableUnfoldedLandscape = DpSize(841.dp, 701.dp)
    }
}
