package app.podlist

import app.podlist.domain.State
import org.junit.Assert.*
import org.junit.Test

class ScreenDataTest {
    @Test fun callerOwnedListsAndRowsCannotChangeASnapshot() {
        val subscription = mutableMapOf("id" to "s", "title" to "Original")
        val episode = mutableMapOf("id" to "e", "title" to "Episode")
        val episodes = mutableListOf(episode)
        val positions = mutableMapOf("e" to 1.0)
        val data = ScreenData(State.initial(), listOf(subscription), episodes, true, true, episodePositions = positions)
        subscription["title"] = "Edited"
        episode["title"] = "Edited"
        positions.clear()
        episodes.clear()
        assertEquals("Original", data.subscriptionsById.getValue("s")["title"])
        assertEquals("Episode", data.episodesById.getValue("e")["title"])
        assertEquals(1.0, data.episodePositions.getValue("e"), 0.0)
    }

    @Test fun copySharesUnchangedListsButSnapshotsReplacementRows() {
        val data = ScreenData(State.initial(), listOf(mapOf("id" to "s")), listOf(mapOf("id" to "e")), true, true)
        val withStats = data.copy(episodePositions = mapOf("e" to 42.0))
        assertSame(data.subscriptions, withStats.subscriptions)
        assertSame(data.episodes, withStats.episodes)
        val replacement = mutableMapOf("id" to "new", "title" to "Original")
        val updated = data.copy(episodes = listOf(replacement))
        replacement.clear()
        assertEquals("Original", updated.episodesById.getValue("new")["title"])
        assertSame(data.subscriptions, updated.subscriptions)
        assertTrue("e" in data.episodesById)
    }
}
