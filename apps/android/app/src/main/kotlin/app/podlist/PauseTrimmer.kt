package app.podlist

import app.podlist.domain.TrimSilence
import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.sqrt

/** Ten millisecond windows, with a six-window safety margin before returning speech.
 * Inspect both channels before any boost, speech filtering or downmix. */
internal class PauseTrimmer(val rate: Int, val channels: Int, private val offset: Double = 0.0,
    /** Called with the frames kept so far and the frames removed so far, whenever some are removed. */
    private val removed: ((kept: Long, skipped: Long) -> Unit)? = null) {
    private val frames = rate / 100
    private val block = frames * channels * 2
    private val tail = 6
    private val ring = ByteArray((tail + 1) * block)
    private var head = 0
    private var pending = 0
    private val detector = doubleArrayOf(32.0, 0.0)
    private var consumed = 0L
    private var kept = 0L
    @Volatile var boundaries: List<Double> = emptyList()
        private set
    var skipped = 0L
        private set
    val capacity get() = ring.size
    val hasPendingAudio get() = pending > 0

    private fun emit(out: ByteBuffer, size: Int) {
        val part = minOf(size, ring.size - head)
        out.put(ring, head, part)
        if (part < size) out.put(ring, 0, size - part)
        kept += size / (2 * channels)
        advance(size)
    }

    private fun advance(size: Int) {
        head = (head + size) % ring.size
        pending -= size
    }

    fun drain(out: ByteBuffer) {
        // Only complete windows have advanced source time. The next window must
        // start aligned so its samples stay contiguous even after wrapping.
        consumed += (pending % block) / (2 * channels)
        emit(out, pending)
        head = 0
        detector[1] = 0.0
    }

    fun process(input: ByteBuffer, output: ByteBuffer, strength: TrimSilence, detect: Boolean = false) {
        if (!PcmEffects.available || (strength == TrimSilence.Off && !detect)) {
            consumed += input.remaining() / (2 * channels)
            drain(output)
            kept += input.remaining() / (2 * channels)
            output.put(input)
            return
        }
        while (input.hasRemaining()) {
            val next = (head + pending) % ring.size
            val copy = minOf(input.remaining(), block - pending % block)
            input.get(ring, next, copy)
            pending += copy
            if (pending % block != 0) break
            consumed += frames
            val start = (head + pending - block) % ring.size
            var peak = 0
            var energy = 0.0
            for (i in start until start + block step 2) {
                val v = (ring[i].toInt() and 255) or (ring[i+1].toInt() shl 8)
                peak = maxOf(peak, abs(v))
                energy += (v * v).toDouble()
            }
            val rms = sqrt(energy / (frames * channels))
            val flags = PcmEffects.window(detector, rms, peak.toDouble(), strength.ordinal)
            if (flags and 1 == 0) {
                if (detect && flags and 4 != 0) {
                    val startAt = offset + (consumed - frames).toDouble() / rate - .08
                    boundaries = boundaries.takeLast(63) + startAt
                }
                drain(output)
                continue
            }
            if (strength == TrimSilence.Off) {
                emit(output, pending)
                continue
            }
            if (pending <= tail * block) continue
            if (flags and 2 != 0) {
                advance(block)
                skipped += frames
                removed?.invoke(kept, skipped)
            } else emit(output, block)
        }
    }
}
