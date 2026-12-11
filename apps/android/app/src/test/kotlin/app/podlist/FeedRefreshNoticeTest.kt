package app.podlist

import app.podlist.domain.FeedRefreshNotice
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

/** The same plain wording as the web app's feedRefreshMessage.test.ts. */
@RunWith(RobolectricTestRunner::class)
class FeedRefreshNoticeTest {
    private val minute = 60_000L
    private val now = 1_000 * 60 * minute
    private fun text(checked: Int, vararg notDue: Long) =
        feedRefreshNoticeText(RuntimeEnvironment.getApplication().resources, FeedRefreshNotice.of(checked, notDue.toList(), now))

    @Test fun `manual refresh says when feeds that were not due were last checked`() {
        assertEquals("Feeds refreshed.", text(3))
        assertEquals("Checked just now.", text(0, now - 30_000))
        assertEquals("Checked 1 minute ago.", text(0, now - minute))
        assertEquals("Checked 12 minutes ago.", text(0, now - 12 * minute))
        assertEquals("Checked 2 days ago.", text(0, now - 49 * 60 * minute))
        assertEquals("All feeds were checked within the last 28 minutes.", text(0, now - 2 * minute, now - 27 * minute - 1))
        assertEquals("Refreshed 2 feeds. The other 1 was checked within the last minute.", text(2, now - 10_000))
        assertEquals("Refreshed 1 feed. The other 2 were checked within the last 3 hours.", text(1, now - 3 * 60 * minute, now - minute))
        assertEquals("Refreshed 2 feeds. The other 5 were checked within the last 28 minutes.", text(2, now - 27 * minute - 1, now, now, now, now))
    }
}
