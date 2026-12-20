package app.podlist.domain

import kotlin.math.ceil
import kotlin.math.floor

/**
 * When a feed may be checked (feed-polling.json). Every check obeys this: the scheduled pass,
 * Refresh All, pull to refresh and refreshing one podcast. Only a feed never checked (a new
 * Subscription's first fetch) is due regardless; failure backoff applies on top of the interval.
 */
object FeedPolling {
    val ChoicesMinutes = listOf(30L, 60L, 120L, 360L, 720L, 1440L)
    const val DefaultMinutes = 30L
    const val MinimumMinutes = 30L
    const val MinimumMillis = MinimumMinutes * 60_000
    private const val DayMillis = 86_400_000L

    data class Decision(val due: Boolean, val nextCheckAt: Long?)

    fun minutesOf(state: State): Long = state.feedRefreshMinutes ?: DefaultMinutes

    fun backoffMillis(failures: Int): Long =
        if (failures <= 0) 0 else (MinimumMillis * (1L shl (failures - 1).coerceAtMost(6))).coerceAtMost(DayMillis)

    fun nextCheckAt(checkedAt: Long, failures: Int, intervalMinutes: Long): Long =
        checkedAt + maxOf(maxOf(intervalMinutes, MinimumMinutes) * 60_000, backoffMillis(failures))

    fun decide(checkedAt: Long?, failures: Int, now: Long, intervalMinutes: Long): Decision {
        val raw = uniffi.podlist_core_ffi.coreFeedPollDecisionJson(
            checkedAt,
            failures.toLong(),
            now,
            maxOf(intervalMinutes, MinimumMinutes) * 60_000L,
        )
        val obj = ProtocolJson.parseToJsonElement(raw) as kotlinx.serialization.json.JsonObject
        val due = (obj["due"] as kotlinx.serialization.json.JsonPrimitive).content.toBoolean()
        val next = (obj["nextCheckAt"] as? kotlinx.serialization.json.JsonPrimitive)?.content?.toLongOrNull()
        return Decision(due, next)
    }
}

/** What a finished manual refresh says about the feeds that weren't due (feedRefreshMessage.ts). */
sealed interface FeedRefreshNotice {
    enum class SpanUnit { Minute, Hour, Day }
    /** A whole number of minutes, hours or days; null means under a minute. */
    data class Span(val count: Int, val unit: SpanUnit)

    data object Refreshed : FeedRefreshNotice
    /** "Checked 12 minutes ago." (or "just now" when [ago] is null). */
    data class CheckedAgo(val ago: Span?) : FeedRefreshNotice
    /** "All feeds were checked within the last 28 minutes." */
    data class AllWithin(val within: Span?) : FeedRefreshNotice
    /** "Refreshed 2 feeds. The other 5 were checked within the last 28 minutes." */
    data class SomeWithin(val refreshed: Int, val others: Int, val within: Span?) : FeedRefreshNotice

    companion object {
        private fun span(millis: Long, round: (Double) -> Double): Span? {
            if (millis < 60_000) return null
            val minutes = round(millis / 60_000.0).toInt()
            return when {
                minutes < 60 -> Span(minutes, SpanUnit.Minute)
                minutes < 24 * 60 -> Span(round(minutes / 60.0).toInt(), SpanUnit.Hour)
                else -> Span(round(minutes / (24 * 60.0)).toInt(), SpanUnit.Day)
            }
        }

        /** [checked] feeds were fetched; [notDue] holds when each skipped feed was last checked. */
        fun of(checked: Int, notDue: List<Long>, now: Long): FeedRefreshNotice {
            if (notDue.isEmpty()) return Refreshed
            if (checked == 0 && notDue.size == 1) return CheckedAgo(span(maxOf(0, now - notDue.single()), ::floor))
            val within = span(maxOf(0, now - notDue.min()), ::ceil)
            return if (checked == 0) AllWithin(within) else SomeWithin(checked, notDue.size, within)
        }
    }
}
