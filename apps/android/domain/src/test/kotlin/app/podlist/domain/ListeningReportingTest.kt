package app.podlist.domain

import kotlin.test.*
import org.junit.jupiter.api.Test

class ListeningReportingTest {
    @Test fun `uneven Media3 progress at double speed counts continuous listening through a final partial interval`() {
        val s = ListeningSession("p", "e", "s", 0.0, 2.0, 1_000.0)
        s.accept(ListeningSession.Event.Play, 0, 0)
        // Media3 reports a little less than one second, then catches up on the next UI tick.
        for (i in 1..23) {
            val position = i - if (i % 2 == 1) 0.18 else 0.0
            s.accept(ListeningSession.Event.Position(position, 1_000.0), 500L * i, 0, periodic = true)
        }
        s.accept(ListeningSession.Event.Position(23.6, 1_000.0), 11_800, 0)
        val report = s.accept(ListeningSession.Event.Pause, 11_800, 0).single() as Change.ReportPosition
        assertEquals(11.8, report.listening!!.sumOf { it.seconds }, 0.001)
    }

    @Test fun `periodic positions stop at the last observation and never bridge a buffering gap or a seek`() {
        val s = session()
        fun tick(seconds: Double, at: Long) =
            s.accept(ListeningSession.Event.Position(seconds, 1000.0), at, 0, periodic = true)
        s.accept(ListeningSession.Event.Play, 0, 0)
        tick(0.5, 500)
        tick(1.0, 1000)
        s.accept(ListeningSession.Event.Discontinuity, 1500, 0)
        tick(1.0, 5000)
        tick(1.5, 5500)
        tick(100.0, 6000)
        tick(100.5, 6500)
        val report = s.accept(ListeningSession.Event.Pause, 7500, 0).single() as Change.ReportPosition
        assertEquals(2.0, report.listening!!.sumOf { it.seconds }, 0.001)
        assertEquals(100.5, report.position)
    }

    @Test fun `periodic positions split at midnight and report at the normal deadline`() {
        val start = 86_400_000L - 7_500
        val s = ListeningSession("p", "e", "s", 0.0, 1.0, 1000.0, initialAt = start)
        s.accept(ListeningSession.Event.Play, start, 0)
        val changes = (1..30).flatMap { i ->
            s.accept(ListeningSession.Event.Position(i / 2.0, 1000.0), start + i * 500L, 0, periodic = true)
        }
        val report = changes.single() as Change.ReportPosition
        assertEquals(start + 15_000, report.listenedAt)
        assertEquals(listOf(ListeningAmount("1970-01-01", "s", 7.5),
            ListeningAmount("1970-01-02", "s", 7.5)), report.listening)
    }

    @Test fun `Played arriving from another action keeps only listening amounts for the tail`() {
        val s = session()
        s.accept(ListeningSession.Event.Play, 0, 0)
        s.accept(ListeningSession.Event.Position(5.0, 1000.0), 5000, 0)
        val marked = s.accept(ListeningSession.Event.ExternalPlayed, 5000, 0).single() as Change.RecordListening
        assertEquals(5.0, marked.amounts.sumOf { it.seconds })
        s.accept(ListeningSession.Event.Position(10.0, 1000.0), 10_000, 0)
        assertIs<Change.RecordListening>(s.accept(ListeningSession.Event.Pause, 10_000, 0).single())
        assertTrue(s.finished)
    }

    @Test fun `late Episode metadata starts attribution without inventing earlier listening`() {
        val s = ListeningSession("p", "e", null, 0.0, 1.0, 1000.0)
        s.accept(ListeningSession.Event.Play, 0, 0)
        s.accept(ListeningSession.Event.Position(5.0, 1000.0), 5000, 0)
        s.accept(ListeningSession.Event.Metadata("subscription", 0.0), 5000, 0)
        s.accept(ListeningSession.Event.Position(10.0, 1000.0), 10_000, 0)
        val report = s.accept(ListeningSession.Event.Position(15.0, 1000.0), 15_000, 0).single() as Change.ReportPosition
        assertEquals(listOf(ListeningAmount("1970-01-01", "subscription", 5.0)), report.listening)
        val changes = s.accept(ListeningSession.Event.Pause, 15_000, 0)
        // The periodic report at 15 seconds owns the five measured seconds.
        assertEquals(emptyList(), changes)
        assertFalse(s.finished)
    }

    @Test fun `paused State adoption creates no listening or fresh Position Operation`() {
        val s = session()
        assertEquals(emptyList(), s.accept(ListeningSession.Event.RemotePosition(100.0, 5000), 6000, 0))
        assertEquals(emptyList(), s.accept(ListeningSession.Event.Flush, 6000, 0))
        s.accept(ListeningSession.Event.Play, 7000, 0)
        s.accept(ListeningSession.Event.Position(105.0, 1000.0), 12_000, 0)
        val report = s.accept(ListeningSession.Event.Pause, 12_000, 0).single() as Change.ReportPosition
        assertEquals(105.0, report.position)
        assertEquals(5.0, report.listening!!.sumOf { it.seconds })
    }

