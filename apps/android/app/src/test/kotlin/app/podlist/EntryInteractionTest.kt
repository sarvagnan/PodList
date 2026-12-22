package app.podlist

import android.content.ComponentName
import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModelProvider
import androidx.work.Configuration
import androidx.work.WorkManager
import app.podlist.data.LocalDatabase
import app.podlist.data.PlaybackMetadata
import app.podlist.domain.Entry
import app.podlist.domain.PlaybackSettingsOverride
import app.podlist.domain.State
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(AudioTestRunner::class)
@Config(qualifiers = "w410dp-h890dp-mdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class EntryInteractionTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()
    private lateinit var db: LocalDatabase

    @After fun tearDown() {
        compose.activityRule.scenario.close()
        if (::db.isInitialized) db.close()
    }

    private val titles = listOf("One", "A much longer second episode title that takes several lines to read", "Three", "Four")
    private var added: String? = null
    private fun launch(scale: Float = 1f, inPlayer: Boolean = true, keyboard: Boolean = false) {
        if (!WorkManager.isInitialized()) WorkManager.initialize(compose.activity.application, Configuration.Builder().build())
        shadowOf(compose.activity.application).declareComponentUnbindable(ComponentName(compose.activity, PlaybackService::class.java))
        val model = ViewModelProvider(compose.activity)[AppModel::class.java]
        db = LocalDatabase(":memory:", standalone = true)
        db.ensureState()
        val session = Session(ReviewTestLibrarySource(), db, "test")
        val state = State.initial()
        val playlist = state.playlists.first().copy(entries = titles.indices.map { Entry("e$it", if (it == 0) 180.0 else 0.0, 1L) }, cursor = "e0")
        val rows = titles.mapIndexed { i, title -> mapOf("id" to "e$i", "title" to title, "published" to 1L, "podcast" to "Show", "duration" to 600.0) }
        val data = ScreenData(state.copy(playlists = listOf(playlist)), emptyList(), rows, true, true)
        val metadata = PlaybackMetadata("e0", null, "One", "Show", null, 600.0, null, null, emptyList(), PlaybackSettingsOverride(), null)
        val now = PlaybackUi(playlist.id, playlist.name, metadata, 180.0, 600.0, true, 1f, 3, null)
        model.playback.value = now
        compose.setContent {
            val mode = LocalInputModeManager.current
            if (keyboard) LaunchedEffect(Unit) { mode.requestInputMode(InputMode.Keyboard) }
            MaterialTheme(colorScheme = BlackColors) {
                CompositionLocalProvider(LocalDensity provides Density(1f, scale), LocalAppModel provides model, LocalAddEpisode provides { added = it }) {
                    Surface {
                        Column {
                            Box(Modifier.weight(1f)) {
                                EntryList(playlist, data, session, {}, header = if (inPlayer) ({ PlayerPlaylistHeader(playlist, listOf(playlist)) {} }) else null)
                            }
                            if (inPlayer) EntriesTransport(now, model)
                        }
                    }
                }
            }
        }
    }

    private fun top(index: Int) = compose.onNodeWithText(titles[index]).fetchSemanticsNode().boundsInRoot.top

    @Test fun enlargedEntryPlayAndSwipeTargetsStayReachable() {
        launch(2f)
        compose.onAllNodesWithContentDescription("Play from here")[0].assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        val entry = compose.onNodeWithText(titles[0])
        entry.performTouchInput { swipeLeft(startX = width * .8f, endX = width * .35f) }
        for (label in listOf("Add to a Playlist", "Remove from this Playlist")) {
            compose.onNodeWithContentDescription(label).assertIsDisplayed().assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        }
        compose.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        compose.onNodeWithContentDescription("Remove from this Playlist").assertDoesNotExist()
        assertEquals(null, added)
    }

    @Test fun shortEpisodesShowSecondsUntilTheFirstMinute() {
        compose.setContent {
            Column {
                for (length in listOf(1.0, 24.0, 59.9, 60.0)) {
                    androidx.compose.material3.Text(lengthLabel(length))
                }
            }
        }
        for (label in listOf("1 second", "24 seconds", "59 seconds", "1 min")) {
            compose.onNodeWithText(label).assertIsDisplayed()
        }
    }

    @Test
    fun controlsMatchNowPlayingAndAPartialSwipeRevealsBothActions() {
        launch()
        fun bounds(action: String) = compose.onNodeWithContentDescription(action).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
        val back = bounds("Back 15 seconds")
        val pause = bounds("Pause")
        val forward = bounds("Forward 30 seconds")
        assertEquals((back.center.x + forward.center.x) / 2f, pause.center.x, 1f)
        assertEquals(back.center.y, pause.center.y, 1f)
        assertEquals(112f, pause.width, 1f)
        assertEquals(88f, pause.height, 1f)
        assertEquals(80f, back.width, 1f)
        assertEquals(80f, forward.width, 1f)
        compose.onNodeWithContentDescription("Entry actions").assertDoesNotExist()
        val entry = compose.onNodeWithText(titles[0])
        entry.performTouchInput { swipeLeft(startX = width * .8f, endX = width * .35f) }
        compose.onNodeWithContentDescription("Remove from this Playlist").assertIsDisplayed().assertHasClickAction()
        assertEquals(null, added)
        compose.onNodeWithContentDescription("Add to a Playlist").assertIsDisplayed().performTouchInput { click() }
        assertEquals("e0", added)
        compose.onNodeWithContentDescription("Remove from this Playlist").assertDoesNotExist()
        entry.performTouchInput { swipeRight() }
        compose.onNodeWithContentDescription("Move up").assertDoesNotExist()
        compose.onNodeWithContentDescription("Remove from this Playlist").assertDoesNotExist()
    }

    @Test fun fullSwipeOnlyRemovesOnReleaseAndCanBeCancelledOrReversed() {
        var removed = 0
        compose.setContent {
            val list = rememberLazyListState()
            CompositionLocalProvider(LocalEntryDrag provides remember(list) { EntryDragState(list) }) {
                EntrySwipeSurface("e1", {}, { removed++ }) { modifier ->
                    Box(modifier.fillMaxWidth().height(96.dp).testTag("swipe"))
                }
            }
        }
        val entry = compose.onNodeWithTag("swipe")
        entry.performTouchInput { down(centerRight); moveTo(centerLeft); cancel() }
        compose.waitForIdle()
        assertEquals(0, removed)
        entry.performTouchInput { down(centerRight); moveTo(centerLeft); moveTo(center); up() }
        compose.onNodeWithContentDescription("Add to a Playlist").assertIsDisplayed()
        assertEquals(0, removed)
        compose.onRoot().performTouchInput { swipeRight() }
        compose.onNodeWithContentDescription("Remove from this Playlist").assertDoesNotExist()
        entry.performTouchInput { down(centerRight); moveTo(centerLeft) }
        compose.onNodeWithContentDescription("Remove from this Playlist").assertIsDisplayed()
        compose.onNodeWithContentDescription("Add to a Playlist").assertDoesNotExist()
        assertEquals(0, removed)
        compose.onRoot().performTouchInput { up() }
        compose.waitForIdle()
        assertEquals(1, removed)
        entry.performTouchInput { swipeLeft(startX = width * .8f, endX = width * .35f) }
        compose.onNodeWithContentDescription("Remove from this Playlist").performTouchInput { click() }
        assertEquals(2, removed)
    }

    @Test fun playlistActionsDismissWithoutEditingAndSupportTheKeyboard() {
        launch(inPlayer = false, keyboard = true)
        val entry = compose.onNodeWithText(titles[1])
        entry.requestFocus()
        entry.assertIsFocused()
        entry.performKeyInput { pressKey(Key.DirectionLeft) }
        compose.onNodeWithContentDescription("Add to a Playlist").assertIsDisplayed()
        entry.performKeyInput { pressKey(Key.Escape) }
        compose.onNodeWithContentDescription("Add to a Playlist").assertDoesNotExist()
        entry.performTouchInput { swipeLeft(startX = width * .8f, endX = width * .35f) }
        compose.onNodeWithContentDescription("Add to a Playlist").assertIsDisplayed()
        entry.performTouchInput { click() }
        compose.onNodeWithContentDescription("Add to a Playlist").assertDoesNotExist()
        assertEquals(null, added)
    }

    @Test fun dragSkipsTwoRowsReversesAndDropsInThePreviewedGap() {
        launch()
        val start = top(0)
        val secondHeight = top(2) - top(1)
        val thirdHeight = top(3) - top(2)
        val handle = compose.onAllNodesWithContentDescription("Drag to reorder Entry", useUnmergedTree = true)[0]
        compose.mainClock.autoAdvance = false
        handle.performTouchInput { down(center); moveBy(Offset(0f, secondHeight + thirdHeight)) }
        compose.mainClock.advanceTimeBy(500)
        assertEquals(start, top(1), 2f)
        assertEquals(start + secondHeight, top(2), 2f)
        assertTrue(top(0) > top(2))
        compose.onRoot().performTouchInput { moveBy(Offset(0f, -thirdHeight)) }
        compose.mainClock.advanceTimeBy(500)
        assertTrue(top(1) < top(0) && top(0) < top(2))
        compose.onRoot().performTouchInput { up() }
        compose.mainClock.advanceTimeBy(600)
        assertEquals(start, top(1), 2f)
        assertEquals(start + secondHeight, top(0), 2f)
        assertTrue(top(0) < top(2) && top(2) < top(3))
    }

    @Test fun draggingAcrossTallEntryMakesSpaceBeforeReleaseAndCancelRestoresOrder() {
        launch()
        val first = top(0)
        val second = top(1)
        val distance = top(2) - second
        val handle = compose.onAllNodesWithContentDescription("Drag to reorder Entry", useUnmergedTree = true)[0]
        compose.mainClock.autoAdvance = false
        handle.performTouchInput { down(center); moveBy(Offset(0f, distance)) }
        compose.mainClock.advanceTimeBy(80)
        assertTrue("Neighbour begins moving immediately", top(1) < second)
        compose.mainClock.advanceTimeBy(470)
        assertEquals("Next row fills the gap before release", first, top(1), 2f)
        // Motion before the gesture crosses touch slop belongs to the handle.
        assertEquals("Dragged row follows touch", first + distance, top(0), 18f)
        compose.onRoot().performTouchInput { cancel() }
        compose.mainClock.advanceTimeBy(700)
        assertEquals(first, top(0), 1f)
        assertEquals(second, top(1), 1f)
    }

    @Test fun draggingUpMovesTheTallerNeighbourDownOnlyOnce() {
        launch()
        val first = top(0)
        val second = top(1)
        val distance = top(2) - second
        val fourth = top(3)
        val sourceHeight = fourth - top(2)
        assertTrue(distance > sourceHeight)
        val handle = compose.onAllNodesWithContentDescription("Drag to reorder Entry", useUnmergedTree = true)[2]
        compose.mainClock.autoAdvance = false
        handle.performTouchInput { down(center); moveBy(Offset(0f, -distance)) }
        compose.mainClock.advanceTimeBy(500)
        assertEquals(second + sourceHeight, top(1), 2f)
        compose.onRoot().performTouchInput { moveBy(Offset(0f, 1f)); up() }
        compose.mainClock.advanceTimeBy(600)
        assertEquals(first, top(0), 2f)
        assertEquals(second, top(2), 2f)
        assertEquals(second + sourceHeight, top(1), 2f)
        assertEquals(fourth, top(3), 2f)
    }
}
