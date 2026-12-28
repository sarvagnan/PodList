package app.podlist.domain

import org.junit.jupiter.api.Test
import kotlin.test.*
import java.time.Instant
import java.time.ZoneId

class MilestoneFourTest {
    @Test fun `Trash display expires even without another State edit`() {
        val s = State.initial().copy(trash = listOf(TrashedPlaylist(playlist().copy(id = "deleted"), 0)))
        assertEquals(1, PlaylistRules.availableTrash(s, 30L * 86_400_000).size)
        assertTrue(PlaylistRules.availableTrash(s, 30L * 86_400_000 + 1).isEmpty())
        assertTrue(PlaylistRules.availableTrash(s.copy(trashDays = 7), 8L * 86_400_000).isEmpty())
    }
    @Test fun `reversed View ranges stay invalid until corrected`() {
        assertEquals(ViewEdits.Problem.LengthRange, ViewEdits.problem(ViewFilter(minDuration = 120.0, maxDuration = 60.0)))
        assertEquals(ViewEdits.Problem.DateRange, ViewEdits.problem(ViewFilter(published = PublishedFilter.Between(200, 100))))
        assertNull(ViewEdits.problem(ViewFilter(minDuration = 60.0, maxDuration = 60.0, published = PublishedFilter.Between(null, 100))))
    }
    @Test fun `no selected podcasts means Any and valid selections deduplicate`() {
        assertNull(ViewEdits.podcasts(PodcastMode.Include, emptyList()))
        assertNull(ViewEdits.podcasts(null, listOf("a")))
        assertEquals(PodcastFilter(PodcastMode.Exclude, listOf("a", "b")), ViewEdits.podcasts(PodcastMode.Exclude, listOf("a", "a", "b")))
    }
    private fun playlist() = State.initial().playlists.first().copy(clearOnPlayed = true, entries = listOf(Entry("a", 5.0, 0), Entry("b", 0.0, 0), Entry("c", 0.0, 0)), cursor = "a")
    @Test fun `timeline coalesces stretches but splits a ten minute gap and interleaved Episodes`() {
        val p = playlist().copy(timeline = listOf(TimelinePoint(0, "a", 5.0), TimelinePoint(60_000, "a", 60.0), TimelinePoint(700_001, "a", 70.0), TimelinePoint(710_000, "b", 0.0)))
        val events = TimelinePresentation.events(p)
        assertEquals(3, events.size)
        assertEquals(60.0, events.last().to)
        assertEquals(0, events.last().at)
    }
    @Test fun `timeline deduplicates edits and reverses equal-time arrival order`() {
        val p = playlist().copy(timeline = listOf(TimelinePoint(100, "a", 5.0)), history = listOf(HistoryItem("a", 100)), edits = listOf(PlaylistEdit(100, "added", "a"), PlaylistEdit(100, "added", "a")))
        assertEquals(listOf("added", "finished", "listened"), TimelinePresentation.events(p).map { it.kind })
        assertEquals(99, TimelinePresentation.events(p)[1].moment)
    }
    @Test fun `Rewind preview lists only playback marks and restored Entries while keeping edits and Listening`() {
        var s = State.initial().copy(playlists = listOf(playlist()), listeningLog = mapOf("2026-11-09" to mapOf("sub" to 90.0)))
        s = StateRules.apply(s, Change.ReportPosition("default", "a", 5.0, 100), 100)
        s = StateRules.apply(s, Change.MarkPlayed("a", PlayedSource.Playback("default")), 200)
        s = StateRules.apply(s, Change.MarkPlayed("b", PlayedSource.User), 300)
        s = StateRules.apply(s, Change.AddEntry("default", "d", Placement.Last), 400)
        val preview = TimelinePresentation.preview(s, "default", 100, 500)!!
        assertEquals(listOf("a"), preview.unplayed)
        assertEquals(listOf("a"), preview.restored)
        assertEquals("a", preview.cursor)
        assertEquals(5.0, preview.position)
        val after = Rewind.apply(s, "default", 100, 500)
        assertEquals(s.listeningLog, after.listeningLog)
        assertEquals(PlayedSource.User, after.episodeStates["b"]?.played?.source)
        assertTrue(after.playlists.first().entries.any { it.episodeId == "d" })
    }
    @Test fun `Undo Rewind restores Cursor Positions marks and removes restored Entries without changing Listening`() {
        var before = State.initial().copy(playlists = listOf(playlist()))
        before = StateRules.apply(before, Change.ReportPosition("default", "a", 5.0, 100), 100)
        before = StateRules.apply(before, Change.MarkPlayed("a", PlayedSource.Playback("default")), 200)
        before = StateRules.apply(before, Change.SetCursor("default", "b"), 300)
        before = StateRules.apply(before, Change.ReportPosition("default", "b", 25.0, 400), 400)
        val after = Rewind.apply(before, "default", 100, 500)
        val undo = RewindUndo(before, after, Change.Rewind("default", 100))
        val undone = undo.edits(after, 600).fold(after) { state, (change, time) -> StateRules.apply(state, change, time) }
        assertEquals(before.playlists.first().entries.map { it.episodeId to it.position }, undone.playlists.first().entries.map { it.episodeId to it.position })
        assertEquals("b", undone.playlists.first().cursor)
        assertEquals(before.episodeStates["a"]?.played, undone.episodeStates["a"]?.played)
        assertEquals(before.playlists.first().history, undone.playlists.first().history)
        assertEquals(before.listeningLog, undone.listeningLog)
    }
    @Test fun `Rewind reaches finishes before the visible History and keeps their original successors`() {
        val ids = (1..502).map { "ep-$it" }
        val queue = playlist().copy(entries = ids.map { Entry(it, 0.0, 0) }, cursor = ids.first(),
            timeline = listOf(TimelinePoint(1, ids.first(), 5.0)))
        val finishes = ids.mapIndexed { index, id ->
            Operation(id, "phone", index.toLong(), 2L + index, Change.FinishEntry(id, queue.id))
        }
        val before = StateRules.replay(State.initial().copy(playlists = listOf(queue)), finishes).state
        val saved = State.decode(before.encode())
        assertEquals(ids.asReversed().take(500), PlayedRules.visibleHistory(saved.playlists.single()).map { it.episodeId })
        assertEquals(ids, TimelinePresentation.preview(saved, queue.id, 1, 600)!!.restored)
        val rewound = StateRules.apply(saved, Change.Rewind(queue.id, 1), 600)
        assertTrue(rewound.episodeStates.isEmpty())
        assertEquals(ids, rewound.playlists.single().entries.map { it.episodeId })
        assertEquals(5.0, rewound.playlists.single().entries.first().position)
    }

