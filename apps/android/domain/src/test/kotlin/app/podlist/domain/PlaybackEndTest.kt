package app.podlist.domain

import kotlin.test.*
import org.junit.jupiter.api.Test

/** The last seconds of an Entry: Played has moved the Cursor, and the audio has not ended yet. */
class PlaybackEndTest {
    private fun state(vararg ids: String, cursor: String = ids.first(), clear: Boolean = true) = State.initial().let { initial ->
        initial.copy(playlists = listOf(initial.playlists.single().copy(clearOnPlayed = clear,
            entries = ids.map { Entry(it, 0.0, 0) }, cursor = cursor)))
    }
    private val playlist = DefaultPlaylistId
    private val played = { id: String -> Change.MarkPlayed(id, PlayedSource.Playback(playlist)) }
    private fun State.then(vararg changes: Change) = changes.foldIndexed(this) { index, state, change -> StateRules.apply(state, change, 100L + index) }
    private fun State.end(id: String, finished: FinishedEntry?) = PlaybackPolicy.atEnd(this, playlist, id, finished)
    private fun State.next(id: String, finished: FinishedEntry?) = PlaybackPolicy.upcoming(this, playlist, id, finished)?.entry?.episodeId

    @Test fun `remote completion uses the recorded successor, respecting later explicit choices`() {
        val before = state("hoop", "last")
        val loaded = PlaybackPolicy.finishing(before, playlist, "hoop")
        val remote = before.then(Change.AddEntry(playlist, "bill", Placement.Next), played("hoop"),
            Change.AddEntry(playlist, "robot", Placement.Next), Change.MoveEntry(playlist, "bill", "robot"))
        val finished = PlaybackPolicy.remoteFinish(remote, loaded)
        assertEquals("bill", finished?.next)
        assertEquals("robot", remote.next("hoop", finished))
        assertEquals("last", remote.then(Change.SetCursor(playlist, "last")).next("hoop", finished))
        assertNull(PlaybackPolicy.remoteFinish(before.then(Change.MarkPlayed("hoop", PlayedSource.User)), loaded))
        assertNull(PlaybackPolicy.remoteFinish(remote.then(played("last")), loaded))
    }

    @Test fun `dragging the automatic next Entry down plays the Entry that took its place`() {
        for (clear in listOf(true, false)) {
            val before = state("hoop", "bill", "robot", "last", clear = clear)
            val finished = PlaybackPolicy.finishing(before, playlist, "hoop")
            val after = before.then(played("hoop"), Change.MoveEntry(playlist, "bill", "robot"))
            assertEquals("bill", PlaybackPolicy.target(after)?.entry?.episodeId, "The Cursor alone jumps down the Playlist")
            assertEquals(Change.SetCursor(playlist, "robot"), after.end("hoop", finished))
            assertEquals("robot", after.next("hoop", finished))
        }
    }

    @Test fun `dragging an Entry above the automatic next one plays it first`() {
        for (clear in listOf(true, false)) {
            val before = state("skipped", "hoop", "bill", "robot", cursor = "hoop", clear = clear)
            val finished = PlaybackPolicy.finishing(before, playlist, "hoop")
            val anchor = if (clear) "skipped" else "hoop"
            val after = before.then(played("hoop"), Change.MoveEntry(playlist, "robot", anchor))
            assertEquals("robot", after.next("hoop", finished))
        }
    }

    @Test fun `an unrelated move or an addition leaves the automatic Cursor alone`() {
        val before = state("skipped", "hoop", "bill", "robot", "last", cursor = "hoop")
        val finished = PlaybackPolicy.finishing(before, playlist, "hoop")
        assertNull(before.then(played("hoop")).end("hoop", finished))
        assertNull(before.then(played("hoop"), Change.MoveEntry(playlist, "last", "bill")).end("hoop", finished))
        assertNull(before.then(played("hoop"), Change.AddEntry(playlist, "new", Placement.Last)).end("hoop", finished))
        // Moving the Entry before the finished one must not drag its place along.
        assertNull(before.then(played("hoop"), Change.MoveEntry(playlist, "skipped", "last")).end("hoop", finished))
    }

