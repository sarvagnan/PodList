@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import android.net.Uri
import androidx.media3.common.C
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.Closeable
import java.io.File
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

private const val MB = 1024 * 1024

/** A loopback host that supports ranges and records the first byte of each request. */
private class AudioHost(@Volatile var audio: ByteArray, @Volatile var etag: String? = "\"one\"") : Closeable {
    private val socket = ServerSocket(0, 50, InetAddress.getLoopbackAddress())
    val requests = CopyOnWriteArrayList<Long>()
    val url = "http://127.0.0.1:${socket.localPort}/episode.mp3"
    init {
        thread(isDaemon = true) {
            while (!socket.isClosed) {
                val client = runCatching { socket.accept() }.getOrNull() ?: break
                thread(isDaemon = true) { runCatching { client.use { connection ->
                    val lines = generateSequence(connection.getInputStream().bufferedReader()::readLine).takeWhile { it.isNotEmpty() }.toList()
                    val range = lines.find { it.startsWith("Range:", true) }?.substringAfter("bytes=")?.split('-')
                    val body = audio
                    val from = range?.get(0)?.toInt() ?: 0
                    val to = range?.get(1)?.toIntOrNull()?.coerceAtMost(body.size - 1) ?: (body.size - 1)
                    requests += from.toLong()
                    val status = if (range == null) "200 OK" else "206 Partial Content\r\nContent-Range: bytes $from-$to/${body.size}"
                    connection.getOutputStream().apply {
                        write("HTTP/1.1 $status\r\nContent-Length: ${to - from + 1}\r\n${etag?.let { "ETag: $it\r\n" }.orEmpty()}Connection: close\r\n\r\n".toByteArray())
                        write(body, from, to - from + 1)
                        flush()
                    }
                } } }
            }
        }
    }
    override fun close() = socket.close()
}