    @Test fun `legacy finishes keep the old cap and never truncate longer v14 History`() {
        val history = List(500) { HistoryItem("old-$it", 500L - it) }
        val queue = playlist().copy(history = history, timeline = listOf(TimelinePoint(500, "a", 5.0)))
        val before = State.initial().copy(playlists = listOf(queue))
        val legacy = Change.MarkPlayed("a", PlayedSource.Playback("default"))
        val old = StateRules.apply(before, legacy, 501)
        assertEquals(500, old.playlists.single().history.size)
        assertEquals(history[498], old.playlists.single().history.last())
        val extended = StateRules.apply(before, Change.FinishEntry("b", "default"), 501)
        val rewound = StateRules.apply(extended, Change.Rewind("default", 500), 502)
        assertEquals(history, rewound.playlists.single().history)
        val mixed = StateRules.apply(State.decode(rewound.encode()), legacy, 503)
        assertEquals(history, mixed.playlists.single().history.drop(1))
    }

    @Test fun `a finish from a fast clock cannot erase anchors for a retained Timeline point`() {
        val queue = playlist().copy(timeline = listOf(TimelinePoint(100, "a", 5.0)),
            history = List(499) { HistoryItem("recent-$it", 300) } + HistoryItem("older", 200))
        val future = TimelineRules.RetentionMillis + 500
        val before = State.initial().copy(playlists = listOf(queue))
        val finished = StateRules.apply(before, Change.FinishEntry("a", "default"), future)
        val advanced = StateRules.apply(finished, Change.ReportPosition("default", "b", 2.0, 400), 400)
        val restored = TimelinePresentation.preview(advanced, "default", 100, 600)!!.restored
        assertTrue("older" in restored)
        assertEquals("a", restored.first())
    }

    @Test fun `late finishes use the newest time and Timeline advancement expires only the overflow`() {
        val newest = TimelineRules.RetentionMillis + 100
        val prefix = List(498) { HistoryItem("recent-$it", newest) }
        val history = prefix + listOf(HistoryItem("old but visible", 1), HistoryItem("expired", 99), HistoryItem("boundary", 100))
        val before = State.initial().copy(playlists = listOf(playlist().copy(history = history, rewindHistory = true)))
        val late = StateRules.apply(before, Change.FinishEntry("a", "default"), 10)
        assertEquals(listOf("old but visible", "boundary"), late.playlists.single().history.takeLast(2).map { it.episodeId })
        val advanced = StateRules.apply(late, Change.ReportPosition("default", "b", 30.0, newest + 1), newest + 1)
        assertEquals(late.playlists.single().history.take(500), advanced.playlists.single().history)
        assertEquals(true, advanced.playlists.single().rewindHistory)
    }

    @Test fun `no Rewind before the first recorded moment`() {
        assertNull(TimelinePresentation.preview(State.initial().copy(playlists = listOf(playlist())), "default", 0, 500))
    }
    private val now = Instant.parse("2026-11-09T12:00:00Z")
    private val zone = ZoneId.of("UTC")
    @Test fun `stats manual and future Played facts never count and local date uses Device zone`() {
        val facts = listOf(Played(now.toEpochMilli(), PlayedSource.User), Played(now.plusSeconds(1).toEpochMilli(), PlayedSource.Playback("p")), Played(Instant.parse("2026-11-08T23:00:00Z").toEpochMilli(), PlayedSource.Playback("p")))
        assertEquals(0, ListeningStats.calculate(emptyMap(), facts, now, zone).totals.first().finished)
        assertEquals(1, ListeningStats.calculate(emptyMap(), facts, now, ZoneId.of("Asia/Kolkata")).totals.first().finished)
    }
}
