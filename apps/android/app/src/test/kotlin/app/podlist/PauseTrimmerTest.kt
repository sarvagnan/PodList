package app.podlist

import app.podlist.domain.TrimSilence
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.sin
import org.junit.Assert.*
import org.junit.Test

class PauseTrimmerTest {
    private val rate = 48000

    @Test fun recordedSpeechKeepsEveryWindowAboveTheDetectorsPeakCeiling() {
        // Independently compare the audible blocks, even where the decoder
        // packet size is not an integer multiple of the 10 ms detector window.
        fun audibleWindows(bytes: ByteArray): ByteArray {
            val window = rate / 100 * 4
            val samples = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
            val result = ByteBuffer.allocate(bytes.size)
            for (i in bytes.indices step window) {
                if ((i until i+window step 2).any { abs(samples.getShort(it).toInt()) >= 508 }) {
                    result.put(bytes, i, window)
                }
            }
            return result.array().copyOf(result.position())
        }
        for (file in recordingFixtures()) {
            val source = file.parentFile!!.resolve("originals").resolve(file.name).recordingPcm()
            val expected = audibleWindows(source)
            assertTrue(expected.isNotEmpty())
            var previous = source.size
            for (level in TrimSilence.entries) {
                val result = render(source, level, 4100)
                assertTrue(result.size <= previous)
                assertArrayEquals(expected, audibleWindows(result))
                previous = result.size
                println("${file.name} $level skipped ${(source.size - result.size) / (4 * rate / 1000)} ms")
            }
        }
    }

    @Test fun quietConsonantsAndResumeMarkersSurviveTrimmingInSourceTime() {
        // Low-level breath and sibilant bursts bracket two seconds of room tone.
        // Different frequencies on the two sides catch repeated or reversed edges.
        val edge = rate / 10
        val gap = rate * 2
        val pcm = ShortArray(edge * 2 + gap) { i ->
            val (amplitude, hz) = when {
                i < edge -> 220 to 800
                i < edge + gap -> 24 to 73
                else -> 290 to 6700
            }
            (amplitude * sin(2 * Math.PI * hz * i / rate)).toInt().toShort()
        }
        val source = ByteBuffer.allocate(pcm.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        source.asShortBuffer().put(pcm)
        for (level in TrimSilence.entries) {
            val trim = PauseTrimmer(rate, 1, offset = 30.0)
            val output = ByteBuffer.allocate(source.capacity()).order(ByteOrder.LITTLE_ENDIAN)
            source.rewind()
            while (source.hasRemaining()) {
                val chunk = source.slice()
                chunk.limit(minOf(514, source.remaining()))
                trim.process(chunk, output, level, detect = true)
                source.position(source.position() + chunk.position())
            }
            trim.drain(output)
            val actual = ShortArray(output.position() / 2)
            output.flip()
            output.asShortBuffer().get(actual)
            assertEquals(listOf(0, 48, 82, 118)[level.ordinal] * rate / 100L, trim.skipped)
            assertEquals(pcm.size.toLong(), actual.size + trim.skipped)
            val ending = actual.copyOfRange(actual.size - edge, actual.size)
            assertArrayEquals(pcm.copyOf(edge), actual.copyOf(edge))
            assertArrayEquals(pcm.copyOfRange(pcm.size - edge, pcm.size), ending)
            // Any splice must stay within the original room-tone range.
            for (i in edge until actual.size - edge) assertTrue(abs(actual[i].toInt()) <= 24)

            val context = ResumeContext()
            context.pause(0, 34.0)
            val start = context.consume(15_000, 34.0, 30.0, trim.boundaries)!!
            assertEquals(32.02, start, 1.0 / rate)
            // Replaying from the source must recover the high frequency marker after 80 ms.
            val frame = Math.round((start - 30.0 + .08) * rate).toInt()
            assertArrayEquals(pcm.copyOfRange(frame, frame + edge), ending)
        }
    }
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

    @Test fun reEnablingAfterAPartialWindowPreservesAudioAndSourceTime() {
        val input = fixture(rate / 5)
        val output = ByteBuffer.allocate(input.size)
        val trim = PauseTrimmer(rate, 2)
        val packet = 1024 * 4
        val pause = rate / 2 * 4
        trim.process(ByteBuffer.wrap(input, 0, packet), output, TrimSilence.Gentle)
        trim.process(ByteBuffer.wrap(input, packet, pause - packet), output, TrimSilence.Off)
        trim.process(ByteBuffer.wrap(input, pause, input.size - pause), output, TrimSilence.Gentle, detect = true)
        trim.drain(output)

        assertArrayEquals(input, output.array())
        assertEquals(.7 - .08, trim.boundaries.single(), 1.0 / rate)
    }
}
