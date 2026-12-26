package app.podlist

import android.app.Application
import android.content.ComponentName
import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.lifecycle.ViewModelProvider
import androidx.work.Configuration
import androidx.work.WorkManager
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.net.InetAddress

/** What someone sees, and what goes on once they allow it. */
@RunWith(AudioTestRunner::class)
@Config(qualifiers = "w410dp-h890dp-mdpi")
class LocalNetworkFlowTest {
    @get:Rule val compose = createAndroidComposeRule<ComponentActivity>()
    private val home = InetAddress.getByAddress(byteArrayOf(192.toByte(), 168.toByte(), 1, 20))
    private var restricted = true
    private var lookups = 0
    private lateinit var model: AppModel

    @After fun tearDown() { compose.activityRule.scenario.close() }

    private fun launch(server: String? = null) {
        answerRustHere()
        val app: Application = compose.activity.application
        shadowOf(app).declareComponentUnbindable(ComponentName(app, PlaybackService::class.java))
        if (!WorkManager.isInitialized()) WorkManager.initialize(app, Configuration.Builder().build())
        if (server != null) app.getSharedPreferences("connection", 0).edit().putString("server", server).commit()
        // The default factory is shared by the whole process, and keeps the first test's application.
        model = ViewModelProvider(compose.activity, ViewModelProvider.AndroidViewModelFactory(app))[AppModel::class.java]
        // Once allowed, the server at this address still isn't there: the next failure is an ordinary one.
        model.localNetwork = LocalNetwork({ restricted }, { lookups++; listOf(home) }, { _, _ -> Reach.Blocked })
    }

    private fun text(id: Int) = compose.activity.getString(id)
    private fun waitFor(condition: () -> Boolean) = compose.waitUntil(20_000) {
        shadowOf(Looper.getMainLooper()).idle()
        condition()
    }

    @Test fun connectingAsksAndGoesOnOnceAllowed() {
        launch()
        compose.setContent { MaterialTheme { ServerScreen(model, null) } }
        waitFor { !model.starting.value }
        compose.runOnIdle { model.connect("https://127.0.0.1:1") {} }
        waitFor { model.localNetworkRequest.value != null }
        assertEquals("The dialog comes by itself, but Settings doesn't", false, model.localNetworkRequest.value?.take())
        compose.onNodeWithText(text(R.string.local_network_error)).assertExists()

        // Refused: the button asks again, and may lead to Settings.
        compose.onNodeWithText(text(R.string.local_network_allow)).performClick()
        compose.waitForIdle()
        assertEquals(true, model.localNetworkRequest.value?.take())

        // Coming back without allowing it changes nothing.
        compose.runOnIdle { model.localNetworkMayBeAllowed() }
        assertEquals(ConnectionError.LocalNetwork, model.connectionError.value)
        assertEquals(1, lookups)

        restricted = false
        compose.runOnIdle { model.localNetworkMayBeAllowed() }
        waitFor { !model.connecting.value && model.connectionError.value != null }
        assertEquals("It tried the connection again", ConnectionError.Offline, model.connectionError.value)
        compose.onNodeWithText(text(R.string.offline_error)).assertExists()
        compose.onNodeWithText(text(R.string.local_network_allow)).assertDoesNotExist()
    }

    @Test fun onlyARefusalLeadsToSettings() {
        launch()
        assertFalse("The first dialog was dismissed", model.localNetworkRefusedForGood(asksAgain = false))
        assertFalse("Refused once", model.localNetworkRefusedForGood(asksAgain = true))
        assertTrue("Refused again", model.localNetworkRefusedForGood(asksAgain = false))
    }

    @Test fun aServerFromBeforeTheUpdateSaysWhatIsMissing() {
        launch("https://127.0.0.1:1")
        waitFor { model.status.value == SyncStatus.Error }
        assertEquals(R.string.sync_local_network, syncNoticeResource(model.status.value, model.syncFailureResource.value))
        assertNull("Nothing asks before someone wants it", model.localNetworkRequest.value)
        assertEquals(R.string.local_network_allow, syncActionResource(R.string.sync_local_network, R.string.retry))
        assertEquals(R.string.retry, syncActionResource(R.string.offline, R.string.retry))

        compose.runOnIdle { model.fixSync() }
        assertEquals(true, model.localNetworkRequest.value?.take())

        restricted = false
        compose.runOnIdle { model.localNetworkMayBeAllowed() }
        waitFor { model.status.value == SyncStatus.Offline }
        assertEquals("It synced again", R.string.offline, model.syncFailureResource.value)
    }
}
