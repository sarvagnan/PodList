package app.podlist

import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.podlist.data.EpisodeSwipeDirection
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h800dp-mdpi")
class EpisodeSwipeGestureTest {
    @get:Rule val compose = createComposeRule()

    @Test fun `physical swipes commit on release and leave taps long presses and vertical scroll available`() {
        val actions = mutableListOf<EpisodeSwipeDirection>()
        var taps = 0
        var longPresses = 0
        lateinit var scroll: androidx.compose.foundation.ScrollState
        compose.setContent {
            val list = rememberScrollState()
            CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Rtl) {
                Column(Modifier.verticalScroll(list)) {
                    Box(Modifier.testTag("gestureArea")) {
                        EpisodeSwipeSurface("episode", starActionDisplay(false), playedActionDisplay(true), { actions += it }) { semantics ->
                            Text("Episode", semantics.testTag("episode").fillMaxWidth().height(120.dp)
                                .combinedClickable(onClick = { taps++ }, onLongClick = { longPresses++ }))
                        }
                    }
                    Spacer(Modifier.height(1000.dp))
                }
            }
            scroll = list
        }

        val area = compose.onNodeWithTag("gestureArea")
        area.performTouchInput {
            down(center)
            moveBy(Offset(120f, 0f))
        }
        compose.runOnIdle { assertTrue(actions.isEmpty()) }
        area.performTouchInput {
            moveBy(Offset(-65f, 0f))
            up()
        }
        area.performTouchInput { swipe(center, center + Offset(120f, 0f)) }
        area.performTouchInput { swipe(center, center + Offset(-120f, 0f)) }
        area.performTouchInput { click(center); longClick(center) }

        val customActions = compose.onNodeWithTag("episode").fetchSemanticsNode().config[SemanticsActions.CustomActions]
        assertEquals(listOf("Star", "Mark Unplayed"), customActions.map { it.label })
        area.performTouchInput { swipe(Offset(centerX, 108f), Offset(centerX, 25f)) }
        compose.runOnIdle {
            assertEquals(listOf(EpisodeSwipeDirection.Right, EpisodeSwipeDirection.Left), actions)
            assertEquals(1, taps)
            assertEquals(1, longPresses)
            assertTrue(scroll.value > 0)
        }
    }

    @Test fun `disabled direction consumes a horizontal drag without opening the row`() {
        var taps = 0
        compose.setContent {
            EpisodeSwipeSurface("episode", null, starActionDisplay(false), { error("Unexpected swipe") }) { modifier ->
                Text("Episode", modifier.testTag("row").fillMaxWidth().height(120.dp)
                    .combinedClickable(onClick = { taps++ }))
            }
        }
        compose.onNodeWithTag("row").performTouchInput {
            down(center)
            moveBy(Offset(110f, 0f))
            up()
        }
        compose.runOnIdle { assertEquals(0, taps) }
    }

    @Test fun `download finishing on the other side preserves the active gesture`() {
        var stored by mutableStateOf(false)
        val actions = mutableListOf<EpisodeSwipeDirection>()
        compose.setContent {
            Box(Modifier.testTag("area")) {
                val download = if (stored) DownloadPhase.Stored else DownloadPhase.Transferring
                EpisodeSwipeSurface("episode", EpisodeActionDisplay(downloadActionLabel(download), downloadActionIcon(download)),
                    starActionDisplay(false), { actions += it }) { modifier ->
                    Text("Episode", modifier.fillMaxWidth().height(120.dp))
                }
            }
        }
        val area = compose.onNodeWithTag("area")
        area.performTouchInput { down(center); moveBy(Offset(-120f, 0f)) }
        compose.runOnIdle { stored = true }
        compose.waitForIdle()
        area.performTouchInput { up() }
        compose.runOnIdle { assertEquals(listOf(EpisodeSwipeDirection.Left), actions) }
    }

    @Test fun `disabling swipes on release keeps row state and lets it spring back`() {
        var enabled by mutableStateOf(true)
        var contentIdentity: Any? = null
        compose.setContent {
            Box(Modifier.testTag("gestureArea")) {
                EpisodeSwipeSurface("episode", starActionDisplay(false).takeIf { enabled }, null, { enabled = false }) { semantics ->
                    val identity = remember { Any() }
                    SideEffect { contentIdentity = identity }
                    Text("Episode", semantics.testTag("episode").fillMaxWidth().height(120.dp))
                }
            }
        }
        val episode = compose.onNodeWithTag("episode")
        val restingX = episode.fetchSemanticsNode().positionInRoot.x
        val initialIdentity = compose.runOnIdle { checkNotNull(contentIdentity) }

        compose.mainClock.autoAdvance = false
        compose.onNodeWithTag("gestureArea").performTouchInput { swipe(center, center + Offset(125f, 0f)) }
        compose.mainClock.advanceTimeBy(48)
        compose.runOnIdle {
            assertFalse(enabled)
            assertSame(initialIdentity, contentIdentity)
        }
        val returning = episode.fetchSemanticsNode()
        assertFalse(returning.config.contains(SemanticsActions.CustomActions))
        assertTrue(returning.positionInRoot.x > restingX)

        compose.mainClock.advanceTimeBy(2_000)
        assertEquals(restingX, episode.fetchSemanticsNode().positionInRoot.x, 0.5f)
        compose.runOnIdle { assertSame(initialIdentity, contentIdentity) }
    }
}
