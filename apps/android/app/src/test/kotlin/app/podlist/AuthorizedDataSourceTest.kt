@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.net.Uri
import androidx.media3.datasource.DataSpec
import app.podlist.data.DeviceAuthorization
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AuthorizedDataSourceTest {
    @Test fun serverAudioRequestReceivesBearerTokenWhilePublisherDoesNot() {
        val previous = DeviceAuthorization.lookup
        DeviceAuthorization.lookup = { origin -> if (origin == "https://podlist.example.ts.net") "secret-token" else null }
        try {
            val (isServer, serverSpec) = authorizedAudioDataSpec(
                DataSpec(Uri.parse("https://podlist.example.ts.net/api/episodes/ep-1/audio")),
                "https://podlist.example.ts.net",
            )
            assertTrue(isServer)
            assertEquals("Bearer secret-token", serverSpec.httpRequestHeaders["Authorization"])

            val (isPublicServer, publicSpec) = authorizedAudioDataSpec(
                DataSpec(Uri.parse("https://cdn.publisher.example/ep-1.mp3")),
                "https://podlist.example.ts.net",
            )
            assertFalse(isPublicServer)
            assertNull(publicSpec.httpRequestHeaders["Authorization"])
        } finally {
            DeviceAuthorization.lookup = previous
        }
    }

    @Test fun globalSettingsRoutesAreRecognized() {
        assertTrue(isGlobalSettingsRoute("settings"))
        assertTrue(isGlobalSettingsRoute("appearance"))
        assertTrue(isGlobalSettingsRoute("server"))
        assertTrue(isGlobalSettingsRoute("getting-started"))
        assertTrue(isGlobalSettingsRoute("listening-stats"))
        assertFalse(isGlobalSettingsRoute("view:starter-new-this-week"))
        assertFalse(isGlobalSettingsRoute("playlist:default"))
        assertFalse(isGlobalSettingsRoute(null))
    }
}
