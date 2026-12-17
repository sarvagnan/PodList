package app.podlist

import app.podlist.domain.TrimSilence
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class PauseTrimmerTest {
    private val rate = 48000
    private fun fixture(gap: Int, noise: Int = 0): ByteArray {
        // Speech in the right channel alone, followed by a quiet syllable.
        val result = ByteBuffer.allocate(4 * (rate + gap)).order(ByteOrder.LITTLE_ENDIAN)
        repeat(rate + gap) { i ->
            val quiet = i in rate/2 until rate/2+gap
            val value = if (quiet) noise else if (i < rate/2) 2000 else 320
            result.putShort(0)
            result.putShort((if (i % 2 == 0) value else -value).toShort())
        }
        return result.array()
    }
    private fun render(source: ByteArray, strength: TrimSilence, chunk: Int): ByteArray {
        val trim = PauseTrimmer(rate, 2)
        val output = ByteBuffer.allocate(source.size)
        var at = 0
        while (at < source.size) {
            val n = minOf(chunk, source.size - at)
            trim.process(ByteBuffer.wrap(source, at, n), output, strength)
            at += n
        }
        trim.drain(output)
        assertEquals(source.size.toLong(), output.position() + 4 * trim.skipped)
        return output.array().copyOf(output.position())
    }

    @Test fun preservesBriefPausesAndNeverDropsSpeech() {
        val short = fixture(rate/7)
        val speech = fixture(0)
        for (level in TrimSilence.entries) {
            assertArrayEquals(short, render(short, level, 504))
            assertArrayEquals(speech, render(speech, level, 8192))
        }
    }

    @Test fun keepsBothEdgesAcrossDecoderBoundariesAndCountsOnlyRemovedFrames() {
        for (noise in listOf(0, 90)) {
            val source = fixture(rate*2, noise)
            var size = source.size
            for (level in TrimSilence.entries) {
                val out = render(source, level, 392)
                assertArrayEquals(out, render(source, level, 16384))
                if (level == TrimSilence.Off) assertArrayEquals(source, out)
                else assertTrue(out.size < size)
                size = out.size
                val protected = 4*(rate/2 + rate/20)
                assertArrayEquals(source.copyOf(protected), out.copyOf(protected))
                assertArrayEquals(source.copyOfRange(source.size-protected, source.size), out.copyOfRange(out.size-protected, out.size))
            }
        }
    }

    @Test fun disablingDrainsPartialFramesAndTheProtectedTail() {
        val input = fixture(rate)
        val output = ByteBuffer.allocate(input.size)
        val trim = PauseTrimmer(rate, 2)
        trim.process(ByteBuffer.wrap(input, 0, 100004), output, TrimSilence.Gentle)
        trim.process(ByteBuffer.wrap(input, 100004, input.size-100004), output, TrimSilence.Off)
        assertArrayEquals(input, output.array())
    }
}
