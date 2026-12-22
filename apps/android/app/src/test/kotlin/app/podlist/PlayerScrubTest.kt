package app.podlist

import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createComposeRule
import app.podlist.data.PlaybackMetadata
import app.podlist.domain.PlaybackSettingsOverride
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w410dp-h890dp-mdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PlayerScrubTest {
    @get:Rule val compose = createComposeRule()
    private val metadata = PlaybackMetadata("first", null, "One", "Show", null, 600.0, null, null, emptyList(), PlaybackSettingsOverride(), null)
    private val current = mutableStateOf(PlaybackUi("playlist", "Default", metadata, 0.0, 600.0, true, 2f, 1, null))
    private val progress = mutableStateOf(PlaybackProgress("first", 0.0, 600.0))
    private val seeks = mutableListOf<Pair<Double, String>>()

    private fun startScrubbing() {
        compose.setContent {
            ChapterSeek(current.value, progress.value) { seconds, episode -> seeks.add(seconds to episode) }
        }
        compose.onNodeWithContentDescription("Position").performTouchInput {
            down(Offset(width * .1f, center.y))
            for (i in 2..5) moveTo(Offset(width * i / 10f, center.y))
        }
        compose.waitForIdle()
        compose.onNodeWithText("0:00").assertDoesNotExist()
    }

    @Test fun unknownDurationDoesNotLookFinishedAndBecomesSeekableWhenMeasured() {
        current.value = current.value.copy(duration = null, metadata = metadata.copy(duration = null))
        progress.value = PlaybackProgress("first", 2064.0, null)
        compose.setContent { ChapterSeek(current.value, progress.value) { seconds, episode -> seeks.add(seconds to episode) } }
        compose.onNodeWithText("34:24").assertIsDisplayed()
        compose.onNodeWithText("−0:00").assertDoesNotExist()
        compose.onNodeWithText("Duration unknown").assertIsDisplayed()
        compose.onNodeWithContentDescription("Position").assertDoesNotExist()
        compose.runOnIdle { progress.value = PlaybackProgress("first", 2064.0, 3706.0) }
        compose.onNodeWithContentDescription("Position").assertIsEnabled()
        compose.onNodeWithText("−27:22").assertIsDisplayed()
        compose.runOnIdle { assertTrue(seeks.isEmpty()) }
    }

    @Test fun scrubPreviewsBothTimesAcrossTicksAndCommitsOnceOnRelease() {
        startScrubbing()
        compose.runOnIdle { progress.value = PlaybackProgress("first", 2.0, 600.0) }
        compose.onNodeWithText("0:02").assertDoesNotExist()
        compose.onNodeWithText("−9:58").assertDoesNotExist()
        compose.runOnIdle { assertTrue(seeks.isEmpty()) }
        compose.onRoot().performTouchInput { up() }
        compose.runOnIdle {
            val (seconds, episode) = seeks.single()
            assertEquals("first", episode)
            assertEquals(300.0, seconds, 30.0)
        }
    }

    @Test fun aNewEpisodeUnderTheFingerNeverReceivesTheOldSeek() {
        startScrubbing()
        compose.runOnIdle { current.value = current.value.copy(metadata = metadata.copy(episodeId = "second"), position = 15.0) }
        compose.onNodeWithText("0:15").assertIsDisplayed()
        compose.onRoot().performTouchInput { up() }
        compose.runOnIdle { assertTrue(seeks.isEmpty()) }
    }
}
