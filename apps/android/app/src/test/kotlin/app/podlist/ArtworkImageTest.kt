package app.podlist

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.test.core.app.ApplicationProvider
import app.podlist.data.DirectoryResult
import app.podlist.data.ImportSummary
import app.podlist.data.LibrarySource
import app.podlist.data.ParsedFeed
import app.podlist.data.RefreshSummary
import app.podlist.data.ServerAddress
import app.podlist.domain.Chapter
import app.podlist.domain.Subscription
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

private class FakeLibrarySource(override val server: ServerAddress?) : LibrarySource {
    override val key: String = server?.origin ?: "standalone"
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
class ArtworkImageTest {
    @Test fun `server mode caps proxy size at 512 instead of falling back to raw publisher URL`() {
        val publisherUrl = "https://cdn.publisher.test/cover-3000.jpg"
        val server = ServerAddress.parse("https://podlist.test", false)
        val serverSource = FakeLibrarySource(server)
        assertEquals(server.artwork(publisherUrl, 256), artworkEndpoint(serverSource, publisherUrl, 105, direct = false))
        assertEquals(server.artwork(publisherUrl, 256), artworkEndpoint(serverSource, publisherUrl, 256, direct = false))
        assertEquals(server.artwork(publisherUrl, 512), artworkEndpoint(serverSource, publisherUrl, 257, direct = false))
        assertEquals(server.artwork(publisherUrl, 512), artworkEndpoint(serverSource, publisherUrl, 1080, direct = false))
        assertEquals(publisherUrl, artworkEndpoint(serverSource, publisherUrl, 128, direct = true))

        val standaloneSource = FakeLibrarySource(null)
        assertEquals(publisherUrl, artworkEndpoint(standaloneSource, publisherUrl, 128, direct = false))
    }

