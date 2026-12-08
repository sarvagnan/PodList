package app.podlist

import app.podlist.CarBrowse.Node
import app.podlist.domain.Entry
import app.podlist.domain.PlaybackSettings
import app.podlist.domain.Playlist
import app.podlist.domain.State
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CarBrowseTest {
    private val labels = CarBrowse.Labels("PodList", "Playlists", "Views", "Pending")
    private fun playlist(id: String, name: String, vararg episodes: String) =
        Playlist(id, name, false, false, episodes.map { Entry(it, 0.0, 0) }, episodes.firstOrNull(), emptyList(), emptyList())
    private val newThisWeek = View("v1", "New this week", ViewFilter(), ViewSort.PublishedDesc, null)
    private val state = State(
        playlists = listOf(playlist("p1", "Morning", "e1", "e2", "e3"), playlist("p:2", "Drive home", "e4")),
        activePlaylistId = "p1", episodeStates = emptyMap(), views = listOf(newThisWeek), downloadRules = emptyList(),
        playbackSettings = PlaybackSettings(1.0, 0.0, 0.0, false))
    private val known = mapOf(
        "e1" to CarBrowse.EpisodeInfo("e1", "First", "Show A", "https://art/e1.jpg"),
        "e2" to CarBrowse.EpisodeInfo("e2", "Second", "Show A", null),
        "e4" to CarBrowse.EpisodeInfo("e4", "Fourth", "Show B", "https://art/show-b.jpg"))
    private val looked = mutableListOf<List<String>>()
    private val episodes = CarBrowse.Episodes { ids -> looked += ids; known.filterKeys { it in ids } }
    private val viewRuns = mutableListOf<String>()
    private val runView: (View) -> List<CarBrowse.EpisodeInfo> = { viewRuns += it.id; listOf(known.getValue("e4"), known.getValue("e1")) }
    private fun children(parent: Node, page: Int = 0, pageSize: Int = Int.MAX_VALUE) = CarBrowse.children(parent, state, labels, episodes, runView, page, pageSize)

    @Test fun rootHasPlaylistsAndViewsAsBrowsableTabs() {
        val root = children(Node.Root)!!
        assertEquals(listOf("playlists", "views"), root.map { it.mediaId })
        assertEquals(listOf("Playlists", "Views"), root.map { it.title })
        assertTrue(root.none { it.playable })
    }

    @Test fun playlistsAndViewsListInStateOrder() {
        assertEquals(listOf(Node.Playlist("p1"), Node.Playlist("p:2")), children(Node.Playlists)!!.map { it.node })
        assertEquals(listOf("Morning", "Drive home"), children(Node.Playlists)!!.map { it.title })
        assertEquals(listOf(Node.SavedView("v1")), children(Node.Views)!!.map { it.node })
        assertTrue(children(Node.Playlists)!!.none { it.playable })
    }

    @Test fun playlistChildrenArePlayableEntriesWithTheirArtwork() {
        val entries = children(Node.Playlist("p1"))!!
        assertEquals(listOf(Node.Entry("p1", "e1"), Node.Entry("p1", "e2"), Node.Entry("p1", "e3")), entries.map { it.node })
        assertTrue(entries.all { it.playable })
        assertEquals(listOf("First", "Second", "Pending"), entries.map { it.title })
        assertEquals(listOf("Show A", "Show A", null), entries.map { it.subtitle })
        assertEquals(listOf("https://art/e1.jpg", null, null), entries.map { it.artwork })
    }

    @Test fun aPageLooksUpOnlyItsOwnEpisodes() {
        val second = children(Node.Playlist("p1"), page = 1, pageSize = 2)!!
        assertEquals(listOf(Node.Entry("p1", "e3")), second.map { it.node })
        assertEquals(listOf(listOf("e3")), looked)
    }

    @Test fun viewChildrenArePlayableEpisodesFromTheSavedView() {
        val shown = children(Node.SavedView("v1"))!!
        assertEquals(listOf(Node.Episode("e4"), Node.Episode("e1")), shown.map { it.node })
        assertTrue(shown.all { it.playable })
        assertEquals("https://art/show-b.jpg", shown.first().artwork)
        assertEquals(listOf("v1"), viewRuns)
    }

    @Test fun onlyTheOpenedViewRuns() {
        children(Node.Root); children(Node.Views); children(Node.Playlist("p1"))
        assertTrue(viewRuns.isEmpty())
    }

    @Test fun unknownParentsAndPlayableItemsHaveNoChildren() {
        assertNull(children(Node.Playlist("gone")))
        assertNull(children(Node.SavedView("gone")))
        assertNull(children(Node.Entry("p1", "e1")))
        assertNull(children(Node.Episode("e1")))
    }

    @Test fun mediaIdsRoundTripIdsWithSeparators() {
        listOf(Node.Root, Node.Playlists, Node.Views, Node.Playlist("p:2"), Node.SavedView("a b%c"),
            Node.Entry("p:2", "https://feed/ep?id=1:2"), Node.Episode("ep 100%")).forEach {
            assertEquals(it, CarBrowse.parse(CarBrowse.id(it)))
        }
        assertEquals("entry:p%3A2:e4", CarBrowse.id(Node.Entry("p:2", "e4")))
    }

    @Test fun unknownOrMalformedIdsParseToNothing() {
        listOf("", "playlist", "entry:p1", "queue:x", "view:%zz", "episode:a:b").forEach { assertNull(it, CarBrowse.parse(it)) }
    }

    @Test fun itemsResolveOnlyWhatStateStillHolds() {
        assertEquals("PodList", CarBrowse.item(Node.Root, state, labels, episodes)!!.title)
        assertEquals("Drive home", CarBrowse.item(Node.Playlist("p:2"), state, labels, episodes)!!.title)
        assertEquals("Fourth", CarBrowse.item(Node.Entry("p:2", "e4"), state, labels, episodes)!!.title)
        assertNull(CarBrowse.item(Node.Entry("p1", "e4"), state, labels, episodes))
        assertEquals("First", CarBrowse.item(Node.Episode("e1"), state, labels, episodes)!!.title)
        assertNull(CarBrowse.item(Node.Episode("unknown"), state, labels, episodes))
        assertNull(CarBrowse.item(Node.SavedView("gone"), state, labels, episodes))
    }

    @Test fun rowsUseEpisodeArtworkThenPodcastArtwork() {
        val own = CarBrowse.episode(mapOf("id" to "e1", "title" to "T", "podcast" to "P", "artwork_url" to "ep.jpg", "podcast_artwork_url" to "show.jpg"))
        val fallback = CarBrowse.episode(mapOf("id" to "e2", "title" to null, "podcast" to "P", "artwork_url" to null, "podcast_artwork_url" to "show.jpg"))
        assertEquals("ep.jpg", own.artwork)
        assertEquals("show.jpg", fallback.artwork)
        assertEquals(listOf("Pending"), CarBrowse.searchResults(listOf(mapOf("id" to "e2", "podcast_artwork_url" to "show.jpg")), labels).map { it.title })
    }

    @Test fun searchIsATextViewOfRecentEpisodes() {
        assertNull(CarBrowse.searchView(" \t"))
        val search = CarBrowse.searchView("  history ")!!
        assertEquals(ViewFilter(text = "history"), search.filter)
        assertEquals(ViewSort.PublishedDesc, search.sort)
        assertEquals(50L, search.limit)
        assertEquals(Node.Episode("e1"), CarBrowse.searchResults(listOf(mapOf("id" to "e1")), labels).single().node)
    }
}
