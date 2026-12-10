package app.podlist

import android.app.Application
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import app.podlist.data.*
import app.podlist.domain.*
import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.CancellationException
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.ByteArrayOutputStream
import java.io.File
import java.net.InetSocketAddress
import java.time.Instant
import java.time.ZoneId
import java.util.Locale
import java.util.concurrent.Callable
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

private class ReviewTestLibrarySource(override val server: ServerAddress? = null) : LibrarySource {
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

    @Test
    fun `PodcastEpisodeIndex handles rapid concurrent filtering and cancellation without torn cache`() {
        val rows = (0 until 500).map { i ->
            val topic = when (i % 5) {
                0 -> "Quantum Physics"
                1 -> "Compose Rendering"
                2 -> "SQLite WAL"
                3 -> "Audio Chapters"
                else -> "Distributed Sync"
            }
            mapOf<String, Any?>(
                "id" to "ep-$i",
                "guid" to "guid-$i",
                "title" to "$topic #$i",
                "description" to "Detailed notes about $topic episode $i",
            )
        }
        val index = PodcastEpisodeIndex(rows)
        val queries = listOf(
            "q", "qu", "qua", "quantum", "quantum #10",
            "c", "co", "com", "compose", "sqlite", "wal", "chapters", "sync", ""
        )
        val expectedByQuery = queries.associateWith { q -> filterPodcastEpisodes(rows, q).map { it["id"] } }

        val pool = Executors.newFixedThreadPool(8)
        try {
            val tasks = (0 until 8).map { worker ->
                pool.submit(Callable {
                    repeat(60) { step ->
                        val q = queries[(worker * 7 + step) % queries.size]
                        val display = index.filter(q)
                        assertEquals("Mismatch for '$q'", expectedByQuery[q], display.rows.map { it["id"] })
                        assertEquals(display.rows.size + 1, display.keys.size)
                        assertEquals("header", display.keys.first())
                    }
                })
            }
            tasks.forEach { it.get() }
        } finally {
            pool.shutdownNow()
        }

        // Cancelled filter must not publish its result to lastCache
        val valid = index.filter("quantum")
        assertTrue(valid.rows.isNotEmpty())
        try {
            index.filter("sqlite") { throw CancellationException("cancelled before publish") }
            fail("Expected CancellationException")
        } catch (_: CancellationException) {
            // expected
        }
        val refined = index.filter("quantum #10")
        assertEquals(expectedByQuery["quantum #10"], refined.rows.map { it["id"] })
    }

    @Test
    fun `PodcastEpisodeIndex namespaces episode keys so guid header or empty never collides`() {
        val rows = listOf(
            mapOf<String, Any?>("id" to "id-1", "guid" to "header", "title" to "Header Episode", "description" to ""),
            mapOf<String, Any?>("id" to "id-2", "guid" to "empty", "title" to "Empty Episode", "description" to ""),
        )
        val index = PodcastEpisodeIndex(rows)
        assertEquals(listOf("header", "ep:header", "ep:empty"), index.fullDisplay.keys)
        assertEquals(index.fullDisplay.keys.size, index.fullDisplay.keys.toSet().size)

        val filtered = index.filter("header")
        assertEquals(listOf("header", "ep:header"), filtered.keys)
        assertEquals(2, filtered.keys.toSet().size)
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

    @Test
    fun `ShowNotes cache is byte-bounded and bypasses oversized entries`() {
        clearShowNotesCache()
        val typography = Typography()
        val links = TextLinkStyles()

        val small = "<p>Small episode note</p>"
        formatShowNotes(small, typography, links)
        val sizeAfterSmall = showNotesCacheSizeBytes()
        assertTrue(sizeAfterSmall > 0)

        // Oversized (> 128 KiB) entry parses accurately and bypasses the cache without evicting small
        val huge = "<p>" + "a".repeat(80_000) + "</p>"
        val parsedHuge = formatShowNotes(huge, typography, links)
        assertEquals(80_000, parsedHuge.text.length)
        assertEquals(sizeAfterSmall, showNotesCacheSizeBytes())

        // Filling with many 20KB notes keeps total cache strictly within 4 MiB
        for (i in 0 until 150) {
            val medium = "<p>Note #$i " + "word ".repeat(2_000) + "</p>"
            formatShowNotes(medium, typography, links)
        }
        assertTrue("Expected cache <= 4 MiB, got ${showNotesCacheSizeBytes()}", showNotesCacheSizeBytes() <= 4 * 1024 * 1024)
        clearShowNotesCache()
    }

    @Test
    fun `artworkByIdentity stays strictly synchronized with LRU cache across concurrent evictions`() {
        clearArtworkMemoryCache()
        val pool = Executors.newFixedThreadPool(4)
        try {
            // Each 512x512 ARGB_8888 bitmap is 1 MiB; inserting 40 entries forces heavy eviction past 16 MiB
            val tasks = (0 until 4).map { worker ->
                pool.submit(Callable {
                    for (i in 0 until 10) {
                        val bmp = Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888)
                        val id = "id-${worker * 10 + i}"
                        putArtworkMemory(id, 512, ArtworkEntry(bmp))
                        // Also exercise replacement on an existing key
                        if (i % 3 == 0) {
                            val replacement = Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888)
                            putArtworkMemory(id, 512, ArtworkEntry(replacement))
                        }
                    }
                })
            }
            tasks.forEach { it.get() }
        } finally {
            pool.shutdownNow()
        }

