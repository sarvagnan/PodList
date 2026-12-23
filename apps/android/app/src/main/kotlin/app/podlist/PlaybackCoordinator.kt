package app.podlist

import app.podlist.domain.*
import java.util.TimeZone
import kotlinx.coroutines.Deferred
import uniffi.podlist_core_ffi.CoreLoadRequest
import uniffi.podlist_core_ffi.CorePlaybackContractInterface
import uniffi.podlist_core_ffi.CorePlaybackEffect
import uniffi.podlist_core_ffi.CorePlaybackInput
import uniffi.podlist_core_ffi.CorePlaybackStatus
import uniffi.podlist_core_ffi.CorePrefetchDecision
import uniffi.podlist_core_ffi.CorePrefetchInput
import uniffi.podlist_core_ffi.CoreSleepRequest
import uniffi.podlist_core_ffi.CoreSleepStatus
import uniffi.podlist_core_ffi.CoreTransportEvent
import uniffi.podlist_core_ffi.CoreTransportTime

/** What a player said, in the order it happened. [command] is the newest one it had taken by then. */
internal class Heard(val command: ULong, val at: Long, val events: List<CoreTransportEvent>)

/** Carries out numbered commands. It says what happens on its own through [Heard]. */
internal interface PlaybackTransport {
    fun load(command: ULong, position: Double, speed: Double, play: Boolean)
    fun play(command: ULong)
    fun pause(command: ULong)
    fun seek(command: ULong, position: Double)
    fun setSpeed(command: ULong, speed: Double)
    fun stop(command: ULong)
    /** The audio is over and nothing follows by itself. */
    fun halt()
    /** What it would say right now, or null while no audio is open. */
    fun sample(): Heard?
}

internal data class LoadedEntry(
    val playlistId: String, val episodeId: String,
    /** Null until the catalogue has the Episode. Listening before that belongs to no Subscription. */
    val subscriptionId: String?, val playedThreshold: Double?,
    /** Played came from elsewhere, so nothing may report a Position or Played for it again. */
    val playedElsewhere: Boolean = false,
)

/** Carries inputs to the shared Rust contract and its answers to the player and the database.
 *
 * Call it only from the player's serial queue. Its suspending calls return once the answer is
 * carried out, so nothing else is decided between storing Played and loading what comes next.
 * Which events count, what to report, when an Entry is Played and when to advance are the
 * contract's. Choosing the next Entry is [next]'s, from the stored Playlist.
 *
 * [clock] never goes back, so a corrected system clock can't end a Sleep timer or invent listening. */
