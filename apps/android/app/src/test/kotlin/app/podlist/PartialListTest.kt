package app.podlist

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModelProvider
import androidx.work.Configuration
import androidx.work.WorkManager
import app.podlist.data.LocalDatabase
import app.podlist.domain.BrowsingContext
import app.podlist.domain.ScrollAnchor
import app.podlist.domain.State
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The first rows of a list, before the complete one replaces them. */
@RunWith(AudioTestRunner::class)
@Config(qualifiers = "w410dp-h890dp-mdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PartialListTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test fun aSearchShowsItsFirstRowsOnlyUntilItHasBetterOnes() {
        var query by mutableStateOf("instant")
        var revision by mutableStateOf(1L)
        val passOn = mutableMapOf<String, (String) -> Unit>()
        val answers = mutableMapOf<String, CompletableDeferred<String>>()
        compose.setContent {
            val asked = query
            val shown = rememberSearchRows(asked, revision, submitted = 0) { early ->
                if (asked == "instant") return@rememberSearchRows "instant"
                val key = "$asked $revision"
                passOn[key] = early
                CompletableDeferred<String>().also { answers[key] = it }.await()
            }
            Text(shown ?: "nothing", Modifier.testTag("shown"))
        }
        fun assertShown(text: String) { compose.waitForIdle(); compose.onNodeWithTag("shown").assertTextEquals(text) }
        fun type(text: String) { compose.runOnIdle { query = text }; compose.waitForIdle(); compose.mainClock.advanceTimeBy(500); compose.waitForIdle() }
        assertShown("instant")
        type("first")
        assertShown("nothing")
        compose.runOnIdle { passOn.getValue("first 1")("some") }
        assertShown("some")
        // Playback reports its position. A long search has to end all the same.
        compose.runOnIdle { revision = 2 }
        compose.runOnIdle { assertEquals(setOf("first 1"), answers.keys) }
        compose.runOnIdle { answers.getValue("first 1").complete("all") }
        assertShown("all")
        compose.runOnIdle { passOn.getValue("first 2")("some again") }
        assertShown("all")
        compose.runOnIdle { answers.getValue("first 2").complete("all again") }
        assertShown("all again")
        type("second")
        compose.runOnIdle { assertTrue("second 2" in answers) }
        assertShown("nothing")
        type("third")
        compose.runOnIdle {
            assertTrue("third 2" in answers)
            passOn.getValue("second 2")("late")
            answers.getValue("second 2").complete("late")
        }
        assertShown("nothing")
        compose.runOnIdle { answers.getValue("third 2").complete("third") }
        assertShown("third")
        compose.runOnIdle { revision++ }
        assertShown("third")
        compose.runOnIdle { answers.getValue("third 3").complete("third refreshed") }
        assertShown("third refreshed")
    }

    private fun rows(count: Int) = (0 until count).map { mapOf<String, Any?>("id" to "e$it", "title" to "Episode $it", "published" to 1L, "podcast" to "Show", "duration" to 600.0) }

    @Test fun theRestOfAListKeepsWhatWasSelectedAndLoadsNoFurtherPageBeforeIt() {
        if (!WorkManager.isInitialized()) WorkManager.initialize(compose.activity.application, Configuration.Builder().build())
        val model = ViewModelProvider(compose.activity)[AppModel::class.java]
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val session = Session(ReviewTestLibrarySource(), db, "test")
            val data = ScreenData(State.initial(), emptyList(), emptyList(), true, true)
            // Restored with the screen: the second isn't among the first rows, and the third is gone.
            val selection = EpisodeSelection().apply { ids = setOf("e1", "e9", "gone") }
            var partial by mutableStateOf(true)
            var more = 0
            compose.setContent {
                MaterialTheme(colorScheme = BlackColors) {
                    CompositionLocalProvider(LocalAppModel provides model, LocalAddEpisode provides {}, LocalEpisodeSelection provides selection) {
                        EpisodeList(rows(if (partial) 5 else 10), data, session, {}, hasMore = true, onLoadMore = { more++ }, partial = partial)
                    }
                }
            }
            compose.runOnIdle { assertEquals(setOf("e1", "e9", "gone"), selection.ids); assertEquals(0, more) }
            partial = false
            compose.waitForIdle()
            compose.runOnIdle { assertEquals(setOf("e1", "e9"), selection.ids); assertTrue(more > 0) }
            compose.activityRule.scenario.close()
        }
    }

    @Test fun anEpisodeCannotBePlayedBeforeTheImportBringsIt() {
        if (!WorkManager.isInitialized()) WorkManager.initialize(compose.activity.application, Configuration.Builder().build())
        val model = ViewModelProvider(compose.activity)[AppModel::class.java]
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val session = Session(ReviewTestLibrarySource(), db, "test")
            val data = ScreenData(State.initial(), emptyList(), emptyList(), true, true)
            val (here, waiting) = rows(2)
            compose.setContent {
                MaterialTheme(colorScheme = BlackColors) {
                    CompositionLocalProvider(LocalAppModel provides model, LocalAddEpisode provides {}) {
                        Column { for (row in listOf(here, waiting + ("waiting_for_import" to true))) EpisodeRow(row, data, session) {} }
                    }
                }
            }
            val play = compose.onAllNodesWithContentDescription(compose.activity.getString(R.string.play_now))
            play.assertCountEquals(2)
            play[0].assertIsEnabled()
            play[1].assertIsNotEnabled()
            compose.activityRule.scenario.close()
        }
    }

    private fun list(anchor: ScrollAnchor, check: (LazyListState, show: () -> Unit) -> Unit) {
        val browsing = BrowsingState(BrowsingContext(scrolls = mapOf("route/list" to anchor)))
        var partial by mutableStateOf(true)
        lateinit var state: LazyListState
        compose.setContent {
            CompositionLocalProvider(LocalBrowsingState provides browsing, LocalBrowsingRoute provides "route") {
                val keys = (0 until if (partial) 50 else 200).map { "e$it" }
                state = rememberBrowsingListState(keys = keys, partial = partial)
                Column(Modifier.height(400.dp)) { LazyColumn(Modifier.testTag("list"), state) { items(keys, key = { it }) { Text(it, Modifier.height(40.dp)) } } }
            }
        }
        compose.waitForIdle()
        check(state) { partial = false; compose.waitForIdle() }
    }

    @Test fun aSavedPlaceIsRestoredOnceTheRestOfTheListIsThere() = list(ScrollAnchor("e120", 100, 0)) { state, show ->
        show()
        compose.runOnIdle { assertEquals(120, state.firstVisibleItemIndex) }
    }

    @Test fun someoneWhoScrolledTheFirstRowsStaysThere() = list(ScrollAnchor()) { state, show ->
        compose.onNodeWithTag("list").performTouchInput { swipeUp() }
        compose.waitForIdle()
        val place = compose.runOnIdle { state.firstVisibleItemIndex }
        assertTrue(place > 0)
        show()
        compose.runOnIdle { assertEquals(place, state.firstVisibleItemIndex) }
    }
}
