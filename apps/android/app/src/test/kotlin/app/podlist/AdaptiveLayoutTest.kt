@file:OptIn(androidx.compose.material3.adaptive.ExperimentalMaterial3AdaptiveApi::class)

package app.podlist

import app.podlist.domain.SettingsPage
import app.podlist.domain.SettingKey
import app.podlist.domain.AudioChoices
import app.podlist.domain.Change
import app.podlist.domain.TrimSilence
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.adaptive.layout.ListDetailPaneScaffoldRole
import androidx.compose.material3.adaptive.navigation.BackNavigationBehavior
import androidx.compose.runtime.LaunchedEffect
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
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.WindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.graphics.luminance
import app.podlist.data.Appearance
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeUp
import androidx.compose.ui.test.click
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.semantics.SemanticsActions
import kotlinx.coroutines.awaitCancellation
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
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
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextInputSelection
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.hasScrollToIndexAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntOffset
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
import org.robolectric.annotation.GraphicsMode

/** The app's own adaptive pieces (PodListNavigationSuite, rememberRouteNavigator with ListDetailPanes,
 * PlayerLayout) at phone, foldable and tablet window sizes. The window size reaches them the way a
 * device's does, through LocalWindowInfo, and folds through WindowInfoTracker. mdpi: 1 px is 1 dp.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1600dp-h1400dp-mdpi")
class AdaptiveLayoutTest {
    @Test fun firstSyncShowsProgressAndReplacesTheSpinnerWithAnActionableFailure() {
        assertTrue(!directoryReady(Destination.Views, hasState = true, hasLibrary = false))
        assertTrue(directoryReady(Destination.Playlists, hasState = true, hasLibrary = false))
        assertTrue(directoryReady(Destination.Views, hasState = true, hasLibrary = true))
        var status by mutableStateOf(SyncStatus.Loading)
        var retried = false
        compose.setContent {
            Window(DpSize(360.dp, 480.dp)) {
                InitialSyncPanel(status, 23, R.string.sync_server_error) { retried = true }
            }
        }
        compose.onNodeWithText("23 Episodes received", substring = true).assertIsDisplayed()
        compose.mainClock.advanceTimeBy(9_000)
        compose.onNodeWithText("Still waiting", substring = true).assertIsDisplayed()
        compose.runOnIdle { status = SyncStatus.Offline }
        compose.onNodeWithText("23 Episodes received", substring = true).assertDoesNotExist()
        compose.onNodeWithText("Server unreachable", substring = true).assertIsDisplayed()
        compose.onNodeWithText("Retry sync").performClick()
        compose.runOnIdle { assertTrue(retried) }
    }

    @Test fun disabledEffectExplainsServerRequirementToAccessibilityWithoutRepeatingItOnScreen() {
        var supported by mutableStateOf(false)
        var opened = false
        compose.setContent {
            Window(DpSize(320.dp, 480.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    Column {
                        AudioEffectRow("Trim silence", "Gentle", false, "Shorten long pauses.", supported) { opened = true }
                    }
                }
            }
        }
        val reason = androidx.compose.ui.test.SemanticsMatcher.expectValue(
            androidx.compose.ui.semantics.SemanticsProperties.StateDescription,
            "Update your PodList server to change these settings.")
        compose.onNodeWithText("Gentle").assertIsDisplayed().assertIsNotEnabled()
        compose.onNode(reason).assertExists()
        compose.runOnIdle { supported = true }
        compose.onNode(reason).assertDoesNotExist()
        compose.onNodeWithText("Gentle").assertIsEnabled().performClick()
        compose.runOnIdle { assertTrue(opened) }
    }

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

    @Test fun settingsKeepsItsOwnListAndDetailClearOfBothHinges() {
        compose.setContent {
            Window(DpSize(880.dp, 840.dp)) {
                SettingsPanes(SettingsPage.Server) { page, active ->
                    Box(Modifier.fillMaxSize().track(if (active) "active" else "list")) { Text(page.route) }
                }
            }
        }
        val vertical = fold(FoldingFeature.Orientation.VERTICAL)
        assertTrue(rects.getValue("list").right <= vertical)
        assertTrue(rects.getValue("active").left >= vertical)
        val horizontal = fold(FoldingFeature.Orientation.HORIZONTAL)
        assertTrue(rects.getValue("list").bottom <= horizontal)
        assertTrue(rects.getValue("active").top >= horizontal)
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

    @OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun enlargedToolbarKeepsShortTitlesInlineAndMovesActionsBelowLongOnes() {
        var title by mutableStateOf("Views")
        compose.setContent {
            Window(DpSize(412.dp, 480.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PodListTopAppBar(titleText = title, buttonSlots = 4,
                        title = { Text(title, Modifier.track("title"), maxLines = 2) },
                        actions = { Box(Modifier.size(192.dp, 48.dp).track("actions")) })
                }
            }
        }
        compose.runOnIdle {
            assertTrue("Expected one row: $rects", rects.getValue("title").center.y in rects.getValue("actions").top..rects.getValue("actions").bottom)
            title = "New Episodes from the Library"
        }
        compose.runOnIdle { assertTrue("Expected separate rows: $rects", rects.getValue("actions").top >= rects.getValue("title").bottom) }
    }

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun tabletopSubscriptionActionKeepsItsSpokenHintAndFitsAboveTheHinge() {
        var scale by mutableStateOf(1f)
        var opened = false
        compose.setContent {
            Window(DpSize(592.dp, 160.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                    Column { SubscriptionSelectionRow(tabletop = true, selected = false) { opened = true } }
                }
            }
        }
        val row = compose.onNodeWithText("Select Subscriptions")
        val bounds = row.getUnclippedBoundsInRoot()
        assertTrue("Tabletop action $bounds", (bounds.bottom - bounds.top).value in 48f..60f)
        compose.runOnIdle { scale = 2f }
        compose.onNodeWithText("Change Download Rules together").assertDoesNotExist()
        assertEquals("Change Download Rules together", row.fetchSemanticsNode().config[SemanticsActions.OnClick].label)
        row.assertIsDisplayed().performClick()
        compose.runOnIdle { assertTrue(opened) }
    }

    @Test fun playlistCreationHistoryDescribesWhatWillHappen() {
        val edit = AppMessage(R.string.playlist_created, formatArgs = listOf("Outdoors"))
        var undo by mutableStateOf(true)
        compose.setContent {
            if (undo) HistoryButton({ undo = false }, edit, null, null)
            else HistoryButton(null, null, { undo = true }, edit)
        }
        compose.onNodeWithContentDescription("Undo: Move Playlist “Outdoors” to Trash").performClick()
        compose.onNodeWithContentDescription("Redo: Restore Playlist “Outdoors”").assertIsDisplayed()
    }

    @Test fun enlargedBottomNavigationGivesTheSelectionPillRoom() {
        compose.setContent {
            Window(Phone) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PodListNavigationSuite(Destination.Playlists, select = {}) { Text("Content") }
                }
            }
        }
        val height = compose.onNodeWithText("Playlists").getUnclippedBoundsInRoot().let { it.bottom - it.top }
        assertTrue("Navigation height was $height", height >= 96.dp)
    }

    @Test fun compactPhoneUsesTheBar() = assertEquals("bar", navigation(Phone))
    @Test fun foldableInnerPortraitUsesTheRail() = assertEquals("rail", navigation(FoldableInnerPortrait))
    @Test fun tabletLandscapeUsesTheRail() = assertEquals("rail", navigation(TabletLandscape))
    @Test fun unfoldedFoldableLandscapeUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape))
    @Test fun bookPostureUsesTheRail() = assertEquals("rail", navigation(FoldableUnfoldedLandscape, FoldingFeature.Orientation.VERTICAL))
    @Test fun tabletopPostureUsesTheBar() = assertEquals("bar", navigation(FoldableInnerPortrait, FoldingFeature.Orientation.HORIZONTAL))

    @Test fun wideTabletopMovesNavigationAboveTheHingeAndFreesTheLowerPane() {
        compose.setContent {
            Window(DpSize(884.dp, 852.dp)) {
                PodListNavigationSuite(Destination.Library, select = {}) {
                    Column {
                        Box(Modifier.weight(1f)) { Panes() }
                        Spacer(Modifier.height(72.dp))
                    }
                }
            }
        }
        val hinge = fold(FoldingFeature.Orientation.HORIZONTAL)
        select("e1")
        assertTrue(showsDetail("e1"))
        val library = compose.onNodeWithText("Library").getUnclippedBoundsInRoot()
        assertTrue(library.bottom.value < hinge)
        val detail = rects.getValue("detail")
        assertTrue(detail.top >= hinge)
        assertTrue("detail with mini player: $detail", detail.height >= 350f)
    }

    @Test fun largeTypeKeepsTabletopNavigationOffTheHinge() {
        compose.setContent {
            Window(DpSize(884.dp, 852.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PodListNavigationSuite(Destination.Views, select = {}) { Text("Content") }
                }
            }
        }
        val hinge = fold(FoldingFeature.Orientation.HORIZONTAL)
        assertTrue(compose.onNodeWithText("Views").getUnclippedBoundsInRoot().top.value > hinge)
    }

    @Test fun wideViewFooterKeepsCountBesideActionsUntilTextIsEnlarged() {
        var scale by mutableStateOf(1f)
        compose.setContent {
            Window(DpSize(592.dp, 500.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                    ViewEditorFooter("12 Episodes match") {
                        TextButton(onClick = {}) { Text("Discard draft") }
                        CommitButton(onClick = {}) { Text("Create View") }
                    }
                }
            }
        }
        val count = compose.onNodeWithText("12 Episodes match")
        val discard = compose.onNodeWithText("Discard draft")
        val create = compose.onNodeWithText("Create View")
        assertTrue(count.getUnclippedBoundsInRoot().right < discard.getUnclippedBoundsInRoot().left)
        val button = create.getUnclippedBoundsInRoot()
        val label = count.getUnclippedBoundsInRoot()
        assertTrue(label.top >= button.top && label.bottom <= button.bottom)
        assertEquals(discard.getUnclippedBoundsInRoot().top, button.top)
        compose.runOnIdle { scale = 2f }
        assertTrue(count.getUnclippedBoundsInRoot().bottom < discard.getUnclippedBoundsInRoot().top)
        create.assertIsDisplayed()
    }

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
        val second = Any()
        compose.runOnIdle { chrome.set(owner, true) }
        playlists.assertIsEnabled()
        compose.runOnIdle { assertEquals(before, rects.getValue("content")) }
        compose.runOnIdle {
            chrome.set(second, true)
            chrome.remove(owner)
            assertTrue(chrome.hidden)
        }
        playlists.assertIsEnabled()
        compose.runOnIdle {
            chrome.remove(second)
            assertFalse(chrome.hidden)
        }
        playlists.assertIsEnabled()
        compose.runOnIdle { assertEquals(before, rects.getValue("content")) }
    }

    @Test fun shortViewEditorKeepsTheFocusedNameAndActionsTogetherAcrossResize() {
        var size by mutableStateOf(DpSize(411.dp, 400.dp))
        var nameValue by mutableStateOf(androidx.compose.ui.text.input.TextFieldValue("Travel"))
        compose.setContent {
            Window(size) {
                ViewEditorLayout(creating = true, name = {
                    OutlinedTextField(nameValue, { nameValue = it }, Modifier.fillMaxWidth().padding(16.dp)
                        .testTag("name").focusedInput(), label = { Text("Name") }, singleLine = true)
                }, conditions = {
                    item { Text("Conditions") }
                    item { Spacer(Modifier.height(600.dp)) }
                }) {
                    ViewEditorFooter("15 Episodes match") {
                        TextButton(onClick = {}) { Text("Discard draft") }
                        CommitButton(onClick = {}) { Text("Create View") }
                    }
                }
            }
        }
        val field = compose.onNodeWithTag("name")
        field.performTextInputSelection(androidx.compose.ui.text.TextRange(3))
        val start = field.getUnclippedBoundsInRoot()
        for (width in listOf(914, 994)) {
            compose.runOnIdle { size = DpSize(width.dp, 122.dp) }
            field.assertIsFocused()
            val name = field.getUnclippedBoundsInRoot()
            val create = compose.onNodeWithText("Create View").assertIsDisplayed().getUnclippedBoundsInRoot()
            assertTrue("Field $name and action $create must fit side by side",
                name.top >= 0.dp && name.bottom <= 122.dp && create.left >= name.right && create.bottom <= 122.dp)
            compose.onNodeWithText("15 Episodes match").assertIsDisplayed()
            compose.onNodeWithText("Conditions").assertDoesNotExist()
            // The old keyboard insets can cover almost the entire pane for a layout pass.
            compose.runOnIdle { size = DpSize(width.dp, 24.dp) }
            compose.waitForIdle()
            compose.runOnIdle { size = DpSize(411.dp, 400.dp) }
            assertEquals(start, field.assertIsFocused().getUnclippedBoundsInRoot())
        }
        field.performTextInput("Q")
        compose.runOnIdle { assertEquals("TraQvel", nameValue.text) }
    }

    @Test fun rotatingAnIntentionallyScrolledViewKeepsItsConditionInPlace() {
        var size by mutableStateOf(DpSize(411.dp, 600.dp))
        compose.setContent {
            Window(size) {
                ViewEditorLayout(creating = true, name = { Text("Name") }, conditions = {
                    items(20) { Text("Condition $it", Modifier.height(64.dp)) }
                }) { Text("Create View") }
            }
        }
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(6)
        val anchor = compose.onNodeWithText("Condition 5")
        val start = anchor.assertIsDisplayed().getUnclippedBoundsInRoot()
        compose.runOnIdle { size = DpSize(914.dp, 122.dp) }
        anchor.assertIsDisplayed()
        compose.runOnIdle { size = DpSize(411.dp, 600.dp) }
        assertEquals(start, anchor.assertIsDisplayed().getUnclippedBoundsInRoot())
        // At the end the list has no slack. One frame with landscape system
        // insets in portrait can clamp the offset even though nobody scrolled.
        compose.onNode(hasScrollToIndexAction()).performScrollToIndex(20)
        val last = compose.onNodeWithText("Condition 19")
        val end = last.assertIsDisplayed().getUnclippedBoundsInRoot()
        for (window in listOf(DpSize(914.dp, 300.dp), DpSize(411.dp, 624.dp), DpSize(411.dp, 600.dp))) {
            compose.runOnIdle { size = window }
            compose.waitForIdle()
        }
        assertEquals(end, last.assertIsDisplayed().getUnclippedBoundsInRoot())
    }

    @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
    @Test fun remountingTheDraftNameDoesNotReopenADismissedEditor() {
        var visible by mutableStateOf(true)
        val input = object : InputModeManager {
            override var inputMode by mutableStateOf(InputMode.Touch)
            override fun requestInputMode(inputMode: InputMode) = inputMode == this.inputMode
        }
        compose.setContent {
            val handled = remember { mutableStateOf(false) }
            CompositionLocalProvider(LocalInputModeManager provides input) {
                if (visible) {
                    OutlinedTextField("Travel", {}, Modifier.testTag("name")
                        .focusedInput(initialFocusHandled = handled))
                }
            }
        }
        val field = compose.onNodeWithTag("name")
        field.assertIsFocused()
        compose.runOnIdle { visible = false }
        field.assertDoesNotExist()
        compose.runOnIdle { visible = true }
        // A pane can try to restore its first text field while the cover wakes.
        field.performSemanticsAction(SemanticsActions.RequestFocus).assertIsNotFocused()
        field.performTouchInput { click() }.assertIsFocused()
        compose.runOnIdle { visible = false }
        field.assertDoesNotExist()
        compose.runOnIdle { input.inputMode = InputMode.Keyboard; visible = true }
        field.performSemanticsAction(SemanticsActions.RequestFocus).assertIsFocused()
    }

    @Test fun scrollingPastTheDraftNameReleasesItsCaret() {
        compose.setContent {
            Window(DpSize(411.dp, 400.dp)) {
                val handled = remember { mutableStateOf(false) }
                ViewEditorLayout(creating = true, name = {
                    OutlinedTextField("Travel", {}, Modifier.testTag("name")
                        .focusedInput(initialFocusHandled = handled))
                }, conditions = {
                    items(20) { TextButton({}, Modifier.height(64.dp)) { Text("Condition $it") } }
                }) { Text("Create View") }
            }
        }
        compose.onNodeWithTag("name").performTouchInput { click() }.assertIsFocused()
        val list = compose.onNode(hasScrollToIndexAction())
        list.performTouchInput { swipeUp() }
        compose.onNodeWithText("Condition 0").assertDoesNotExist()
        compose.waitForIdle()
        list.performScrollToIndex(0)
        compose.onNodeWithTag("name").assertIsDisplayed().assertIsNotFocused()
    }

    @Test fun partiallyScrolledNameLosesItsHandleWithoutMovingTheForm() {
        compose.setContent {
            Window(DpSize(443.dp, 464.dp)) {
                ScreenFrame("New View", showUndo = false, route = "new-view:travel", back = {}) {
                    val handled = remember { mutableStateOf(false) }
                    ViewEditorLayout(creating = true, name = {
                        OutlinedTextField("Travel", {}, Modifier.padding(16.dp).testTag("name")
                            .focusedInput(initialFocusHandled = handled))
                    }, conditions = {
                        items(6) { Text("Condition $it", Modifier.height(56.dp)) }
                    }) { Text("Create View", Modifier.height(24.dp)) }
                }
            }
        }
        val field = compose.onNodeWithTag("name")
        field.performTouchInput { click() }.assertIsFocused()
        val list = compose.onNode(hasScrollToIndexAction())
        list.performTouchInput { swipeUp() }
        compose.waitForIdle()
        field.assertIsDisplayed().assertIsNotFocused()
        compose.onNodeWithText("Condition 5").assertIsDisplayed()
        list.performScrollToIndex(0)
        field.assertIsNotFocused().performTouchInput { click() }.assertIsFocused()
    }

    @Test fun podcastCountsDistinguishPendingFromAnEmptyResult() {
        val empty = PodcastEpisodeIndex(emptyList()).fullDisplay.count
        var count by mutableStateOf<app.podlist.data.PodcastEpisodeCount?>(null)
        var pending by mutableStateOf(true)
        compose.setContent { Text(podcastCountLabel(count, pending)) }
        compose.onNodeWithText("0 Episodes").assertDoesNotExist()
        compose.runOnIdle { count = empty }
        compose.onNodeWithText("0 Episodes").assertDoesNotExist()
        compose.runOnIdle { pending = false }
        compose.onNodeWithText("0 Episodes").assertIsDisplayed()
        compose.runOnIdle { count = app.podlist.data.PodcastEpisodeCount(0, 5, true) }
        compose.onNodeWithText("0 of 5 Episodes").assertIsDisplayed()
        compose.runOnIdle { pending = true }
        compose.onNodeWithText("0 of 5 Episodes").assertDoesNotExist()
    }

    @Test fun shortEnlargedViewCanReachNameActionsAndConditions() {
        compose.setContent {
            Window(DpSize(360.dp, 122.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    ViewEditorLayout(creating = true, name = {
                        OutlinedTextField("Travel", {}, label = { Text("Name") }, singleLine = true)
                    }, conditions = {
                        item { Text("Conditions") }
                    }) {
                        ViewEditorFooter("15 Episodes match") {
                            TextButton(onClick = {}) { Text("Discard draft") }
                            CommitButton(onClick = {}) { Text("Create View") }
                        }
                    }
                }
            }
        }
        val list = compose.onNode(hasScrollToIndexAction())
        for (label in listOf("Create View", "Conditions", "Discard draft", "Travel")) {
            list.performScrollToNode(hasText(label))
            compose.onNodeWithText(label).assertIsDisplayed()
        }
    }

    @Test fun landscapeDraftFitsTheViewportAboveTheKeyboard() {
        // Pixel 7 landscape, after the status bar, rail and keyboard.
        compose.setContent {
            Window(DpSize(592.dp, 122.dp)) {
                PlaylistDraftLayout(field = {
                    OutlinedTextField("Weekend", {}, Modifier.fillMaxWidth().testTag("field"),
                        label = { Text("Name") }, singleLine = true, supportingText = { PlaylistNameFeedback(null) })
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

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun correctingADuplicateDoesNotMoveTheCommitButton() {
        var problem by mutableStateOf<String?>(null)
        compose.setContent {
            Window(DpSize(411.dp, 520.dp)) {
                PlaylistDraftLayout(field = {
                    OutlinedTextField("Default", {}, Modifier.fillMaxWidth(),
                        label = { Text("Name") }, singleLine = true, isError = problem != null,
                        supportingText = { PlaylistNameFeedback(problem) })
                }) { CommitButton(onClick = {}) { Text("Create Playlist") } }
            }
        }
        val button = compose.onNodeWithText("Create Playlist")
        val before = button.getUnclippedBoundsInRoot()
        val window = compose.onNodeWithTag("window").getUnclippedBoundsInRoot()
        assertEquals(window.bottom - 8.dp, before.bottom)
        compose.runOnIdle { problem = "There’s already a Playlist called “Default”." }
        compose.onNodeWithText(problem!!).assertIsDisplayed()
        assertEquals(before, button.getUnclippedBoundsInRoot())
        compose.runOnIdle { problem = null }
        assertEquals(before, button.getUnclippedBoundsInRoot())
    }

    @Test fun onlyOneTitleRemainsWhenTheHeadingScrollsUnderTheBar() {
        var top by mutableStateOf(16.dp)
        compose.setContent {
            val title = remember { CollapsingTitle() }
            Column {
                Box(Modifier.height(64.dp)) { if (!title.headlineVisible) Text("Deep Field", Modifier.testTag("pinned")) }
                Box(Modifier.fillMaxSize().titleViewport(title)) {
                    Text("Deep Field", Modifier.offset { IntOffset(0, top.roundToPx()) }.headlineVisibility(title))
                }
            }
        }
        for (offset in listOf(16, -2, -12, 12)) {
            compose.runOnIdle { top = offset.dp }
            compose.onNodeWithText("Deep Field").assertIsDisplayed()
            assertEquals(offset < 0, shown("pinned"))
        }
    }

    @Test fun switchMenuDescribesPlaybackOnlyForNonemptyPlaylists() {
        val active = app.podlist.domain.State.initial().playlists.single()
        val filled = active.copy(id = "commute", name = "Commute", entries = listOf(app.podlist.domain.Entry("ep", 0.0, 0L)))
        val empty = active.copy(id = "empty", name = "Empty")
        compose.setContent { PlayerPlaylistHeader(active, listOf(active, filled, empty)) {} }
        compose.onNodeWithText("Switch Playlist").performClick()
        compose.onNodeWithText("Switch and play").assertIsDisplayed()
        compose.onNodeWithContentDescription("Switch to “Commute” and play").assertIsDisplayed()
        compose.onNodeWithContentDescription("Switch to “Empty”").assertIsDisplayed()
    }

    @Test fun playerShowsTheActivePlaylistAndGroupsSwitchTargetsBehindOneCommand() {
        val active = app.podlist.domain.State.initial().playlists.single()
        val other = active.copy(id = "commute", name = "Commute")
        var chosen: String? = null
        compose.setContent {
            Window(DpSize(411.dp, 720.dp)) {
                PlayerPlaylistHeader(active, listOf(active, other)) { chosen = it }
            }
        }
        compose.onNodeWithText("Switch Playlist").assertIsDisplayed()
        compose.onNodeWithText("Commute").assertDoesNotExist()
        compose.onNodeWithText("Switch Playlist").performClick()
        compose.onNodeWithContentDescription("Switch to “Commute”").assertIsDisplayed().performClick()
        compose.waitForIdle()
        assertEquals(other.id, chosen)
        compose.onNodeWithText("Commute").assertDoesNotExist()
    }

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun enlargedPlaylistTabsKeepTheFullSpokenNameAndFitThePhone() {
        var selected by mutableStateOf(0)
        compose.setContent {
            Window(DpSize(411.dp, 914.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PlaylistTabs(selected) { selected = it }
                }
            }
        }
        val timeline = compose.onNodeWithContentDescription("Listening Timeline")
        val bounds = timeline.getUnclippedBoundsInRoot()
        assertTrue("Timeline ends at ${bounds.right}", bounds.right <= 411.dp)
        timeline.performClick()
        compose.runOnIdle { assertEquals(2, selected) }
    }

    @Test fun enlargedFoldGivesTheLongerDetailColumnMoreSpace() {
        compose.setContent {
            Window(DpSize(852.dp, 883.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                    PodListNavigationSuite(Destination.Playlists, select = {}) { Panes() }
                }
            }
        }
        select("e1")
        assertTrue(showsDetail("e1"))
        assertFalse(shown("list"))
        assertEquals(592f, rects.getValue("detail").width, 1f)

        // Changing posture must keep the selected route while restoring the
        // physical partitions, even when the same flat screen used one pane.
        val hinge = fold(FoldingFeature.Orientation.VERTICAL)
        assertTrue(shown("list"))
        assertTrue(showsDetail("e1"))
        assertTrue(rects.getValue("list").right <= hinge)
        assertTrue(rects.getValue("detail").left >= hinge)
        folds.overrideWindowLayoutInfo(TestWindowLayoutInfo(emptyList()))
        compose.waitForIdle()
        assertFalse(shown("list"))
        assertTrue(showsDetail("e1"))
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

    @Test fun openingEntriesOnWideTabletKeepsArtworkVisibleAndTransportInPlace() {
        var expanded by mutableStateOf(false)
        compose.setContent {
            Window(DpSize(1200.dp, 640.dp)) {
                PlayerLayout(
                    artwork = { Box(Modifier.size(it).track("art")) },
                    entries = if (expanded) ({ Box(Modifier.fillMaxSize().track("queue")) }) else null,
                    controls = { Box(Modifier.fillMaxWidth().height(160.dp).track("transport")) }
                )
            }
        }
        compose.waitForIdle()
        val before = rects.getValue("transport")
        assertEquals(512f, rects.getValue("art").width, 1f)
        compose.runOnIdle { expanded = true }
        compose.onNodeWithTag("art").assertIsDisplayed()
        compose.onNodeWithTag("queue").assertIsDisplayed()
        val queue = rects.getValue("queue")
        val art = rects.getValue("art")
        assertTrue(queue.width in 420f..592f && queue.right <= art.left)
        assertTrue(art.width >= 268f && art.right <= before.left)
        assertEquals(before, rects.getValue("transport"))
        compose.runOnIdle { expanded = false }
        compose.onNodeWithTag("queue").assertDoesNotExist()
        assertEquals(before, rects.getValue("transport"))
    }

    @Test fun narrowerAndEnlargedTabletsKeepEntriesInTheArtworkPane() {
        var enlarged by mutableStateOf(false)
        compose.setContent {
            Window(DpSize(if (enlarged) 1200.dp else 1080.dp, 640.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, if (enlarged) 2f else 1f)) {
                    PlayerLayout(artwork = { Box(Modifier.size(it).track("art")) },
                        entries = { Box(Modifier.fillMaxSize().track("queue")) },
                        controls = { Box(Modifier.fillMaxWidth().height(160.dp).track("transport")) })
                }
            }
        }
        for (large in listOf(false, true)) {
            compose.runOnIdle { enlarged = large }
            compose.onNodeWithTag("art").assertDoesNotExist()
            compose.onNodeWithTag("queue").assertIsDisplayed()
            val queue = rects.getValue("queue")
            assertTrue(queue.width >= 540f && queue.right <= rects.getValue("transport").left)
        }
    }

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun keyboardFocusPaintsAContrastingRingWithoutMovingButtons() {
        var theme by mutableStateOf(Appearance.Light)
        compose.setContent {
            val mode = androidx.compose.ui.platform.LocalInputModeManager.current
            LaunchedEffect(Unit) { mode.requestInputMode(androidx.compose.ui.input.InputMode.Keyboard) }
            PodListTheme(theme) {
                androidx.compose.material3.Surface {
                    Column {
                        PodListButton({}) { Text("Filled") }
                        PodListFilledTonalButton({}) { Text("Tonal") }
                        PodListOutlinedButton({}) { Text("Outlined") }
                        PodListTextButton({}) { Text("Text") }
                    }
                }
            }
        }
        for (mode in listOf(Appearance.Light, Appearance.Dark)) {
            compose.runOnIdle { theme = mode }
            for (label in listOf("Filled", "Tonal", "Outlined", "Text")) {
                val node = compose.onNodeWithText(label)
                val before = node.getUnclippedBoundsInRoot()
                node.performSemanticsAction(SemanticsActions.RequestFocus).assertIsFocused()
                assertEquals(before, node.getUnclippedBoundsInRoot())
                val pixels = node.captureToImage().toPixelMap()
                val x = pixels.width / 2
                // At mdpi the ring is two pixels thick, inset from the Material surface.
                val fill = pixels[x, 10].luminance()
                val contrast = (1..8).map { y ->
                    val ink = pixels[x, y].luminance()
                    (maxOf(ink, fill) + .05f) / (minOf(ink, fill) + .05f)
                }
                assertTrue("$mode $label focus contrast $contrast", contrast.count { it >= 3f } >= 2)
            }
        }
    }

    @Test fun movingTabFocusLeavesTheActivePlaylistTabAndItsGeometryAlone() {
        var selected = 0
        compose.setContent {
            val mode = LocalInputModeManager.current
            LaunchedEffect(Unit) { mode.requestInputMode(InputMode.Keyboard) }
            PlaylistTabs(selected) { selected = it }
        }
        val history = compose.onNodeWithContentDescription("History")
        val bounds = history.getUnclippedBoundsInRoot()
        history.performSemanticsAction(SemanticsActions.RequestFocus).assertIsFocused()
        assertEquals(bounds, history.getUnclippedBoundsInRoot())
        assertEquals(0, selected)
        history.performClick()
        compose.runOnIdle { assertEquals(1, selected) }
    }

    @Test fun historyCommandsNameTheValueEachActionWillSet() {
        compose.setContent {
            val before = Change.SetAudioSettings(null, AudioChoices())
            val next = before.copy(settings = AudioChoices(trimSilence = TrimSilence.Gentle))
            val description = androidx.compose.ui.platform.LocalContext.current.playbackEditMessage(next, before)
            HistoryButton({}, description, {}, description)
        }
        compose.onNodeWithContentDescription("Undo or Redo").performClick()
        compose.onNodeWithText("Undo: Restore Trim silence to Off").assertIsDisplayed()
        compose.onNodeWithText("Redo: Set Trim silence to Gentle").assertIsDisplayed()
    }

    @OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun narrowLibraryTitleClearsFiveFullSizeActions() {
        compose.setContent {
            Window(DpSize(328.dp, 220.dp)) {
                PodListTopAppBar(titleText = "Library", buttonSlots = 5,
                    title = { Text("Library", Modifier.track("title")) },
                    actions = { Box(Modifier.size(240.dp, 48.dp).track("actions")) })
            }
        }
        compose.runOnIdle {
            val title = rects.getValue("title")
            val actions = rects.getValue("actions")
            assertTrue("$rects", title.center.y in actions.top..actions.bottom)
            assertTrue("$rects", actions.left - title.right >= 12f)
        }
    }

    @Test fun historySlotSupportsRedoAloneAndBothActionsAfterFeedback() {
        var redone = 0
        var undone = 0
        var both by mutableStateOf(false)
        compose.setContent {
            HistoryButton(if (both) ({ undone++ }) else null, null, { redone++ }, null)
        }
        compose.onNodeWithContentDescription("Redo").assertIsDisplayed().performClick()
        compose.runOnIdle { assertEquals(1, redone); both = true }
        compose.onNodeWithContentDescription("Undo or Redo").performClick()
        compose.onNodeWithText("Redo").assertIsDisplayed()
        compose.onNodeWithText("Undo").performClick()
        compose.runOnIdle { assertEquals(1, undone) }
    }

    @Test fun shortcutReferenceMatchesTheAndroidPanel() {
        assertEquals(listOf("Ctrl+F", "Ctrl+P", "Ctrl+A", "Ctrl+Z", "Ctrl+Shift+Z"), appShortcuts.map { it.keys })
        assertEquals(listOf(R.string.m4_search_library, R.string.toggle_playback, R.string.select_all, R.string.undo, R.string.m4_redo), appShortcuts.map { it.label })
    }

    @Test fun newEmptyPlaylistKeepsKeyboardFocusInTheDetailPane() {
        compose.setContent {
            val mode = androidx.compose.ui.platform.LocalInputModeManager.current
            var submitted by remember { mutableStateOf(false) }
            TextButton(onClick = {
                mode.requestInputMode(androidx.compose.ui.input.InputMode.Keyboard)
                submitted = true
            }) { Text("Submit") }
            if (submitted) PlaylistTabs(0, focusOnArrival = true) {}
        }
        compose.onNodeWithText("Submit").performClick()
        compose.onNodeWithContentDescription("Entries").assertIsFocused()
    }

    @Test fun playerListsStayCentredAndBoundedOnTablet() {
        compose.setContent { Window(TabletLandscape) { DetailColumn { Box(Modifier.fillMaxSize().track("entries")) } } }
        compose.waitForIdle()
        val entries = rects.getValue("entries")
        assertEquals(592f, entries.width, 1f)
        assertEquals(rects.getValue("window").center.x, entries.center.x, 1f)
    }

    @Test fun sheetsFollowTheirPaneOnEitherSideOfTheHinge() {
        assertEquals(220.dp, SheetPane(440.dp, 840.dp).offsetIn(1280.dp))
        assertEquals((-213).dp, SheetPane(0.dp, 426.dp).offsetIn(852.dp))
        assertEquals(213.dp, SheetPane(426.dp, 426.dp).offsetIn(852.dp))
        assertEquals(0.dp, SheetPane(0.dp, 411.dp).offsetIn(411.dp))
    }

    @Test fun tabletDetailsStayReadableWhenExtraSpaceIsAvailable() {
        compose.setContent { Window(TabletLandscape) { Panes() } }
        select("e2")
        assertTrue(showsDetail("e2"))
        val detail = rects.getValue("detail")
        assertEquals(592f, detail.width, 1f)
        assertTrue(rects.getValue("list").right <= detail.left)
        val surface = rects.getValue("surface")
        assertTrue(surface.width > detail.width)
        assertEquals(surface.center.x, detail.center.x, 1f)
    }

    // List and detail.

    @Composable
    private fun testNavigator(details: List<String>) = rememberRouteNavigator(
        Destination.Views,
        remember { BrowsingState(app.podlist.domain.BrowsingContext(stacks = mapOf("Views" to details))) }
    )

    @Composable
    private fun Panes() {
        val navigator = testNavigator(emptyList())
        val scope = rememberCoroutineScope()
        ListDetailPanes(navigator,
            list = {
                Column(Modifier.fillMaxSize().paneContent().track("list")) {
                    listOf("e1", "e2").forEach { id ->
                        TextButton(onClick = { scope.launch { navigator.navigateTo(ListDetailPaneScaffoldRole.Detail, "episode:$id") } }) { Text("Open $id") }
                    }
                }
            },
            detail = {
                Box(Modifier.fillMaxSize().track("surface")) {
                    Box(Modifier.fillMaxSize().paneContent().track("detail")) {
                        Text(navigator.currentDestination?.contentKey ?: "Nothing selected")
                    }
                }
            })
    }

    private fun shown(tag: String): Boolean {
        compose.waitForIdle()
        return compose.onAllNodesWithTag(tag).fetchSemanticsNodes().isNotEmpty() && runCatching { compose.onNodeWithTag(tag).assertIsDisplayed() }.isSuccess
    }
    private fun select(episode: String) = compose.onNodeWithText("Open $episode").performClick()
    private fun showsDetail(episode: String) = shown("detail") &&
        compose.onAllNodesWithText("episode:$episode").fetchSemanticsNodes().isNotEmpty() && runCatching { compose.onNodeWithText("episode:$episode").assertIsDisplayed() }.isSuccess

    @OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
    @Test fun paneFocusDoesNotStartEpisodeSearchUntilTapped() {
        var sessions = 0
        val touch = object : InputModeManager {
            override val inputMode = InputMode.Touch
            override fun requestInputMode(inputMode: InputMode) = inputMode == this.inputMode
        }
        compose.setContent {
            InterceptPlatformTextInput(interceptor = { _, _ ->
                sessions++
                awaitCancellation()
            }) {
                CompositionLocalProvider(LocalInputModeManager provides touch) {
                    PodcastSearchField(rememberTextFieldState())
                }
            }
        }
        val field = compose.onNodeWithText("Search Episodes")
        // A warm pane can request focus on the first editor during navigation.
        field.performSemanticsAction(SemanticsActions.RequestFocus).assertIsNotFocused()
        compose.runOnIdle { assertEquals(0, sessions) }
        field.performTouchInput { click() }.assertIsFocused()
        compose.runOnIdle { assertEquals(1, sessions) }
    }

    @Test fun podcastSearchAcceptsKeyboardFocusWithoutATouch() {
        compose.setContent {
            val mode = LocalInputModeManager.current
            LaunchedEffect(Unit) { mode.requestInputMode(InputMode.Keyboard) }
            PodcastSearchField(rememberTextFieldState())
        }
        compose.onNodeWithText("Search Episodes").performSemanticsAction(SemanticsActions.RequestFocus).assertIsFocused()
    }

    @Test fun removalReturnsToTheDirectory() {
        var removed by mutableStateOf(false)
        compose.setContent {
            Window(DpSize(411.dp, 914.dp)) {
                val navigator = testNavigator(listOf("playlist:outdoors"))
                val scope = rememberCoroutineScope()
                val route = navigator.currentDestination?.contentKey
                LaunchedEffect(removed, route) {
                    if (removed && route != null) scope.closeMissingDetail(navigator, route)
                }
                ListDetailPanes(navigator,
                    list = { Box(Modifier.fillMaxSize().track("list")) { Text("Default") } },
                    detail = { Box(Modifier.fillMaxSize().track("detail")) { Text(route ?: "Choose") } })
            }
        }
        assertTrue(shown("detail"))
        compose.runOnIdle { removed = true }
        assertTrue("Directory returns", shown("list"))
        assertFalse("Prompt hidden", shown("detail"))
    }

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

    @Test fun explicitSearchReplacesRestoredTextButNormalEditingKeepsTheCaret() {
        val request = mutableStateOf<Long?>(1L)
        var query by mutableStateOf("quiet")
        var expanded by mutableStateOf(true)
        compose.setContent {
            PlayerContent(72.dp, expanded) {
                LibrarySearchField(query, false, request, onSubmit = {}) { query = it }
            }
        }
        val field = compose.onNodeWithText("Search the Library")
        field.assertIsNotFocused()
        compose.runOnIdle { expanded = false }
        field.assertIsFocused().performTextInput("quiet")
        compose.runOnIdle { assertEquals("quiet", query); assertEquals(null, request.value) }
        field.performTextInputSelection(androidx.compose.ui.text.TextRange(2))
        field.performTextInput("x")
        compose.runOnIdle { assertEquals("quxiet", query); request.value = 2L }
        field.performTextInput("space")
        compose.runOnIdle { assertEquals("space", query) }
        compose.onNodeWithContentDescription("Clear search").performClick()
        compose.runOnIdle { assertEquals("", query) }
    }

    @Test fun explicitSearchWaitsForCollapseAndDoesNotRefocusOnPassiveReturn() {
        var expanded by mutableStateOf(true)
        val request = mutableStateOf<Long?>(1L)
        var query by mutableStateOf("")
        compose.setContent {
            PlayerContent(72.dp, expanded) {
                OutlinedTextField(query, { query = it }, Modifier.testTag("search")
                    .focusedInput(once = true, focusRequest = request))
            }
        }
        val field = compose.onNodeWithTag("search")
        field.assertIsNotFocused()
        compose.runOnIdle { assertEquals(1L, request.value); expanded = false }
        field.assertIsFocused().performTextInput("r")
        compose.runOnIdle {
            assertEquals("r", query)
            assertEquals(null, request.value)
            expanded = true
        }
        field.assertIsNotFocused()
        compose.runOnIdle { expanded = false }
        field.assertIsNotFocused()
        compose.runOnIdle { request.value = 2L }
        field.assertIsFocused()
        compose.runOnIdle { assertEquals(null, request.value); assertEquals("r", query) }
    }

    @Test fun expandingPlayerReleasesSearchFocusAndKeepsTheQuery() {
        var expanded by mutableStateOf(false)
        compose.setContent {
            PlayerContent(72.dp, expanded) {
                OutlinedTextField("Voyager", {}, Modifier.testTag("search").focusedInput(once = true))
            }
        }
        val field = compose.onNodeWithTag("search")
        field.assertIsFocused()
        compose.runOnIdle { expanded = true }
        field.assertIsNotFocused()
        compose.runOnIdle { expanded = false }
        field.assertIsNotFocused()
        compose.onNodeWithText("Voyager").assertIsDisplayed().performClick().assertIsFocused()
    }

    @Test fun keyboardOnlyConsumesSpaceAbovePlayerAndNavigation() {
        lateinit var view: android.view.View
        var bar by mutableStateOf(80.dp)
        compose.setContent {
            view = LocalView.current
            Box(Modifier.fillMaxSize().track("frame").padding(bottom = bar)) {
                PlayerContent(72.dp) {
                    Box(Modifier.fillMaxSize().imePadding()) {
                        Box(Modifier.fillMaxSize().track("results"))
                    }
                }
            }
        }
        fun keyboard(height: Int) = setKeyboardHeight(view, height)
        for (navigation in listOf(80, 0)) {
            compose.runOnIdle { bar = navigation.dp }
            keyboard(0)
            val bottom = rects.getValue("frame").bottom
            assertEquals(bottom - navigation - 72, rects.getValue("results").bottom, 1f)
            keyboard(330)
            assertEquals(bottom - 330, rects.getValue("results").bottom, 1f)
        }
    }

    @Test fun topInsetClearsTheLargerOfTheStatusBarAndCameraCutout() {
        lateinit var view: android.view.View
        compose.setContent {
            view = LocalView.current
            Window(DpSize(412.dp, 914.dp)) {
                Column(Modifier.safeTopPadding()) {
                    Box(Modifier.size(48.dp).track("handle"))
                }
            }
        }
        compose.waitForIdle()
        // Pixel 7 reported a 74px status bar inside a 136px cutout during capture.
        for ((status, camera) in listOf(74 to 136, 136 to 74, 74 to 0)) {
            compose.runOnIdle {
                val bars = android.view.WindowInsets.Type.statusBars()
                val cutout = android.view.WindowInsets.Type.displayCutout()
                val inset = android.graphics.Insets.of(0, camera, 0, 0)
                view.dispatchApplyWindowInsets(android.view.WindowInsets.Builder()
                    .setInsets(bars, android.graphics.Insets.of(0, status, 0, 0)).setVisible(bars, true)
                    .setInsets(cutout, inset).setVisible(cutout, camera > 0).build())
            }
            compose.waitForIdle()
            assertEquals("status=$status cutout=$camera", maxOf(status, camera).toFloat(),
                rects.getValue("handle").top - rects.getValue("window").top, 1f)
        }
    }

    private fun setKeyboardHeight(view: android.view.View, height: Int) {
        compose.runOnIdle {
            val ime = android.view.WindowInsets.Type.ime()
            view.dispatchApplyWindowInsets(android.view.WindowInsets.Builder()
                .setInsets(ime, android.graphics.Insets.of(0, 0, 0, height))
                .setVisible(ime, height > 0).build())
        }
        compose.waitForIdle()
    }

    @Test fun firstBackAfterUnfoldingDismissesTheKeyboardBeforeLeavingTheEditor() {
        val inner = DpSize(852.dp, 883.dp)
        var size by mutableStateOf(inner)
        lateinit var view: android.view.View
        lateinit var dispatcher: androidx.activity.OnBackPressedDispatcher
        var hides = 0
        var imeShown = false
        val keyboard = object : androidx.compose.ui.platform.SoftwareKeyboardController {
            override fun hide() { hides++ }
            override fun show() = Unit
        }
        compose.setContent {
            Window(size) {
                view = LocalView.current
                dispatcher = checkNotNull(androidx.activity.compose.LocalOnBackPressedDispatcherOwner.current)
                    .onBackPressedDispatcher
                val navigator = testNavigator(listOf("new-view:travel"))
                imeShown = keyboardVisible()
                CompositionLocalProvider(androidx.compose.ui.platform.LocalSoftwareKeyboardController provides keyboard) {
                    ListDetailPanes(navigator, list = { Text("Directory") }, detail = {
                        Text(navigator.currentDestination?.contentKey ?: "No draft")
                    })
                }
            }
        }
        compose.waitForIdle()
        setKeyboardHeight(view, 250)
        compose.runOnIdle { size = DpSize(443.dp, 994.dp) }
        compose.runOnIdle { size = inner }
        compose.runOnIdle { assertTrue("IME up on inner display", imeShown) }
        compose.onNodeWithText("new-view:travel").assertIsDisplayed()
        compose.runOnIdle { dispatcher.onBackPressed() }
        compose.runOnIdle { assertEquals(1, hides) }
        compose.onNodeWithText("new-view:travel").assertIsDisplayed()
        setKeyboardHeight(view, 0)
        compose.runOnIdle { dispatcher.onBackPressed() }
        compose.onNodeWithText("No draft").assertIsDisplayed()
        assertEquals(1, hides)
    }

    @Test fun dismissingKeyboardKeepsTheDraftEditorMounted() {
        lateinit var view: android.view.View
        var visits = 0
        var size by mutableStateOf(DpSize(852.dp, 883.dp))
        compose.setContent {
            Window(size) {
                view = LocalView.current
                ScreenFrame("New View", showUndo = false, route = "new-view:travel") {
                    // Re-entering this content runs the editor's initial focus request again.
                    LaunchedEffect(Unit) { visits++ }
                    Box(Modifier.fillMaxSize().imePadding().track("editor"))
                }
            }
        }
        fun keyboard(height: Int) = setKeyboardHeight(view, height)
        for (window in listOf(size, DpSize(914.dp, 411.dp))) {
            compose.runOnIdle { size = window }
            keyboard(0)
            val original = rects.getValue("editor")
            keyboard(250)
            assertTrue(rects.getValue("editor").bottom < original.bottom)
            keyboard(0)
            assertEquals(original, rects.getValue("editor"))
            assertEquals(1, visits)
        }
    }

    @Test fun landscapeKeyboardTemporarilyReclaimsTheRail() {
        lateinit var view: android.view.View
        compose.setContent {
            Window(DpSize(914.dp, 411.dp)) {
                view = LocalView.current
                PodListNavigationSuite(Destination.Library, select = {}) {
                    Box(Modifier.fillMaxSize().track("content"))
                }
            }
        }
        fun keyboard(height: Int) = setKeyboardHeight(view, height)
        compose.waitForIdle()
        val before = rects.getValue("content")
        assertTrue(before.left > rects.getValue("window").left)
        // The first landscape frame above an open IME must have the same
        // width as the settled frame, without a sliding rail in between.
        compose.mainClock.autoAdvance = false
        keyboard(250)
        compose.mainClock.advanceTimeByFrame()
        compose.waitForIdle()
        assertEquals(rects.getValue("window").left, rects.getValue("content").left)
        compose.mainClock.autoAdvance = true
        compose.waitForIdle()
        assertEquals(rects.getValue("window").left, rects.getValue("content").left)
        keyboard(0)
        assertEquals(before, rects.getValue("content"))
    }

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

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun latestEpisodesUsesTheSameHeaderForViewsAndLibrary() {
        var destination by mutableStateOf(Destination.Views)
        var fallback by mutableStateOf(true)
        var opened: String? = null
        compose.setContent {
            Window(DpSize(420.dp, 400.dp)) {
                Column {
                    val views = destination == Destination.Views
                    DirectoryPreviewHeader(if (views) "From New this week" else "Latest Episodes",
                        destination, views && fallback, if (views) "view:new" else null) { opened = it }
                }
            }
        }
        val latest = compose.onNodeWithText("Latest Episodes")
        val bounds = latest.getUnclippedBoundsInRoot()
        assertEquals(32f, (bounds.top.value + bounds.bottom.value) / 2, 1f)
        compose.onNodeWithText("Open View").assertDoesNotExist()
        compose.runOnIdle { destination = Destination.Library }
        assertEquals(bounds, latest.getUnclippedBoundsInRoot())
        compose.runOnIdle { destination = Destination.Views; fallback = false }
        latest.assertDoesNotExist()
        compose.onNodeWithText("Open View").performClick()
        compose.runOnIdle { assertEquals("view:new", opened) }
    }

    @Test fun flatInnerDisplayLeavesMoreRoomForEpisodeTitles() {
        compose.setContent {
            Window(DpSize(852.dp, 883.dp)) {
                PodListNavigationSuite(Destination.Library, select = {}) { Panes() }
            }
        }
        select("e2")
        assertTrue(showsDetail("e2"))
        assertEquals(328f, rects.getValue("list").width, 1f)
        assertTrue(rects.getValue("detail").width >= 420f)
    }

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
                    val navigator = testNavigator(listOf("subscription:1"))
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

    @Test fun unfoldingAnEditorReservesTheRailOnTheFirstInnerFrame() {
        val inner = DpSize(852.dp, 883.dp)
        var size by mutableStateOf(DpSize(443.dp, 994.dp))
        val chrome = ContextualChrome().apply { set(Any(), true) }
        val widths = mutableListOf<Int>()
        compose.setContent {
            Window(size) {
                CompositionLocalProvider(LocalContextualChrome provides chrome) {
                    PodListNavigationSuite(Destination.Views, select = {}) {
                        Box(Modifier.fillMaxSize().onSizeChanged { widths.add(it.width) })
                    }
                }
            }
        }
        compose.runOnIdle { widths.clear(); size = inner }
        compose.waitForIdle()
        assertEquals(listOf(772), widths.distinct())
    }

    @Test fun displayHandoffNeverMeasuresDetailAtAnIntermediatePaneWidth() {
        val inner = DpSize(852.dp, 883.dp)
        val cover = DpSize(443.dp, 994.dp)
        var size by mutableStateOf(inner)
        val widths = mutableListOf<Int>()
        compose.setContent {
            Window(size) {
                PodListNavigationSuite(Destination.Views, select = {}) {
                    val navigator = testNavigator(listOf("search"))
                    ListDetailPanes(navigator, list = { Text("Views") }, detail = {
                        Box(Modifier.fillMaxSize().onSizeChanged { widths.add(it.width) })
                    })
                }
            }
        }
        compose.waitForIdle()
        val split = widths.last()
        compose.runOnIdle { size = cover }
        compose.waitForIdle()
        assertEquals(443, widths.last())
        compose.runOnIdle { size = inner }
        compose.waitForIdle()
        assertEquals(split, widths.last())
        // A transient wider measure can drop the last line of a scrolled row.
        assertEquals(listOf(split, 443, split), widths)
    }

    @Test fun returningFromATallerCoverUndoesOnlyTheAutomaticEndClamp() {
        val inner = DpSize(852.dp, 883.dp)
        val cover = DpSize(443.dp, 994.dp)
        var size by mutableStateOf(inner)
        var viewport by mutableStateOf(600.dp)
        val rows = List(20) { "Episode $it" }
        val innerMeasurements = mutableListOf<Pair<Int, Int>>()
        lateinit var list: androidx.compose.foundation.lazy.LazyListState
        lateinit var scope: kotlinx.coroutines.CoroutineScope
        compose.setContent {
            Window(size) {
                list = rememberLazyListState(13, 80)
                scope = rememberCoroutineScope()
                val modifier = Modifier.fillMaxWidth().height(viewport)
                    .onSizeChanged {
                        if (it.height == 600) innerMeasurements.add(list.firstVisibleItemIndex to list.firstVisibleItemScrollOffset)
                    }
                EpisodeResults(list, rows, modifier) {
                    items(rows.size) { index -> Text(rows[index], Modifier.height(100.dp)) }
                }
            }
        }
        fun checkPosition(index: Int, offset: Int) = compose.runOnIdle {
            assertEquals(index, list.firstVisibleItemIndex)
            assertEquals(offset, list.firstVisibleItemScrollOffset)
        }
        checkPosition(13, 80)
        compose.runOnIdle { size = cover; viewport = 640.dp }
        checkPosition(13, 80)
        // Window size returns before the app receives the new insets.
        compose.runOnIdle { size = inner }
        checkPosition(13, 80)
        compose.runOnIdle { viewport = 600.dp }
        checkPosition(13, 80)
        assertEquals(listOf(13 to 80, 13 to 80), innerMeasurements)
        compose.runOnIdle { size = cover; viewport = 800.dp }
        checkPosition(12, 64)
        compose.runOnIdle { scope.launch { list.animateScrollToItem(7, 10) } }
        checkPosition(7, 10)
        compose.runOnIdle { size = inner; viewport = 600.dp }
        checkPosition(7, 10)
        assertEquals(7 to 10, innerMeasurements.last())
        // Large changes still fill the whole screen. Only auto-clamped offsets return.
        compose.runOnIdle { scope.launch { list.animateScrollToItem(13, 80) } }
        checkPosition(13, 80)
        compose.runOnIdle { size = cover; viewport = 800.dp }
        checkPosition(12, 64)
        compose.runOnIdle { size = inner; viewport = 600.dp }
        checkPosition(13, 80)
    }

    @Test fun partlyScrolledRowKeepsItsOffsetFromInnerToCoverAndBack() {
        val inner = DpSize(852.dp, 883.dp)
        val cover = DpSize(443.dp, 994.dp)
        var size by mutableStateOf(inner)
        compose.setContent {
            Window(size) {
                PodListNavigationSuite(Destination.Views, select = {}) {
                    val navigator = testNavigator(listOf("search"))
                    ListDetailPanes(navigator, list = { Text("Views") }, detail = {
                        BoxWithConstraints(Modifier.fillMaxSize().testTag("results")) {
                            // The first visible row wraps on both displays. A temporary
                            // single pane on the inner display would make it shorter
                            // than the scroll offset and advance the list to the next row.
                            val rowHeight = if (maxWidth < 500.dp) 120.dp else 64.dp
                            val state = rememberLazyListState(3, 80)
                            LazyColumn(state = state) {
                                items(30) { index -> Text("Result $index", Modifier.height(rowHeight)) }
                            }
                        }
                    })
                }
            }
        }
        fun offset() = compose.onNodeWithText("Result 4").getUnclippedBoundsInRoot().top -
            compose.onNodeWithTag("results").getUnclippedBoundsInRoot().top
        assertEquals(40.dp, offset())
        compose.runOnIdle { size = cover }
        assertEquals(40.dp, offset())
        compose.runOnIdle { size = inner }
        assertEquals(40.dp, offset())
    }

    @Test fun backAfterHandoffPopsOneRouteAndDoesNotResurrectItOnReopen() {
        val inner = DpSize(852.dp, 883.dp)
        val cover = DpSize(443.dp, 994.dp)
        var size by mutableStateOf(inner)
        compose.setContent {
            Window(size) {
                val navigator = testNavigator(listOf("subscription:1", "episode:2"))
                val scope = rememberCoroutineScope()
                ListDetailPanes(navigator, list = { Text("Directory") }, detail = {
                    TextButton(onClick = {
                        scope.launch { navigator.navigateBack(BackNavigationBehavior.PopLatest) }
                    }) { Text(navigator.currentDestination?.contentKey ?: "Empty") }
                })
            }
        }
        compose.onNodeWithText("episode:2").assertIsDisplayed()
        compose.runOnIdle { size = cover }
        compose.onNodeWithText("episode:2").performClick()
        compose.onNodeWithText("subscription:1").assertIsDisplayed()
        compose.runOnIdle { size = inner }
        compose.onNodeWithText("subscription:1").assertIsDisplayed().performClick()
        compose.onNodeWithText("Empty").assertIsDisplayed()
        compose.runOnIdle { size = cover }
        compose.onNodeWithText("Directory").assertIsDisplayed()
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

    @OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
    @Test fun eachDetailKeepsItsOwnScrolledAppBar() {
        var route by mutableStateOf("settings")
        lateinit var bar: androidx.compose.material3.TopAppBarState
        compose.setContent {
            val pages = androidx.compose.runtime.saveable.rememberSaveableStateHolder()
            DetailPage(pages, route) {
                bar = androidx.compose.material3.TopAppBarDefaults.pinnedScrollBehavior().state
            }
        }
        compose.runOnIdle { bar.contentOffset = -180f; route = "playlist:outdoors" }
        compose.runOnIdle { assertEquals(0f, bar.contentOffset); route = "settings" }
        compose.runOnIdle { assertEquals(-180f, bar.contentOffset) }
    }

    @Test fun sleepPresetsWrapAndStartTheChosenMinutesAtLargeType() {
        val selected = mutableListOf<Int>()
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                Box(Modifier.width(280.dp)) { SleepPresets { selected.add(it) } }
            }
        }
        for (minutes in listOf(15, 30, 45, 60)) {
            compose.onNodeWithText("$minutes min").assertIsDisplayed().performClick()
        }
        assertEquals(listOf(15, 30, 45, 60), selected)
    }

    @Test fun replacingASearchRemovesOldActionsUntilTheMatchingResultsArrive() {
        var query by mutableStateOf("first")
        var revision by mutableStateOf(1L)
        val evaluating = mutableListOf<String>()
        val slow = kotlinx.coroutines.CompletableDeferred<Unit>()
        val latest = kotlinx.coroutines.CompletableDeferred<Unit>()
        val refresh = kotlinx.coroutines.CompletableDeferred<Unit>()
        compose.setContent {
            val requested = query
            val rows = rememberSearchRows(requested, revision, submitted = 0) {
                evaluating += requested
                when {
                    revision > 1L -> refresh.await()
                    requested == "slow" -> slow.await()
                    requested == "latest" -> latest.await()
                }
                listOf(mapOf("title" to requested))
            }
            Box(Modifier.fillMaxSize()) {
                rows?.forEach { row -> TextButton(onClick = {}) { Text(row["title"] as String) } }
            }
        }
        compose.onNodeWithText("first").assertIsDisplayed()
        compose.runOnIdle { query = "slow" }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(500)
        compose.runOnIdle { assertEquals("slow", evaluating.last()) }
        compose.onNodeWithText("first").assertDoesNotExist()
        compose.runOnIdle { query = "latest" }
        compose.waitForIdle()
        compose.mainClock.advanceTimeBy(500)
        compose.runOnIdle { assertEquals("latest", evaluating.last()) }
        compose.runOnIdle { slow.complete(Unit) }
        compose.onNodeWithText("slow").assertDoesNotExist()
        compose.onNodeWithText("latest").assertDoesNotExist()
        compose.runOnIdle { latest.complete(Unit) }
        compose.waitForIdle()
        compose.onNodeWithText("latest").assertIsDisplayed()
        compose.runOnIdle { revision++ }
        compose.onNodeWithText("latest").assertIsDisplayed()
        compose.runOnIdle { refresh.complete(Unit) }
    }

    @Test fun settingsFeedbackLivesInOnePaneAndKeepsRowsClear() {
        val feedback = SheetFeedback(androidx.compose.material3.SnackbarHostState())
        var show by mutableStateOf(false)
        var expanded by mutableStateOf(false)
        compose.setContent {
            LaunchedEffect(show) {
                if (show) feedback.snackbar.showSnackbar("Changed Swipe right", "Undo",
                    duration = androidx.compose.material3.SnackbarDuration.Indefinite)
            }
            Window(DpSize(1280.dp, 800.dp)) {
                CompositionLocalProvider(LocalSheetFeedback provides feedback, LocalPlayerExpanded provides expanded) {
                    Box(Modifier.offset(x = 580.dp).width(592.dp).height(580.dp).track("pane")) {
                        SettingsFeedbackColumn {
                            LazyColumn(Modifier.fillMaxSize().track("rows")) {
                                items(12) { Text("Setting $it", Modifier.height(80.dp).track("row$it")) }
                            }
                        }
                    }
                    if (feedback.windowOwnsFeedback) FeedbackSnackbarHost(feedback.snackbar)
                }
            }
        }
        compose.waitForIdle()
        val original = rects.getValue("row0")
        compose.runOnIdle { show = true }
        compose.onNodeWithText("Undo").assertIsDisplayed()
        val notice = compose.onNodeWithTag("feedback-snackbar").getUnclippedBoundsInRoot()
        val pane = rects.getValue("pane")
        assertTrue(notice.left.value >= pane.left && notice.right.value <= pane.right)
        assertEquals(original, rects.getValue("row0"))
        assertTrue(rects.getValue("rows").bottom <= notice.top.value)
        compose.onNodeWithTag("rows").performScrollToIndex(11)
        compose.waitForIdle()
        assertEquals(80f, rects.getValue("row11").height, 1f)
        compose.runOnIdle { expanded = true }
        compose.onNodeWithText("Undo").assertIsDisplayed().performClick()
        compose.onNodeWithText("Undo").assertDoesNotExist()
    }

    @Test fun windowSyncNoticeHasOneRetryAndNeverMovesControls() {
        var status by mutableStateOf(SyncStatus.Ready)
        var retries = 0
        var width by mutableStateOf(411.dp)
        compose.setContent {
            val feedback = remember { SheetFeedback(androidx.compose.material3.SnackbarHostState()) }
            SyncFeedback(feedback, syncNoticeResource(status, R.string.sync_server_error)) { retries++ }
            Box(Modifier.width(width).height(600.dp)) {
                TextButton(onClick = {}, modifier = Modifier.track("play")) { Text("Play") }
                FeedbackSnackbarHost(feedback.snackbar, Modifier.align(androidx.compose.ui.Alignment.BottomCenter))
            }
        }
        for (size in listOf(411.dp, 852.dp, 1280.dp)) {
            compose.runOnIdle { width = size }
            compose.waitForIdle()
            val before = rects.getValue("play")
            compose.runOnIdle { status = SyncStatus.Offline }
            compose.onNodeWithText("Try again").assertIsDisplayed()
            assertEquals(before, rects.getValue("play"))
            compose.runOnIdle { status = SyncStatus.Ready }
            compose.onNodeWithText("Try again").assertDoesNotExist()
            assertEquals(before, rects.getValue("play"))
            compose.runOnIdle { status = SyncStatus.Error }
            compose.onNodeWithText("Try again").performClick()
            compose.runOnIdle { status = SyncStatus.Ready }
        }
        compose.runOnIdle { assertEquals(3, retries) }
    }

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun queueFractionGrowsWithTypeAndFitsBesideTheCover() {
        var scale by mutableStateOf(1f)
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                Box(Modifier.size(64.dp, 56.dp)) {
                    QueuePosition(1, 4, Modifier.width(64.dp).track("fraction"))
                }
            }
        }
        compose.waitForIdle()
        val normal = rects.getValue("fraction").height
        compose.runOnIdle { scale = 2f }
        compose.waitForIdle()
        assertTrue("normal=$normal enlarged=${rects.getValue("fraction")}", rects.getValue("fraction").height >= normal * 1.5f)
        assertTrue(rects.getValue("fraction").height <= 56f)
    }

    @Test fun enlargedSleepLabelStaysInsideItsOwnSection() {
        compose.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                Column(Modifier.width(280.dp)) {
                    SleepPresets {}
                    CustomSleepDuration("30", true, {}, {})
                }
            }
        }
        val last = compose.onNodeWithText("60 min").getUnclippedBoundsInRoot()
        val heading = compose.onNodeWithText("Custom duration").getUnclippedBoundsInRoot()
        val label = compose.onNodeWithText("Minutes", useUnmergedTree = true).getUnclippedBoundsInRoot()
        assertTrue(last.bottom <= heading.top)
        assertTrue(heading.bottom <= label.top && label.right <= 280.dp)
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

    @Test fun settingsUndoLeavesVisibleRowsStillAndRevealsClippedOrOffscreenRows() {
        var reveal by mutableStateOf<SettingReveal?>(null)
        compose.setContent {
            Window(DpSize(360.dp, 220.dp)) {
                val list = rememberLazyListState()
                val rows = SettingsRows().apply {
                    item { Spacer(Modifier.height(72.dp)) }
                    item(SettingKey.MonoAudio) { Spacer(Modifier.height(96.dp).track("mono")) }
                    item(SettingKey.ResumeContext) { Spacer(Modifier.height(96.dp).track("resume")) }
                    item { Spacer(Modifier.height(300.dp)) }
                    item(SettingKey.SwipeRight) { Spacer(Modifier.height(96.dp).track("right")) }
                    item { Spacer(Modifier.height(300.dp)) }
                }
                rows.RevealSetting(list, "settings", reveal)
                LazyColumn(state = list) { rows.render(this) }
            }
        }
        compose.waitForIdle()
        val original = rects.getValue("mono")
        compose.runOnIdle { reveal = SettingReveal(SettingKey.MonoAudio) }
        compose.waitForIdle()
        assertEquals(original, rects.getValue("mono"))
        for ((key, name) in listOf(SettingKey.ResumeContext to "resume", SettingKey.SwipeRight to "right",
            SettingKey.MonoAudio to "mono")) {
            compose.runOnIdle { reveal = SettingReveal(key) }
            compose.waitForIdle()
            assertEquals(rects.getValue("window").top, rects.getValue(name).top, 1f)
        }
    }

    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    @Test fun landscapePlayerKeepsTheWholeEpisodeLabelInsideItsButton() {
        // The 914 dp phone window leaves 376 dp before grid padding in landscape.
        val episode = "Episode · Nov\u00a05 · 37:20"
        var scale by mutableStateOf(1f)
        compose.setContent {
            Window(DpSize(376.dp, 280.dp)) {
                CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                    PlayerActionGrid(compact = true) { inline ->
                        for (label in listOf("1.0×", "Sleep", episode, "Entries · 3 next")) {
                            if (label == episode) EpisodePlayerAction("Nov\u00a05", "37:20", inline, compact = true) {}
                            else LabelledAction(R.drawable.ic_episode, label, inline = inline) {}
                        }
                    }
                }
            }
        }
        for (fontScale in listOf(1f, 1.3f, 2f)) {
            compose.runOnIdle { scale = fontScale }
            val button = compose.onNodeWithContentDescription(episode).assertIsDisplayed()
            val result = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
            val visible = "Episode\nNov\u00a05 · 37:20"
            compose.onNodeWithText(visible, useUnmergedTree = true)
                .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(result) }
            val text = result.single()
            assertEquals(2, text.lineCount)
            for (line in 0 until text.lineCount) {
                assertTrue("Clipped line $line at $fontScale in ${text.size.width}px (left ${text.getLineLeft(line)}, right ${text.getLineRight(line)}, ellipsis ${text.isLineEllipsized(line)}, text ${text.layoutInput.text})", !text.isLineEllipsized(line) &&
                    text.getLineLeft(line) >= -1 && text.getLineRight(line) <= text.size.width + 1)
            }
            val bounds = button.getUnclippedBoundsInRoot()
            assertTrue("Episode at $fontScale: $bounds", bounds.right - bounds.left >= 120.dp)
            if (fontScale == 1f) assertTrue(bounds.bottom <= 108.dp)
        }
    }

    @Test fun tabletopEpisodeDateAndDurationStayTogetherAtNormalTextSize() {
        compose.setContent {
            Window(DpSize(520.dp, 140.dp)) {
                PlayerActionGrid(compact = true) { inline ->
                    repeat(3) { LabelledAction(R.drawable.ic_speed, "Speed", inline = inline) {} }
                    EpisodePlayerAction("Nov 5", "37:20", inline, compact = true) {}
                }
            }
        }
        compose.onNodeWithContentDescription("Episode · Nov 5 · 37:20").assertIsDisplayed()
        val results = mutableListOf<androidx.compose.ui.text.TextLayoutResult>()
        compose.onNodeWithText("Episode\nNov 5 · 37:20", useUnmergedTree = true)
            .performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(results) }
        assertEquals(2, results.single().lineCount)
        assertFalse(results.single().hasVisualOverflow)
    }

    @Test fun portraitTabletUsesTheWidthLeftByTheRailForArtwork() {
        val available = DpSize(SmallTabletPortrait.width - 80.dp, SmallTabletPortrait.height)
        player(available)
        val cover = rects.getValue("artwork")
        val controls = rects.getValue("controls")
        assertEquals(480f, cover.width, 1f)
        assertEquals(cover.width, cover.height)
        assertTrue(cover.bottom < controls.top)
        assertTrue(controls.bottom <= rects.getValue("window").bottom)
    }

    @Test fun nowPlayingStacksArtworkOverControlsWhenFlat() {
        player(FoldableInnerPortrait)
        val artwork = rects.getValue("artwork"); val controls = rects.getValue("controls")
        assertEquals(320f, artwork.width)
        assertTrue(artwork.bottom <= controls.top)
        assertTrue("flat layout centres across the middle", artwork.top < FoldableInnerPortrait.height.value / 2 && artwork.bottom > FoldableInnerPortrait.height.value / 2)
    }

    @Test fun tabletopEntriesUseTheArtworkPaneAndKeepTransportBelowTheFold() {
        compose.setContent {
            Window(FoldableInnerPortrait) {
                PlayerLayout(artwork = { Box(Modifier.size(it).track("art")) },
                    entries = { Box(Modifier.fillMaxSize().track("queue")) },
                    controls = { Box(Modifier.fillMaxWidth().height(240.dp).track("transport")) })
            }
        }
        val hinge = fold(FoldingFeature.Orientation.HORIZONTAL)
        compose.onNodeWithTag("art").assertDoesNotExist()
        assertTrue(rects.getValue("queue").bottom <= hinge)
        assertTrue(rects.getValue("transport").top >= hinge)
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
