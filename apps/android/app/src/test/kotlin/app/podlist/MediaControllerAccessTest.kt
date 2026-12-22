@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.os.Bundle
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.session.MediaSession
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class MediaControllerAccessTest {
    @Test fun onlyTrustedControllersCanConnectEvenWithAFamiliarPackageName() {
        val app = RuntimeEnvironment.getApplication()
        val player = ExoPlayer.Builder(app).build()
        val session = MediaSession.Builder(app, player).build()
        try {
            val callback = PlaybackService().Browser()
            fun accepted(trusted: Boolean, verified: Boolean): Boolean {
                val controller = MediaSession.ControllerInfo.createTestOnlyControllerInfo(
                    "com.google.android.projection.gearhead", 123, 456, 1, 1, trusted, Bundle.EMPTY, verified
                )
                return callback.onConnectAsync(session, controller).get().isAccepted
            }
            assertFalse(accepted(trusted = false, verified = false))
            assertFalse(accepted(trusted = false, verified = true))
            assertTrue(accepted(trusted = true, verified = true))
        } finally {
            session.release()
            player.release()
        }
    }
}
