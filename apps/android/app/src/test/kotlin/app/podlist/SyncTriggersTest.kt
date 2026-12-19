package app.podlist

import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertFalse
import org.junit.Test

class SyncTriggersTest {
    @Test fun failuresSpreadOutAndSuccessRestartsTheSequence() {
        val backoff = SyncBackoff()
        for (base in listOf(60, 120, 240, 480, 720, 720)) {
            org.junit.Assert.assertTrue(backoff.failed() in base * 1000L..minOf(base * 1250L, 900_000L))
        }
        backoff.reset()
        org.junit.Assert.assertTrue(backoff.failed() in 60_000L..72_000L)
    }

    @Test fun sustainedFailureLimitsAutomaticPassesDuringFirstHour() {
        val backoff = SyncBackoff()
        var elapsed = 0L
        var passes = 0
        while (elapsed < 3_600_000L) {
            passes++
            elapsed += backoff.failed()
        }
        // Even the lower bound of the jitter window caps load on a failed server.
        org.junit.Assert.assertTrue(passes <= 8)
    }

    @Test fun playbackCannotDefeatOutageDelayButReconnectCan() = runBlocking {
        val triggers = SyncTriggers(batchMillis = 0)
        triggers.request()
        val next = async(start = CoroutineStart.UNDISPATCHED) { triggers.awaitNext(60_000, backingOff = true) }
        repeat(20) { triggers.request() }
        assertFalse(next.isCompleted)
        triggers.retry()
        withTimeout(1_000) { next.await() }
        val idle = async(start = CoroutineStart.UNDISPATCHED) { triggers.awaitNext(60_000) }
        assertFalse(idle.isCompleted)
        idle.cancel()
        withTimeout(1_000) { triggers.awaitNext(1, backingOff = true) }
    }

    @Test fun retryInterruptsBatchAndCoalescesRoutineChanges() = runBlocking {
        val signals = SyncTriggers(batchMillis = 60_000)
        signals.request()
        val next = async(start = CoroutineStart.UNDISPATCHED) { signals.awaitNext(60_000) }
        assertFalse(next.isCompleted)
        repeat(10) { signals.request() }
        signals.retry()
        withTimeout(1_000) { next.await() }
        val idle = async(start = CoroutineStart.UNDISPATCHED) { signals.awaitNext(60_000) }
        assertFalse(idle.isCompleted)
        idle.cancel()
    }

    @Test fun routineRequestCannotMaskAnAlreadyPendingRetry() = runBlocking {
        val signals = SyncTriggers(batchMillis = 60_000)
        signals.retry()
        signals.request()
        withTimeout(1_000) { signals.awaitNext(60_000) }
        // Neither the periodic timeout nor a new batch requires a manual retry.
        withTimeout(1_000) { signals.awaitNext(1) }
    }
}
