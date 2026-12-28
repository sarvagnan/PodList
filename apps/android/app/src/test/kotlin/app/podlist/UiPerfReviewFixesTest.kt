package app.podlist

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import androidx.compose.material3.Typography
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.TextLinkStyles
import androidx.test.core.app.ApplicationProvider
import app.podlist.data.*
import app.podlist.domain.*
import com.sun.net.httpserver.HttpServer
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.InetSocketAddress
import java.util.concurrent.atomic.AtomicInteger

internal class ReviewTestLibrarySource(override val server: ServerAddress? = null) : LibrarySource {
    override val key: String = server?.origin ?: "review-test-standalone"
    override fun refresh() = Unit
    override fun refreshAllFeeds(): RefreshSummary = error("unused")
    override fun refreshSubscription(id: String): RefreshSummary = error("unused")
    override fun search(query: String): List<DirectoryResult> = error("unused")
    override fun readPodcast(feedUrl: String): ParsedFeed = error("unused")
    override fun bringEpisode(feedUrl: String, guid: String): String = error("unused")
    override fun subscribe(feedUrl: String): Subscription = error("unused")
    override fun unsubscribe(id: String) = Unit
    override fun chapters(episodeId: String, stored: File?): List<Chapter> = emptyList()
    override fun artwork(url: String, size: Int): String = server?.artwork(url, size) ?: url
    override fun importOpml(xml: String): ImportSummary = error("unused")
    override fun exportOpml(): String = ""
    override fun audioFallback(episodeId: String): String? = null
}

@RunWith(RobolectricTestRunner::class)
class UiPerfReviewFixesTest {
    @get:Rule val compose = createComposeRule()

    @Test fun chartAxisNeverTruncatesAHalfMinute() {
        fun ticks(seconds: Double, large: Boolean = false) =
            chartMinuteTicks(ListeningPresentation.chartMaximum(seconds), large)
        assertEquals(listOf(1L, 0L), ticks(45.0))
        assertEquals(listOf(2L, 1L, 0L), ticks(95.0))
        assertEquals(listOf(3L, 0L), ticks(145.0))
        assertEquals(listOf(2L, 0L), ticks(95.0, large = true))
    }

    @Test fun entryMovesResolveInBothDirectionsAndUndoRestoresTheOriginalOrder() {
        val entries = listOf("a", "b", "c", "d").map { Entry(it, 0.0, 0L) }
        val playlist = Playlist("p", "Test", false, false, entries, "a", emptyList(), emptyList())
        for (entry in entries) for (index in entries.indices) {
            val move = playlist.entryMove(entry.episodeId, index)
            if (entries[index] == entry) {
                assertNull(move)
                continue
            }
            requireNotNull(move)
            val moved = PlaylistRules.moveEntry(playlist, move.change.episodeId, move.change.after)
            assertEquals(entry, moved.entries[index])
            assertEquals(playlist, PlaylistRules.moveEntry(moved, move.undo.episodeId, move.undo.after))
        }
        assertNull(playlist.entryMove("removed", 0))
        assertNull(playlist.entryMove("b", -1))
        assertNull(playlist.entryMove("b", entries.size))
        assertNull(playlist.copy(entries = emptyList()).entryMove("a", 0))
    }

    @Test
    fun `ShowNotes preserves angle brackets and decodes full HTML entities and Windows-1252 numeric refs`() {
        clearShowNotesCache()
        val typography = Typography()
        val links = TextLinkStyles()

        val mathAndHearts = formatShowNotes("<p>x < limit and y < 5 and <3 and <unclosed</p>", typography, links)
        assertEquals("x < limit and y < 5 and <3 and <unclosed", mathAndHearts.text)

        val unclosedAtEnd = formatShowNotes("Keep reading x < limit to the very end", typography, links)
        assertEquals("Keep reading x < limit to the very end", unclosedAtEnd.text)

        val entities = formatShowNotes(
            "<p>Caf&eacute; &Eacute;l&egrave;ve &uuml;ber &ntilde; &ccedil; &szlig; &OElig; &oelig; &alpha; &Omega; &rarr; &le;</p>",
            typography,
            links
        )
        assertEquals("Café Élève über ñ ç ß Œ œ α Ω → ≤", entities.text)

        val win1252 = formatShowNotes(
            "<p>&#128; &#x80; &#147;hello&#148; &#150; &#151; &#153;</p>",
            typography,
            links
        )
        assertEquals("€ € \u201Chello\u201D \u2013 \u2014 \u2122", win1252.text)
    }

    @Test(timeout = 5_000)
    fun malformedAnchorKeepsItsTextAndTheNextValidLink() {
        val notes = formatShowNotes(
            """<a title "a > b" href="https://broken.example">Read</a> <a title="a > b" href="https://example.org">more</a>""",
            Typography(),
            TextLinkStyles(),
        )
        assertEquals("Read more", notes.text)
        val link = notes.getLinkAnnotations(0, notes.length).single()
        assertEquals("https://example.org", (link.item as LinkAnnotation.Url).url)
    }

    @Test
    fun `ensureArtworkCacheFile recreates evicted disk WebP file even on warm memory cache hit`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val sourceBitmap = Bitmap.createBitmap(256, 256, Bitmap.Config.ARGB_8888)
        Canvas(sourceBitmap).drawColor(Color.rgb(20, 120, 200))
        val jpegBytes = ByteArrayOutputStream().use { out ->
            sourceBitmap.compress(Bitmap.CompressFormat.JPEG, 90, out)
            out.toByteArray()
        }
        sourceBitmap.recycle()

