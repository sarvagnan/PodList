package app.podlist

import android.os.Looper
import app.podlist.data.LocalDatabase
import app.podlist.domain.*
import java.io.File
import java.time.Duration
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ServiceController
import org.robolectric.annotation.Config

/** The real service, ExoPlayer, queue and database on the JVM. MP3 has no decoder here, so ExoPlayer
 * reads and times it on the simulated clock without sound. */
@RunWith(AudioTestRunner::class)
@Config(application = PodListApplication::class)
class PlaybackServiceTest {
    private val model get() = (RuntimeEnvironment.getApplication() as PodListApplication).model
    private val db: LocalDatabase get() = checkNotNull(model.session.value).db
    @get:Rule val folder = TemporaryFolder()
    private var service: ServiceController<PlaybackService>? = null

    @Before fun library() {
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

    private fun open() { service = Robolectric.buildService(PlaybackService::class.java).create() }
    private fun await(what: String, condition: () -> Boolean) {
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
    private fun loaded() = model.playback.value?.metadata?.episodeId
    private fun position() = model.currentPlaybackPosition(-1.0)
    private fun playing(id: String) = await("$id plays") { loaded() == id && model.playback.value?.playing == true && position() > 0.5 }
    private fun playlist() = db.loadState().playlists.first { it.id == DefaultPlaylistId }
    private fun played(id: String) = db.query("SELECT operation FROM local_operation").count {
        (Operation.decode(it["operation"] as String).change as? Change.MarkPlayed)?.episodeId == id
    }
    private fun stored() = playlist().entries.first().position

    @Test fun playsSeeksChangesSpeedResumesAfterARestartAndAdvancesOnce() {
        model.playEntry(DefaultPlaylistId, "a")
        playing("a")
        model.seek(20.0, "a")
        await("seek lands") { position() in 20.5..25.0 && model.playback.value?.playing == true }
        for (speed in listOf(2f, 0.75f, 1.5f, 1f)) {
            val before = position()
            model.speed(speed)
            await("goes on at $speed") { model.playback.value?.speed == speed && model.playback.value?.playing == true && position() > before + 1 }
            assertTrue("No jump at $speed", position() < before + 5)
        }

        val left = position()
        service?.destroy()
        service = null
        await("the last Position is stored") { stored() >= left - 0.01 }
        assertNull(model.playback.value)
        val saved = stored()
        open()
        model.restorePlayback()
        await("restored") { loaded() == "a" }
        assertEquals(saved, position(), 0.01)
        assertEquals(false, model.playback.value?.active)

        model.togglePlayback()
        playing("a")
        assertTrue("Went on at ${position()} after $saved", position() in saved..saved + 5)
        // Three taps, then a move that changes what is next while Played has already moved the Cursor.
        for (at in listOf(5.0, 50.0, 35.0)) model.seek(at, "a")
        await("Played near the end") { played("a") == 1 }
        assertEquals("a" to "b", loaded() to playlist().cursor)
        db.record(Change.MoveEntry(DefaultPlaylistId, "b", "c"), System.currentTimeMillis())
        model.revision.value++
        playing("c")
        assertEquals(1, played("a"))
        assertEquals("c", playlist().cursor)
        assertEquals(listOf("a"), playlist().history.map { it.episodeId })
        assertEquals("Not touched", 0.0, playlist().entries.first { it.episodeId == "b" }.position, 0.0)
    }

    @Test fun playPutsAnEpisodeAtTheTopWhenAskedAndUndoesInOneStep() {
        fun order() = playlist().entries.map { it.episodeId }
        model.playEntry(DefaultPlaylistId, "b")
        playing("b")
        assertEquals(listOf("a", "b", "c"), order())
        assertNull("A row only moves the Cursor", model.latestUndo.value)

        model.playNow("c")
        playing("c")
        assertEquals("c" to listOf("a", "c", "b"), playlist().cursor to order())
        checkNotNull(model.latestUndo.value)()
        await("back to b") { playlist().cursor == "b" && loaded() == "b" }
        assertEquals(listOf("a", "b", "c"), order())
        assertNull(model.latestUndo.value)

        model.setPlayPlacement(PlayPlacement.Top)
        await("chosen") { model.playPlacement.value == PlayPlacement.Top && model.latestUndo.value != null }
        val left = playlist().entries.first { it.episodeId == "b" }.position
        model.playNow("c")
        playing("c")
        assertEquals("c" to listOf("c", "a", "b"), playlist().cursor to order())
        assertEquals("Keeps its Position", left, playlist().entries.first { it.episodeId == "b" }.position, 0.01)
        checkNotNull(model.latestUndo.value)()
        await("back to b again") { playlist().cursor == "b" && loaded() == "b" }
        assertEquals(listOf("a", "b", "c"), order())
        assertEquals(PlayPlacement.Top, model.playPlacement.value)
    }

    @Test fun playingARowMovesItOnlyWhenAskedAndUndoRestoresTheOtherPlaylistToo() {
        fun commute() = db.loadState().playlists.single { it.id == "commute" }
        fun order() = commute().cursor to commute().entries.map { it.episodeId }
        db.recordAll(listOf(Change.CreatePlaylist("commute", "Commute", false)) +
            listOf("b", "a", "c").map { Change.AddEntry("commute", it, Placement.Last) } + Change.SetCursor("commute", "a"), System.currentTimeMillis())
        model.revision.value++
        fun ready(id: String) = await("$id plays") { loaded() == id && model.playback.value?.playing == true }
        fun active() = db.loadState().activePlaylistId

        model.setPlaylistPlay(PlaylistPlay.Top)
        await("chosen") { model.playlistPlay.value == PlaylistPlay.Top && model.latestUndo.value != null }
        model.playRow("commute", "c")
        ready("c")
        assertEquals("commute" to ("c" to listOf("c", "b", "a")), active() to order())
        // The move is the newest step: Undo takes it back, not the setting.
        checkNotNull(model.latestUndo.value)()
        await("back in the first Playlist") { active() == DefaultPlaylistId }
        assertEquals(PlaylistPlay.Top, model.playlistPlay.value)
        assertEquals("a" to listOf("b", "a", "c"), order())

        // Play from here keeps the order, whatever the setting. So does the current Episode.
        model.playEntry("commute", "c")
        ready("c")
        model.playRow("commute", "c")
        await("still c") { loaded() == "c" && active() == "commute" }
        assertEquals("c" to listOf("b", "a", "c"), order())

        model.setPlaylistPlay(PlaylistPlay.BeforeCurrent)
        await("chosen") { model.playlistPlay.value == PlaylistPlay.BeforeCurrent }
        model.playRow("commute", "b")
        ready("b")
        assertEquals("b" to listOf("a", "b", "c"), order())
    }

    @Test fun sleepAtTheEndStopsAndMissingAudioIsAnErrorThatPlayRetries() {
        model.playEntry(DefaultPlaylistId, "a")
        playing("a")
        model.sleep(SleepTimer.EpisodeEnd)
        await("timer shows") { model.playback.value?.sleep == SleepTimer.EpisodeEnd }
        val file = File(folder.root, "b.mp3")
        val away = File(folder.root, "away")
        assertTrue(file.renameTo(away))
        model.seek(58.0, "a")
        await("the next Entry waits") { loaded() == "b" }
        await("silent") { model.playback.value?.active == false }
        assertEquals(1, played("a"))
        assertNull(model.playback.value?.sleep)
        await("error") { model.playback.value?.error == true }
        assertEquals("b" to false, loaded() to model.playback.value?.active)
        assertEquals(0, played("b"))
        // A seek while it can't load decides where the next try starts.
        model.seek(12.0, "b")
        assertTrue(away.renameTo(file))
        model.togglePlayback()
        playing("b")
        assertFalse(checkNotNull(model.playback.value).error)
        assertTrue("Started at ${position()}", position() in 12.0..17.0)
        assertEquals(1, played("a"))
    }

    /** The file is longer than the stream, so the duration tells which one plays. */
    @Test fun aFinishedDownloadTakesOverAtOnceWhetherPlayingOrPaused() {
        fun settle() = repeat(50) { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(2)); Thread.sleep(1) }
        fun duration() = model.playback.value?.duration ?: 0.0
        fun land(id: String, seconds: Int) = runBlocking {
            val bytes = model.downloads(checkNotNull(model.session.value)).audioFiles().save(id, listOf("host")) { _, output ->
                silence("$id-download", seconds).inputStream().use { it.copyTo(output) }
            }
            db.execute("INSERT INTO download (episode_id, manual, bytes, saved_at) VALUES (?, 1, ?, 0)", listOf(id, bytes))
            db.notifyChanged()
        }
        model.playEntry(DefaultPlaylistId, "a")
        playing("a")
        model.speed(1.5f)
        await("speed") { model.playback.value?.speed == 1.5f && position() > 2 }
        assertEquals(60.0, duration(), 1.0)
        val before = position()
        land("a", 90)
        await("the file plays") { duration() > 85 && model.playback.value?.playing == true && position() > before + 0.5 }
        assertTrue("Went on at ${position()} after $before", position() < before + 5)
        assertEquals(1.5f, model.playback.value?.speed)
        // One listen at 1x and then 1.5x, with nothing heard twice at the switch.
        val listened = db.loadState().listeningLog.orEmpty().values.flatMap { it.values }.sum()
        assertTrue("Listened $listened to ${position()}", listened in before / 1.5 - 0.5..position())

        model.playEntry(DefaultPlaylistId, "b")
        playing("b")
        model.togglePlayback()
        await("paused") { model.playback.value?.active == false }
        settle()
        val paused = position()
        land("b", 80)
        settle()
        assertEquals(false, model.playback.value?.active)
        assertEquals(paused, position(), 0.01)
        model.togglePlayback()
        await("the file plays from there") { duration() > 75 && model.playback.value?.playing == true && position() > paused + 0.5 }
        assertTrue("Went on at ${position()} after $paused", position() < paused + 5)
    }

    /** MPEG-1 Layer III, 128 kbps at 44.1 kHz: 1152 samples in 417 bytes, without a seek table. */
    private fun silence(id: String, seconds: Int) = File(folder.root, "$id.mp3").apply {
        val frames = ByteArray(seconds * 44_100 / 1152 * 417)
        for (at in frames.indices step 417) byteArrayOf(0xff.toByte(), 0xfb.toByte(), 0x90.toByte(), 0).copyInto(frames, at)
        writeBytes(frames)
    }
}
