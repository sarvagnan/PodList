package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.json.*
import java.util.Base64
import java.nio.file.Files
import java.nio.file.Path
import org.junit.jupiter.api.Test
import kotlin.test.*

private fun id3(version: Int): ByteArray {
    fun size(n: Int): ByteArray = if (version == 4) byteArrayOf((n shr 21 and 127).toByte(), (n shr 14 and 127).toByte(), (n shr 7 and 127).toByte(), (n and 127).toByte())
        else byteArrayOf((n ushr 24).toByte(), (n ushr 16).toByte(), (n ushr 8).toByte(), n.toByte())
    fun frame(id: String, body: ByteArray) = id.toByteArray() + size(body.size) + byteArrayOf(0, 0) + body
    val title = frame("TIT2", byteArrayOf(3) + "Chapter café".toByteArray())
    val chap = frame("CHAP", "ch1".toByteArray() + byteArrayOf(0, 0, 0, 3, -24) + ByteArray(12) + title)
    // Both fixture tags are small enough for syncsafe and big-endian sizes to agree.
    return "ID3".toByteArray() + byteArrayOf(version.toByte(), 0, 0) + size(chap.size) + chap
}
private val connectedEpisode = Episode("e", "s", "g", "Episode", "", 0, 100.0, "https://test/audio", null, emptyList(), null)
/** A connected source over one Episode, counting requests to the server's Chapters endpoint. */
private fun connected(serverChapters: () -> String, block: (LocalDatabase, ServerLibrary, () -> Int) -> Unit) =
    LocalDatabase(":memory:").use { db ->
        db.ensureState()
        db.upsertLibrary(listOf(Subscription("s", "https://test/rss", "Show", null, null, null, 0, null, null, PlaybackSettingsOverride())), listOf(connectedEpisode))
        var requests = 0
        val library = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { _, path, _ ->
            assertEquals("/api/episodes/e/chapters", path)
            requests++
            serverChapters()
        })
        block(db, library, { requests })
    }
