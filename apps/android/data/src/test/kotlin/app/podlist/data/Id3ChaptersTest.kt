package app.podlist.data

import app.podlist.domain.Chapter
import app.podlist.domain.ProtocolJson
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
class Id3ChaptersTest {
    @Test fun `shared ID3 chapter probes`() {
        val file = Path.of(System.getProperty("podlist.protocol"), "id3-chapters.json")
        for (value in ProtocolJson.parseToJsonElement(Files.readString(file)).jsonObject.getValue("cases").jsonArray) {
            val row = value.jsonObject
            val bytes = Base64.getDecoder().decode(row.getValue("base64").jsonPrimitive.content)
            assertEquals(ProtocolJson.decodeFromJsonElement<List<Chapter>>(row.getValue("chapters")), id3Chapters(bytes), row.getValue("name").jsonPrimitive.content)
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
            assertEquals("bytes=0-${Id3ProbeBytes - 1}", requests.last().second["Range"])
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
}
