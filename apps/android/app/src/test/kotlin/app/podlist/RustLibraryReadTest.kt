package app.podlist

import app.podlist.data.*
import app.podlist.domain.*
import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/** Screens over a Library that Rust lists. */
class RustLibraryReadTest {
    @get:Rule val folder = TemporaryFolder()
    private val podcast = Subscription("pod", "https://example.test/feed", "Podcast", null, null, null, 1, null, null, PlaybackSettingsOverride())
    private fun episode(i: Int) = Episode("ep-$i", "pod", "$i", "Episode $i", "", 1000L - i, 60.0, "https://example.test/$i.mp3", null, emptyList(), null)

    @Test fun onlyAnOptInBuildLendsANewLibraryToRust() {
        val optedIn = System.getProperty("podlistRustLibrary") == "true"
        assertEquals(optedIn, BuildConfig.RUST_LIBRARY)
        LocalDatabase(File(folder.root, "new.sqlite").path, standalone = true).use { db ->
            db.ensureState(); db.initializeStandalone()
            val library = PortableLibrary.attach(db, null, keep = BuildConfig.RUST_LIBRARY)
            assertEquals(optedIn, library != null)
            assertEquals(optedIn, db.getMeta("portableHandoff") != null)
        }
    }

    @Test fun aViewShowsTheSameRowsWhoeverListsThem() {
        LocalDatabase(File(folder.root, "views.sqlite").path, standalone = true).use { db ->
            db.ensureState(); db.initializeStandalone()
            db.upsertLibrary(listOf(podcast), (0 until 300).map(::episode))
            db.record(Change.SaveView(View("v", "Unplayed", ViewFilter(played = PlayedFilter.Unplayed), ViewSort.PublishedDesc, null)), 5)
            db.record(Change.MarkPlayed("ep-1", PlayedSource.User), 6)
            val kotlin = ScreenData.read(db, "view:v")
            assertNotNull(PortableLibrary.attach(db, null, keep = true))
            val failures = mutableListOf<Exception>()
            db.onListFailure = { failures += it }
            val rust = ScreenData.read(db, "view:v")
            assertEquals(emptyList<Exception>(), failures)
            assertEquals(299, rust.totalEpisodeCount)
            assertEquals(200, rust.episodes.size)
            assertEquals(kotlin, rust)
            assertEquals(299, ScreenData.read(db, "view:v", episodeLimit = 400).episodes.size)
            assertEquals(0, ScreenData.read(db, "view:gone").episodes.size)
        }
    }

    @Test fun listsOpenDuringTheFirstImportOnceItHasBroughtAPodcast() {
        LocalDatabase(File(folder.root, "importing.sqlite").path).use { db ->
            db.ensureState()
            assertFalse(ScreenData.read(db, null).hasLibrary)
            PortableLibrary.attach(db, ServerAddress.parse("https://podlist.example.test", false), keep = true)
            db.setMeta("userCursor", "4")
            assertFalse(ScreenData.read(db, null).hasLibrary)
            db.upsertLibrary(listOf(podcast), listOf(episode(1)))
            assertTrue(ScreenData.read(db, null).hasLibrary)
            assertFalse(db.hasCompletedLibrarySync())
        }
    }

    @Test fun aPlaylistShowsTheSameRowsWhoeverListsThem() {
        LocalDatabase(File(folder.root, "playlists.sqlite").path, standalone = true).use { db ->
            db.ensureState(); db.initializeStandalone()
            db.upsertLibrary(listOf(podcast), (0 until 80).map(::episode))
            db.record(Change.CreatePlaylist("p", "Commute", false), 5)
            db.recordAll((0 until 70).map { Change.AddEntry("p", "ep-$it", Placement.Next) } + Change.AddEntry("p", "missing", Placement.Last) + Change.SetCursor("p", "ep-9"), 6)
            val kotlin = listOf("playlist:p", "playlist-settings:p", "playlist:gone").map { ScreenData.read(db, it) }
            assertEquals(70, kotlin[0].episodes.size)
            assertNotNull(PortableLibrary.attach(db, null, keep = true))
            val failures = mutableListOf<Exception>()
            db.onListFailure = { failures += it }
            assertEquals(kotlin, listOf("playlist:p", "playlist-settings:p", "playlist:gone").map { ScreenData.read(db, it, read = ListRead()) })
            assertEquals(emptyList<Exception>(), failures)
        }
    }

    @Test fun aLongViewShowsItsFirstRowsWhileItIsRead() {
        LocalDatabase(File(folder.root, "long.sqlite").path, standalone = true).use { db ->
            db.ensureState(); db.initializeStandalone()
            db.upsertLibrary(listOf(podcast), (0 until 20_500).map(::episode))
            while (db.pendingSearchUpgrade()?.use { it.prepareIndexes { true } && it.indexNextBatch() } == true) {
                // Finish indexing the fixture before testing the first page.
            }
            db.record(Change.SaveView(View("v", "Found", ViewFilter(text = "episode"), ViewSort.PublishedDesc, null)), 5)
            db.record(Change.SaveView(View("all", "All", ViewFilter(), ViewSort.PublishedDesc, null)), 6)
            assertNotNull(PortableLibrary.attach(db, null, keep = true))
            val early = mutableListOf<ScreenData>()
            val all = ScreenData.read(db, "view:v", read = ListRead(), early = { early += it })
            val first = early.single()
            assertTrue(first.partial && !all.partial)
            assertTrue(first.episodes.isNotEmpty())
            assertEquals(all.episodes.take(first.episodes.size), first.episodes)
            assertEquals(all.state, first.state)
            assertEquals(listOf(200, 20_500), listOf(all.episodes.size, all.totalEpisodeCount))
            assertFalse(first == all)
            // Without a search it doesn't wait for the order, so it is complete at once.
            val plain = ScreenData.read(db, "view:all", read = ListRead(), early = { fail("There is nothing to wait for") })
            assertEquals(listOf(200, 20_500), listOf(plain.episodes.size, plain.totalEpisodeCount))
        }
    }

    @Test fun theFirstRowsNeverFollowTheCompleteList() = runBlocking {
        repeat(200) {
            val shown = mutableListOf<Int>()
            shown += readList<Int>(early = { shown += it }) { _, early -> early(1); early(2); 3 }
            assertEquals(3, shown.last())
            assertEquals(shown.sorted(), shown)
        }
        // Nor do they reach someone who has left.
        val reading = CountDownLatch(1)
        var seen = 0
        val job = launch {
            readList<Int>(early = { seen++ }) { read, early ->
                reading.countDown()
                while (!read.isCancelled) Thread.sleep(1)
                early(1)
                2
            }
        }
        kotlinx.coroutines.withContext(Dispatchers.IO) { reading.await(10, TimeUnit.SECONDS) }
        job.cancelAndJoin()
        assertEquals(0, seen)
    }

    @Test fun leavingAListStopsItsRead() = runBlocking {
        val reading = CountDownLatch(1)
        val stopped = CountDownLatch(1)
        val job = launch(Dispatchers.Default) {
            readList { read ->
                reading.countDown()
                // Stands for a blocking read that only the cancelled ListRead can end.
                while (!read.isCancelled) Thread.sleep(1)
                stopped.countDown()
                throw CancellationException("stopped")
            }
        }
        assertTrue(reading.await(10, TimeUnit.SECONDS))
        job.cancelAndJoin()
        assertTrue(stopped.await(10, TimeUnit.SECONDS))
        assertThrows(IllegalStateException::class.java) { runBlocking { readList<Unit> { error("A read's own failure reaches the caller") } } }
        Unit
    }
}