        val hits = AtomicInteger(0)
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/cover.jpg") { exchange ->
            hits.incrementAndGet()
            exchange.responseHeaders.add("Content-Type", "image/jpeg")
            exchange.sendResponseHeaders(200, jpegBytes.size.toLong())
            exchange.responseBody.use { it.write(jpegBytes) }
        }
        server.start()
        try {
            val source = ReviewTestLibrarySource(null)
            val url = "http://127.0.0.1:${server.address.port}/cover.jpg"
            val identity = "${source.key}#$url"
            File(context.cacheDir, "artwork").deleteRecursively()
            clearArtworkMemoryCache()

            assertNotNull(fetchArtworkEntry(context, source, url, CarArtworkProvider.BrowsePixels))
            val diskFile = artworkCacheFile(context, source, url, CarArtworkProvider.BrowsePixels)
            assertTrue(diskFile.exists())
            assertNotNull(cachedArtwork(identity, CarArtworkProvider.BrowsePixels))
            assertEquals(1, hits.get())

            assertTrue(diskFile.delete())
            assertFalse(diskFile.exists())
            assertNotNull(cachedArtwork(identity, CarArtworkProvider.BrowsePixels))

            // CarArtworkProvider path must recreate the missing WebP file from warm memory without FileNotFoundException
            val ensured = ensureArtworkCacheFile(context, source, url, CarArtworkProvider.BrowsePixels)
            assertNotNull(ensured)
            assertTrue(ensured!!.exists())
            assertTrue(ensured.length() > 0)
            assertEquals("Should rewrite from warm memory without refetching network", 1, hits.get())
        } finally {
            server.stop(0)
            clearArtworkMemoryCache()
            File(context.cacheDir, "artwork").deleteRecursively()
        }
    }

    @Test
    fun `ArtworkImage does not leave previous chapter cover visible when next chapter artwork fails`() {
        clearArtworkMemoryCache()
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/missing.jpg") { exchange ->
            exchange.sendResponseHeaders(404, -1)
            exchange.close()
        }
        server.start()
        try {
            val source = ReviewTestLibrarySource(null)
            val chapter1Url = "http://127.0.0.1:${server.address.port}/chapter1.jpg"
            val chapter2Url = "http://127.0.0.1:${server.address.port}/missing.jpg"
            val bmp = Bitmap.createBitmap(128, 128, Bitmap.Config.ARGB_8888)
            val chapter1Entry = ArtworkEntry(bmp)
            // Cache the browse size so the large view shows it while looking up 512 px artwork.
            putArtworkMemory("${source.key}#$chapter1Url", 256, chapter1Entry)

            var currentUrl by mutableStateOf(chapter1Url)
            var observed: ArtworkEntry? = null
            compose.setContent {
                observed = rememberArtworkEntry(source, currentUrl, pixels = 512, direct = true)
            }
            compose.waitForIdle()
            assertSame("Chapter 1 should display its cached fallback", chapter1Entry, observed)

            // Switch to Chapter 2 whose fetch returns 404: must reset to null instead of leaving Chapter 1 visible
            currentUrl = chapter2Url
            compose.waitForIdle()
            assertNull("Failed Chapter 2 artwork must not leave Chapter 1 cover visible", observed)
        } finally {
            server.stop(0)
            clearArtworkMemoryCache()
        }
    }

    @Test
    fun `updatePlaybackTick ignores ticks for non-matching episodeId without mutating either flow`() {
        val app = ApplicationProvider.getApplicationContext<Application>()
        val model = AppModel(app)

        // When playback is null, tick is ignored and playbackProgress stays default
        assertFalse(
            model.updatePlaybackTick(
                episodeId = "ep-1", position = 42.0, duration = 600.0, chapterIndex = 0,
                artwork = null, playing = true, speed = 1.0f, buffering = false, error = false, sleep = null
            )
        )
        assertNull(model.playbackProgress.value.episodeId)
        assertEquals(0.0, model.playbackProgress.value.position, 0.0)

        val metadata = PlaybackMetadata(
            episodeId = "ep-1", subscriptionId = "sub-1", title = "Ep 1", podcast = "Show",
            audioUrl = "https://cdn.example.test/1.mp3", duration = 600.0,
            episodeArtwork = null, podcastArtwork = null, chapters = emptyList(),
            override = PlaybackSettingsOverride(), playedThreshold = 30.0
        )
        val ui = PlaybackUi(
            playlistId = DefaultPlaylistId, playlistName = "Default", metadata = metadata,
            position = 15.0, duration = 600.0, playing = true, speed = 1.0f,
            nextCount = 1, sleep = null, error = false, buffering = false
        )
        model.playback.value = ui
        model.playbackProgress.value = PlaybackProgress("ep-1", 15.0, 600.0)

        assertFalse(
            model.updatePlaybackTick(
                episodeId = "ep-old", position = 599.0, duration = 1200.0, chapterIndex = 3,
                artwork = "https://cdn.example.test/old.jpg", playing = false, speed = 2.0f,
                buffering = true, error = true, sleep = null
            )
        )
        assertEquals("ep-1", model.playbackProgress.value.episodeId)
        assertEquals(15.0, model.playbackProgress.value.position, 0.0)
        assertSame(ui, model.playback.value)
    }

    @Test
    fun playerDurationAppliesOnlyToItsEpisodeWhenKnown() {
        val loaded = MediaDuration("episode-a", 2239.5)
        assertEquals(2239.5, loaded.forEpisode("episode-a")!!, 0.0)
        assertNull(loaded.forEpisode("episode-b"))
        for (invalid in listOf(0.0, -1.0, Double.NaN, Double.POSITIVE_INFINITY)) {
            assertNull(loaded.copy(seconds = invalid).forEpisode("episode-a"))
        }
    }
}
