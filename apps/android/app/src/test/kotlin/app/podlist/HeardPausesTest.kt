@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessingPipeline
import androidx.media3.common.audio.AudioProcessor
import app.podlist.domain.TrimSilence
import com.google.common.collect.ImmutableList
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class HeardPausesTest {
    private fun HeardPauses.start(at: Long) { bufferUs = at; start() }

    @Test fun aPauseIsAddedOnceItsPlaceIsHeard() {
        val pauses = HeardPauses()
        pauses.start(1_000)
        pauses.remove(500, 10)
        pauses.remove(500, 20)
        pauses.remove(800, 50)
        assertEquals(listOf(1_000L, 1_499L, 1_520L, 1_819L, 1_850L), listOf(1_000L, 1_499L, 1_500L, 1_799L, 1_800L).map(pauses::sourceUs))
        assertEquals(50, pauses.heardUs)
        // The sink's estimate can move back a little after that.
        assertEquals(1_840, pauses.sourceUs(1_790))
        // More of the pause being heard goes.
        pauses.remove(800, 90)
        assertEquals(1_890, pauses.sourceUs(1_800))
    }

    @Test fun severalSpeedsCanBeQueued() {
        val pauses = HeardPauses()
        pauses.start(0)
        pauses.remove(100, 300)
        // 200 kept and 300 removed, so the next stretch starts at 500.
        pauses.start(500)
        pauses.remove(50, 40)
        pauses.start(640)
        pauses.start(640)
        pauses.remove(10, 5)
        assertEquals(listOf(99L, 400L, 499L, 500L, 549L, 590L, 639L, 640L, 649L, 655L),
            listOf(99L, 100L, 199L, 500L, 549L, 550L, 599L, 640L, 649L, 650L).map(pauses::sourceUs))
        assertEquals(345, pauses.heardUs)
    }

    @Test fun aSkippedReadStillCountsEveryPause() {
        val pauses = HeardPauses()
        pauses.start(0)
        pauses.remove(100, 300)
        pauses.start(500)
        pauses.remove(50, 40)
        assertEquals(640, pauses.sourceUs(600))
        assertEquals(340, pauses.heardUs)
    }

    @Test fun aSeekForgetsThePausesBeforeIt() {
        val pauses = HeardPauses()
        pauses.start(5_000)
        pauses.remove(100, 300)
        pauses.sourceUs(5_100)
        pauses.clear()
        assertEquals(0, pauses.heardUs)
        pauses.start(2_000)
        assertEquals(5_100, pauses.sourceUs(5_100))
        // A stretch that starts earlier without a seek takes over at once.
        pauses.remove(100, 300)
        assertEquals(5_400, pauses.sourceUs(5_100))
        pauses.start(1_000)
        assertEquals(1_200, pauses.sourceUs(1_200))
    }

    @Test fun aFormatThatIsNotTrimmedDropsTheCount() {
        if (!PcmEffects.available) fail("The host audio library is missing")
        val processor = PodcastProcessor()
        processor.options = processor.options.copy(trimSilence = TrimSilence.Balanced)
        val pipeline = AudioProcessingPipeline(ImmutableList.of(processor))
        try {
            processor.pauses.bufferUs = 7_000_000
            pipeline.configure(AudioProcessor.AudioFormat(48_000, 2, C.ENCODING_PCM_16BIT))
            pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
            pipeline.queueInput(ByteBuffer.allocateDirect(2 * 48_000 * 4).order(ByteOrder.nativeOrder()))
            assertTrue(processor.skipped > 0)
            assertEquals(9_000_000 + processor.skipped * 1_000_000 / 48_000, processor.pauses.sourceUs(9_000_000))
            // Surround sound goes past this processor.
            processor.pauses.bufferUs = 9_000_000
            pipeline.configure(AudioProcessor.AudioFormat(48_000, 6, C.ENCODING_PCM_16BIT))
            pipeline.flush(AudioProcessor.StreamMetadata.DEFAULT)
            assertFalse(processor.isActive)
            assertEquals(9_500_000, processor.pauses.sourceUs(9_500_000))
        } finally { pipeline.reset() }
    }
}