internal class PlaybackCoordinator(
    private val contract: CorePlaybackContractInterface,
    private val transport: PlaybackTransport,
    private val clock: () -> Long,
    /** Queues one batch in order. `prompt` is false for the reports of steady playback. */
    private val store: (changes: List<Change>, prompt: Boolean) -> Deferred<Unit>?,
    private val wallClock: () -> Long = System::currentTimeMillis,
    /** The Entry is over and its reports are stored. */
    private val next: suspend (play: Boolean) -> Unit,
) {
    var status: CorePlaybackStatus? = null
        private set
    var entry: LoadedEntry? = null
        private set
    private var request: CoreLoadRequest? = null
    private var chapterStarts = emptyList<Double>()
    private var write: Deferred<Unit>? = null
    /** When the contract last heard where the audio is. */
    private var toldAt = Long.MIN_VALUE
    /** Moving on failed, for example on a full disk. The contract won't ask again. */
    private var unfinished: Boolean? = null

    val finished get() = status?.finished == true || entry?.playedElsewhere == true
    val stuck get() = unfinished != null

    /** The caller has flushed, so the replaced Entry has nothing left to report. */
    fun load(entry: LoadedEntry, position: Double, speed: Double, duration: Double?, play: Boolean) {
        val request = CoreLoadRequest(entry.episodeId, entry.playlistId, position, speed, duration, entry.playedThreshold, play)
        deliver(CorePlaybackInput.Load(request), loads = entry)
        this.request = request
        // Dragging an Entry that was only restored to its end must not start the next one.
        if (!play) deliver(CorePlaybackInput.Pause)
    }

    suspend fun send(input: CorePlaybackInput) {
        // Commit what was heard up to now. A command must not stretch or lose it.
        transport.sample()?.let { hear(it) }
        if (deliver(input)) finish()
    }

    suspend fun hear(heard: Heard) {
        for (event in heard.events) {
            // It waited in the queue behind a command that has since told something newer.
            val outdated = heard.at < toldAt && (event is CoreTransportEvent.State || event is CoreTransportEvent.Buffering)
            if (!outdated && tell(heard.command, event, maxOf(heard.at, toldAt), prompt = true)) finish()
        }
    }

    /** Steady playback. Returns whether the contract now knows where the audio is. Never waits for a write.
     *
     * Media3's clock lags and catches up between half-second ticks, and each sample counts at most the
     * time that passed. Long samples keep the catch-up, unless something is due at this Position. */
    fun tick(): Boolean {
        val status = status?.takeUnless { it.ended } ?: return false
        val now = clock()
        val timedOut = (status.sleep as? CoreSleepStatus.Until)?.let { now >= it.at } == true
        val heard = transport.sample()
        val playing = (heard?.events?.singleOrNull() as? CoreTransportEvent.State)?.takeIf { it.playing }
        if (heard == null || playing == null) {
            if (timedOut) deliver(CorePlaybackInput.Tick, now)
            return false
        }
        if (now - toldAt < SampleMillis && !timedOut && !isDue(status, playing)) return false
        tell(heard.command, playing, now, prompt = false)
        return true
    }

    private fun isDue(status: CorePlaybackStatus, state: CoreTransportEvent.State): Boolean {
        val position = (state.position as? CoreTransportTime.Source)?.seconds ?: return true
        return (status.sleep as? CoreSleepStatus.ChapterEnd)?.let { position >= it.position } == true ||
            !finished && PlayedRules.isFinished(position, state.duration ?: status.duration, entry?.playedThreshold)
    }

    suspend fun sleep(timer: CoreSleepRequest?) {
        chapterStarts = (timer as? CoreSleepRequest.ChapterEnd)?.starts.orEmpty()
        send(CorePlaybackInput.SetSleep(timer))
    }

    fun prefetch(bufferedTo: Double, skipOutro: Double, metered: Boolean): CorePrefetchDecision =
        contract.prefetch(clock(), CorePrefetchInput(bufferedTo, skipOutro, metered))

    /** Stores what is heard but not reported, without touching playback. The contract reports before
     * every change of speed, also one to the same speed. */
    suspend fun flush() {
        val speed = status?.speed ?: return
        send(CorePlaybackInput.SetSpeed(speed))
        stored()
    }

    /** Doesn't wait, because the service may be going away. */
    fun stop() {
        transport.sample()?.let { heard -> heard.events.forEach { tell(heard.command, it, heard.at, prompt = false) } }
        deliver(CorePlaybackInput.Stop)
    }

    /** Try again to leave an Entry that ended. */
    suspend fun retryFinish() {
        val play = unfinished ?: return
        next(play)
        unfinished = null
    }

    /** Another Device moved this paused Entry. Adopting that is not a report of our own. */
    fun moved(position: Double) = restart(checkNotNull(entry), position, play = false)

    suspend fun playedElsewhere() {
        entry = entry?.copy(playedElsewhere = true)
        flush()
    }

    /** Marked Unplayed again: listen for the finish again. Past the threshold the next sample would
     * undo that choice, so leave it alone until another load. */
    suspend fun unplayedElsewhere() {
        flush()
        val status = status ?: return
        val entry = entry ?: return
        if (PlayedRules.isFinished(status.position, status.duration, entry.playedThreshold)) return
        val open = entry.copy(playedElsewhere = false)
        if (status.finished) restart(open, status.position, status.playing) else this.entry = open
    }

    suspend fun catalogued(subscriptionId: String?, playedThreshold: Double?) {
        val old = entry ?: return
        val new = old.copy(subscriptionId = subscriptionId, playedThreshold = playedThreshold)
        if (new == old) return
        flush()
        val status = status ?: return
        if (new.playedThreshold == old.playedThreshold || finished || status.ended || status.failure != null) entry = new
        else restart(new, status.position, status.playing)
    }

    /** A new load of the audio that is already open. The transport keeps it, so nothing is heard. */
    private fun restart(entry: LoadedEntry, position: Double, play: Boolean) {
        val sleep = status?.sleep
        load(entry, position, status?.speed ?: 1.0, request?.duration, play)
        // A load forgets a Sleep timer that belongs to the Episode.
        when (sleep) {
            is CoreSleepStatus.ChapterEnd -> deliver(CorePlaybackInput.SetSleep(CoreSleepRequest.ChapterEnd(chapterStarts)))
            CoreSleepStatus.EpisodeEnd -> deliver(CorePlaybackInput.SetSleep(CoreSleepRequest.EpisodeEnd))
            is CoreSleepStatus.Until, null -> Unit
        }
    }

    private fun tell(command: ULong, event: CoreTransportEvent, at: Long, prompt: Boolean): Boolean {
        val stops = event is CoreTransportEvent.Ended || event is CoreTransportEvent.Failed ||
            event is CoreTransportEvent.State && !event.playing && status?.playing == true
        if (event is CoreTransportEvent.State || event is CoreTransportEvent.Buffering) toldAt = at
        return deliver(CorePlaybackInput.Transport(command, event), at, prompt && stops)
    }

    /** Applies one input and carries out its answer in order. Returns whether [finish] must follow. */
    private fun deliver(input: CorePlaybackInput, at: Long = clock(), prompt: Boolean = true, loads: LoadedEntry? = null): Boolean {
        val wasEnded = status?.ended == true
        // Reports in the answer to a load are about the Entry it replaces.
        val reporter = entry
        val answer = contract.apply(at, input)
        status = answer.status
        if (loads != null || answer.status == null) {
            entry = loads
            unfinished = null
        }
        val batch = mutableListOf<Change>()
        var saved = false
        fun save() {
            if (batch.isEmpty()) return
            store(batch.toList(), prompt)?.let { write = it }
            batch.clear()
            saved = true
        }
        var advance = false
        for (effect in answer.effects) {
            report(effect, reporter)?.let { batch += it; continue }
            save()
            when (effect) {
                is CorePlaybackEffect.Load -> transport.load(effect.command, effect.position, effect.speed, effect.play)
                is CorePlaybackEffect.Play -> transport.play(effect.command)
                is CorePlaybackEffect.Pause -> transport.pause(effect.command)
                is CorePlaybackEffect.Seek -> transport.seek(effect.command, effect.position)
                is CorePlaybackEffect.SetSpeed -> transport.setSpeed(effect.command, effect.speed)
                is CorePlaybackEffect.Stop -> transport.stop(effect.command)
                is CorePlaybackEffect.Advance -> advance = true
                // Media3 repeats failed requests itself and never says Interrupted.
                is CorePlaybackEffect.Retry -> Unit
                is CorePlaybackEffect.ReportPosition, is CorePlaybackEffect.RecordListening, is CorePlaybackEffect.MarkPlayed -> Unit
            }
        }
        save()
        // Reports of steady playback may be waiting to sync. This is a moment to do it.
        if (!saved && prompt && input !is CorePlaybackInput.Play && input !is CorePlaybackInput.Load) store(emptyList(), true)?.let { write = it }
        val stays = !advance && !wasEnded && answer.status?.ended == true
        if (stays) transport.halt()
        if (advance || stays) unfinished = advance
        return advance || stays
    }

    /** Null for a command. Empty when there is nothing left to store. */
    private fun report(effect: CorePlaybackEffect, entry: LoadedEntry?): List<Change>? {
        val at = wallClock()
        return when (effect) {
            is CorePlaybackEffect.ReportPosition ->
                if (entry?.playedElsewhere == true) listening(effect.listenedSeconds, entry, at)
                else listOf(Change.ReportPosition(effect.playlistId, effect.episodeId, effect.position, at,
                    amounts(effect.listenedSeconds, entry?.subscriptionId, at).takeIf { it.isNotEmpty() }))
            is CorePlaybackEffect.RecordListening -> listening(effect.listenedSeconds, entry, at)
            is CorePlaybackEffect.MarkPlayed ->
                if (entry?.playedElsewhere == true) emptyList()
                else listOf(Change.MarkPlayed(effect.episodeId, PlayedSource.Playback(effect.playlistId)))
            else -> null
        }
    }

    private fun listening(seconds: Double, entry: LoadedEntry?, at: Long): List<Change> =
        amounts(seconds, entry?.subscriptionId, at).let { if (it.isEmpty()) emptyList() else listOf(Change.RecordListening(it)) }

    private suspend fun stored() {
        val pending = write ?: return
        try { pending.await() } finally { if (write === pending) write = null }
    }

    /** Played moves the Cursor that says what is next, so it is stored first. */
    private suspend fun finish() {
        stored()
        retryFinish()
    }

    private companion object { const val SampleMillis = 5_000L }
}

/** The contract measures how long was listened up to a report. This says on which local days. */
internal fun amounts(seconds: Double, subscriptionId: String?, at: Long, zone: TimeZone = TimeZone.getDefault()): List<ListeningAmount> {
    if (subscriptionId == null) return emptyList()
    val offsetMinutes = -zone.getOffset(at) / 60_000
    val parts = ArrayDeque<ListeningAmount>()
    var left = seconds
    var end = at.toDouble()
    while (left > 0) {
        // One sample covers at most 30 seconds.
        val part = minOf(left, 20.0)
        val start = Listening.Sample(end - part * 1000, 0.0)
        Listening.sample(start, Listening.Sample(end, part), 1.0, offsetMinutes)
            .asReversed().forEach { parts.addFirst(ListeningAmount(it.day, subscriptionId, it.seconds)) }
        end -= part * 1000
        left -= part
    }
    return Listening.coalesce(parts)
}
