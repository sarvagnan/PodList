package app.podlist

import android.os.Looper
import app.podlist.data.LocalDatabase
import app.podlist.domain.*
import java.io.File
import java.time.Duration
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ServiceController

/** Robolectric loads the bindings once per kind of test, but the library is in the process once and
 * calls back whoever registered last. Call this before the library can call back. */
internal fun answerRustHere() {
    fun type(name: String) = Class.forName("uniffi.podlist_core_ffi.$name")
    val bindings = type("UniffiLib").getField("Companion").get(null)
    val library = bindings.javaClass.methods.first { it.name.startsWith("getINSTANCE") }.apply { isAccessible = true }.invoke(bindings)
    for (name in listOf("PlayingHost", "SearchIndexListener", "SecretsStore", "SyncListener")) {
        val callbacks = type("uniffiCallbackInterfaceCore$name")
        callbacks.declaredMethods.first { it.name.startsWith("register") }.apply { isAccessible = true }
            .invoke(callbacks.getField("INSTANCE").apply { isAccessible = true }.get(null), library)
    }
}

/** The real service, ExoPlayer, queue and database on the JVM, with three Episodes in the first Playlist.
 * MP3 has no decoder here, so ExoPlayer reads and times it on the simulated clock without sound. */
abstract class PlaybackServiceHarness {
    protected val model get() = (RuntimeEnvironment.getApplication() as PodListApplication).model
    protected val db: LocalDatabase get() = checkNotNull(model.session.value).db
    @get:Rule val folder = TemporaryFolder()
    protected var service: ServiceController<PlaybackService>? = null

    /** What the app finds when it starts. */
    protected open fun beforeStart(app: android.app.Application) = Unit

    @Before open fun library() {
        answerRustHere()
        beforeStart(RuntimeEnvironment.getApplication())
        if (!androidx.work.WorkManager.isInitialized()) androidx.work.WorkManager.initialize(RuntimeEnvironment.getApplication(), androidx.work.Configuration.Builder().build())
        await("start") { !model.starting.value }
        model.startOnPhone()
        await("Library") { model.session.value != null }
        val at = System.currentTimeMillis()
        db.upsertLibrary(listOf(Subscription("sub", "http://127.0.0.1/feed", "Feed", null, null, null, at, null, null, PlaybackSettingsOverride())),
            listOf("a" to 60, "b" to 50, "c" to 40).map { (id, seconds) ->
                Episode(id, "sub", id, id, "", at, seconds.toDouble(), silence(id, seconds).path, null, emptyList(), null)
            })
        db.recordAll(listOf("a", "b", "c").map { Change.AddEntry(DefaultPlaylistId, it, Placement.Last) } + Change.SetClearOnPlayed(DefaultPlaylistId, true), at)
        open()
    }
    @After fun close() {
        service?.destroy()
    }

    protected fun open() { service = Robolectric.buildService(PlaybackService::class.java).create() }
    protected fun await(what: String, condition: () -> Boolean) {
        val until = System.nanoTime() + 15_000_000_000
        while (System.nanoTime() < until) {
            // Simulated time may only run ahead while audio plays. Loading takes real time.
            val step = if (model.playback.value?.playing == true) 20L else 2L
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(step))
            if (condition()) return
            Thread.sleep(1)
        }
        fail("Timed out: $what. ${model.playback.value} ${model.playbackProgress.value} ${playlist()}")
    }
    protected fun loaded() = model.playback.value?.metadata?.episodeId
    protected fun position() = model.currentPlaybackPosition(-1.0)
    protected fun playing(id: String) = await("$id plays") { loaded() == id && model.playback.value?.playing == true && position() > 0.5 }
    protected fun playlist() = db.loadState().playlists.first { it.id == DefaultPlaylistId }
    protected fun played(id: String) = db.query("SELECT operation FROM local_operation").count {
        (Operation.decode(it["operation"] as String).change as? Change.FinishEntry)?.episodeId == id
    }
    protected fun stored() = playlist().entries.first().position

    /** MPEG-1 Layer III, 128 kbps at 44.1 kHz: 1152 samples in 417 bytes, without a seek table. */
    protected fun silence(id: String, seconds: Int): File = File(folder.root, "$id.mp3").apply {
        val frames = ByteArray(seconds * 44_100 / 1152 * 417)
        for (at in frames.indices step 417) byteArrayOf(0xff.toByte(), 0xfb.toByte(), 0x90.toByte(), 0).copyInto(frames, at)
        writeBytes(frames)
    }
}
