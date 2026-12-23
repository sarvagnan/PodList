@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.AudioProcessingPipeline
import androidx.media3.common.audio.SonicAudioProcessor
import app.podlist.domain.TrimSilence
import com.google.common.collect.ImmutableList
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class ProcessorEndTest {
    @Test fun rateChangesDrainTheOldSpeedAndProduceAudioAtTheNewSpeed() {
        val sonic = SonicAudioProcessor()
        val pipeline = AudioProcessingPipeline(ImmutableList.of(PodcastProcessor(), sonic))
        try {
            val format = AudioProcessor.AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT)
            for (speed in listOf(1f, 2f, 1.5f, 0.75f, 1f)) {
                sonic.setSpeed(speed)
                pipeline.configure(format)
                pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
                val pcm = ByteBuffer.allocateDirect(48_000 * 4).order(ByteOrder.nativeOrder())
                pipeline.queueInput(pcm)
                assertFalse(pcm.hasRemaining())
                fun consume(): Int {
                    val out = pipeline.output
                    val frames = out.remaining() / 4
                    out.position(out.limit())
                    return frames
                }
                var frames = consume()
                // DefaultAudioSink drains before applying the next playback parameters.
                pipeline.queueEndOfStream()
                repeat(8) { if (!pipeline.isEnded) frames += consume() }
                assertTrue("Still waiting for audio at ${speed}x", pipeline.isEnded)
                assertEquals("Duration at ${speed}x", 48_000.0 / speed, frames.toDouble(), 1000.0)
            }
        } finally { pipeline.reset() }
    }

    @Test fun pipelinePollingDuringDrainPreservesTheLastDetectorWindow() {
        val processor = PodcastProcessor()
        processor.options = processor.options.copy(trimSilence = TrimSilence.Gentle)
        val pipeline = AudioProcessingPipeline(ImmutableList.of(processor))
        try {
            pipeline.configure(AudioProcessor.AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT))
            pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
            val pcm = ByteBuffer.allocateDirect(123 * 4).order(ByteOrder.nativeOrder())
            pcm.putInt(0, 12345)
            pipeline.queueInput(pcm)
            assertFalse(pipeline.output.hasRemaining())
            pipeline.queueEndOfStream()
            val tail = pipeline.output
            assertEquals(123 * 4, tail.remaining())
            assertEquals(12345, tail.getInt(0))
            tail.position(tail.limit())
            assertFalse("No repeated tail on the next poll", pipeline.output.hasRemaining())
            assertTrue(pipeline.isEnded)
        } finally { pipeline.reset() }
    }

    @Test fun endingLeavesOutputTheSinkHasNotReadAlone() {
        val processor = PodcastProcessor()
        processor.options = processor.options.copy(trimSilence = TrimSilence.Balanced)
        val pipeline = AudioProcessingPipeline(ImmutableList.of(processor))
        try {
            pipeline.configure(AudioProcessor.AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT))
            pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
            val pcm = ByteBuffer.allocateDirect(1200 * 4).order(ByteOrder.nativeOrder())
            // Two loud detector windows, then a pause the trimmer holds.
            for (i in 0 until 1200) pcm.putInt(i * 4, if (i < 960) 0x20002000 + i else i)
            pipeline.queueInput(pcm)
            val waiting = pipeline.output
            assertEquals(960 * 4, waiting.remaining())
            // The sink took part of it before AudioTrack filled up.
            waiting.position(400)
            pipeline.queueEndOfStream()
            assertFalse(pipeline.isEnded)
            assertSame(waiting, pipeline.output)
            assertEquals(960 * 4 - 400, waiting.remaining())
            for (i in 100 until 960) assertEquals(0x20002000 + i, waiting.getInt(i * 4))
            waiting.position(waiting.limit())
            val tail = pipeline.output
            assertEquals(240 * 4, tail.remaining())
            for (i in 0 until 240) assertEquals(960 + i, tail.getInt(i * 4))
            tail.position(tail.limit())
            assertFalse(pipeline.output.hasRemaining())
            assertTrue(pipeline.isEnded)
        } finally { pipeline.reset() }
    }

    private fun processor() = PodcastProcessor().apply {
        configure(AudioProcessor.AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT))
        flush(AudioProcessor.StreamMetadata.DEFAULT)
    }

    @Test fun drainedProcessorEndsWithoutAnotherRead() {
        val processor = processor()
        try {
            val pcm = ByteBuffer.allocateDirect(1152 * 4).order(ByteOrder.nativeOrder())
            processor.queueInput(pcm)
            assertEquals(pcm.capacity(), processor.output.remaining())
            processor.queueEndOfStream()
            assertTrue("No more input or output callbacks are required", processor.isEnded)
        } finally { processor.reset() }
    }

    @Test fun partialDetectorWindowIsReturnedBeforeEnding() {
        val processor = processor()
        try {
            processor.options = processor.options.copy(trimSilence = TrimSilence.Gentle)
            val pcm = ByteBuffer.allocateDirect(123 * 4).order(ByteOrder.nativeOrder())
            pcm.putInt(0, 12345)
            processor.queueInput(pcm)
            assertFalse(processor.output.hasRemaining())
            processor.queueEndOfStream()
            assertFalse(processor.isEnded)
            processor.queueInput(AudioProcessor.EMPTY_BUFFER)
            val tail = processor.output
            assertEquals(pcm.capacity(), tail.remaining())
            assertEquals(12345, tail.getInt(0))
            assertTrue(processor.isEnded)
        } finally { processor.reset() }
    }
}
