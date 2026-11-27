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
enum class OpmlProblem { Syntax, WrongDocument, MissingBody, Declarations, TooLarge }
class InvalidOpml(val problem: OpmlProblem, val line: Int = 1) : Exception()

object Opml {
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
