@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.audio.AudioProcessingPipeline
import androidx.media3.common.audio.AudioProcessor
import app.podlist.domain.TrimSilence
import com.google.common.collect.ImmutableList
import java.io.File
import java.lang.management.ManagementFactory
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Assume.assumeNotNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RuntimeEnvironment

/** Renders private local speech through both chains for scripts/audio/android_renderer.py, which starts it.
 * Reads 48 kHz stereo PCM16 from PODLIST_RENDER_FIXTURES and writes to PODLIST_RENDER_OUTPUT. */
@RunWith(NativeAudioRunner::class)
class SharedRendererRecordingTest {
    private val rate = 48_000
    private val output get() = File(System.getenv("PODLIST_RENDER_OUTPUT")!!)

    private fun recordings(): Map<String, ShortArray> {
        val path = System.getenv("PODLIST_RENDER_FIXTURES")
        assumeNotNull(path, System.getenv("PODLIST_RENDER_OUTPUT"))
        val files = File(path!!).listFiles { file -> file.name.matches(Regex("recording-\\d+\\.wav")) }.orEmpty().sorted()
        assertTrue(files.isNotEmpty())
        return files.associate { file ->
            val wav = ByteBuffer.wrap(file.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
            assertEquals(listOf(2, rate), listOf(wav.getShort(22).toInt(), wav.getInt(24)))
            wav.position(44)
            file.nameWithoutExtension to ShortArray(wav.remaining() / 2).also { wav.slice().order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(it) }
        }
    }

    private fun save(name: String, playout: SinkPlayout) {
        val samples = playout.output.samples
        val bytes = ByteBuffer.allocate(samples.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        bytes.asShortBuffer().put(samples)
        output.resolve("$name.s16").writeBytes(bytes.array())
        output.resolve("$name.csv").writeText(playout.reports.joinToString("\n") { "${it.frame},${it.seconds}" })
        output.resolve("$name.skipped").writeText("${playout.processor.skipped}")
    }

    @Test fun renderEveryRecording() {
        var removed = 0L
        for ((name, pcm) in recordings()) for (trim in listOf(TrimSilence.Off, TrimSilence.Balanced)) {
            for (speed in listOf(1f, 1.5f, 2f, 2.5f)) {
                val (sonic, shared) = listOf(false, true).map { shared ->
                    val processor = PodcastProcessor().apply { options = options.copy(trimSilence = trim) }
                    SinkPlayout(RuntimeEnvironment.getApplication(), pcm, shared, processor).apply {
                        speed(speed)
                        play()
                        save("$name-$speed-$trim-${if (shared) "shared" else "sonic"}", this)
                    }
                }
                assertEquals(sonic.processor.skipped, shared.processor.skipped)
                if (trim == TrimSilence.Off) assertEquals(0L, shared.processor.skipped)
                removed += shared.processor.skipped
                assertEquals(pcm.size / 2.0 / rate, shared.reports.last().seconds, .001)
            }
        }
        assertTrue(removed > 0)
    }

    @Test fun changeSpeedDuringSpeech() {
        for ((name, pcm) in recordings()) for (shared in listOf(false, true)) {
            val processor = PodcastProcessor().apply { options = options.copy(trimSilence = TrimSilence.Balanced) }
            val playout = SinkPlayout(RuntimeEnvironment.getApplication(), pcm, shared, processor)
            for ((i, speed) in listOf(1f, 1.5f, 2.5f, 2f, 1f, 1.5f).withIndex()) {
                playout.speed(speed)
                playout.play(until = rate * (i + 1) * 3 / 2)
            }
            playout.play()
            save("$name-changes-${if (shared) "shared" else "sonic"}", playout)
        }
    }

    @Test fun processorTime() {
        val threads = ManagementFactory.getThreadMXBean()
        val pcm = recordings().values.first()
        val input = ByteBuffer.allocateDirect(pcm.size * 2).order(ByteOrder.LITTLE_ENDIAN)
        input.asShortBuffer().put(pcm)
        val rows = mutableListOf<String>()
        for (speed in listOf(1f, 1.5f, 2f, 2.5f)) for (shared in listOf(false, true)) {
            val processor = PodcastProcessor().apply { options = options.copy(trimSilence = TrimSilence.Balanced) }
            val chain = audioChain(processor, shared)
            val pipeline = AudioProcessingPipeline(ImmutableList.copyOf(chain.audioProcessors))
            val best = (0 until 8).minOf {
                pipeline.configure(AudioProcessor.AudioFormat(rate, 2, C.ENCODING_PCM_16BIT))
                chain.applyPlaybackParameters(PlaybackParameters(speed))
                pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
                val start = threads.currentThreadCpuTime
                fun consume() { while (true) pipeline.output.let { if (!it.hasRemaining()) return; it.position(it.limit()) } }
                for (at in 0 until input.capacity() step 4608) {
                    val part = input.duplicate().order(ByteOrder.LITTLE_ENDIAN)
                    part.limit(minOf(at + 4608, input.capacity())).position(at)
                    while (part.hasRemaining()) { pipeline.queueInput(part); consume() }
                }
                pipeline.queueEndOfStream()
                while (!pipeline.isEnded) consume()
                threads.currentThreadCpuTime - start
            }
            pipeline.reset()
            rows += "$speed,${if (shared) "shared" else "sonic"},${best / 1e6 / (pcm.size / 2.0 / rate)}"
        }
        output.resolve("cpu.csv").writeText(rows.joinToString("\n"))
    }
}
