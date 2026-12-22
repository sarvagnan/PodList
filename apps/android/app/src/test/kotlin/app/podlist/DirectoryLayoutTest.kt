package app.podlist

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import app.podlist.data.*
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1300dp-h900dp-xhdpi")
class DirectoryLayoutTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()
    private val items = listOf("Commute", "A very long Playlist name for quiet evenings at home", "Default", "Zoo", "Gym").mapIndexed { index, name ->
        DirectoryItem("playlist:$index", "playlist:$index", name, "$index Entries · Keeps Entries", "$index Entries")
    }

    @Test fun orderIsStableAndIgnoresCase() {
        val names = listOf("beta", "Alpha", "gamma")
        assertEquals(names, directoryOrder(names, DirectoryOrder.Saved, { it }))
        assertEquals(listOf("Alpha", "beta", "gamma"), directoryOrder(names, DirectoryOrder.Name, { it }))
        assertEquals(listOf("gamma", "beta", "Alpha"), directoryOrder(names, DirectoryOrder.ActiveFirst, { it }) { it == "gamma" })
        assertFalse("Views have no active one", DirectoryOrder.ActiveFirst in DirectoryPage.Views.orders)
    }

    @Test fun cardsFitPhonesFoldablePanesAndTablets() {
        fun cards(width: Int, scale: Float = 1f) = directoryColumns(DirectoryStyle.Cards, width.dp, scale)
        assertEquals(2, cards(360))
        assertEquals("Directory pane beside a detail", 2, cards(328))
        assertEquals("Open foldable", 4, cards(673))
        assertEquals(4, cards(1280))
        assertEquals("Large text needs the full width", 1, cards(360, 2f))
        for (style in listOf(DirectoryStyle.Comfortable, DirectoryStyle.Compact)) assertEquals(1, directoryColumns(style, 1280.dp, 1f))
    }

    @Test fun everyStyleShowsEveryItemInsideItsPaneAndOpensIt() {
        var style by mutableStateOf(DirectoryStyle.Comfortable)
        var width by mutableIntStateOf(328)
        val opened = mutableListOf<String>()
        compose.setContent {
            PodListTheme(Appearance.Dark, trueBlack = true) {
                Box(Modifier.width(width.dp)) {
                    val columns = directoryColumns(style, width.dp, 1f)
                    LazyColumn { directoryRows(directoryRows(items, columns), style, columns, "playlist:2") { opened += it } }
                }
            }
        }
        for (nextStyle in DirectoryStyle.entries) for (nextWidth in listOf(328, 360, 673, 1280)) {
            compose.runOnIdle { style = nextStyle; width = nextWidth; opened.clear() }
            for (item in items) {
                val node = compose.onNode(hasText(item.title) and hasClickAction()).assertIsDisplayed()
                val bounds = node.getUnclippedBoundsInRoot()
                assertTrue("$nextStyle at $nextWidth: $bounds", bounds.left >= 0.dp && bounds.right <= nextWidth.dp + 1.dp)
                assertTrue(bounds.bottom - bounds.top >= 48.dp)
                node.performClick()
            }
            compose.runOnIdle { assertEquals(items.map { it.route }, opened) }
            compose.onNode(hasText("Default") and hasClickAction()).assertIsSelected()
        }
    }

    @Test fun previewFollowsTheDraftAndResetReturnsToTheDefault() {
        var draft by mutableStateOf(DirectoryLayout.Default)
        compose.setContent {
            PodListTheme { Column(Modifier.width(360.dp).verticalScroll(rememberScrollState())) {
                DirectoryLayoutEditor(DirectoryPage.Playlists, draft, items) { draft = it }
            } }
        }
        compose.onNodeWithText("Reset to default").assertIsNotEnabled()
        compose.onNodeWithText("Cards").performScrollTo().performClick()
        compose.onNodeWithText("Active Playlist first").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(DirectoryLayout(DirectoryStyle.Cards, DirectoryOrder.ActiveFirst), draft) }
        // The preview is a picture of the choice, not a second set of buttons.
        compose.onNodeWithText("Commute").assertDoesNotExist()
        compose.onNodeWithText("Reset to default").performScrollTo().performClick()
        compose.runOnIdle { assertEquals(DirectoryLayout.Default, draft) }
    }
}
