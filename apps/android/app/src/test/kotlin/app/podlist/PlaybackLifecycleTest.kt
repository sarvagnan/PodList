package app.podlist

import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.LaunchedEffect
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import app.podlist.data.PlaybackMetadata
import app.podlist.domain.DefaultPlaylistId
import app.podlist.domain.ListeningSession
import app.podlist.domain.OneShotEvent
import app.podlist.domain.PlaybackSettingsOverride
import java.time.Duration
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class PlaybackLifecycleTest {
    @Test fun stoppedPlayerReleasesCollectorsAndCatchesUpOnceOnReturn() {
        val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()
        val activity = controller.get()
        val model = ViewModelProvider(activity)[AppModel::class.java]
        val metadata = PlaybackMetadata("ep", "sub", "Episode", "Show", "https://test/audio",
            600.0, null, null, emptyList(), PlaybackSettingsOverride(), 30.0)
        val playing = PlaybackUi(DefaultPlaylistId, "Default", metadata, 0.0, 600.0, true, 1f, 0, null)
        model.playback.value = playing
        val loads = mutableListOf<Long>()
        activity.setContent {
            MiniPlayerProgressBar("ep", 0.0, 600.0, model)
            DownloadNotificationPermission(model)
            val revision = model.revision.collectAsStateWithLifecycle().value
            LaunchedEffect(revision) { loads.add(revision) }
        }
        fun advance() = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(500))
        fun assertCollectors(expected: Int) {
            assertEquals(expected, model.playbackProgress.subscriptionCount.value)
            assertEquals(expected, model.revision.subscriptionCount.value)
            assertEquals(expected, model.downloadNotificationRequest.subscriptionCount.value)
        }
        advance()
        assertCollectors(1)
        controller.pause().stop()
        advance()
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
            advance()
        }
        assertSame(playing, model.playback.value)
        assertEquals(30.0, model.currentPlaybackPosition(0.0), 0.0)
        assertEquals(2L, model.revision.value)
        assertEquals(listOf(0L), loads)
        assertSame(request, model.downloadNotificationRequest.value)

        controller.restart().start().resume().visible()
        advance()
        assertCollectors(1)
        assertEquals(listOf(0L, 2L), loads)
        assertNull(model.downloadNotificationRequest.value)
        assertNull(request.take())
        controller.pause().stop().destroy()
        advance()
        assertCollectors(0)
    }
}
