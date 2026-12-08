package app.podlist.data

import app.podlist.domain.Artwork
import app.podlist.domain.Entry
import app.podlist.domain.Episode
import app.podlist.domain.PlaybackSettingsOverride
import app.podlist.domain.State
import app.podlist.domain.Subscription
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.junit.jupiter.api.Test

/** The car's reads on a real database: every list is one SQL page of at most CarLibrary.Cap rows. */
class CarLibraryTest {
    private val now = 2_000_000_000_000L
    private val episodes = 1000
    private val unlimited = View("under-30", "Under 30 minutes", ViewFilter(maxDuration = 1800.0), ViewSort.DurationAsc, null)
    private val five = View("five", "Five newest", ViewFilter(), ViewSort.PublishedDesc, 5)

    private fun library(block: (LocalDatabase, DatabaseCarSource) -> Unit) = LocalDatabase(":memory:").use { db ->
        val show = Subscription("s1", "https://feed", "Show", null, null, Artwork("https://art/show.jpg"), 0, null, null, PlaybackSettingsOverride())
        db.upsertLibrary(listOf(show), (1..episodes).map {
            Episode("e$it", "s1", "g$it", "Episode $it", "About $it", now - it * 60_000L, 600.0 + it, "https://audio/$it",
                Artwork("https://art/e$it.jpg").takeIf { _ -> it % 2 == 0 }, emptyList(), null)
        })
        val state = State.initial()
        val long = state.playlists.single().copy(name = "Everything", entries = (1..episodes).map { Entry("e$it", 0.0, 0) } + Entry("unsynced", 0.0, 0), cursor = "e1")
        db.saveState(state.copy(playlists = listOf(long), views = listOf(unlimited, five)))
        block(db, DatabaseCarSource(db) { now })
    }

    @Test fun `a View page carries LIMIT and OFFSET in its SQL within the cap`() {
        val page = CarLibrary.viewPage(unlimited, now, offset = 40, limit = 50)
        assertTrue(page.sql.trimEnd().endsWith("LIMIT ? OFFSET ?"), page.sql)
        assertEquals(listOf<Any?>(10L, 40), page.params.takeLast(2))
        assertEquals(listOf<Any?>(3L, 2), CarLibrary.viewPage(five, now, offset = 2, limit = 50).params.takeLast(2))
        assertEquals(listOf<Any?>(0L, 50), CarLibrary.viewPage(unlimited, now, offset = 50, limit = 50).params.takeLast(2))
    }

    @Test fun `an unpaged browse reads one capped page`() = library { _, car ->
        val (offset, limit) = CarLibrary.window(0, Int.MAX_VALUE)
        assertEquals(0 to CarLibrary.Cap, offset to limit)
        val view = car.viewEpisodes(unlimited.id, offset, limit)!!
        assertEquals(CarLibrary.Cap, view.size)
        assertEquals("e1", view.first().id)
        val playlist = car.playlistEpisodes(car.playlists(0, limit).single().id, offset, limit)!!
        assertEquals((1..CarLibrary.Cap).map { "e$it" }, playlist.map { it.id })
    }

    @Test fun `pages follow the order and stop at the cap`() = library { _, car ->
        val id = car.playlists(0, 1).single().id
        assertEquals(listOf("e41", "e42"), car.playlistEpisodes(id, 40, 2)!!.map { it.id })
        val (offset, limit) = CarLibrary.window(2, 20)
        assertEquals(10, car.viewEpisodes(unlimited.id, offset, limit)!!.size)
        assertEquals(5, car.viewEpisodes(five.id, 0, CarLibrary.Cap)!!.size)
    }

    @Test fun `rows carry titles and Artwork, falling back to the Podcast's`() = library { _, car ->
        val id = car.playlists(0, 1).single().id
        val (odd, even) = car.playlistEpisodes(id, 0, 2)!!
        assertEquals(CarEpisode("e1", "Episode 1", "Show", "https://art/show.jpg"), odd)
        assertEquals("https://art/e2.jpg", even.artwork)
        assertEquals(CarEpisode("unsynced", null, null, null), car.playlistEpisodes(id, episodes, 5)!!.single())
        assertEquals(CarEpisode("unsynced", null, null, null), car.entry(id, "unsynced"))
        assertNull(car.entry(id, "missing"))
        assertEquals("Episode 7", car.episode("e7")!!.title)
        assertNull(car.episode("unsynced"))
    }

    @Test fun `folders and names come from their rows`() = library { _, car ->
        val id = car.playlists(0, CarLibrary.Cap).single().id
        assertEquals("Everything", car.playlistName(id))
        assertEquals(listOf(CarFolder("under-30", "Under 30 minutes"), CarFolder("five", "Five newest")), car.views(0, CarLibrary.Cap))
        assertEquals(listOf(CarFolder("five", "Five newest")), car.views(1, 1))
        assertEquals("Five newest", car.viewName("five"))
        assertNull(car.viewName("gone"))
        assertNull(car.playlistEpisodes("gone", 0, 10))
        assertNull(car.viewEpisodes("gone", 0, 10))
        assertEquals(id, car.activePlaylist())
    }

    @Test fun `search returns the newest matches up to the cap`() = library { _, car ->
        val found = car.search("Episode 1")
        assertEquals(CarLibrary.Cap, found.size)
        assertEquals("e1", found.first().id)
        assertEquals(listOf("e500"), car.search("  episode 500 ").map { it.id })
        assertTrue(car.search(" ").isEmpty())
        assertTrue(car.search("no such words").isEmpty())
    }
}
