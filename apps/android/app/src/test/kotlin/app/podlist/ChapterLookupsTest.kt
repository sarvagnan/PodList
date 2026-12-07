package app.podlist

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** pod-i18: Chapters are looked up when playback starts, never on a paused load. */
class ChapterLookupsTest {
    @Test fun `a paused load asks no one, and the first play does`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertTrue(lookups.claim("a"))
    }
    @Test fun `an answer, even none, stands for the load`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertTrue(lookups.claim("a"))
        // Pause and play again while the lookup runs, and after it answered.
        assertFalse(lookups.claim("a"))
        assertFalse(lookups.claim("a"))
    }
    @Test fun `a failure is retried at the next play`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertTrue(lookups.claim("a"))
        lookups.failed("a")
        assertTrue(lookups.claim("a"))
        assertFalse(lookups.claim("a"))
    }
    @Test fun `a new load asks again, and a late failure for another Episode changes nothing`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertTrue(lookups.claim("a"))
        lookups.load("b")
        lookups.failed("a")
        assertFalse(lookups.claim("a"))
        assertEquals(true, lookups.claim("b"))
        assertFalse(lookups.claim("b"))
        lookups.load("a")
        assertTrue(lookups.claim("a"))
    }
}
