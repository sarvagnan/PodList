package app.podlist.domain

import org.junit.jupiter.api.Test
import kotlin.test.*

class DownloadProgressTest {
    @Test fun `known totals show bounded determinate progress including large files`() {
        val halfway = DownloadProgress(3_000_000_000, 6_000_000_000)
        assertFalse(halfway.indeterminate)
        assertEquals(.5f, halfway.fraction)
        assertEquals(5_000, halfway.progress)
        assertEquals(10_000, DownloadProgress(120, 100).progress)
        assertEquals(0, DownloadProgress(-1, 100).progress)
        assertEquals(0, DownloadProgress(0, 100).progress)
        assertEquals(10_000, DownloadProgress(Long.MAX_VALUE, Long.MAX_VALUE).progress)
    }

    @Test fun `unknown totals alone are indeterminate`() {
        listOf(-1L, 0L).forEach { total ->
            val progress = DownloadProgress(500, total)
            assertTrue(progress.indeterminate)
            assertEquals(0, progress.maximum)
            assertEquals(500, progress.boundedReceived)
        }
    }
}
