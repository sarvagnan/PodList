@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.audio.AudioProcessor
import app.podlist.domain.EnhanceSpeech
import app.podlist.domain.TrimSilence
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.sin
import kotlin.math.sqrt
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RuntimeEnvironment

/** The shared renderer and Sonic, each driven by Media3's own sink over the same synthetic audio. */
@RunWith(NativeAudioRunner::class)
class SharedRendererTest {
    /** Media3 scales the time heard by all Sonic has read and written, which moves back a little
     * when Sonic reads ahead. ExoPlayer holds its clock until that has passed. */
    private val sonicStep = .04
    private val rate = 48_000
    private val context get() = RuntimeEnvironment.getApplication()

    /** Tone bursts with room tone between them, so an onset in the output names its source time. */
    private val onsets = List(8) { 0.5 + it * 1.5 }
    private val speech = pcm(12.5) { t ->
        val burst = onsets.indexOfLast { t >= it && t < it + .4 }
        if (burst < 0) 20 * sin(t * 460) else 9000 * sin(2 * Math.PI * (300 + 70 * burst) * t)
    }

    private fun pcm(seconds: Double, channels: Int = 2, value: (Double) -> Double) =
        ShortArray((seconds * rate).toInt() * channels) { value((it / channels).toDouble() / rate).toInt().toShort() }

    private fun processor(trim: TrimSilence = TrimSilence.Off) =
        PodcastProcessor().apply { options = options.copy(trimSilence = trim) }

    private fun play(shared: Boolean, speed: Float = 1f, trim: TrimSilence = TrimSilence.Off, pcm: ShortArray = speech,
        channels: Int = 2, block: Int = 1024) =
        SinkPlayout(context, pcm, shared, processor(trim), channels).apply { speed(speed); play(block = block) }

    /** Frames where a burst starts in stereo output: loud after 50 ms of quiet. */
    private fun starts(samples: ShortArray): List<Int> {
        val found = mutableListOf<Int>()
        var quiet = rate
        for (i in 0 until samples.size / 2) {
            if (abs(samples[i * 2].toInt()) < 1000) quiet++ else {
                if (quiet > rate / 20) found += i
                quiet = 0
            }
        }
        return found
    }

    /** Frames where a burst ends in stereo output: the last loud one before 50 ms of quiet. */
    private fun ends(samples: ShortArray): List<Int> {
        val found = mutableListOf<Int>()
        var last = -1
        for (i in 0 until samples.size / 2) {
            if (abs(samples[i * 2].toInt()) >= 1000) last = i
            else if (last >= 0 && i - last > rate / 20) { found += last; last = -1 }
        }
        return found
    }

    /** How far the reported time is ahead (+) or behind (-) where each burst starts and ends. */
    private fun errors(playout: SinkPlayout, at: (Int) -> Double = playout::reported): List<Double> {
        val samples = playout.output.samples
        val (starts, ends) = starts(samples) to ends(samples)
        assertEquals(onsets.size, starts.size)
        assertEquals(onsets.size, ends.size)
        return starts.zip(onsets) { frame, seconds -> at(frame) - seconds } +
            ends.zip(onsets) { frame, seconds -> at(frame) - seconds - .4 }
    }

    private fun worst(playout: SinkPlayout, expected: List<Double> = onsets): Double {
        val starts = starts(playout.output.samples)
        assertEquals(expected.size, starts.size)
        return starts.zip(expected).maxOf { (frame, seconds) -> abs(playout.reported(frame) - seconds) }
    }

    @Test fun onlyTheBuildSwitchSelectsTheSharedRenderer() {
        assertEquals(BuildConfig.SHARED_RENDERER, audioChain(PodcastProcessor()) is SharedRendererChain)
        assertTrue(audioChain(PodcastProcessor(), shared = false).audioProcessors.none { it is SharedRenderer })
    }

    @Test fun normalSpeedKeepsEverySample() {
        for (block in listOf(1, 480, 1152, 4096)) {
            val short = speech.copyOf(rate * 2)
            // Media3 fades in the first 20 ms of a new output, so compare with its own path too.
            val output = play(shared = true, pcm = short, block = block).output.samples
            assertArrayEquals(play(shared = false, pcm = short, block = block).output.samples, output)
            assertArrayEquals(short.copyOfRange(rate / 25, short.size), output.copyOfRange(rate / 25, output.size))
        }
        val mono = pcm(1.0, channels = 1) { 8000 * sin(it * 900) }
        assertArrayEquals(play(shared = false, pcm = mono, channels = 1).output.samples,
            play(shared = true, pcm = mono, channels = 1).output.samples)
    }

