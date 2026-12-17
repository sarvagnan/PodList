package app.podlist

import java.nio.ByteBuffer
import java.nio.ByteOrder
import org.junit.Assert.*
import org.junit.Test

class AudioBridgeTest {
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
