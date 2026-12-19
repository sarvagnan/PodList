package app.podlist

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.withTimeoutOrNull

/** One failure sequence per server session. Keep successful polling deterministic.
 * Positive jitter spreads reconnect attempts without retrying before one minute. */
internal class SyncBackoff {
    private var delayMillis = 0L
    fun reset() { delayMillis = 0L }

    fun failed(): Long {
        delayMillis = (delayMillis * 2).coerceIn(60_000L, 900_000L)
        val spread = delayMillis / 5
        val upper = minOf(delayMillis + spread, 900_000L)
        return kotlin.random.Random.nextLong(upper - spread, upper + 1)
    }
}

/** The worker stays single-flight. Recovery and manual retry interrupt a failure delay. */
internal class SyncTriggers(private val batchMillis: Long = 2_000L) {
    private val changes = Channel<Unit>(Channel.CONFLATED)
    private val retries = Channel<Unit>(Channel.CONFLATED)

    fun request() { changes.trySend(Unit) }
    fun retry() { retries.trySend(Unit) }

    suspend fun awaitNext(pollMillis: Long, backingOff: Boolean = false) {
        if (backingOff) {
            // Pending changes are persisted. Playback ticks must not defeat the delay.
            withTimeoutOrNull(pollMillis) { retries.receive() }
            changes.tryReceive()
            return
        }
        val manual = withTimeoutOrNull(pollMillis) {
            select<Boolean> {
                retries.onReceive { true }
                changes.onReceive { false }
            }
        }
        if (manual == false) withTimeoutOrNull(batchMillis) { retries.receive() }
        // A change already queued will be included in the upcoming pass. Do not
        // drain retries here. A retry that arrives during a pass must survive it.
        changes.tryReceive()
    }
}
