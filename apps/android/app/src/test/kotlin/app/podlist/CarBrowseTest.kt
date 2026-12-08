package app.podlist

import app.podlist.CarBrowse.Node
import app.podlist.CarBrowse.Play
import app.podlist.data.CarEpisode
import app.podlist.data.CarFolder
import app.podlist.data.CarLibrary
import app.podlist.data.CarSource
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CarBrowseTest {
    private val labels = CarBrowse.Labels("PodList", "Playlists", "Views", "Pending")
    private val reads = mutableListOf<String>()

    /** A fake Library of 200 Entries in "p1"; it records each page the tree asks for. */
    private val source = object : CarSource {
        val entries = (1..200).map { CarEpisode("e$it", "Episode $it".takeIf { _ -> it != 3 }, "Show", "https://art/e$it.jpg".takeIf { _ -> it % 2 == 1 }) }
        override fun playlists(offset: Int, limit: Int) = listOf(CarFolder("p1", "Morning"), CarFolder("p:2", "Drive home")).drop(offset).take(limit).also { reads += "playlists $offset $limit" }
        override fun views(offset: Int, limit: Int) = listOf(CarFolder("v1", "New this week")).drop(offset).take(limit).also { reads += "views $offset $limit" }
        override fun playlistEpisodes(id: String, offset: Int, limit: Int) = if (id != "p1") null else entries.drop(offset).take(limit).also { reads += "playlist $id $offset $limit" }
        override fun viewEpisodes(id: String, offset: Int, limit: Int) = if (id != "v1") null else entries.reversed().drop(offset).take(limit).also { reads += "view $id $offset $limit" }
        override fun playlistName(id: String) = mapOf("p1" to "Morning", "p:2" to "Drive home")[id]
        override fun viewName(id: String) = "New this week".takeIf { id == "v1" }
        override fun entry(playlist: String, episode: String) = entries.find { it.id == episode }?.takeIf { playlist == "p1" }
        override fun episode(id: String) = entries.find { it.id == id }
        override fun search(query: String) = entries.filter { it.title?.contains(query) == true }.take(CarLibrary.Cap)
        override fun activePlaylist() = "p1"
    }
    private fun children(parent: Node, page: Int = 0, pageSize: Int = CarLibrary.Cap) = CarBrowse.children(parent, source, labels, page, pageSize)

    @Test fun rootHasPlaylistsAndViewsAsBrowsableTabs() {
        val root = children(Node.Root)!!
        assertEquals(listOf("playlists", "views"), root.map { it.mediaId })
        assertEquals(listOf("Playlists", "Views"), root.map { it.title })
        assertTrue(root.none { it.playable })
    }

    @Test fun foldersListPlaylistsAndViews() {
        assertEquals(listOf(Node.Playlist("p1"), Node.Playlist("p:2")), children(Node.Playlists)!!.map { it.node })
        assertEquals(listOf(Node.SavedView("v1")), children(Node.Views)!!.map { it.node })
        assertTrue(children(Node.Playlists)!!.none { it.playable })
    }

    @Test fun playlistChildrenArePlayableEntriesWithTheirArtwork() {
        val entries = children(Node.Playlist("p1"))!!.take(3)
        assertEquals(listOf(Node.Entry("p1", "e1"), Node.Entry("p1", "e2"), Node.Entry("p1", "e3")), entries.map { it.node })
        assertTrue(entries.all { it.playable })
        assertEquals(listOf("Episode 1", "Episode 2", "Pending"), entries.map { it.title })
        assertEquals(listOf("https://art/e1.jpg", null, "https://art/e3.jpg"), entries.map { it.artwork })
    }

    @Test fun viewChildrenArePlayableEpisodes() {
        val shown = children(Node.SavedView("v1"))!!
        assertEquals(Node.Episode("e200"), shown.first().node)
        assertTrue(shown.all { it.playable })
    }

    /** Media3 asks for page 0 of Int.MAX_VALUE when Android Auto sends no paging: still one capped page. */
    @Test fun anUnpagedRequestReadsOnlyTheCap() {
        assertEquals(CarLibrary.Cap, children(Node.Playlist("p1"), 0, Int.MAX_VALUE)!!.size)
        assertEquals(CarLibrary.Cap, children(Node.SavedView("v1"), 0, Int.MAX_VALUE)!!.size)
        assertEquals(listOf("playlist p1 0 50", "view v1 0 50"), reads)
    }

    @Test fun pagesStopAtTheCap() {
        assertEquals(listOf(Node.Entry("p1", "e21"), Node.Entry("p1", "e22")), children(Node.Playlist("p1"), 10, 2)!!.map { it.node })
        assertEquals(10, children(Node.Playlist("p1"), 2, 20)!!.size)
        assertEquals(0, children(Node.Playlist("p1"), 5, 20)!!.size)
        assertEquals(0, children(Node.Playlist("p1"), Int.MAX_VALUE, Int.MAX_VALUE)!!.size)
        assertEquals(listOf("playlist p1 20 2", "playlist p1 40 10", "playlist p1 50 0", "playlist p1 50 0"), reads)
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

    @Test fun itemsResolveOnlyWhatTheLibraryStillHolds() {
        assertEquals("PodList", CarBrowse.item(Node.Root, source, labels)!!.title)
        assertEquals("Drive home", CarBrowse.item(Node.Playlist("p:2"), source, labels)!!.title)
        assertEquals("Episode 4", CarBrowse.item(Node.Entry("p1", "e4"), source, labels)!!.title)
        assertNull(CarBrowse.item(Node.Entry("p:2", "e4"), source, labels))
        assertEquals("Episode 1", CarBrowse.item(Node.Episode("e1"), source, labels)!!.title)
        assertNull(CarBrowse.item(Node.Episode("unknown"), source, labels))
        assertNull(CarBrowse.item(Node.SavedView("gone"), source, labels))
    }

    @Test fun browsedEpisodesPlayThemselves() = runBlocking {
        assertEquals(Play.Start(Node.Entry("p1", "e2")), CarBrowse.play(CarBrowse.id(Node.Entry("p1", "e2")), null) { error("no search") })
        assertEquals(Play.Start(Node.Episode("e9")), CarBrowse.play(CarBrowse.id(Node.Episode("e9")), "ignored") { error("no search") })
    }

    @Test fun voiceRequestsPlayTheFirstMatch() = runBlocking {
        assertEquals(Play.Start(Node.Episode("e12")), CarBrowse.play("", "Episode 12", source::search))
    }

    @Test fun aVoiceRequestWithNoMatchChangesNothing() = runBlocking {
        assertEquals(Play.NoMatch, CarBrowse.play("", "nothing like this", source::search))
    }

    @Test fun anEmptyVoiceRequestOrAFolderResumes() = runBlocking {
        assertEquals(Play.Resume, CarBrowse.play("", "  ") { error("no search") })
        assertEquals(Play.Resume, CarBrowse.play("", null) { error("no search") })
        assertEquals(Play.Resume, CarBrowse.play("playlists", null) { error("no search") })
    }

    @Test fun searchResultsArePlayableEpisodes() {
        val found = CarBrowse.searchResults(source.search("Episode 1"), labels)
        assertEquals(CarLibrary.Cap, found.size)
        assertTrue(found.all { it.node is Node.Episode && it.playable })
    }
}
