package app.podlist.data

import com.sun.net.httpserver.HttpServer
import org.junit.jupiter.api.Test
import java.io.ByteArrayInputStream
import java.net.InetSocketAddress
import java.util.zip.GZIPInputStream
import kotlin.test.*

class HttpTransportTest {
    @Test fun `decompresses gzip responses and negotiates safe gzip POST uploads only when server advertises gzip`() {
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        var advertiseGzip = false
        val seenAcceptEncodings = mutableListOf<String?>()
        val seenContentEncodings = mutableListOf<String?>()
        val receivedBodies = mutableListOf<String>()
        val receivedWireBytes = mutableListOf<Int>()

        server.createContext("/api/health") { exchange ->
            seenAcceptEncodings += exchange.requestHeaders.getFirst("Accept-Encoding")
            val json = """{"status":"ok","protocolVersion":8}""".toByteArray(Charsets.UTF_8)
            val compressed = gzipBytes(json)
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.responseHeaders.add("Content-Encoding", "gzip")
            if (advertiseGzip) exchange.responseHeaders.add("Accept-Encoding", "gzip, deflate")
            exchange.sendResponseHeaders(200, compressed.size.toLong())
            exchange.responseBody.use { it.write(compressed) }
        }
        server.createContext("/api/sync/push") { exchange ->
            val contentEncoding = exchange.requestHeaders.getFirst("Content-Encoding")
            seenContentEncodings += contentEncoding
            val wire = exchange.requestBody.use { it.readBytes() }
            receivedWireBytes += wire.size
            val decoded = if (contentEncoding.equals("gzip", ignoreCase = true)) {
                GZIPInputStream(ByteArrayInputStream(wire)).bufferedReader(Charsets.UTF_8).use { it.readText() }
            } else {
                wire.toString(Charsets.UTF_8)
            }
            receivedBodies += decoded
            val reply = """{"cursor":1,"accepted":1}""".toByteArray(Charsets.UTF_8)
            exchange.responseHeaders.add("Content-Type", "application/json")
            exchange.sendResponseHeaders(200, reply.size.toLong())
            exchange.responseBody.use { it.write(reply) }
        }
        server.createContext("/api/compat") { exchange ->
            val err = gzipBytes("""{"_tag":"UpdateRequired","minimumProtocolVersion":9}""".toByteArray(Charsets.UTF_8))
            exchange.responseHeaders.add("Content-Encoding", "gzip")
            exchange.sendResponseHeaders(426, err.size.toLong())
            exchange.responseBody.use { it.write(err) }
        }
        server.start()
        try {
            val transport = HttpTransport("http://127.0.0.1:${server.address.port}")
            val largeBody = """{"operations":[""" + (1..40).joinToString(",") {
                """{"id":"op-$it","deviceId":"dev","sequence":$it,"recordedAt":1000,"change":{"_tag":"SetStar","episodeId":"ep-$it","starred":true}}"""
            } + "]}"
            val smallBody = """{"operations":[]}"""
            assertTrue(largeBody.toByteArray().size >= GzipRequestThresholdBytes)
            assertTrue(smallBody.toByteArray().size < GzipRequestThresholdBytes)

            // 1. Gzipped response decompresses cleanly; server has NOT advertised Accept-Encoding yet.
            assertEquals("""{"status":"ok","protocolVersion":8}""", transport.request("GET", "/api/health", null))
            assertEquals(listOf<String?>("gzip"), seenAcceptEncodings)

            // 2. Older server: large POST stays uncompressed (safe against legacy servers).
            transport.request("POST", "/api/sync/push", largeBody)
            assertNull(seenContentEncodings.last())
            assertEquals(largeBody, receivedBodies.last())
            val plainSize = receivedWireBytes.last()

            // 3. Server advertises Accept-Encoding: gzip, deflate.
            advertiseGzip = true
            transport.request("GET", "/api/health", null)

            // 4. Small POST (< 1024 B) stays uncompressed.
            transport.request("POST", "/api/sync/push", smallBody)
            assertNull(seenContentEncodings.last())
            assertEquals(smallBody, receivedBodies.last())

            // 5. Large POST (>= 1024 B) is gzip-compressed with Content-Encoding: gzip!
            transport.request("POST", "/api/sync/push", largeBody)
            assertEquals("gzip", seenContentEncodings.last())
            assertEquals(largeBody, receivedBodies.last())
            assertTrue(receivedWireBytes.last() < plainSize / 3, "Expected >=3x compression, got ${receivedWireBytes.last()} vs $plainSize")

            // 6. Gzipped 426 error stream decodes cleanly into SyncCompatibilityFailure.
            val failure = assertFailsWith<SyncCompatibilityFailure> { transport.request("GET", "/api/compat", null) }
            assertEquals("UpdateRequired", failure._tag)
        } finally { server.stop(0) }
    }