    private fun session(duration: Double? = 1000.0) = ListeningSession("p", "e", "s", 0.0, 1.0, duration)
    @Test fun `reports every fifteen seconds and flushes less than one second with pending listening`() {
        val s = session()
        s.accept(ListeningSession.Event.Play, 0, 0)
        assertEquals(emptyList(), s.accept(ListeningSession.Event.Position(14.5, 1000.0), 14_500, 0))
        val report = s.accept(ListeningSession.Event.Position(15.0, 1000.0), 15_000, 0).single() as Change.ReportPosition
        assertEquals(15.0, report.listening!!.sumOf { it.seconds })
        s.accept(ListeningSession.Event.Position(15.5, 1000.0), 15_500, 0)
        assertEquals(0.5, (s.accept(ListeningSession.Event.Pause, 15_500, 0).single() as Change.ReportPosition).listening!!.sumOf { it.seconds })
    }
    @Test fun `failure preserves last Position and listening without counting recovery gap`() {
        val s = session()
        s.accept(ListeningSession.Event.Play, 0, 0)
        s.accept(ListeningSession.Event.Position(5.0, 1000.0), 5000, 0)
        val failure = s.accept(ListeningSession.Event.Failure, 5000, 0)
        assertEquals(5.0, (failure.single() as Change.ReportPosition).position)
        s.accept(ListeningSession.Event.Discontinuity, 6000, 0)
        assertEquals(emptyList(), s.accept(ListeningSession.Event.Position(100.0, 1000.0), 7000, 0))
    }
    @Test fun `Played tail emits only RecordListening and never resurrects Entry Position`() {
        val s = session(100.0)
        s.accept(ListeningSession.Event.Play, 0, 0)
        val finish = s.accept(ListeningSession.Event.Position(70.0, 100.0), 1000, 0)
        assertIs<Change.ReportPosition>(finish[0])
        assertIs<Change.MarkPlayed>(finish[1])
        assertTrue(s.finished)
        s.accept(ListeningSession.Event.Position(75.0, 100.0), 6000, 0)
        val tail = s.accept(ListeningSession.Event.Pause, 6000, 0)
        assertIs<Change.RecordListening>(tail.single())
        assertEquals(5.0, (tail.single() as Change.RecordListening).amounts.sumOf { it.seconds })
    }

    @Test fun `thirty half-second ticks coalesce into one ListeningAmount entry per day and subscription`() {
        val s = session()
        s.accept(ListeningSession.Event.Play, 0, 0)
        var emitted: Change.ReportPosition? = null
        for (i in 1..30) {
            val changes = s.accept(ListeningSession.Event.Position(i * 0.5, 1000.0), i * 500L, 0)
            if (i < 30) assertEquals(emptyList(), changes)
            else emitted = changes.single() as Change.ReportPosition
        }
        val report = checkNotNull(emitted)
        assertEquals(listOf(ListeningAmount("1970-01-01", "s", 15.0)), report.listening)
    }

    @Test fun `midnight rollover coalesces into exactly two daily ListeningAmount entries`() {
        val startAt = 86_395_000L // 23:59:55 UTC on 1970-01-01
        val s = ListeningSession("p", "e", "s", 0.0, 1.0, 1000.0, initialAt = startAt)
        s.accept(ListeningSession.Event.Play, startAt, 0)
        var emitted: Change.ReportPosition? = null
        for (i in 1..30) {
            val changes = s.accept(ListeningSession.Event.Position(i * 0.5, 1000.0), startAt + i * 500L, 0)
            if (changes.isNotEmpty()) emitted = changes.single() as Change.ReportPosition
        }
        val report = checkNotNull(emitted)
        assertEquals(
            listOf(
                ListeningAmount("1970-01-01", "s", 5.0),
                ListeningAmount("1970-01-02", "s", 10.0)
            ),
            report.listening
        )
    }

    @Test fun `Listening coalesce sums matching keys and preserves first-seen order`() {
        val coalesced = Listening.coalesce(listOf(
            ListeningAmount("2026-12-09", "sub-a", 1.5),
            ListeningAmount("2026-12-09", "sub-b", 2.0),
            ListeningAmount("2026-12-09", "sub-a", 3.5),
            ListeningAmount("2026-12-10", "sub-a", 4.0),
            ListeningAmount("2026-12-09", "sub-b", 1.0)
        ))
        assertEquals(
            listOf(
                ListeningAmount("2026-12-09", "sub-a", 5.0),
                ListeningAmount("2026-12-09", "sub-b", 3.0),
                ListeningAmount("2026-12-10", "sub-a", 4.0)
            ),
            coalesced
        )
    }
}
