package app.podlist.data

import app.podlist.domain.ProtocolJson
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*
import org.junit.jupiter.api.DynamicTest.dynamicTest
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.TestFactory
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.*

class FeedVectorsTest {
    private val vectors = ProtocolJson.parseToJsonElement(Files.readString(Path.of(System.getProperty("podlist.protocol"), "feeds.json"))).jsonObject
    @TestFactory fun `shared RSS vectors`() = vectors.getValue("feeds").jsonArray.map { value ->
        val vector = value.jsonObject
        dynamicTest(vector.getValue("name").jsonPrimitive.content) {
            val xml = vector.getValue("xml").jsonPrimitive.content
            if (vector["error"]?.jsonPrimitive?.boolean == true) assertFails { parseFeed(xml) }
            else assertEquals(ProtocolJson.decodeFromJsonElement<ParsedFeed>(vector.getValue("expected")), parseFeed(xml))
        }
    }
    @TestFactory fun `shared duration vectors`() = vectors.getValue("durations").jsonArray.map { value ->
        val vector = value.jsonObject
        dynamicTest("duration ${vector["input"]}") {
            assertEquals(vector.getValue("expected").jsonPrimitive.doubleOrNull, parseDuration(vector.getValue("input").jsonPrimitive.contentOrNull))
        }
    }
    @Test fun `size limit measures UTF8 bytes`() {
        assertFails { parseFeed("<rss>${"é".repeat(FeedSizeLimit / 2)}</rss>") }
        assertFails { Opml.parse("<!DOCTYPE opml SYSTEM 'https://test/evil'><opml><body/></opml>") }
    }
    @Test fun `DTD expansion bombs remain literal even with many references`() {
        val declarations = (1..9).joinToString("") { n ->
            "<!ENTITY lol$n '${"&lol${n - 1};".repeat(10)}'>"
        }
        val literal = "&lol9;".repeat(10_000)
        val xml = "<!DOCTYPE rss [<!ENTITY lol0 'EXPANDED'>$declarations]>" +
            "<rss><channel><title>Safe</title><description>$literal</description></channel></rss>"
        assertEquals(literal, parseFeed(xml).description)
    }
    @Test fun `nesting is bounded even inside unused markup`() {
        assertFailsWith<IllegalArgumentException> {
            parseFeed("<rss><channel><title>Safe</title>${"<unused>".repeat(1000)}${"</unused>".repeat(1000)}</channel></rss>")
        }
    }
    @Test fun `doctype text inside comments CDATA and attributes is inert`() {
        val xml = "<rss><channel><!-- <!DOCTYPE fake [ -->" +
            "<title><![CDATA[<!DOCTYPE literal> &amp;]]></title>" +
            "<item><enclosure url=\"https://test/<!DOCTYPE literal>\"/></item></channel></rss>"
        val feed = parseFeed(xml)
        assertEquals("<!DOCTYPE literal> &amp;", feed.title)
        assertEquals("https://test/<!DOCTYPE literal>", feed.episodes.single().audioUrl)
    }
    @Test fun `Unicode whitespace including NBSP is trimmed from RSS text like Kotlin trim`() {
        val xml = "<rss><channel>" +
            "<title>\u00A0Unicode\u2003Show\u3000</title>" +
            "<item>" +
            "<guid>\u00A0ep-guid-42\u00A0</guid>" +
            "<title>\u2003Episode Title\u00A0</title>" +
            "<description>\u3000Show notes\u00A0</description>" +
            "<enclosure url=\"\u00A0https://test/ep.mp3\u00A0\"/>" +
            "</item></channel></rss>"
        val feed = parseFeed(xml)
        assertEquals("Unicode\u2003Show", feed.title)
        val ep = feed.episodes.single()
        assertEquals("ep-guid-42", ep.guid)
        assertEquals("Episode Title", ep.title)
        assertEquals("Show notes", ep.description)
        assertEquals("https://test/ep.mp3", ep.audioUrl)
    }

    @Test fun `RFC 2822 offsets beyond plus-minus 18 hours are rejected`() {
        fun pubDate(raw: String): Long {
            val xml = "<rss><channel><title>T</title><item><guid>g</guid><pubDate>$raw</pubDate><enclosure url=\"https://test/a.mp3\"/></item></channel></rss>"
            return parseFeed(xml).episodes.single().published
        }
        assertEquals(0L, pubDate("Mon, 09 Nov 2026 12:00:00 +1830"))
        assertEquals(0L, pubDate("Mon, 09 Nov 2026 12:00:00 -1830"))
        assertEquals(0L, pubDate("Mon, 09 Nov 2026 12:00:00 +18:30"))
        assertEquals(0L, pubDate("Mon, 09 Nov 2026 12:00:00 -18:30"))
        assertEquals(0L, pubDate("Mon, 09 Nov 2026 12:00:00 +1801"))
        val expectedPlus18 = java.time.ZonedDateTime.parse("2026-11-09T12:00:00+18:00").toInstant().toEpochMilli()
        val expectedMinus18 = java.time.ZonedDateTime.parse("2026-11-09T12:00:00-18:00").toInstant().toEpochMilli()
        assertEquals(expectedPlus18, pubDate("Mon, 09 Nov 2026 12:00:00 +1800"))
        assertEquals(expectedPlus18, pubDate("Mon, 09 Nov 2026 12:00:00 +18:00"))
        assertEquals(expectedMinus18, pubDate("Mon, 09 Nov 2026 12:00:00 -1800"))
        assertEquals(expectedMinus18, pubDate("Mon, 09 Nov 2026 12:00:00 -18:00"))
    }
}
