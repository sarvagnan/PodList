package app.podlist.data

import app.podlist.domain.ProtocolJson
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.*
import java.net.URI
import java.net.URLEncoder

@Serializable data class DirectoryResult(val title: String, val author: String?, val feedUrl: String, val artworkUrl: String?, val source: String)
fun isFeedAddress(query: String) = Regex("^https?://\\S+$", RegexOption.IGNORE_CASE).matches(query.trim())
class PodcastDirectory(private val http: PublisherTransport = PublisherHttp()) {
    fun search(query: String): List<DirectoryResult> {
        val clean = query.trim()
        if (isFeedAddress(clean)) {
            val response = http.get(clean, mapOf("Accept" to "application/rss+xml, application/xml, text/xml"))
            if (response.status !in 200..299) throw HttpFailure(response.status)
            val feed = readPodcastFeed(response.body)
            return listOf(DirectoryResult(feed.title, feed.author, clean, feed.artworkUrl, "feed"))
        }
        val response = http.get("https://itunes.apple.com/search?media=podcast&entity=podcast&limit=30&term=${URLEncoder.encode(clean, "UTF-8")}", emptyMap())
        if (response.status !in 200..299) throw HttpFailure(response.status)
        val seen = mutableSetOf<String>()
        return ProtocolJson.parseToJsonElement(response.body).jsonObject.getValue("results").jsonArray.mapNotNull { value ->
            val row = value as? JsonObject ?: return@mapNotNull null
            fun text(key: String) = (row[key] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.isNotBlank() }
            val feed = text("feedUrl") ?: return@mapNotNull null
            val uri = try { URI(feed) } catch (_: java.net.URISyntaxException) { return@mapNotNull null }
            if (!uri.isPublisherAddress() || !seen.add(feed)) return@mapNotNull null
            DirectoryResult(text("collectionName") ?: feed, text("artistName"), feed,
                text("artworkUrl600") ?: text("artworkUrl100"), "itunes")
        }
    }
}

@Serializable data class ImportFailure(val feedUrl: String, val message: String? = null, val error: LookupError = LookupError.Response)
@Serializable data class ImportSummary(val added: Int, val alreadySubscribed: Int, val failed: List<ImportFailure>)
enum class OpmlProblem { Syntax, WrongDocument, MissingBody, Declarations, TooLarge, InvalidEncoding, UnsupportedEncoding }
class InvalidOpml(val problem: OpmlProblem, val line: Int = 1, val encoding: String = "") : Exception()

object Opml {
    private val declaration = Regex("""^<\?xml\s[^?]*?\bencoding\s*=\s*["']([^"']+)["']""")
    private val utf8Names = setOf("utf-8", "utf8", "us-ascii", "ascii")
    // A declaration readable as ASCII bytes cannot belong to a UTF-16 document without a BOM.
    private val utf16Names = setOf("utf-16", "utf-16le", "utf-16be")

    /** The labels WHATWG TextDecoder reads as Windows-1252, so ISO-8859-1 files with smart quotes
     * match the web and desktop clients. US-ASCII is read as UTF-8 on every client. */
    private val windows1252Labels = setOf("ansi_x3.4-1968", "cp1252", "cp819", "csisolatin1", "ibm819", "iso-8859-1", "iso-ir-100", "iso8859-1", "iso88591", "iso_8859-1", "iso_8859-1:1987", "l1", "latin1", "windows-1252", "x-cp1252")
    private val windows1252High = intArrayOf(
        0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
        0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178
    )

    /** WHATWG windows-1252: never rejects; 0x80-0x9F use its table, other bytes are Latin-1. */
    private fun windows1252(bytes: ByteArray) = buildString(bytes.size) {
        for (byte in bytes) {
            val value = byte.toInt() and 0xFF
            append((if (value in 0x80..0x9F) windows1252High[value - 0x80] else value).toChar())
        }
    }

    /** The encoding named in an ASCII-compatible XML declaration, as written. */
    fun declaredEncoding(bytes: ByteArray): String? {
        val prefix = buildString {
            for (byte in bytes.take(256)) { if (byte == '>'.code.toByte()) break; append((byte.toInt() and 0xFF).toChar()) }
        }
        return declaration.find(prefix)?.groupValues?.get(1)
    }

    /** The one place OPML bytes become text. A BOM decides first (UTF-8 or UTF-16), then the
     * encoding named in the XML declaration, then UTF-8. Invalid bytes are rejected, never replaced. */
    fun decode(bytes: ByteArray): String {
        fun at(index: Int) = bytes.getOrNull(index)?.toInt()?.and(0xFF)
        var name = "UTF-8"
        var charset: java.nio.charset.Charset = Charsets.UTF_8
        var start = 0
        if (at(0) == 0xEF && at(1) == 0xBB && at(2) == 0xBF) start = 3
        else if (at(0) == 0xFF && at(1) == 0xFE) { name = "UTF-16LE"; charset = Charsets.UTF_16LE; start = 2 }
        else if (at(0) == 0xFE && at(1) == 0xFF) { name = "UTF-16BE"; charset = Charsets.UTF_16BE; start = 2 }
        else {
            val declared = declaredEncoding(bytes)
            if (declared != null) {
                name = declared
                val key = declared.lowercase(java.util.Locale.ROOT)
                if (key in utf16Names) throw InvalidOpml(OpmlProblem.InvalidEncoding, encoding = declared)
                if (key in windows1252Labels) return windows1252(bytes)
                if (key !in utf8Names) charset = try { java.nio.charset.Charset.forName(declared) }
                    catch (_: IllegalArgumentException) { throw InvalidOpml(OpmlProblem.UnsupportedEncoding, encoding = declared) }
            }
        }
        return try {
            charset.newDecoder()
                .onMalformedInput(java.nio.charset.CodingErrorAction.REPORT)
                .onUnmappableCharacter(java.nio.charset.CodingErrorAction.REPORT)
                .decode(java.nio.ByteBuffer.wrap(bytes, start, bytes.size - start)).toString()
        } catch (_: java.nio.charset.CharacterCodingException) {
            throw InvalidOpml(OpmlProblem.InvalidEncoding, encoding = name)
        }
    }

    fun parse(xml: String): List<String> {
        val root = try { safeXml(xml) } catch (e: org.xml.sax.SAXParseException) {
            throw InvalidOpml(OpmlProblem.Syntax, e.lineNumber.coerceAtLeast(1))
        }
        if (root.tagName != "opml") throw InvalidOpml(OpmlProblem.WrongDocument)
        val bodies = root.children("body")
        if (bodies.isEmpty()) throw InvalidOpml(OpmlProblem.MissingBody)
        val urls = linkedSetOf<String>()
        for (body in bodies) {
            val outlines = body.getElementsByTagName("outline")
            for (index in 0 until outlines.length) {
                val outline = outlines.item(index) as org.w3c.dom.Element
                outline.getAttribute("xmlUrl").trim().takeIf { it.isNotEmpty() }?.let(urls::add)
            }
        }
        return urls.toList()
    }
    private fun escape(value: String) = value.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace("\"", "&quot;").replace("'", "&apos;")
    fun generate(subscriptions: List<app.podlist.domain.Subscription>): String = listOf(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>", "<opml version=\"2.0\">", "  <head><title>PodList subscriptions</title></head>", "  <body>",
        *subscriptions.filter { it.unsubscribedAt == null }.map { "    <outline type=\"rss\" text=\"${escape(it.title)}\" title=\"${escape(it.title)}\" xmlUrl=\"${escape(it.feedUrl)}\"/>" }.toTypedArray(),
        "  </body>", "</opml>", "").joinToString("\n")
}
