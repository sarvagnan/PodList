package app.podlist.domain

import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.json.*
import org.junit.jupiter.api.DynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory
import kotlin.test.*

private val polling = ProtocolJson.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "feed-polling.json"))).jsonObject

class FeedPollingTest {
    @Test fun `choices default and minimum match the shared rule`() {
        assertEquals(polling.getValue("choicesMinutes").jsonArray.map { it.jsonPrimitive.long }, FeedPolling.ChoicesMinutes)
        assertEquals(polling.getValue("defaultMinutes").jsonPrimitive.long, FeedPolling.DefaultMinutes)
        assertEquals(polling.getValue("minimumMinutes").jsonPrimitive.long, FeedPolling.MinimumMinutes)
        assertEquals(FeedPolling.DefaultMinutes, FeedPolling.minutesOf(State.initial()))
        assertFails { Change.SetFeedRefreshInterval(10) }
    }

    @TestFactory
    fun `shared poll decisions`() = polling.getValue("decisions").jsonArray.map { value ->
        val case = value.jsonObject
        DynamicTest.dynamicTest(case.getValue("name").jsonPrimitive.content) {
            val decision = FeedPolling.decide(case.getValue("checkedAt").jsonPrimitive.longOrNull, case.getValue("failures").jsonPrimitive.int,
                case.getValue("now").jsonPrimitive.long, case.getValue("intervalMinutes").jsonPrimitive.long)
            assertEquals(case.getValue("due").jsonPrimitive.boolean, decision.due)
            assertEquals(case.getValue("nextCheckAt").jsonPrimitive.longOrNull, decision.nextCheckAt)
        }
    }

    @Test fun `manual refresh says when feeds that were not due were last checked`() {
        val minute = 60_000L
        val now = 1_000 * 60 * minute
        fun ago(at: Long) = FeedRefreshNotice.of(0, listOf(at), now)
        fun span(count: Int, unit: FeedRefreshNotice.SpanUnit) = FeedRefreshNotice.Span(count, unit)
        assertEquals(FeedRefreshNotice.CheckedAgo(null), ago(now - 30_000))
        assertEquals(FeedRefreshNotice.CheckedAgo(span(1, FeedRefreshNotice.SpanUnit.Minute)), ago(now - minute))
        assertEquals(FeedRefreshNotice.CheckedAgo(span(12, FeedRefreshNotice.SpanUnit.Minute)), ago(now - 12 * minute - 59_000))
        assertEquals(FeedRefreshNotice.CheckedAgo(span(1, FeedRefreshNotice.SpanUnit.Hour)), ago(now - 90 * minute))
        assertEquals(FeedRefreshNotice.CheckedAgo(span(5, FeedRefreshNotice.SpanUnit.Hour)), ago(now - 5 * 60 * minute))
        assertEquals(FeedRefreshNotice.CheckedAgo(span(2, FeedRefreshNotice.SpanUnit.Day)), ago(now - 49 * 60 * minute))
        assertEquals(FeedRefreshNotice.Refreshed, FeedRefreshNotice.of(3, emptyList(), now))
        assertEquals(FeedRefreshNotice.AllWithin(span(28, FeedRefreshNotice.SpanUnit.Minute)),
            FeedRefreshNotice.of(0, listOf(now - 2 * minute, now - 27 * minute - 1), now))
        assertEquals(FeedRefreshNotice.SomeWithin(2, 1, null), FeedRefreshNotice.of(2, listOf(now - 10_000), now))
        assertEquals(FeedRefreshNotice.SomeWithin(1, 2, span(3, FeedRefreshNotice.SpanUnit.Hour)),
            FeedRefreshNotice.of(1, listOf(now - 3 * 60 * minute, now - minute), now))
    }
}
