package app.podlist

import androidx.activity.ComponentActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModelProvider
import app.podlist.data.LocalDatabase
import app.podlist.data.PlaybackMetadata
import app.podlist.domain.DefaultPlaylistId
import app.podlist.domain.PlaybackSettingsOverride
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import uniffi.podlist_core_ffi.CoreDeviceKind
import uniffi.podlist_core_ffi.CorePlayingBar
import uniffi.podlist_core_ffi.CorePlayingItem
import uniffi.podlist_core_ffi.CorePlayingOther
import uniffi.podlist_core_ffi.CorePlayingView

@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1000dp-h800dp-xhdpi")
class MiniPlayerLayoutTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    private fun verifyControlsWithinBar(barWidth: Dp, expectTitles: Boolean, buffering: Boolean = false) {
        val model = ViewModelProvider(compose.activity)[AppModel::class.java]
        val db = LocalDatabase(":memory:")
        val session = Session(ReviewTestLibrarySource(), db, "test-device")
        val metadata = PlaybackMetadata(
            episodeId = "ep-1",
            subscriptionId = "sub-1",
            title = "A Very Long Episode Title That Should Ellipsize Instead Of Pushing Transport Off Screen",
            podcast = "The Really Long Podcast Show Name",
            audioUrl = "https://example.test/episode.mp3",
            duration = 3600.0,
            episodeArtwork = null,
            podcastArtwork = null,
            chapters = emptyList(),
            override = PlaybackSettingsOverride(),
            playedThreshold = null,
        )
        val now = PlaybackUi(
            playlistId = DefaultPlaylistId,
            playlistName = "Default",
            metadata = metadata,
            position = 120.0,
            duration = 3600.0,
            playing = false,
            buffering = buffering,
            speed = 1f,
            nextCount = 4,
            sleep = null,
            entryNumber = 1,
            activePlaylistName = "Default",
            activeNextCount = 4,
        )
        try {
            compose.setContent {
                MaterialTheme {
                    Box(Modifier.width(barWidth)) {
                        MiniPlayer(now, session, model, expand = {}, openPlaylist = {})
                    }
                }
            }
            compose.waitForIdle()

            val openPlayer = compose.onNodeWithContentDescription(metadata.title!!, substring = true)
                .assertIsDisplayed()
                .getUnclippedBoundsInRoot()
            val back = compose.onNodeWithContentDescription("Back 15 seconds").assertIsDisplayed().getUnclippedBoundsInRoot()
            val play = compose.onNodeWithContentDescription(if (buffering) compose.activity.getString(R.string.pause_buffering) else "Play").assertIsDisplayed().getUnclippedBoundsInRoot()
            val forward = compose.onNodeWithContentDescription("Forward 30 seconds").assertIsDisplayed().getUnclippedBoundsInRoot()
            val playlist = compose.onNodeWithContentDescription("Default", substring = true).assertIsDisplayed().getUnclippedBoundsInRoot()

            if (expectTitles) {
                val titleAreaWidth = openPlayer.right - openPlayer.left
                assertTrue("Expected wide title+artwork area ($titleAreaWidth) > 120dp at $barWidth", titleAreaWidth > 120.dp)
                assertTrue("Expected title area right (${openPlayer.right}) <= back.left (${back.left})", openPlayer.right <= back.left + 1.dp)
            }

            for (bounds in listOf(back, play, forward, playlist)) {
                assertTrue("Expected positive control width for $bounds at $barWidth", bounds.right - bounds.left >= 40.dp)
                assertTrue("Expected control right (${bounds.right}) <= barWidth ($barWidth)", bounds.right <= barWidth + 1.dp)
            }
            assertTrue("Expected Back < Play < Forward < Playlist order",
                back.right <= play.left + 1.dp && play.right <= forward.left + 1.dp && forward.right <= playlist.left + 1.dp)
        } finally {
            db.close()
        }
    }

    @Test fun `wide foldable collapsed bar keeps titles and all transport controls on screen`() {
        verifyControlsWithinBar(barWidth = 600.dp, expectTitles = true)
    }

    @Test fun `tablet collapsed bar keeps titles and all transport controls on screen`() {
        verifyControlsWithinBar(barWidth = 840.dp, expectTitles = true)
    }

    @Test fun `compact phone collapsed bar keeps all transport controls on screen`() {
        verifyControlsWithinBar(barWidth = 390.dp, expectTitles = false)
    }

    // Waiting for audio must neither move the controls nor take Pause away.
    @Test fun `buffering keeps every control in place on a phone`() { verifyControlsWithinBar(390.dp, false, buffering = true) }
    @Test fun `buffering keeps every control in place on a foldable`() { verifyControlsWithinBar(600.dp, true, buffering = true) }
    @Test fun `buffering keeps every control in place on a tablet`() { verifyControlsWithinBar(840.dp, true, buffering = true) }

    private fun verifyOtherDevice(barWidth: Dp, lost: Boolean = false, fontScale: Float = 1f) {
        val model = ViewModelProvider(compose.activity)[AppModel::class.java]
        val db = LocalDatabase(":memory:")
        val session = Session(ReviewTestLibrarySource(), db, "test-device")
        val metadata = PlaybackMetadata("ep-1", "sub-1", "A Very Long Episode Title That Should Ellipsize Instead Of Pushing Buttons Away",
            "Show", "https://example.test/episode.mp3", 3600.0, null, null, emptyList(), PlaybackSettingsOverride(), null)
        val name = "MacBook Pro in the living room"
        val there = PlaybackUi(DefaultPlaylistId, "Default", metadata, 120.0, 3600.0, !lost, 1f, 4, null, device = name)
        val now = System.currentTimeMillis()
        val device = CorePlayingOther("mac", name, CoreDeviceKind.DESKTOP, CorePlayingItem("ep-1", null, 120.0, 3600.0, 1.0, null), now, now)
        val bar = if (lost) CorePlayingBar.Lost(device) else CorePlayingBar.PlayingOn(device, true, false, true, false)
        try {
            compose.setContent {
                val density = LocalDensity.current
                CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale)) {
                    MaterialTheme {
                        Box(Modifier.width(barWidth).testTag("bar")) {
                            OtherMiniPlayer(there, CorePlayingView(true, bar, null, false, null), session, model) {}
                        }
                    }
                }
            }
            compose.waitForIdle()
            val height = compose.onNodeWithTag("bar").getUnclippedBoundsInRoot().let { it.bottom - it.top }
            assertTrue("$height high at $barWidth", height <= if (fontScale > 1f) 260.dp else 140.dp)
            val open = compose.onNodeWithContentDescription(name, substring = true).assertIsDisplayed().getUnclippedBoundsInRoot()
            assertTrue("The names get ${open.right - open.left} at $barWidth", open.right - open.left >= 200.dp)
            for (label in if (lost) listOf(R.string.playing_continue_here) else listOf(R.string.playing_control, R.string.playing_move_here)) {
                val button = compose.onNodeWithText(compose.activity.getString(label)).assertIsDisplayed().getUnclippedBoundsInRoot()
                assertTrue("$button at $barWidth", button.left >= 0.dp && button.right <= barWidth && button.bottom - button.top >= 40.dp)
                assertTrue("Beside or below the names", button.left >= open.right - 1.dp || button.top >= open.bottom - 1.dp)
            }
        } finally { db.close() }
    }

    @Test fun `another Device's player fits a phone`() { verifyOtherDevice(360.dp) }
    @Test fun `another Device's player fits a foldable`() { verifyOtherDevice(600.dp) }
    @Test fun `another Device's player fits a tablet`() { verifyOtherDevice(1000.dp) }
    @Test fun `another Device's player fits a phone with large text`() { verifyOtherDevice(360.dp, fontScale = 2f) }
    @Test fun `a lost Device's player fits a phone`() { verifyOtherDevice(360.dp, lost = true) }
    @Test fun `a lost Device's player fits a tablet`() { verifyOtherDevice(1000.dp, lost = true) }
}
