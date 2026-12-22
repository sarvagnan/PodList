package app.podlist.domain

import kotlin.math.abs

/** Pure accounting of a loaded Entry's measurement boundaries and reports; no audio or platform APIs.
 * The adapter durably records returned batches in event order.
 */
class ListeningSession(
    private val playlistId: String,
    private val episodeId: String,
    private var subscriptionId: String?,
    initialPosition: Double,
    initialSpeed: Double,
    initialDuration: Double?,
    private var threshold: Double? = null,
    private val reportEveryMillis: Long = 15_000,
    initialAt: Long = 0
) {
    sealed interface Event {
        data object Play : Event
        data object Pause : Event
        data class Position(val seconds: Double, val duration: Double?) : Event
        data class Seek(val seconds: Double) : Event
        data class Metadata(val subscriptionId: String?, val threshold: Double?) : Event
        data class RemotePosition(val seconds: Double, val listenedAt: Long) : Event
        data class Speed(val value: Double) : Event
        data object Discontinuity : Event
        data object Failure : Event
        data object ExternalPlayed : Event
        data object ExternalUnplayed : Event
        data object Ended : Event
        data object Flush : Event
    }

    private var position = initialPosition
    private var speed = initialSpeed
    private var duration = initialDuration
    private var playing = false
    var finished = false
        private set
    private var before: Listening.Sample? = null
    private var lastTick: Listening.Sample? = null
    private var lastTickOffset = 0
    private val pending = LinkedHashMap<Pair<String, String>, Double>()
    private var lastReportAt = initialAt
    private var lastReportPosition = initialPosition

    private fun measure(after: Listening.Sample, offsetMinutes: Int) {
        val subscription = subscriptionId
        if (playing && subscription != null) {
            for (measured in Listening.sample(before, after, speed, offsetMinutes)) {
                val key = measured.day to subscription
                pending[key] = (pending[key] ?: 0.0) + measured.seconds
            }
        }
        before = if (playing) after else null
    }

    fun accept(event: Event, at: Long, offsetMinutes: Int, periodic: Boolean = false): List<Change> {
        val changes = mutableListOf<Change>()
        // Commit the last observed position before a pause, seek, speed change or other boundary.
        // Never extend a sample to the time of a command that arrived later.
        if (event !is Event.Position) {
            lastTick?.let { measure(it, lastTickOffset) }
            lastTick = null
        }
        fun report() {
            if (finished && pending.isEmpty()) return
            if (abs(position - lastReportPosition) < 1 && pending.isEmpty()) return
            lastReportAt = at
            lastReportPosition = position
            val amounts = pending.map { (key, seconds) -> ListeningAmount(key.first, key.second, seconds) }
            changes += if (finished) Change.RecordListening(amounts) else Change.ReportPosition(
                playlistId, episodeId, maxOf(0.0, position), at, amounts.takeIf { it.isNotEmpty() }
            )
            pending.clear()
        }
        fun finish() {
            if (finished) return
            report()
            finished = true
            changes += Change.MarkPlayed(episodeId, PlayedSource.Playback(playlistId))
        }
        when (event) {
            Event.Play -> { playing = true; before = Listening.Sample(at.toDouble(), position) }
            Event.Pause -> { playing = false; before = null; report() }
            Event.Discontinuity -> before = null
            Event.Failure -> { playing = false; before = null; report() }
            is Event.Position -> {
                val after = Listening.Sample(at.toDouble(), event.seconds)
                val previous = lastTick ?: before
                val elapsed = previous?.let { (after.at - it.at) / 1000 } ?: 0.0
                val progress = previous?.let { (after.position - it.position) / speed } ?: 0.0
                val steady = elapsed > 0 && progress > 0 && abs(progress - elapsed) < 0.25
                if (!steady) lastTick?.let { measure(it, lastTickOffset) }
                lastTick = null
                position = event.seconds
                duration = event.duration ?: duration
                val reached = !finished && PlayedRules.isFinished(position, duration, threshold)
                // Media3's clock alternately lags and catches up. Capping each 500 ms UI tick
                // independently loses the catch-up. Sample steady playback over up to five
                // seconds, keeping the usual per-sample cap and jump rejection intact.
                if (periodic && playing && steady && !reached && at - lastReportAt < reportEveryMillis &&
                    before?.let { after.at - it.at < 5_000 && abs((position - it.position) / speed - (after.at - it.at) / 1000) < 0.5 } == true) {
                    lastTick = after
                    lastTickOffset = offsetMinutes
                } else measure(after, offsetMinutes)
                if (reached) finish()
                if (playing && at - lastReportAt >= reportEveryMillis) report()
            }
            is Event.Seek -> {
                report()
                before = null
                position = maxOf(0.0, minOf(event.seconds, duration ?: event.seconds))
                report()
            }
            is Event.Metadata -> {
                if (subscriptionId != event.subscriptionId) before = null
                subscriptionId = event.subscriptionId
                threshold = event.threshold
            }
            is Event.RemotePosition -> {
                before = null
                position = event.seconds
                lastReportPosition = event.seconds
                lastReportAt = event.listenedAt
            }
            is Event.Speed -> { report(); before = null; speed = event.value }
            Event.ExternalPlayed -> { finished = true; report() }
            // Marked Played and then Unplayed again mid-Episode: listen for the finish again. Past the
            // threshold the next sample would undo that choice, so leave it alone until another load.
            Event.ExternalUnplayed -> if (!PlayedRules.isFinished(position, duration, threshold)) finished = false
            Event.Ended -> { report(); finish(); playing = false; before = null }
            Event.Flush -> report()
        }
        return changes
    }
}