    @Test fun `a chosen Cursor wins over a move`() {
        val before = state("hoop", "bill", "robot", "last")
        val finished = PlaybackPolicy.finishing(before, playlist, "hoop")
        val after = before.then(played("hoop"), Change.MoveEntry(playlist, "bill", "robot"), Change.SetCursor(playlist, "last"))
        assertNull(after.end("hoop", finished))
        assertEquals("last", after.next("hoop", finished))
        val elsewhere = before.then(Change.SetCursor(playlist, "last"))
        assertNull(PlaybackPolicy.finishing(elsewhere, playlist, "hoop"))
    }

    @Test fun `a last Entry can gain a successor by a move but never invents one`() {
        val before = state("one", "two", "hoop", cursor = "hoop")
        val finished = PlaybackPolicy.finishing(before, playlist, "hoop")
        assertNull(before.then(played("hoop")).next("hoop", finished))
        assertEquals("one", before.then(played("hoop"), Change.MoveEntry(playlist, "one", "two")).next("hoop", finished))
    }

    @Test fun `an Entry a person marked Played does not play again at its end`() {
        val before = state("hoop", "bill", clear = false).then(Change.MarkPlayed("hoop", PlayedSource.User))
        assertEquals("hoop", PlaybackPolicy.target(before)?.entry?.episodeId)
        assertEquals(played("hoop"), before.end("hoop", null))
        assertEquals("bill", before.next("hoop", null))
        val after = before.then(played("hoop"))
        assertNull(after.end("hoop", null))
        assertEquals(1, after.playlists.single().history.size)
    }

    @Test fun `undoing Played mid-Episode still finishes once at the end`() {
        val session = ListeningSession(playlist, "robot", "sub", 0.0, 1.0, 300.0)
        session.accept(ListeningSession.Event.Play, 0, 0)
        session.accept(ListeningSession.Event.Position(100.0, 300.0), 1_000, 0)
        session.accept(ListeningSession.Event.ExternalPlayed, 1_000, 0)
        assertTrue(session.finished)
        session.accept(ListeningSession.Event.ExternalUnplayed, 2_000, 0)
        assertFalse(session.finished)
        // The feed's length was short. Position passes it and the audio keeps going.
        val changes = listOf(271.0, 300.0, 330.0).flatMapIndexed { index, at ->
            session.accept(ListeningSession.Event.Position(at, 300.0), 3_000L + index, 0)
        } + session.accept(ListeningSession.Event.Ended, 4_000, 0)
        assertEquals(1, changes.count { it is Change.MarkPlayed })
    }

    @Test fun `Unplayed chosen in the last seconds is not immediately reversed`() {
        val session = ListeningSession(playlist, "robot", "sub", 0.0, 1.0, 300.0)
        session.accept(ListeningSession.Event.Play, 0, 0)
        assertTrue(session.accept(ListeningSession.Event.Position(271.0, 300.0), 1_000, 0).any { it is Change.MarkPlayed })
        session.accept(ListeningSession.Event.ExternalUnplayed, 2_000, 0)
        assertTrue(session.accept(ListeningSession.Event.Position(272.0, 300.0), 3_000, 0).none { it is Change.MarkPlayed })
        assertTrue(session.accept(ListeningSession.Event.Ended, 4_000, 0).none { it is Change.MarkPlayed })
    }

    @Test fun `prefetch waits until this Entry is safely buffered and near its end`() {
        fun ready(position: Double, buffered: Double, duration: Double? = 3600.0, speed: Double = 1.0, outro: Double = 0.0, sleep: SleepTimer? = null) =
            PlaybackPolicy.shouldPrefetch(position, duration, buffered, speed, outro, sleep, 0)
        assertTrue(ready(3500.0, 3600.0))
        assertTrue(ready(3500.0, 3530.0))
        assertFalse(ready(3500.0, 3510.0), "This Entry comes first")
        assertFalse(ready(3000.0, 3600.0), "Too early")
        assertTrue(ready(3300.0, 3400.0, speed = 2.0), "Three listening minutes at this speed")
        assertTrue(ready(3300.0, 3400.0, outro = 200.0), "The outro is skipped")
        assertFalse(ready(10.0, 20.0, duration = null))
    }

    @Test fun `prefetch stops for a Sleep timer that ends before the next Entry`() {
        fun ready(sleep: SleepTimer) = PlaybackPolicy.shouldPrefetch(3500.0, 3600.0, 3600.0, 1.0, 0.0, sleep, 0)
        assertFalse(ready(SleepTimer.EpisodeEnd))
        assertFalse(ready(SleepTimer.Until(60_000)))
        assertTrue(ready(SleepTimer.Until(300_000)))
    }
}