    @Test fun reportedTimeMatchesWhatIsHeardAndSpeedIsAppliedOnce() {
        for (speed in listOf(0.5f, 0.8f, 1f, 1.5f, 2f, 2.5f, 3f)) for (shared in listOf(false, true)) {
            val playout = play(shared, speed)
            assertEquals(speed != 1f && !shared, playout.sonic)
            assertEquals(shared, playout.renderer)
            assertEquals(speed, playout.speed)
            val frames = playout.output.written
            assertEquals("Length at ${speed}x", speech.size / 2 / speed.toDouble(), frames.toDouble(), 2.0)
            assertEquals(12.5, playout.reports.last().seconds, .001)
            val worst = worst(playout)
            println("HEARD shared=$shared speed=$speed worst=${"%.1f".format(worst * 1000)} ms")
            assertTrue("$shared ${speed}x: $worst", worst < .03)
            if (shared) playout.reports.zipWithNext { a, b -> assertTrue(b.seconds >= a.seconds) }
            // The tone keeps its pitch: 300 Hz for the first burst.
            val from = starts(playout.output.samples).first() + (rate * .1 / speed).toInt()
            val count = (rate * .2 / speed).toInt()
            val rises = (from until from + count).count { playout.output.samples2(it - 1) < 0 && playout.output.samples2(it) >= 0 }
            assertEquals("Pitch at ${speed}x", 300.0, rises * rate.toDouble() / count, 60.0)
        }
    }
    private var cached: Pair<SinkPlayout.Output, ShortArray>? = null
    private fun SinkPlayout.Output.samples2(frame: Int): Short {
        if (cached?.first !== this) cached = this to samples
        return cached!!.second[frame * 2]
    }

    @Test fun pausesAreRemovedOnceAndCountedLikeTheNativeTrimmer() {
        for (trim in TrimSilence.entries) for (speed in listOf(1f, 1.5f, 2.5f)) {
            val native = play(shared = false, speed, trim)
            val shared = play(shared = true, speed, trim)
            assertEquals("$trim", native.processor.skipped, shared.processor.skipped)
            assertEquals(native.processor.trimmedSeconds, shared.processor.trimmedSeconds, 1e-6)
            assertEquals(trim == TrimSilence.Off, shared.processor.skipped == 0L)
            val kept = (speech.size / 2 - shared.processor.skipped) / speed.toDouble()
            assertEquals("$trim ${speed}x", kept, shared.output.written.toDouble(), 2.0)
            assertEquals(12.5, shared.reports.last().seconds, .001)
            assertEquals("$trim ${speed}x", kept, native.output.written.toDouble(), if (speed == 1f) 0.0 else 2.0)
            println("TRIM $trim speed=$speed skipped=${shared.processor.skipped} native=${"%.0f".format(worst(native) * 1000)} ms " +
                "shared=${"%.0f".format(worst(shared) * 1000)} ms")
            assertTrue(worst(native) < .03)
            assertTrue(worst(shared) < .03)
        }
    }

    @Test fun removedPausesCountWhenTheyAreHeard() {
        val failures = mutableListOf<String>()
        for (trim in TrimSilence.entries) for (speed in listOf(1f, 1.5f, 2f, 2.5f, 3f)) for (shared in listOf(false, true)) {
            val playout = play(shared, speed, trim)
            val errors = errors(playout)
            val backwards = playout.reports.zipWithNext { a, b -> a.seconds - b.seconds }.max()
            val line = "$trim ${speed}x shared=$shared behind=${(errors.min() * 1000).toInt()} ahead=${(errors.max() * 1000).toInt()} back=${(backwards * 1000).toInt()} ms"
            println("PAUSES $line")
            // Without a pause Sonic is up to 11 ms out, and the renderer 18 ms.
            if (errors.any { abs(it) >= (if (shared) .04 else .03) } || backwards >= sonicStep) failures += line
            assertEquals(12.5, playout.reports.last().seconds, .001)
        }
        assertEquals(emptyList<String>(), failures)
    }

