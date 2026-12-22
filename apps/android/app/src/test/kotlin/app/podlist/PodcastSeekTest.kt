@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.extractor.DefaultExtractorInput
import androidx.media3.extractor.DiscardingTrackOutput
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.SeekMap
import androidx.media3.extractor.mp3.Mp3Extractor
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class PodcastSeekTest {
    // MPEG-1 Layer III, 128 kbps at 44.1 kHz. No Xing/VBRI table. Use the
    // very same bytes for a bounded response and for a chunked stream.
    private val frames = ByteArray(417 * 240).apply {
        for (at in indices step 417) byteArrayOf(0xff.toByte(), 0xfb.toByte(), 0x90.toByte(), 0).copyInto(this, at)
    }

    private fun seekMap(length: Long, frameCount: Int): SeekMap {
        val source = frames.inputStream()
        val input = DefaultExtractorInput(source::read, 0, length)
        val extractor = podcastExtractors().createExtractors().filterIsInstance<Mp3Extractor>().single()
        lateinit var map: SeekMap
        extractor.init(object : ExtractorOutput {
            override fun track(id: Int, type: Int) = DiscardingTrackOutput()
            override fun endTracks() = Unit
            override fun seekMap(seekMap: SeekMap) { map = seekMap }
        })
        try {
            val holder = PositionHolder()
            while (input.position < 417L * frameCount) {
                check(extractor.read(input, holder) == Extractor.RESULT_CONTINUE)
            }
            return map
        } finally {
            extractor.release()
        }
    }

    @Test fun unknownLengthCanSeekBackAndForwardFromIndexedAudio() {
        val map = seekMap(C.LENGTH_UNSET.toLong(), 160)
        assertTrue("Media3 resets seeks to zero on an unseekable map", map.isSeekable)
        assertTrue(map.getSeekPoints(2_000_000).first.timeUs in 1_800_000L..2_000_000L)
        assertTrue(map.getSeekPoints(5_000_000).first.position > 417L * 140)
    }

    @Test fun knownLengthCanStillSeekBeyondWhatHasBeenRead() {
        val map = seekMap(frames.size.toLong(), 5)
        assertTrue(map.isSeekable)
        assertTrue(map.getSeekPoints(5_000_000).first.timeUs in 4_900_000L..5_000_000L)
    }
}
