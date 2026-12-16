package app.podlist

import androidx.activity.ComponentActivity
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.podlist.data.PlaybackMetadata
import app.podlist.domain.DefaultPlaylistId
import app.podlist.domain.ListeningSession
import app.podlist.domain.OneShotEvent
import app.podlist.domain.PlaybackSettingsOverride
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class PlaybackLifecycleTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()

    @Test fun stoppedPlayerReleasesCollectorsAndCatchesUpOnceOnReturn() {
        val scenario = compose.activityRule.scenario
        val activity = compose.activity
        val model = ViewModelProvider(activity)[AppModel::class.java]
        val metadata = PlaybackMetadata("ep", "sub", "Episode", "Show", "https://test/audio",
            600.0, null, null, emptyList(), PlaybackSettingsOverride(), 30.0)
        val playing = PlaybackUi(DefaultPlaylistId, "Default", metadata, 0.0, 600.0, true, 1f, 0, null)
        model.playback.value = playing
        val loads = mutableListOf<Long>()
        compose.setContent {
            MiniPlayerProgressBar("ep", 0.0, 600.0, model)
            DownloadNotificationPermission(model)
            val revision = model.revision.collectAsStateWithLifecycle().value
            LaunchedEffect(revision) { loads.add(revision) }
        }
        fun assertCollectors(expected: Int) {
            assertEquals(expected, model.playbackProgress.subscriptionCount.value)
            assertEquals(expected, model.revision.subscriptionCount.value)
            assertEquals(expected, model.downloadNotificationRequest.subscriptionCount.value)
        }
        compose.waitForIdle()
        assertCollectors(1)
        scenario.moveToState(Lifecycle.State.CREATED)
        compose.mainClock.advanceTimeBy(500)
        assertCollectors(0)

        val request = OneShotEvent(Unit)
        model.downloadNotificationRequest.value = request
        val accounting = ListeningSession(DefaultPlaylistId, "ep", "sub", 0.0, 1.0, 600.0)
        accounting.accept(ListeningSession.Event.Play, 0, 0)
        for (tick in 1..60) {
            val position = tick * 0.5
            val changes = accounting.accept(ListeningSession.Event.Position(position, 600.0), tick * 500L, 0)
            if (changes.isNotEmpty()) model.revision.value++
            model.updatePlaybackTick("ep", position, 600.0, playing.chapterIndex, null, true, 1f, false, false, null)
            compose.mainClock.advanceTimeBy(500)
        }
        assertSame(playing, model.playback.value)
        assertEquals(30.0, model.currentPlaybackPosition(0.0), 0.0)
        assertEquals(2L, model.revision.value)
        assertEquals(listOf(0L), loads)
        assertSame(request, model.downloadNotificationRequest.value)

        scenario.moveToState(Lifecycle.State.RESUMED)
        compose.waitForIdle()
        assertCollectors(1)
        assertEquals(listOf(0L, 2L), loads)
        assertNull(model.downloadNotificationRequest.value)
        assertNull(request.take())
        scenario.moveToState(Lifecycle.State.DESTROYED)
        compose.mainClock.advanceTimeBy(500)
        assertCollectors(0)
    }
}