    /** One change, or three in quick succession, at every phase of the bursts and pauses. */
    @Test fun aPauseQueuedAtASpeedChangeIsStillCountedOnce() {
        val failures = mutableListOf<String>()
        for (trim in listOf(TrimSilence.Balanced, TrimSilence.Aggressive)) for (speeds in listOf(listOf(3f), listOf(1.5f, 2f, 1.25f)))
            for (shared in listOf(false, true)) {
                var (behind, ahead, back) = listOf(0.0, 0.0, 0.0)
                for (step in 0 until 15) {
                    val at = 4.7 + step / 10.0
                    val playout = SinkPlayout(context, speech, shared, processor(trim))
                    while (playout.reports.lastOrNull()?.let { it.seconds < at } != false) playout.play(until = playout.heard + rate / 100)
                    for (speed in speeds) {
                        playout.speed(speed)
                        playout.play(until = playout.heard + rate / 20)
                    }
                    playout.play()
                    val errors = errors(playout) { frame -> playout.reports.last { it.frame <= frame }.seconds }
                    behind = minOf(behind, errors.min())
                    ahead = maxOf(ahead, errors.max())
                    back = maxOf(back, playout.reports.zipWithNext { a, b -> a.seconds - b.seconds }.max())
                    assertEquals(12.5, playout.reports.last().seconds, .001)
                }
                val line = "$trim $speeds shared=$shared behind=${(behind * 1000).toInt()} ahead=${(ahead * 1000).toInt()} back=${(back * 1000).toInt()} ms"
                println("QUEUED $line")
                if (behind <= -.04 || ahead >= .04 || back >= sonicStep) failures += line
            }
        assertEquals(emptyList<String>(), failures)
    }

