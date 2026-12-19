package app.podlist

import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Assume.assumeNotNull
import org.junit.Test

internal fun recordingFixtures(): List<File> {
    val path = System.getenv("PODLIST_AUDIO_FIXTURES")
    assumeNotNull(path)
    val inputs = File(path!!).listFiles { file -> file.extension == "wav" }.orEmpty()
    assertTrue(inputs.isNotEmpty())
    return inputs.sorted()
}

// quality.py writes exactly 24 seconds of stereo PCM16 with a canonical WAV header.
internal fun File.recordingPcm(): ByteArray {
    val wav = readBytes()
    assertEquals(44 + 24 * 48000 * 4, wav.size)
    return wav.copyOfRange(44, wav.size)
}

class AudioBridgeTest {
    @Test fun recordingMatchesWebWorkletThroughJni() {
        for (file in recordingFixtures()) {
            val source = ByteBuffer.wrap(file.recordingPcm())
            val expected = ByteBuffer.wrap(File(file.parent, file.nameWithoutExtension + ".f32").readBytes())
                .order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer()
            assertEquals(expected.remaining() * 2, source.remaining())
            val block = ByteBuffer.allocateDirect(128 * 4).order(ByteOrder.LITTLE_ENDIAN)
            val handle = PcmEffects.create(48000, 2)
            assertNotEquals(0L, handle)
            var error = 0f
            try {
                while (source.hasRemaining()) {
                    block.clear()
                    source.limit(source.position() + block.capacity())
                    block.put(source)
                    source.limit(source.capacity())
                    block.flip()
                    PcmEffects.render(handle, block, 128, true, 2, true)
                    while (block.hasRemaining()) {
                        error = maxOf(error, kotlin.math.abs(block.short / 32768f - expected.get()))
                    }
                }
            } finally {
                PcmEffects.destroy(handle)
            }
            assertFalse(expected.hasRemaining())
            assertTrue("${file.name}: max error $error", error <= 1f / 32768)
        }
    }

    @Test fun nativeRendererRejectsShortAndUnalignedDirectBuffers() {
        assertTrue(PcmEffects.available)
        val handle = PcmEffects.create(48000, 2)
        assertNotEquals(0L, handle)
        try {
            val pcm = ByteBuffer.allocateDirect(8).order(ByteOrder.nativeOrder())
            pcm.putLong(0, -1L)
            PcmEffects.render(handle, pcm, Int.MAX_VALUE, true, 1, true)
            assertEquals(-1L, pcm.getLong(0))
            PcmEffects.render(handle, pcm, 3, true, 1, true)
            assertEquals(-1L, pcm.getLong(0))
            pcm.position(1)
            PcmEffects.render(handle, pcm.slice(), 1, true, 1, true)
            assertEquals(-1L, pcm.getLong(0))
            pcm.clear()
            pcm.putLong(0, Long.MAX_VALUE)
            PcmEffects.render(handle, pcm, 2, true, 1, true)
            assertNotEquals(Long.MAX_VALUE, pcm.getLong(0))
        } finally {
            PcmEffects.destroy(handle)
        }
    }
}
