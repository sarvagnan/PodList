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
        var scroll = 0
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
            scroll = list.value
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
            assertTrue(scroll > 0)
        }
    }
}