        val (lruCount, indexedCount) = artworkMemoryCacheStats()
        assertTrue("Expected LRU eviction to cap entries <= 16, got $lruCount", lruCount in 1..16)
        assertEquals("Evicted bitmaps must not remain in artworkByIdentity", lruCount, indexedCount)
        clearArtworkMemoryCache()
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

            // Initial fetch populates both memory cache and disk WebP file
            assertNotNull(fetchArtwork(context, source, url, CarArtworkProvider.BrowsePixels))
            val diskFile = artworkCacheFile(context, source, url, CarArtworkProvider.BrowsePixels)
            assertTrue(diskFile.exists())
            assertNotNull(cachedArtwork(identity, CarArtworkProvider.BrowsePixels))
            assertEquals(1, hits.get())

            // Evict disk file while memory cache stays warm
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
    @org.robolectric.annotation.GraphicsMode(org.robolectric.annotation.GraphicsMode.Mode.NATIVE)
    fun `decodeArtwork preserves JPEG EXIF orientation for little-endian and big-endian headers`() {
        val raw = Bitmap.createBitmap(100, 200, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(raw)
        val paint = Paint()
        paint.color = Color.RED
        canvas.drawRect(0f, 0f, 100f, 100f, paint)
        paint.color = Color.BLUE
        canvas.drawRect(0f, 100f, 100f, 200f, paint)
        val plainJpeg = ByteArrayOutputStream().use { out ->
            raw.compress(Bitmap.CompressFormat.JPEG, 95, out)
            out.toByteArray()
        }
        raw.recycle()

        fun withExifOrientation(jpeg: ByteArray, orientation: Int, littleEndian: Boolean): ByteArray {
            val app1Payload = ByteArrayOutputStream().apply {
                write("Exif\u0000\u0000".toByteArray(Charsets.US_ASCII))
                if (littleEndian) {
                    write(byteArrayOf('I'.code.toByte(), 'I'.code.toByte(), 0x2A, 0x00, 0x08, 0x00, 0x00, 0x00))
                    // 1 IFD entry: tag 0x0112, type SHORT (3), count 1, value = orientation
                    write(byteArrayOf(0x01, 0x00))
                    write(byteArrayOf(0x12, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, orientation.toByte(), 0x00, 0x00, 0x00))
                } else {
                    write(byteArrayOf('M'.code.toByte(), 'M'.code.toByte(), 0x00, 0x2A, 0x00, 0x00, 0x00, 0x08))
                    write(byteArrayOf(0x00, 0x01))
                    write(byteArrayOf(0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, orientation.toByte(), 0x00, 0x00))
                }
                write(byteArrayOf(0x00, 0x00, 0x00, 0x00)) // next IFD offset = 0
            }.toByteArray()
            val segLen = app1Payload.size + 2
            return ByteArrayOutputStream().apply {
                write(jpeg, 0, 2) // SOI FF D8
                write(0xFF)
                write(0xE1)
                write((segLen ushr 8) and 0xFF)
                write(segLen and 0xFF)
                write(app1Payload)
                write(jpeg, 2, jpeg.size - 2)
            }.toByteArray()
        }

        assertEquals(1, readJpegExifOrientation(plainJpeg))
        for (littleEndian in listOf(true, false)) {
            val rotatedJpeg = withExifOrientation(plainJpeg, orientation = 6, littleEndian = littleEndian)
            assertEquals(6, readJpegExifOrientation(rotatedJpeg))
            val decoded = decodeArtwork(rotatedJpeg, 256)
            assertNotNull(decoded)
            // Original was 100x200; 90 deg CW rotation swaps to 200x100
            assertEquals(200, decoded!!.width)
            assertEquals(100, decoded.height)
            // Original top (red) rotates 90 deg CW to the right half; bottom (blue) rotates to the left half
            val rightPixel = decoded.getPixel(175, 50)
            val leftPixel = decoded.getPixel(25, 50)
            assertTrue(
                "Expected right half red (config=${decoded.config}, plainSize=${plainJpeg.size}, rotSize=${rotatedJpeg.size}, left=${Integer.toHexString(leftPixel)}, right=${Integer.toHexString(rightPixel)})",
                Color.red(rightPixel) > 180 && Color.blue(rightPixel) < 80
            )
            assertTrue("Expected left half blue, got ${Integer.toHexString(leftPixel)}", Color.blue(leftPixel) > 180 && Color.red(leftPixel) < 80)
            decoded.recycle()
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
            // Cache chapter 1 at a different bucket (64) so rememberArtworkEntry renders via produceState fallback (not immediate)
            putArtworkMemory("${source.key}#$chapter1Url", 64, chapter1Entry)

            var currentUrl by mutableStateOf(chapter1Url)
            var observed: ArtworkEntry? = null
            compose.setContent {
                observed = rememberArtworkEntry(source, currentUrl, pixels = 256, direct = true)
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
    fun `ScreenData defensively copies caller collections so episodes and episodesById cannot diverge`() {
        val row1 = mutableMapOf<String, Any?>("id" to "ep-1", "title" to "First")
        val episodes = mutableListOf<Row>(row1)
        val subscriptions = mutableListOf<Row>(mutableMapOf("id" to "sub-1", "title" to "Show", "unsubscribed_at" to null))
        val positions = mutableMapOf("ep-1" to 12.0)

        val data = ScreenData(
            state = State.initial(),
            subscriptions = subscriptions,
            episodes = episodes,
            hasState = true,
            hasLibrary = true,
            episodePositions = positions,
        )
        assertEquals("First", data.episodesById["ep-1"]?.get("title"))

        // Mutate caller-owned lists, maps, and row entries
        episodes.add(mapOf("id" to "ep-2", "title" to "Second"))
        row1["title"] = "Mutated"
        subscriptions.clear()
        positions["ep-1"] = 999.0

        assertEquals(1, data.episodes.size)
        assertEquals("First", data.episodes.single()["title"])
        assertEquals("First", data.episodesById["ep-1"]?.get("title"))
        assertNull(data.episodesById["ep-2"])
        assertEquals(1, data.subscriptions.size)
        assertEquals(12.0, data.episodePositions["ep-1"])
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

        // Load ep-1 as active playback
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

        // Stale tick for ep-old must not mutate playbackProgress OR playback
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
    fun `dateTimeCache includes current local year across Dec 31 to Jan 1 rollover and nextTrashExpiryAt finds earliest deadline`() {
        val prevLocale = Locale.getDefault()
        Locale.setDefault(Locale.US)
        try {
            val dec31 = java.time.ZonedDateTime.of(2025, 12, 31, 12, 30, 0, 0, ZoneId.systemDefault()).toInstant().toEpochMilli()
            val formattedIn2025 = dateTime(dec31, currentYear = 2025)
            val formattedIn2026 = dateTime(dec31, currentYear = 2026)
            assertFalse("Same-year formatting should omit 2025: $formattedIn2025", formattedIn2025.contains("2025"))
            assertTrue("After Jan 1 rollover, formatting must include 2025: $formattedIn2026", formattedIn2026.contains("2025"))
        } finally {
            Locale.setDefault(prevLocale)
        }

        val dayMs = 86_400_000L
        val base = 1_800_000_000_000L
        val p1 = Playlist("p1", "Soon", false, true, emptyList(), null, emptyList(), emptyList())
        val p2 = Playlist("p2", "Later", false, true, emptyList(), null, emptyList(), emptyList())
        val state = State.initial().copy(
            trashDays = 7L,
            trash = listOf(
                TrashedPlaylist(p2, deletedAt = base - 2 * dayMs),
                TrashedPlaylist(p1, deletedAt = base - 6 * dayMs),
            )
        )
        val earliest = nextTrashExpiryAt(state, base)
        assertEquals(base + dayMs + 1L, earliest)
        assertEquals(2, PlaylistRules.availableTrash(state, base).size)
        assertEquals(1, PlaylistRules.availableTrash(state, earliest!!).size)
        assertEquals("p2", PlaylistRules.availableTrash(state, earliest).single().playlist.id)
    }
}
