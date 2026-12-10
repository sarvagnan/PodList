package app.podlist

import app.podlist.data.DirectoryResult
import app.podlist.data.ImportSummary
import app.podlist.data.LibrarySource
import app.podlist.data.ParsedFeed
import app.podlist.data.RefreshSummary
import app.podlist.data.ServerAddress
import app.podlist.domain.Chapter
import app.podlist.domain.Subscription
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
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

class ArtworkImageTest {
    @Test fun `buckets pixel sizes and caps above 512`() {
        assertEquals(64, bucketArtworkPixels(0))
        assertEquals(64, bucketArtworkPixels(48))
        assertEquals(64, bucketArtworkPixels(64))
        assertEquals(96, bucketArtworkPixels(80))
        assertEquals(128, bucketArtworkPixels(105))
        assertEquals(128, bucketArtworkPixels(126))
        assertEquals(192, bucketArtworkPixels(144))
        assertEquals(256, bucketArtworkPixels(256))
        assertEquals(384, bucketArtworkPixels(336))
        assertEquals(384, bucketArtworkPixels(360))
        assertEquals(512, bucketArtworkPixels(400))
        assertEquals(512, bucketArtworkPixels(512))
        assertEquals(512, bucketArtworkPixels(1080))
    }

    @Test fun `server mode caps proxy size at 512 instead of falling back to raw publisher URL`() {
        val publisherUrl = "https://cdn.publisher.test/cover-3000.jpg"
        val server = ServerAddress.parse("https://podlist.test", false)
        val serverSource = FakeLibrarySource(server)
        assertEquals(server.artwork(publisherUrl, 128), artworkEndpoint(serverSource, publisherUrl, 105, direct = false))
        assertEquals(server.artwork(publisherUrl, 128), artworkEndpoint(serverSource, publisherUrl, 126, direct = false))
        assertEquals(server.artwork(publisherUrl, 384), artworkEndpoint(serverSource, publisherUrl, 336, direct = false))
        assertEquals(server.artwork(publisherUrl, 512), artworkEndpoint(serverSource, publisherUrl, 1080, direct = false))
        assertEquals(publisherUrl, artworkEndpoint(serverSource, publisherUrl, 128, direct = true))

        val standaloneSource = FakeLibrarySource(null)
        assertEquals(publisherUrl, artworkEndpoint(standaloneSource, publisherUrl, 128, direct = false))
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
                    singleFlight(inFlight, "same-podcast#128") {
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
}