    @Test fun `caches ETag responses for chapters and directory search and handles 304 Not Modified cleanly`() {
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        var chapterHits = 0
        var searchHits = 0
        var pullHits = 0
        server.createContext("/api/episodes/ep-1/chapters") { exchange ->
            chapterHits++
            if (exchange.requestHeaders.getFirst("If-None-Match") == "\"ch-v1\"") {
                exchange.sendResponseHeaders(304, -1)
                exchange.close()
                return@createContext
            }
            val body = """[{"start":0,"title":"Intro","artwork":null,"url":null}]""".toByteArray(Charsets.UTF_8)
            exchange.responseHeaders.add("ETag", "\"ch-v1\"")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        server.createContext("/api/directory/search") { exchange ->
            searchHits++
            if (exchange.requestHeaders.getFirst("If-None-Match") == "\"dir-v1\"") {
                exchange.sendResponseHeaders(304, -1)
                exchange.close()
                return@createContext
            }
            val body = """[{"title":"Show","author":"Host","feedUrl":"https://test/rss","artworkUrl":null,"source":"itunes"}]""".toByteArray(Charsets.UTF_8)
            exchange.responseHeaders.add("ETag", "\"dir-v1\"")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        server.createContext("/api/sync/pull") { exchange ->
            pullHits++
            assertNull(exchange.requestHeaders.getFirst("If-None-Match"))
            val body = """{"cursor":$pullHits,"snapshot":null,"operations":[]}""".toByteArray(Charsets.UTF_8)
            exchange.responseHeaders.add("ETag", "\"pull-v1\"")
            exchange.sendResponseHeaders(200, body.size.toLong())
            exchange.responseBody.use { it.write(body) }
        }
        server.start()
        try {
            val transport = HttpTransport("http://127.0.0.1:${server.address.port}")
            val ch1 = transport.request("GET", "/api/episodes/ep-1/chapters", null)
            val ch2 = transport.request("GET", "/api/episodes/ep-1/chapters", null)
            assertEquals(ch1, ch2)
            assertEquals(2, chapterHits)

            val dir1 = transport.request("GET", "/api/directory/search?q=systems", null)
            val dir2 = transport.request("GET", "/api/directory/search?q=systems", null)
            assertEquals(dir1, dir2)
            assertEquals(2, searchHits)

            // Sync pull is never cached by HttpTransport.
            assertContains(transport.request("GET", "/api/sync/pull?since=0", null), "\"cursor\":1")
            assertContains(transport.request("GET", "/api/sync/pull?since=0", null), "\"cursor\":2")
        } finally { server.stop(0) }
    }

    @Test fun `PublisherHttp sends Accept-Encoding gzip for feeds and decompresses gzipped RSS`() {
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        var acceptEncoding: String? = null
        server.createContext("/rss") { exchange ->
            acceptEncoding = exchange.requestHeaders.getFirst("Accept-Encoding")
            val compressed = gzipBytes("<rss><channel><title>Compressed Feed</title></channel></rss>".toByteArray(Charsets.UTF_8))
            exchange.responseHeaders.add("Content-Encoding", "gzip")
            exchange.sendResponseHeaders(200, compressed.size.toLong())
            exchange.responseBody.use { it.write(compressed) }
        }
        server.start()
        try {
            val response = PublisherHttp().get("http://127.0.0.1:${server.address.port}/rss", emptyMap())
            assertEquals("gzip", acceptEncoding)
            assertEquals("Compressed Feed", parseFeed(response.body).title)
        } finally { server.stop(0) }
    }
}