    /** What Trim Silence keeps of [pcm], without a sink that reads it late. */
    private fun kept(pcm: ShortArray, trim: TrimSilence): ShortArray {
        val trimmer = PauseTrimmer(rate, 2)
        val input = ByteBuffer.allocate(pcm.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        input.asShortBuffer().put(pcm)
        val output = ByteBuffer.allocate(input.capacity()).order(ByteOrder.LITTLE_ENDIAN)
        trimmer.process(input, output, trim)
        trimmer.drain(output)
        output.flip()
        return ShortArray(output.remaining() / 2).also { output.asShortBuffer().get(it) }
    }

    /** Media3 fades in the first 20 ms of an output. */
    private fun assertSameAfterFade(message: String, expected: ShortArray, actual: ShortArray) {
        assertEquals(message, expected.size, actual.size)
        val fade = rate / 25
        assertArrayEquals(message, expected.copyOfRange(fade, expected.size), actual.copyOfRange(fade, actual.size))
    }

    @Test fun normalSpeedKeepsEveryFrameToTheEnd() {
        // One ends in a pause, one in a burst, and one part way through a detector window.
        for (seconds in listOf(12.5, 11.25, 3.1234)) for (trim in TrimSilence.entries) for (block in listOf(480, 1024, 1152, 4096)) {
            val short = speech.copyOf((seconds * rate).toInt() * 2)
            for (shared in listOf(false, true)) {
                val output = play(shared, trim = trim, pcm = short, block = block).output.samples
                assertSameAfterFade("$seconds $trim $block shared=$shared", kept(short, trim), output)
            }
        }
    }

    @Test fun leavingNormalSpeedKeepsEveryFrame() {
        for (trim in TrimSilence.entries) for (at in listOf(1.2, 2.2, 5.3)) {
            val playout = SinkPlayout(context, speech, false, processor(trim))
            playout.play(until = (at * rate).toInt())
            val offered = playout.offered
            playout.speed(2f)
            playout.play()
            val before = kept(speech.copyOf(offered * 2), trim)
            assertSameAfterFade("$trim $at", before, playout.output.samples.copyOf(before.size))
            assertEquals(12.5, playout.reports.last().seconds, .001)
        }
    }

    @Test fun seeksDiscardHeldAudioAndContinueFromTheTarget() {
        for (trim in listOf(TrimSilence.Off, TrimSilence.Balanced)) for (speed in listOf(1f, 2f)) for (shared in listOf(false, true)) {
            val playout = SinkPlayout(context, speech, shared, processor(trim)).apply { speed(speed) }
            playout.play(until = rate * 2)
            for (target in listOf(6.2, 3.3, 9.0)) {
                playout.seek(target)
                playout.play(until = rate / 100)
                assertEquals(target, playout.reports.first().seconds, .001)
                playout.play()
                assertEquals(12.5, playout.reports.last().seconds, .001)
                val expected = onsets.filter { it >= target - .01 }
                assertTrue("$trim $speed $target", worst(playout, expected) < .03)
                val fresh = SinkPlayout(context, speech, shared, processor(trim)).apply { speed(speed); seek(target); play() }
                assertArrayEquals("Nothing from before the seek", fresh.output.samples, playout.output.samples)
                assertEquals(fresh.processor.skipped, playout.processor.skipped)
            }
        }
    }

    @Test fun seeksDuringASpeedChangeAndAfterTheEndStartClean() {
        val playout = SinkPlayout(context, speech, true, processor(TrimSilence.Balanced))
        playout.play(until = rate * 3)
        playout.speed(2f)
        // The new speed is queued behind a quarter of a second of the old one.
        playout.play(until = rate * 3 + rate / 10)
        playout.seek(6.2)
        playout.play()
        assertTrue(worst(playout, onsets.filter { it > 6.2 }) < .03)
        val events = playout.silencesReported
        playout.seek(1.9)
        playout.play(until = rate / 10)
        assertEquals("No pause has been heard since the seek", events, playout.silencesReported)
        playout.play()
        assertTrue(worst(playout, onsets.filter { it > 1.9 }) < .03)
        assertEquals(12.5, playout.reports.last().seconds, .001)
    }

    @Test fun removedPausesReachTheMediaSession() {
        for (trim in listOf(TrimSilence.Off, TrimSilence.Balanced)) {
            val (native, shared) = listOf(false, true).map { play(it, 1.5f, trim).silencesReported }
            println("SESSION $trim native=$native shared=$shared")
            for (count in listOf(native, shared)) if (trim == TrimSilence.Off) assertEquals(0, count) else assertTrue(count >= onsets.size - 1)
        }
    }

    @Test fun seekingDoesNotReportThePausesBeforeIt() {
        for (shared in listOf(false, true)) {
            val playout = SinkPlayout(context, speech, shared, processor(TrimSilence.Balanced))
            playout.play(until = rate * 3)
            assertTrue(playout.processor.skipped > rate / 2)
            val events = playout.silencesReported
            assertTrue(events > 0)
            // Too close to the end for another pause.
            playout.seek(12.2)
            playout.play()
            assertEquals("shared=$shared", events, playout.silencesReported)
        }
    }

    @Test fun speedChangesKeepEveryBurstAndTheReportedTime() {
        for (trim in listOf(TrimSilence.Off, TrimSilence.Balanced)) for (shared in listOf(false, true)) {
            val playout = SinkPlayout(context, speech, shared, processor(trim))
            val changes = listOf(1f, 2f, 1.5f, 1f, 0.75f, 3f)
            changes.forEachIndexed { i, speed ->
                playout.speed(speed)
                playout.play(until = rate * (i + 1))
            }
            playout.play()
            val starts = starts(playout.output.samples)
            assertEquals("$trim $shared", onsets.size, starts.size)
            assertEquals(12.5, playout.reports.last().seconds, .001)
            assertEquals(3f, playout.speed)
            val errors = starts.zip(onsets) { frame, seconds -> playout.reports.last { it.frame <= frame }.seconds - seconds }
            val backwards = playout.reports.zipWithNext { a, b -> a.seconds - b.seconds }.max()
            println("CHANGES $trim shared=$shared errors=${errors.map { (it * 1000).toInt() }} back=${(backwards * 1000).toInt()} ms")
            // ExoPlayer never reports a step back. A larger one would show as a stalled clock.
            assertTrue("$trim shared=$shared went back $backwards s", backwards < .02)
            assertTrue("$trim shared=$shared $errors", errors.all { abs(it) < .04 })
        }
    }

    @Test fun quickSpeedChangesDoNotMoveTheReportedTime() {
        // Two changes are queued behind the first while its audio still plays.
        for (at in listOf(5.1, 6.0)) for (shared in listOf(false, true)) {
            val playout = SinkPlayout(context, speech, shared, processor(TrimSilence.Balanced))
            while (playout.reports.lastOrNull()?.let { it.seconds < at } != false) playout.play(until = playout.heard + rate / 100)
            assertTrue(playout.processor.skipped > rate)
            for (speed in listOf(1.5f, 2f, 1.25f)) {
                playout.speed(speed)
                playout.play(until = playout.heard + rate / 20)
            }
            playout.play()
            val errors = starts(playout.output.samples).zip(onsets) { frame, seconds -> playout.reported(frame) - seconds }
            val backwards = playout.reports.zipWithNext { a, b -> a.seconds - b.seconds }.max()
            println("QUICK $at shared=$shared errors=${errors.map { (it * 1000).toInt() }} back=${(backwards * 1000).toInt()} ms")
            assertEquals(onsets.size, errors.size)
            assertTrue("$at shared=$shared went back $backwards s", backwards < .02)
            assertTrue("$at shared=$shared $errors", errors.all { abs(it) < .04 })
            assertEquals(12.5, playout.reports.last().seconds, .001)
        }
    }

    @Test fun unsupportedSpeedsUseSonicAndComeBack() {
        val playout = SinkPlayout(context, speech, true, processor(TrimSilence.Balanced))
        for ((i, step) in listOf(2f to true, 4f to false, 0.25f to false, 1.5f to true).withIndex()) {
            val (speed, shared) = step
            playout.speed(speed)
            playout.play(until = rate * (i + 1) / 2)
            assertEquals("${speed}x", shared, playout.renderer)
            assertEquals("${speed}x", !shared, playout.sonic)
            assertEquals(speed, playout.speed)
        }
        playout.play()
        assertEquals(12.5, playout.reports.last().seconds, .001)
        assertEquals(onsets.size, starts(playout.output.samples).size)

        val chain = SharedRendererChain(PodcastProcessor())
        val surround = AudioProcessor.AudioFormat(rate, 6, C.ENCODING_PCM_16BIT)
        chain.audioProcessors.forEach { it.configure(surround) }
        chain.applyPlaybackParameters(PlaybackParameters(2f))
        assertEquals(listOf(false, false, false, true), chain.audioProcessors.map { it.isActive })
    }

    @Test fun resumeMarkersMatchTheNativeTrimmer() {
        for (trim in TrimSilence.entries) {
            val (native, shared) = listOf(false, true).map {
                val processor = processor(trim).apply { detectBoundaries = true }
                SinkPlayout(context, speech, it, processor).apply { speed(1.5f); play() }
            }
            assertTrue(native.processor.boundaries.isNotEmpty())
            assertEquals(native.processor.boundaries, shared.processor.boundaries)
            assertEquals(native.processor.skipped, shared.processor.skipped)
        }
    }

    @Test fun effectsRunOnceAndFollowADownloadsGainInSourceTime() {
        fun level(samples: ShortArray, from: Int) =
            sqrt((from until from + rate / 10).sumOf { samples[it * 2].toDouble() * samples[it * 2] } / (rate / 10))
        // Sonic itself changes the level of a pure tone, so its 1x output is the reference.
        val runs = listOf(false to 1f, true to 1f, true to 2f).map { (shared, speed) ->
            val processor = PodcastProcessor().apply {
                options = options.copy(trimSilence = TrimSilence.Balanced, normalizeVolume = true, enhanceSpeech = EnhanceSpeech.Light)
                // Half the level from six seconds on.
                gain = DownloadGain(FloatArray(126) { if (it < 60) 1f else .5f })
            }
            val playout = SinkPlayout(context, speech, shared, processor).apply { speed(speed); play() }
            starts(playout.output.samples).map { level(playout.output.samples, it + rate / 50) }
        }
        println("EFFECTS $runs")
        for (shared in runs.drop(1)) for ((expected, actual) in runs[0].zip(shared)) assertEquals(1.0, actual / expected, .02)
        assertEquals(.5, runs[0].last() / runs[0].first(), .05)
    }

    @Test fun heapAndMisalignedInputIsCopied() {
        val renderer = SharedRenderer(PodcastProcessor())
        renderer.configure(AudioProcessor.AudioFormat(rate, 2, C.ENCODING_PCM_16BIT))
        assertTrue(renderer.choose(PlaybackParameters.DEFAULT))
        try {
            for (input in listOf(ByteBuffer.allocate(4000), (ByteBuffer.allocateDirect(4001).position(1) as ByteBuffer).slice())) {
                renderer.flush(AudioProcessor.StreamMetadata.DEFAULT)
                input.order(ByteOrder.LITTLE_ENDIAN)
                for (i in 0 until 2000) input.putShort(i * 2, (i * 7).toShort())
                renderer.queueInput(input)
                assertFalse(input.hasRemaining())
                val output = renderer.output
                assertEquals(4000, output.remaining())
                for (i in 0 until 2000) assertEquals((i * 7).toShort(), output.getShort(i * 2))
                renderer.queueEndOfStream()
                assertTrue(renderer.isEnded)
            }
        } finally { renderer.reset() }
        assertFalse(renderer.isActive)
    }
}