@RunWith(RobolectricTestRunner::class)
class StreamCacheTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val streams = File(context.cacheDir, "streams")
    private var free = 10_000L * MB
    private val cache = StreamCache(context, DefaultHttpDataSource.Factory(), { free })
    private val audio = ByteArray(6 * MB) { (it * 31 + it / 251).toByte() }
    private val host = AudioHost(audio)
    private val key = checkNotNull(cache.key("library", host.url, 1))

    @After fun close() { host.close(); runCatching { cache.release() } }

    private fun read(from: Int, length: Int, key: String? = this.key): ByteArray {
        val source = cache.createDataSource()
        return try {
            source.open(DataSpec.Builder().setUri(host.url).setPosition(from.toLong()).setLength(length.toLong()).setKey(key).build())
            val out = ByteArray(length)
            var at = 0
            while (at < length) {
                val count = source.read(out, at, length - at)
                if (count == C.RESULT_END_OF_INPUT) break
                at += count
            }
            assertEquals(length, at)
            out
        } finally { source.close() }
    }

    @Test fun seekingBackReusesTheAudioAlreadyStreamed() {
        assertArrayEquals(audio.copyOfRange(0, 4 * MB), read(0, 4 * MB))
        val before = host.requests.size
        // Ten minutes back to five at 128 kbps is about this far.
        assertArrayEquals(audio.copyOfRange(2 * MB, 3 * MB), read(2 * MB, MB))
        assertEquals("No request for audio already on disk", before, host.requests.size)
        read(3 * MB, 2 * MB)
        assertEquals("Only the missing part is fetched", listOf(4L * MB), host.requests.drop(before))
    }

    @Test fun librariesUpdatesAndAddressesNeverShareAudio() {
        val keys = listOf(key, cache.key("other", host.url, 1), cache.key("library", host.url, 2), cache.key("library", host.url + "?a", 1))
        assertEquals(4, keys.toSet().size)
        assertTrue(keys.all { it != null && "127.0.0.1" !in it })
        assertNull("Local files need no cache", cache.key("library", Uri.fromFile(File("/a")).toString(), 1))
        read(0, MB)
        val before = host.requests.size
        read(0, MB, keys[1])
        assertEquals(before + 1, host.requests.size)
    }

    @Test fun clearingForgetsEverythingAndReleaseDeletesTheFiles() {
        read(0, MB)
        assertTrue(cache.bytes >= MB)
        cache.clear()
        assertEquals(0L, cache.bytes)
        val before = host.requests.size
        read(0, MB)
        assertEquals(before + 1, host.requests.size)
        cache.release()
        assertTrue(streams.listFiles().orEmpty().isEmpty())
    }

    @Test fun aNewServiceDeletesWhatACrashedProcessLeft() {
        val left = File(streams, "left").apply { mkdirs(); resolve("0.0.1.v3.exo").writeText("old") }
        read(0, MB)
        cache.deleteEarlier()
        assertFalse(left.exists())
        assertTrue(cache.cachedBytes(key) >= MB)
    }

    @Test fun aHostThatChangesTheAudioIsNeverSpliced() {
        read(0, MB)
        host.audio = audio.reversedArray()
        host.etag = "\"two\""
        assertThrows(IOException::class.java) { read(MB / 2, MB) }
        assertEquals(0L, cache.cachedBytes(key))
        // The player's retry gets one consistent response, from the host alone.
        assertArrayEquals(host.audio.copyOfRange(MB / 2, MB), read(MB / 2, MB / 2))
        assertEquals(0L, cache.cachedBytes(key))
    }

    @Test fun lowStorageStreamsWithoutWritingOrPrefetching() {
        free = 100L * MB
        assertArrayEquals(audio.copyOfRange(0, MB), read(0, MB))
        val before = host.requests.size
        cache.prefetch(host.url, key, 0.0, 60.0)
        assertEquals(before, host.requests.size)
        assertEquals(0L, cache.bytes)
    }

    @Test fun prefetchingFetchesOnlyTheStartAndPlaybackThenUsesIt() {
        cache.prefetch(host.url, key, 0.0, 60.0)
        assertEquals(2L * MB, cache.cachedBytes(key))
        val before = host.requests.size
        assertArrayEquals(audio.copyOfRange(0, 2 * MB), read(0, 2 * MB))
        assertEquals(before, host.requests.size)
    }

    @Test fun playbackOpeningAPrefetchedMp3GetsTheWholeLengthForSeeking() {
        cache.prefetch(host.url, key, 0.0, null)
        val before = host.requests.size
        for (start in listOf(0L, 100_000L)) {
            val source = cache.createDataSource()
            try {
                val spec = DataSpec.Builder().setUri(host.url).setPosition(start).setKey(key).build()
                assertEquals(audio.size - start, source.open(spec))
            } finally { source.close() }
        }
        assertEquals(before, host.requests.size)
    }

    @Test fun prefetchingAResumedEntryFetchesItsHeaderAndPosition() {
        cache.prefetch(host.url, key, 30.0, 60.0)
        assertEquals(listOf(0L, 3L * MB - MB / 8), host.requests.toList())
        assertEquals(MB / 2 + 2L * MB, cache.cachedBytes(key))
    }

    @Test fun prefetchingWaitsWhileThePlayerIsLoading() {
        cache.playbackPriorities.add(C.PRIORITY_PLAYBACK)
        val work = thread { runCatching { cache.prefetch(host.url, key, 0.0, 60.0) } }
        Thread.sleep(200)
        assertTrue(host.requests.isEmpty())
        cache.playbackPriorities.remove(C.PRIORITY_PLAYBACK)
        work.join(10_000)
        assertFalse(work.isAlive)
        assertEquals(2L * MB, cache.cachedBytes(key))
    }

    @Test fun limitsAndRangesStayBounded() {
        assertEquals(200L * MB, streamCacheLimit(64_000L * MB))
        assertEquals(50L * MB, streamCacheLimit(1_000L * MB))
        assertEquals(0L, streamCacheLimit(0))
        assertEquals(listOf(0L to 1L * MB), prefetchRanges(0.0, 60.0, 1L * MB))
        assertEquals("Without a length there is nowhere to aim", 1, prefetchRanges(30.0, 60.0, null).size)
        assertEquals(1, prefetchRanges(90.0, 60.0, 6L * MB).size)
        for (start in listOf(1.0, 30.0, 59.9)) for ((from, length) in prefetchRanges(start, 60.0, 6L * MB)) {
            assertTrue(from >= 0 && length > 0 && from + length <= 6L * MB)
        }
    }

    @Test fun identityComparesOnlyStrongValidatorsAndTheWholeLength() {
        assertEquals("\"a\"" to 900L, streamIdentity(mapOf("etag" to listOf("\"a\""), "Content-Range" to listOf("bytes 5-9/900"), "Content-Length" to listOf("5"))))
        assertEquals("Mon" to 900L, streamIdentity(mapOf("ETag" to listOf("W/\"a\""), "Last-Modified" to listOf("Mon"), "Content-Length" to listOf("900"))))
        assertNull(streamIdentity(mapOf("Content-Type" to listOf("audio/mpeg"))))
    }
}
