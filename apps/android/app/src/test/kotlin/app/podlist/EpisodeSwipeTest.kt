package app.podlist

import app.podlist.data.EpisodeSwipeAction
import app.podlist.data.EpisodeSwipeDirection
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EpisodeSwipeTest {
    @Test fun `release uses signed distance and cancels below the threshold or in a disabled direction`() {
        assertNull(releasedEpisodeSwipe(79f, 80f, true, true))
        assertNull(releasedEpisodeSwipe(-79f, 80f, true, true))
        assertEquals(EpisodeSwipeDirection.Right, releasedEpisodeSwipe(80f, 80f, true, true))
        assertEquals(EpisodeSwipeDirection.Left, releasedEpisodeSwipe(-80f, 80f, true, true))
        assertNull(releasedEpisodeSwipe(-100f, 80f, true, false))
        assertEquals(0f, episodeSwipeOffset(-100f, true, false), 0f)
    }

    @Test fun `unavailable actions and selection mode offer no swipe`() {
        assertFalse(EpisodeSwipeAction.None.availableForRow(enabled = true, selecting = false, hasAudio = true))
        assertFalse(EpisodeSwipeAction.Download.availableForRow(enabled = true, selecting = false, hasAudio = false))
        assertFalse(EpisodeSwipeAction.Play.availableForRow(enabled = true, selecting = false, hasAudio = false))
        assertTrue(EpisodeSwipeAction.Star.availableForRow(enabled = true, selecting = false, hasAudio = false))
        assertFalse(EpisodeSwipeAction.Star.availableForRow(enabled = false, selecting = false, hasAudio = true))
        assertFalse(EpisodeSwipeAction.Star.availableForRow(enabled = true, selecting = true, hasAudio = true))
    }

    @Test fun `toggle labels and icons describe the effect on the current Episode`() {
        assertEquals(EpisodeActionDisplay(R.string.star, R.drawable.ic_star), starActionDisplay(false))
        assertEquals(EpisodeActionDisplay(R.string.unstar, R.drawable.ic_star_outline), starActionDisplay(true))
        assertEquals(EpisodeActionDisplay(R.string.mark_played, R.drawable.ic_played), playedActionDisplay(false))
        assertEquals(EpisodeActionDisplay(R.string.mark_unplayed, R.drawable.ic_unplayed), playedActionDisplay(true))
    }

    @Test fun `download swipes describe the existing download action for its phase`() {
        val action = EpisodeSwipeAction.Download
        assertEquals(R.string.download, action.display(R.string.play_now, false, false, null).label)
        assertEquals(R.string.cancel_download, action.display(R.string.play_now, false, false, DownloadPhase.Transferring).label)
        assertEquals(R.string.remove_download, action.display(R.string.play_now, false, false, DownloadPhase.Stored).label)
        assertEquals(R.string.retry_download, action.display(R.string.play_now, false, false, DownloadPhase.Failed).label)
    }
}