private fun withStored(bytes: ByteArray, block: (java.io.File) -> Unit) {
    val stored = Files.createTempFile("podlist-download-", ".audio").toFile()
    try { stored.writeBytes(bytes); block(stored) } finally { stored.delete() }
}
private val serverChapter = """[{"start":0,"title":"Server chapter","artwork":null,"url":null}]"""
private fun fetchedAt(db: LocalDatabase) = db.query("SELECT chapters_fetched_at FROM episode").single()["chapters_fetched_at"]
class Id3ChaptersTest {
    @Test fun `shared ID3 chapter probes`() {
        val file = Path.of(System.getProperty("podlist.protocol"), "id3-chapters.json")
        for (value in ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject.getValue("cases").jsonArray) {
            val row = value.jsonObject
            val bytes = Base64.getDecoder().decode(row.getValue("base64").jsonPrimitive.content)
            val name = row.getValue("name").jsonPrimitive.content
            // Never some of the Chapters: a tag that is cut off isn't an answer.
            if (name.startsWith("truncated")) assertFails(name) { readId3Tag(bytes, "https://test/audio") }
            else assertEquals(ProtocolJson.decodeFromJsonElement<List<Chapter>>(row.getValue("chapters")), readId3Tag(bytes, "https://test/audio").chapters, name)
        }
    }
    @Test fun `missing JSON falls back to bounded publisher audio and caches the result`() {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val requests = mutableListOf<Pair<String, Map<String, String>>>()
            val library = DeviceLibrary(db, PublisherTransport { url, headers ->
                requests += url to headers
                if (url.endsWith("rss")) PublisherResponse(200, "<rss><channel><title>S</title><item><enclosure url='https://test/audio'/></item></channel></rss>")
                else PublisherResponse(206, "", bytes = id3(4))
            })
            library.subscribe("https://test/rss")
            val episode = db.query("SELECT id FROM episode").single()["id"] as String
            assertEquals("Chapter café", library.chapters(episode).single().title)
            assertEquals("bytes=0-${Id3InitialProbeBytes - 1}", requests.last().second["Range"])
            library.chapters(episode)
            assertEquals(2, requests.size)
        }
    }
    @Test fun `a download answers for the audio without a publisher request`() {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val requests = mutableListOf<String>()
            val library = DeviceLibrary(db, PublisherTransport { url, _ ->
                requests += url
                if (url.endsWith("rss")) PublisherResponse(200, "<rss><channel><title>S</title><item><enclosure url='https://test/audio'/></item></channel></rss>")
                else PublisherResponse(206, "", bytes = id3(4))
            })
            library.subscribe("https://test/rss")
            val episode = db.query("SELECT id FROM episode").single()["id"] as String
            val stored = Files.createTempFile("podlist-download-", ".audio").toFile()
            try {
                stored.writeBytes(id3(3) + ByteArray(64))
                assertEquals("Chapter café", library.chapters(episode, stored).single().title)
                assertEquals(listOf("https://test/rss"), requests)
                assertNotNull(db.query("SELECT chapters_fetched_at FROM episode").single()["chapters_fetched_at"])
            } finally { stored.delete() }
        }
    }

    @Test fun `connected stored file with Chapters answers without the server`() = connected({ serverChapter }) { db, library, requests ->
        withStored(id3(3) + ByteArray(64)) { stored ->
            assertEquals("Chapter café", library.chapters("e", stored).single().title)
            assertEquals(0, requests())
            assertNotNull(fetchedAt(db))
        }
    }
    @Test fun `connected saved Chapters answer without the file or the server`() = connected({ serverChapter }) { db, library, requests ->
        val saved = """[{"start":0,"title":"Saved","artwork":{"url":"https://publisher/art.png"},"url":"https://publisher/link"}]"""
        db.execute("UPDATE episode SET chapters = ? WHERE id = 'e'", listOf(saved))
        withStored(id3(3) + ByteArray(64)) { stored ->
            assertEquals("https://publisher/art.png", library.chapters("e", stored).single().artwork?.url)
            assertEquals(0, requests())
            assertEquals(ProtocolJson.decodeFromString<List<Chapter>>(saved), ProtocolJson.decodeFromString(db.query("SELECT chapters FROM episode").single()["chapters"] as String))
        }
    }
    @Test fun `connected streamed lookup asks the server once`() = connected({ serverChapter }) { db, library, requests ->
        assertEquals("Server chapter", library.chapters("e", null).single().title)
        assertEquals(1, requests())
        assertNotNull(fetchedAt(db))
    }
    @Test fun `catalogue sync keeps Chapters read from the file until the audio is replaced`() = connected({ "[]" }) { db, library, _ ->
        withStored(id3(3) + ByteArray(64)) { stored -> library.chapters("e", stored) }
        fun chapters() = ProtocolJson.decodeFromString<List<Chapter>>(db.query("SELECT chapters FROM episode").single()["chapters"] as String)
        // A feed edit resends the Episode without Chapters: the server never learned the file's.
        db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(title = "Edited")))
        assertEquals("Chapter café", chapters().single().title)
        assertNotNull(fetchedAt(db))
        db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(audioUpdatedAt = 100)))
        assertTrue(chapters().isEmpty())
        assertNull(fetchedAt(db))
    }
    @Test fun `connected stored file without Chapters asks the server once`() = connected({ serverChapter }) { db, library, requests ->
        withStored(ByteArray(64)) { stored ->
            assertEquals("Server chapter", library.chapters("e", stored).single().title)
            assertEquals(1, requests())
            assertNotNull(fetchedAt(db))
        }
    }
    @Test fun `connected definite none is saved as fetched`() = connected({ "[]" }) { db, library, requests ->
        withStored(ByteArray(64)) { stored ->
            assertTrue(library.chapters("e", stored).isEmpty())
            assertEquals(1, requests())
            assertNotNull(fetchedAt(db))
        }
    }
    @Test fun `connected empty result survives a sync until audio changes`() = connected({ "[]" }) { db, library, requests ->
        assertTrue(library.chapters("e").isEmpty())
        db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(title = "Edited")))
        assertTrue(library.chapters("e").isEmpty())
        withStored(ByteArray(64)) { assertTrue(library.chapters("e", it).isEmpty()) }
        assertEquals(1, requests())
        db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(audioUpdatedAt = 100)))
        assertTrue(library.chapters("e").isEmpty())
        assertEquals(2, requests())
    }
    @Test fun `connected chapter answers cannot overwrite replacement audio`() {
        for (replacement in listOf(connectedEpisode.copy(audioUpdatedAt = 100), connectedEpisode.copy(audioUrl = "https://test/new"))) {
            var replace: (() -> Unit)? = null
            connected({ replace?.invoke(); serverChapter }) { db, library, requests ->
                replace = { db.upsertLibrary(emptyList(), listOf(replacement)) }
                assertTrue(library.chapters("e").isEmpty())
                assertNull(fetchedAt(db))
                replace = null
                assertEquals("Server chapter", library.chapters("e").single().title)
                assertEquals(2, requests())
            }
        }
    }
    @Test fun `a later download can supply chapters after an empty server answer`() = connected({ "[]" }) { _, library, requests ->
        assertTrue(library.chapters("e").isEmpty())
        withStored(id3(3) + ByteArray(64)) { assertEquals("Chapter café", library.chapters("e", it).single().title) }
        assertEquals("Chapter café", library.chapters("e").single().title)
        assertEquals(1, requests())
    }
    @Test fun `connected lookup that could not ask a source stays retryable`() {
        connected({ "[]" }) { db, library, _ ->
            // The file can't be read and the server has none: not an answer.
            assertFails { library.chapters("e", java.io.File("/nonexistent/podlist-download.audio")) }
            assertNull(fetchedAt(db))
        }
        connected({ throw java.io.IOException("offline") }) { db, library, _ ->
            withStored(ByteArray(64)) { stored -> assertFails { library.chapters("e", stored) } }
            assertNull(fetchedAt(db))
        }
    }

    private fun id3WithPadding(version: Int, paddingBytes: Int, footerFlag: Boolean = false): ByteArray {
        fun syncsafe(n: Int): ByteArray = byteArrayOf(
            (n shr 21 and 127).toByte(), (n shr 14 and 127).toByte(), (n shr 7 and 127).toByte(), (n and 127).toByte()
        )
        fun frameSize(n: Int): ByteArray = if (version == 4) syncsafe(n) else byteArrayOf(
            (n ushr 24).toByte(), (n ushr 16).toByte(), (n ushr 8).toByte(), n.toByte()
        )
        fun frame(id: String, body: ByteArray) = id.toByteArray() + frameSize(body.size) + byteArrayOf(0, 0) + body
        val apic = frame("APIC", ByteArray(paddingBytes))
        val title = frame("TIT2", byteArrayOf(3) + "Late chapter".toByteArray())
        val chap = frame("CHAP", "ch2".toByteArray() + byteArrayOf(0, 0, 0, 15, -96) + ByteArray(12) + title)
        val body = apic + chap
        val flags = if (version == 4 && footerFlag) 0x10.toByte() else 0.toByte()
        val footer = if (version == 4 && footerFlag) "3DI".toByteArray() + byteArrayOf(4, 0, flags) + syncsafe(body.size) else byteArrayOf()
        return "ID3".toByteArray() + byteArrayOf(version.toByte(), 0, flags) + syncsafe(body.size) + body + footer
    }

    @Test fun `two-stage ID3 probe stops at 16 KiB for non-ID3 and small ID3 audio`() {
        val nonId3Ranges = mutableListOf<String>()
        val nonId3 = publishedId3Tag("https://test/mp3", PublisherTransport { _, headers ->
            nonId3Ranges += headers.getValue("Range")
            PublisherResponse(206, "", bytes = ByteArray(Id3InitialProbeBytes) { 0xFF.toByte() })
        })
        assertTrue(nonId3.chapters.isEmpty())
        assertEquals(listOf("bytes=0-${Id3InitialProbeBytes - 1}"), nonId3Ranges)

        val smallTag = id3(4) + ByteArray(Id3InitialProbeBytes)
        val smallRanges = mutableListOf<String>()
        val small = publishedId3Tag("https://test/small", PublisherTransport { _, headers ->
            smallRanges += headers.getValue("Range")
            PublisherResponse(206, "", bytes = smallTag.copyOfRange(0, Id3InitialProbeBytes))
        })
        assertEquals(listOf("Chapter café"), small.chapters.map { it.title })
        assertEquals(listOf("bytes=0-${Id3InitialProbeBytes - 1}"), smallRanges)
    }

    @Test fun `two-stage ID3 probe fetches the exact remainder of a tag longer than 512 KiB`() {
        val largeTag = id3WithPadding(version = 4, paddingBytes = 1_800_000, footerFlag = true)
        val audio = largeTag + ByteArray(8_192)
        val ranges = mutableListOf<String>()
        val tag = publishedId3Tag("https://test/large", PublisherTransport { _, headers ->
            val range = headers.getValue("Range")
            ranges += range
            val (start, end) = range.removePrefix("bytes=").split("-").map { it.toInt() }
            PublisherResponse(206, "", bytes = audio.copyOfRange(start, minOf(end + 1, audio.size)))
        })
        assertEquals(listOf("Late chapter"), tag.chapters.map { it.title })
        assertEquals(
            listOf("bytes=0-${Id3InitialProbeBytes - 1}", "bytes=$Id3InitialProbeBytes-${largeTag.size - 1}"),
            ranges
        )

        // The publisher ends early: some of the Chapters are never taken for all of them.
        assertFails {
            publishedId3Tag("https://test/short", PublisherTransport { _, headers ->
                val start = headers.getValue("Range").removePrefix("bytes=").substringBefore("-").toInt()
                PublisherResponse(206, "", bytes = audio.copyOfRange(start, minOf(start + Id3InitialProbeBytes, audio.size)))
            })
        }
    }

    @Test fun `two-stage ID3 probe caps 200 OK full responses to 16 KiB when publisher ignores Range`() {
        val server = com.sun.net.httpserver.HttpServer.create(java.net.InetSocketAddress("127.0.0.1", 0), 0)
        val receivedRanges = mutableListOf<String>()
        val nonId3Audio = ByteArray(600_000) { 0x55 }
        val largeId3Audio = id3WithPadding(version = 3, paddingBytes = 20_000) + ByteArray(64_000)
        server.createContext("/plain") { exchange ->
            receivedRanges += exchange.requestHeaders.getFirst("Range")
            exchange.sendResponseHeaders(200, nonId3Audio.size.toLong())
            runCatching { exchange.responseBody.use { it.write(nonId3Audio) } }
        }
        server.createContext("/large") { exchange ->
            receivedRanges += exchange.requestHeaders.getFirst("Range")
            exchange.sendResponseHeaders(200, largeId3Audio.size.toLong())
            runCatching { exchange.responseBody.use { it.write(largeId3Audio) } }
        }
        server.start()
        try {
            val base = "http://127.0.0.1:${server.address.port}"
            val http = PublisherHttp()
            assertTrue(publishedId3Tag("$base/plain", http).chapters.isEmpty())
            assertEquals(listOf("bytes=0-${Id3InitialProbeBytes - 1}"), receivedRanges)

            receivedRanges.clear()
            val tag = publishedId3Tag("$base/large", http)
            assertEquals(listOf("Late chapter"), tag.chapters.map { it.title })
            assertEquals(2, receivedRanges.size)
            assertEquals("bytes=0-${Id3InitialProbeBytes - 1}", receivedRanges[0])
            assertTrue(receivedRanges[1].startsWith("bytes=$Id3InitialProbeBytes-"))
        } finally { server.stop(0) }
    }

    /** A tag with a cover and a Chapter that has its own picture, then audio. Pictures are PNG headers of [side] pixels. */
    private fun withPictures(side: Int = 1_400): ByteArray {
        fun number(n: Int) = byteArrayOf((n ushr 24).toByte(), (n ushr 16).toByte(), (n ushr 8).toByte(), n.toByte())
        fun syncsafe(n: Int) = byteArrayOf((n shr 21 and 127).toByte(), (n shr 14 and 127).toByte(), (n shr 7 and 127).toByte(), (n and 127).toByte())
        fun frame(id: String, body: ByteArray) = id.toByteArray() + number(body.size) + byteArrayOf(0, 0) + body
        fun picture(type: Int, fill: Byte) = frame("APIC", byteArrayOf(0) + "image/png".toByteArray() + byteArrayOf(0, type.toByte(), 0) +
            byteArrayOf(0x89.toByte(), 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a) + number(13) + "IHDR".toByteArray() + number(side) + number(side) + ByteArray(9) + ByteArray(20_000) { fill })
        val title = frame("TIT2", byteArrayOf(3) + "With a picture".toByteArray())
        val body = picture(3, 1) + frame("CHAP", "c".toByteArray() + ByteArray(17) + title + picture(0, 2))
        return "ID3".toByteArray() + byteArrayOf(3, 0, 0) + syncsafe(body.size) + body + ByteArray(64)
    }
    private fun cover(db: LocalDatabase) = db.query("SELECT artwork_url FROM episode").single()["artwork_url"] as String?

    @Test fun `a download supplies the cover and the Chapters' pictures`() = connected({ "[]" }) { db, library, requests ->
        withStored(withPictures()) { stored ->
            val chapter = library.chapters("e", stored).single()
            val inChapter = checkNotNull(PictureInAudio.at(chapter.artwork!!.url))
            val inCover = checkNotNull(PictureInAudio.at(cover(db)!!))
            assertEquals("https://test/audio", inCover.audioUrl)
            assertEquals(1, inCover.read(stored).last())
            assertEquals(2, inChapter.read(stored).last())
            val audio = stored.readBytes()
            val publisher = PublisherTransport { _, headers ->
                val (first, last) = headers.getValue("Range").removePrefix("bytes=").split("-").map { it.toInt() }
                PublisherResponse(206, "", bytes = audio.copyOfRange(first, last + 1))
            }
            assertContentEquals(inChapter.read(stored), inChapter.read(publisher))
            // A host that doesn't know ranges.
            assertContentEquals(inChapter.read(stored), inChapter.read(PublisherTransport { _, _ -> PublisherResponse(200, "", bytes = audio) }))
            assertEquals(0, requests())

            // The server doesn't know of the cover. It stays for this audio, until the feed has one.
            db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(title = "Edited")))
            assertNotNull(PictureInAudio.at(cover(db)!!))
            db.upsertLibrary(emptyList(), listOf(connectedEpisode.copy(artwork = Artwork("https://test/cover"))))
            assertEquals("https://test/cover", cover(db))
            db.upsertLibrary(emptyList(), listOf(connectedEpisode))
            assertNull(cover(db))
        }
    }
    @Test fun `small pictures and the feed's own cover are left alone`() {
        connected({ "[]" }) { db, library, _ ->
            withStored(withPictures(side = 200)) { assertNull(library.chapters("e", it).single().artwork) }
            assertNull(cover(db))
        }
        connected({ "[]" }) { db, library, _ ->
            db.execute("UPDATE episode SET artwork_url = 'https://test/feed'")
            withStored(withPictures()) { assertNotNull(library.chapters("e", it).single().artwork) }
            assertEquals("https://test/feed", cover(db))
        }
    }
    @Test fun `a standalone feed refresh keeps the cover found in the audio`() {
        LocalDatabase(":memory:", standalone = true).use { db ->
            db.ensureState()
            val audio = withPictures()
            var art = ""
            var now = 1_800_000_000_000
            val library = DeviceLibrary(db, PublisherTransport { url, headers ->
                if (url.endsWith("rss")) PublisherResponse(200, "<rss xmlns:itunes='http://www.itunes.com/dtds/podcast-1.0.dtd'><channel><title>S</title><item><guid>g</guid><title>T</title>$art<enclosure url='https://test/audio'/></item></channel></rss>")
                else {
                    val (first, last) = headers.getValue("Range").removePrefix("bytes=").split("-").map { it.toInt() }
                    PublisherResponse(206, "", bytes = audio.copyOfRange(first, minOf(last + 1, audio.size)))
                }
            }) { now }
            val podcast = library.subscribe("https://test/rss").id
            fun refresh() { now += DeviceLibrary.PollMillis; library.refreshSubscription(podcast) }
            assertNull(cover(db))
            assertNotNull(library.chapters(db.query("SELECT id FROM episode").single()["id"] as String).single().artwork)
            val found = checkNotNull(cover(db))
            refresh()
            assertEquals(found, cover(db))
            art = "<itunes:image href='https://test/cover'/>"
            refresh()
            assertEquals("https://test/cover", cover(db))
        }
    }
    @Test fun `Chapters saved by an older version are looked up again`() = connected({ serverChapter }) { db, library, requests ->
        db.execute("UPDATE episode SET chapters = ?, chapters_fetched_at = 1760000000000", listOf("""[{"start":0,"title":"One of ten","artwork":null,"url":null}]"""))
        assertEquals("Server chapter", library.chapters("e").single().title)
        library.chapters("e")
        assertEquals(1, requests())
        // Offline they are better than none, and asked for again.
        db.execute("UPDATE episode SET chapters_fetched_at = 1760000000000")
        val offline = ServerLibrary(db, ServerAddress.parse("https://podlist.test", false), SyncTransport { _, _, _ -> throw java.io.IOException("offline") })
        assertEquals("Server chapter", offline.chapters("e").single().title)
        assertNull(fetchedAt(db))
    }
    @Test fun `the server gets the time to read a whole tag`() {
        assertEquals(40_000, serverReadTimeoutMillis("GET", "/api/episodes/e/chapters", 1))
        assertEquals(2_000, serverReadTimeoutMillis("GET", "/api/health", 1))
    }
}
