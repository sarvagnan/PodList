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
}
