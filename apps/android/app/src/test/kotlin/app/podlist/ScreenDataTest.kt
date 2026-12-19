package app.podlist

import app.podlist.domain.State
import org.junit.Assert.*
import org.junit.Test

class ScreenDataTest {
    @Test fun unchangedReloadReusesThePublishedSnapshotButChangesStayVisible() {
        val rows = listOf(mapOf("id" to "e", "title" to "First"))
        val previous = ScreenData(State.initial(), emptyList(), rows, true, true)
        val reload = previous.copy(episodes = rows)
        assertNotSame(previous.episodes, reload.episodes)
        assertSame(reload, reload.reuseIfUnchanged(null))
        assertSame(previous, reload.reuseIfUnchanged(previous))
        for (changed in listOf(
            reload.copy(episodes = listOf(mapOf("id" to "e", "title" to "Revised"))),
            reload.copy(episodePositions = mapOf("e" to 4.0)),
            reload.copy(gettingStarted = true),
            reload.copy(serverSupportsAudio = true),
        )) assertSame(changed, changed.reuseIfUnchanged(previous))
    }

    @Test fun placeholderIdentityIsStableAcrossEpisodesAndIndependentOfInitials() {
        val first = coverMark("feed:Deep Field")
        val other = coverMark("feed:Daily Finance")
        assertEquals(first, coverMark("feed:Deep Field"))
        assertNotEquals(first.ink, other.ink)
        assertNotEquals(first.motif, other.motif)
    }

    @Test fun latestSuggestionsAreSeparateAndOnlyLoadedWhenPreviewIsEmpty() {
        val episode = listOf(mapOf("id" to "e1"))
        assertEquals(PreviewRows(episode), previewRowsOrLatest(episode) { error("unneeded query") })
        assertEquals(PreviewRows(episode, showLatest = true), previewRowsOrLatest(emptyList()) { episode })
        assertEquals(PreviewRows(emptyList()), previewRowsOrLatest(emptyList()) { emptyList() })
    }

    @Test fun previewHonorsViewLimitAndPlaylistOrderWithoutFetchingTheWholeQueue() {
        val view = app.podlist.domain.View("v", "Saved", app.podlist.domain.ViewFilter(), app.podlist.domain.ViewSort.PublishedDesc, null)
        assertEquals(8L, view.forPreview().limit)
        assertEquals(2L, view.copy(limit = 2).forPreview().limit)
        val playlist = State.initial().playlists.first()
        assertTrue(playlist.previewRows { error("empty queue should skip the query") }.isEmpty())
        val entries = (1..12).map { app.podlist.domain.Entry("e$it", 0.0, 1L) }
        val rows = playlist.copy(entries = entries).previewRows { ids ->
            assertEquals(8, ids.size)
            ids.reversed().filterNot { it == "e4" }.map { mapOf("id" to it) }
        }
        val compact = playlist.copy(entries = entries, cursor = "e7").previewRows(3) { ids -> ids.map { mapOf("id" to it) } }
        assertEquals(listOf("e7", "e8", "e9"), compact.map { it["id"] })
        val tail = playlist.copy(entries = entries, cursor = "e11").previewRows { ids -> ids.map { mapOf("id" to it) } }
        assertEquals((5..12).map { "e$it" }, tail.map { it["id"] })
        assertEquals(listOf("e1", "e2", "e3", "e5", "e6", "e7", "e8"), rows.map { it["id"] })
    }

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
