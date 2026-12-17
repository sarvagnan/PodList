package app.podlist

import java.nio.ByteBuffer
import java.nio.ByteOrder
import app.podlist.domain.TrimSilence
import org.junit.Assert.*
import org.junit.Test

class ResumeContextTest {
    @Test fun skipsShortInterruptionsAndRespectsExplicitSeeks() {
        val resume = ResumeContext()
        resume.pause(0, 90.0)
        assertNull(resume.consume(9_999, 90.0, 0.0, emptyList()))
        resume.pause(10_000, 90.0)
        assertNull(resume.consume(300_000, 100.0, 0.0, emptyList()))
        resume.pause(400_000, 100.0)
        resume.clear()
        assertNull(resume.consume(800_000, 100.0, 0.0, emptyList()))
    }

    @Test fun respectsChapterAndIntroAndNeverWalksBackRepeatedly() {
        val resume = ResumeContext()
        resume.pause(0, 6.0)
        assertEquals(4.0, resume.consume(600_000, 6.0, 4.0, listOf(3.9)))
        resume.pause(600_100, 4.2)
        assertNull(resume.consume(700_000, 4.2, 4.0, emptyList()))
        resume.pause(700_100, 30.0)
        assertEquals(28.0, resume.consume(730_000, 30.0, 0.0, emptyList()))
        resume.clear()
        resume.pause(0, .2)
        assertNull(resume.consume(700_000, .2, 0.0, emptyList()))
    }

    @Test fun prefersARecentSpeechBoundaryEvenWithTrimDisabled() {
        val trim = PauseTrimmer(48000, 1, offset = 30.0)
        val input = ByteBuffer.allocate(48000).order(ByteOrder.LITTLE_ENDIAN)
        repeat(24000) { input.putShort(if (it < 14400) 0 else 1200) }
        input.flip()
        val output = ByteBuffer.allocate(input.remaining())
        trim.process(input, output, TrimSilence.Off, detect = true)
        trim.drain(output)
        assertArrayEquals(input.array(), output.array())
        val resume = ResumeContext()
        resume.pause(0, 35.0)
        assertEquals(30.22, resume.consume(90_000, 35.0, 28.0, trim.boundaries)!!, .001)
        assertNull(resume.consume(100_000, 35.0, 28.0, trim.boundaries))
    }
}
