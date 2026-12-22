package app.podlist

import android.view.KeyEvent
import android.view.View
import androidx.compose.material3.OutlinedTextField
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.text.TextRange
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class ViewNameInputTest {
    @get:Rule val compose = createComposeRule()

    @Test fun rapidArrowsUseTheLatestSelection() {
        lateinit var view: View
        compose.setContent {
            view = LocalView.current
            val name = remember { viewNameState("New View", "Travel", "0,0", fresh = false) }
            OutlinedTextField(name, Modifier.testTag("name"))
        }
        val field = compose.onNodeWithTag("name")
        field.performClick()
        field.performTextInputSelection(TextRange(0))
        compose.runOnIdle {
            for (key in listOf(KeyEvent.KEYCODE_MOVE_END, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_DPAD_LEFT)) {
                view.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_DOWN, key))
                view.dispatchKeyEvent(KeyEvent(KeyEvent.ACTION_UP, key))
            }
        }
        field.performTextInput("Q")
        field.assertTextEquals("TraQvel")
    }
    @Test fun typingReplacesOnlyTheGeneratedDefault() {
        val name = viewNameState("New View", null, null, fresh = true)
        compose.setContent { OutlinedTextField(name, Modifier.testTag("name")) }
        val field = compose.onNodeWithTag("name")
        field.performSemanticsAction(SemanticsActions.RequestFocus)
        field.performTextInput("Travel")
        field.assertTextEquals("Travel")
    }

    @Test fun suppliedNamesAndCursorPositionsSurviveReentry() {
        assertEquals(TextRange(8), viewNameState("New View", "New View", null, fresh = true).selection)
        assertEquals(TextRange(3), viewNameState("New View", null, "3,3", fresh = true).selection)
        assertEquals(TextRange(5, 2), viewNameState("New View", "Travel", "5,2", fresh = false).selection)
        assertEquals(TextRange(8), viewNameState("New View", null, null, fresh = false).selection)
    }

    @Test fun clippedConditionKeepsItsLabelValueAndAction() {
        var clicked = false
        compose.setContent {
            Box(Modifier.height(11.dp).clipToBounds()) {
                ValueRow("Played", "Any", compact = true) { clicked = true }
            }
        }
        compose.onNode(hasText("Played") and hasClickAction() and hasStateDescription("Any"),
            useUnmergedTree = true).performSemanticsAction(SemanticsActions.OnClick)
        compose.runOnIdle { assertEquals(true, clicked) }
    }
}
