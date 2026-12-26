package app.podlist

import android.app.Application
import app.podlist.data.DeviceAuthorization
import app.podlist.data.DeviceSettingsStore
import app.podlist.data.LocalDatabase
import app.podlist.domain.Change
import app.podlist.domain.PlayChoices
import app.podlist.domain.PlayPlacement
import app.podlist.domain.PlaylistPlay
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.*
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** The app with a server that was updated, or paired with again, while it was away. */
@RunWith(AudioTestRunner::class)
@Config(application = PodListApplication::class)
class ServerConnectionTest : PlaybackServiceHarness() {
    private val server = HomeServer(protocol = 12)
    private val app get() = RuntimeEnvironment.getApplication()
    private val file get() = File(app.filesDir, "device-settings.properties")

    // Each test starts the app when its server is ready.
    @Before override fun library() = answerRustHere()
    @After fun stopServer() { server.before = {}; server.close() }

    private fun launch() {
        if (!androidx.work.WorkManager.isInitialized()) androidx.work.WorkManager.initialize(app, androidx.work.Configuration.Builder().build())
        app.getSharedPreferences("connection", Application.MODE_PRIVATE).edit().putString("server", server.origin).commit()
        model.readAddress = { server.address }
        model.localNetwork = LocalNetwork({ false })
        await("start") { model.session.value != null }
    }
    private fun synced() = await("synced") { model.status.value == SyncStatus.Ready }
    /** The same Library, which last heard from a server that was older. */
    private fun knowsVersion12() {
        launch()
        synced()
        assertEquals("12", db.getMeta("serverProtocolVersion"))
    }
    private fun saved() = if (file.exists()) file.readText() else ""
    private fun shared() = server.log.mapNotNull { it.change as? Change.SetPlayChoices }

    @Test fun anUpdatedServerIsNoticedAtLaunch() {
        file.writeText("playPlacement=top\n")
        // It is all the app knew when it was last open.
        beforehand { it.setMeta("serverProtocolVersion", "12") }
        server.protocol = 13
        launch()
        await("carried") { shared().isNotEmpty() && "playPlacement" !in saved() }
        assertEquals(listOf(Change.SetPlayChoices(PlayChoices(PlayPlacement.Top), ifUnset = true)), shared())
        assertFalse(model.playChoicesStayHere.value)
        model.setPlaylistPlay(PlaylistPlay.Top)
        await("shared") { shared().lastOrNull() == Change.SetPlayChoices(PlayChoices(playlistPlay = PlaylistPlay.Top), ifUnset = false) }
    }

    @Test fun aChoiceMadeBeforeTheUpdateIsNoticedCounts() {
        knowsVersion12()
        // The server is updated, and another Device is first.
        server.record(Change.SetPlayChoices(PlayChoices(PlayPlacement.BeforeCurrent, resumeContext = true), ifUnset = false))
        server.protocol = 13
        model.setPlayPlacement(PlayPlacement.Top)
        await("shared") { shared().lastOrNull() == Change.SetPlayChoices(PlayChoices(PlayPlacement.Top), ifUnset = false) }
        await("settled") { "playPlacement" !in saved() && db.outbox().isEmpty() }
        synced()
        assertEquals(PlayPlacement.Top to true, model.playPlacement.value to model.resumeContext.value)
        assertEquals(PlayChoices(PlayPlacement.Top, null, true), db.loadState().playChoices)
        while (true) {
            val message = model.messages.tryReceive().getOrNull() ?: break
            assertFalse("Nothing gave way", message.resource in listOf(R.string.play_choice_replaced, R.string.play_choices_replaced))
        }
    }

    @Test fun aChoiceIsNotUndoneWhileTheAnswerIsOnItsWay() {
        knowsVersion12()
        server.record(Change.SetPlayChoices(PlayChoices(PlayPlacement.BeforeCurrent), ifUnset = false))
        server.protocol = 13
        val answer = CountDownLatch(1)
        val asked = CountDownLatch(1)
        server.before = { if (it == "/api/library/changes") { asked.countDown(); answer.await(10, TimeUnit.SECONDS) } }
        model.syncNow()
        await("syncing") { asked.count == 0L }
        // This sync asked nothing about the version, and brings the other Device's choice.
        model.setPlayPlacement(PlayPlacement.Top)
        await("chosen") { model.playPlacement.value == PlayPlacement.Top }
        val seen = mutableSetOf<PlayPlacement>()
        answer.countDown()
        await("shared") { seen += model.playPlacement.value; shared().lastOrNull()?.choices == PlayChoices(PlayPlacement.Top) && db.outbox().isEmpty() }
        assertEquals(setOf(PlayPlacement.Top), seen)
    }

    @Test fun aChoiceForAnOldServerGivesWayToALaterOneForAll() {
        knowsVersion12()
        model.setPlayPlacement(PlayPlacement.Top)
        await("the server said that it is still too old") {
            "playPlacement=top" in saved() && DeviceSettingsStore(file).newPlayChoices == PlayChoices() && model.status.value == SyncStatus.Ready
        }
        assertTrue(model.playChoicesStayHere.value)
        server.record(Change.SetPlayChoices(PlayChoices(PlayPlacement.BeforeCurrent), ifUnset = false))
        server.protocol = 13
        model.retrySync()
        await("replaced") { model.playPlacement.value == PlayPlacement.BeforeCurrent }
        assertEquals(PlayPlacement.BeforeCurrent, db.loadState().playChoices?.playPlacement)
        assertTrue(shared().none { it.choices.playPlacement == PlayPlacement.Top && !it.ifUnset })
    }

    @Test fun pairingAgainWithTheSameServerConnectsWithTheNewToken() {
        assumeTrue(BuildConfig.RUST_LIBRARY)
        var token = "old"
        val lookup = DeviceAuthorization.lookup
        try {
            launch()
            DeviceAuthorization.lookup = { token }
            model.pair = { _, code -> token = code }
            synced()
            model.onScreen(true)
            fun live() = server.requests.filter { it.first == "/api/live" }.mapNotNull { it.second }
            model.connect(server.origin, "first") {}
            await("connected") { live().lastOrNull() == "Bearer first" && !model.connecting.value }
            var connected = false
            model.connect(server.origin, "second") { connected = true }
            await("paired") { connected }
            await("with the new token") { live().lastOrNull() == "Bearer second" }
            val at = server.requests.size
            settle(2_000)
            assertEquals("The old connection is gone", emptyList<Any>(), server.requests.drop(at).filter { it.second == "Bearer first" })
        } finally { DeviceAuthorization.lookup = lookup }
    }

    private fun settle(millis: Long) {
        val until = System.nanoTime() + millis * 1_000_000
        runCatching { while (System.nanoTime() < until) { org.robolectric.Shadows.shadowOf(android.os.Looper.getMainLooper()).idle(); Thread.sleep(5) } }
    }
    /** The database of the server's Library, before the app opens it. */
    private fun beforehand(action: (LocalDatabase) -> Unit) {
        val digest = java.security.MessageDigest.getInstance("SHA-256").digest(server.origin.toByteArray()).joinToString("") { "%02x".format(it) }
        val path = app.getDatabasePath("library-$digest.sqlite").also { it.parentFile?.mkdirs() }.path
        LocalDatabase(path).use { it.ensureState(); action(it) }
    }
}
