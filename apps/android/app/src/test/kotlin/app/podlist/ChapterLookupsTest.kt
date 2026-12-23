package app.podlist

import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/** pod-i18: Chapters are looked up when playback starts, never on a paused load. */
class ChapterLookupsTest {
    @Test fun `a paused load asks no one, and the first play does`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertNotNull(lookups.claim("a"))
    }
    @Test fun `an answer, even none, stands for the load`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        assertNotNull(lookups.claim("a"))
        // Pause and play again while the lookup runs, and after it answered.
        assertNull(lookups.claim("a"))
        assertNull(lookups.claim("a"))
    }
    @Test fun `a failure is retried at the next play`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        checkNotNull(lookups.claim("a")).failed()
        assertNotNull(lookups.claim("a"))
        assertNull(lookups.claim("a"))
    }
    @Test fun `a new load asks again, and a late failure for another Episode changes nothing`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        val pending = checkNotNull(lookups.claim("a"))
        lookups.load("b")
        pending.failed()
        assertNull(lookups.claim("a"))
        assertNotNull(lookups.claim("b"))
        assertNull(lookups.claim("b"))
        lookups.load("a")
        assertNotNull(lookups.claim("a"))
    }
    @Test fun `replacement audio gets its own lookup even for the same Episode`() {
        val lookups = ChapterLookups()
        lookups.load("a")
        val original = checkNotNull(lookups.claim("a"))
        lookups.load("a")
        assertNotNull(lookups.claim("a"))
        original.failed()
        assertNull(lookups.claim("a"))
    }
}