    @Test fun `browse artwork reuses a warm image and decodes a cold 512 file at 256 pixels`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val source = FakeLibrarySource(null)
        val url = "https://cdn.publisher.test/already-held.webp"
        val large = ArtworkEntry(Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888))
        val largeFile = artworkCacheFile(context, source, url, 512)
        val smallFile = artworkCacheFile(context, source, url, 256)
        clearArtworkMemoryCache()
        try {
            putArtworkMemory("${source.key}#$url", 512, large)
            assertSame(large, fetchArtworkEntry(context, source, url, 256))
            assertEquals(largeFile, ensureArtworkCacheFile(context, source, url, 512))
            clearArtworkMemoryCache()

            val browse = checkNotNull(fetchArtworkEntry(context, source, url, 256))
            assertEquals(256, browse.bitmap.width)
            assertEquals(256, browse.bitmap.height)
            assertSame(browse, cachedArtwork("${source.key}#$url", 256))
            assertNull(cachedArtwork("${source.key}#$url", 512))
            assertEquals(largeFile, ensureArtworkCacheFile(context, source, url, 256))
            assertTrue(!smallFile.exists())
        } finally {
            clearArtworkMemoryCache()
            largeFile.delete()
            smallFile.delete()
        }
    }

    @Test fun `browse artwork reuses a legacy 384 pixel proxy file without a new disk copy`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val server = ServerAddress.parse("https://podlist.test", false)
        val source = FakeLibrarySource(server)
        val url = "https://cdn.publisher.test/legacy-cover.webp"
        val smallFile = artworkCacheFile(context, source, url, 256)
        val legacyFile = File(smallFile.parentFile, sha256Hex("${server.artwork(url, 384)}#384"))
        clearArtworkMemoryCache()
        try {
            legacyFile.parentFile!!.mkdirs()
            val legacy = Bitmap.createBitmap(384, 384, Bitmap.Config.ARGB_8888)
            legacyFile.outputStream().use { assertTrue(legacy.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it)) }

            val browse = checkNotNull(fetchArtworkEntry(context, source, url, 256))
            assertEquals(256, browse.bitmap.width)
            assertEquals(256, browse.bitmap.height)
            assertEquals(legacyFile, ensureArtworkCacheFile(context, source, url, 256))
            assertTrue(!smallFile.exists())
        } finally {
            clearArtworkMemoryCache()
            legacyFile.delete()
            smallFile.delete()
        }
    }

    @Test fun `system Now Playing prefers readable cached 512 pixel artwork`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val server = ServerAddress.parse("https://podlist.test", false)
        val source = FakeLibrarySource(server)
        val url = "https://cdn.publisher.test/now-playing.webp"
        val largeFile = artworkCacheFile(context, source, url, 512)
        val smallFile = artworkCacheFile(context, source, url, 256)
        try {
            smallFile.parentFile!!.mkdirs()
            val small = Bitmap.createBitmap(256, 256, Bitmap.Config.ARGB_8888)
            smallFile.outputStream().use { assertTrue(small.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it)) }
            assertEquals(Uri.parse(server.artwork(url, 512)), nowPlayingArtworkUri(context, source, url))

            val large = Bitmap.createBitmap(512, 512, Bitmap.Config.ARGB_8888)
            largeFile.outputStream().use { assertTrue(large.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it)) }
            val local = nowPlayingArtworkUri(context, source, url)
            assertEquals("content", local.scheme)
            val decoded = context.contentResolver.openInputStream(local).use { BitmapFactory.decodeStream(it) }
            assertEquals(512, decoded.width)
            assertEquals(512, decoded.height)
        } finally {
            largeFile.delete()
            smallFile.delete()
        }
    }

    @Test fun `singleFlight deduplicates fifteen concurrent callers into one fetch`() {
        val inFlight = ConcurrentHashMap<String, CompletableFuture<String>>()
        val calls = AtomicInteger(0)
        val start = CountDownLatch(1)
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val pool = Executors.newFixedThreadPool(15)
        try {
            val futures = (1..15).map {
                pool.submit<String> {
                    start.await()
                    singleFlight(inFlight, "same-podcast#256") {
                        calls.incrementAndGet()
                        entered.countDown()
                        release.await()
                        "decoded-bitmap"
                    }
                }
            }
            start.countDown()
            entered.await()
            Thread.sleep(50)
            release.countDown()
            val results = futures.map { it.get() }
            assertEquals(1, calls.get())
            assertTrue(results.all { it == "decoded-bitmap" })
            assertTrue(inFlight.isEmpty())
        } finally {
            pool.shutdownNow()
        }
    }

    @Test fun `without a server a picture inside audio is read from its bytes at the publisher`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val picture = java.io.ByteArrayOutputStream().also { Bitmap.createBitmap(600, 600, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
        val audio = ByteArray(1_000) + picture + ByteArray(1_000)
        val ranges = mutableListOf<String>()
        val publisher = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        publisher.createContext("/") { exchange ->
            ranges += exchange.requestHeaders.getFirst("Range")
            val (first, last) = ranges.last().removePrefix("bytes=").split("-").map { it.toInt() }
            exchange.sendResponseHeaders(206, (last - first + 1).toLong())
            exchange.responseBody.use { it.write(audio, first, last - first + 1) }
        }
        publisher.start()
        val url = "http://127.0.0.1:${publisher.address.port}/audio.mp3#podlist-picture=1000-${999 + picture.size}"
        val source = FakeLibrarySource(null)
        clearArtworkMemoryCache()
        try {
            // A controller would play the whole audio for this address: only the app can take it out.
            assertEquals(CarArtworkProvider.uri(context, url, 512), nowPlayingArtworkUri(context, source, url))
            assertEquals(512, checkNotNull(fetchArtworkEntry(context, source, url, 512)).bitmap.width)
            assertEquals(listOf("bytes=1000-${999 + picture.size}"), ranges)
        } finally {
            publisher.stop(0)
            clearArtworkMemoryCache()
            artworkCacheFile(context, source, url, 512).delete()
        }
    }
}
