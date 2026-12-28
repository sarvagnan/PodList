package app.podlist

import android.os.Looper
import app.podlist.data.AudioFiles
import app.podlist.domain.*
import java.io.File
import java.lang.management.ManagementFactory
import java.time.Duration
import kotlinx.coroutines.runBlocking
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

@RunWith(AudioTestRunner::class)
@Config(application = PodListApplication::class)
class PlaybackServiceTest : PlaybackServiceHarness() {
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

    @Test fun undoDuringDownloadCommitRemovesBothTheAudioAndItsRow() {
        val session = checkNotNull(model.session.value)
        val downloads = model.downloads(session)
        val files = model.audioFiles(session)
        downloads.offerRequestUndo(listOf("a"), false, R.string.m4_downloads_requested)
        await("request can be undone") { model.latestUndo.value != null }
        files.withCommitLock("a") {
            // The worker has renamed its file and checked cancellation, but hasn't inserted the row yet.
            val bytes = files.save("a", listOf("host")) { _, output ->
                silence("download", 1).inputStream().use { it.copyTo(output) }
            }
            val worker = Thread.currentThread().threadId()
            val threads = ManagementFactory.getThreadMXBean()
            checkNotNull(model.latestUndo.value)()
            // Wait for the IO thread to actually contend for the lock held by this worker.
            await("Undo waits for the download commit") {
                assertNotNull("Undo deleted the file before the row was inserted", files.stored("a"))
                threads.dumpAllThreads(false, false).any { thread ->
                    thread.lockOwnerId == worker && thread.stackTrace.any {
                        it.className == AudioFiles::class.java.name && it.methodName == "withCommitLock"
                    }
                }
            }
            db.execute("INSERT INTO download (episode_id, manual, bytes, saved_at) VALUES ('a', 1, ?, 0)", listOf(bytes))
        }
        await("Undo finished") { model.latestRedo.value != null }
        assertNull(files.stored("a"))
        assertTrue(db.query("SELECT episode_id FROM download WHERE episode_id = 'a'").isEmpty())
        assertNull(downloads.status.value["a"])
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
}
