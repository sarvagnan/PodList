package app.podlist.data

import kotlinx.serialization.Serializable
import org.w3c.dom.Element
import java.io.StringReader
import java.time.*
import java.time.format.DateTimeFormatter
import java.util.Locale
import javax.xml.parsers.DocumentBuilderFactory
import org.xml.sax.InputSource

const val FeedSizeLimit = 32 * 1024 * 1024
private const val DocumentSizeLimit = 8 * 1024 * 1024
private val forbiddenDeclaration = Regex("<!\\s*(DOCTYPE|ENTITY)", RegexOption.IGNORE_CASE)
@Serializable data class ParsedEpisode(val guid: String, val title: String, val description: String, val published: Long, val duration: Double?, val audioUrl: String, val artworkUrl: String?, val chaptersUrl: String?, val link: String? = null)
@Serializable data class ParsedFeed(val title: String, val author: String?, val description: String?, val artworkUrl: String?, val episodes: List<ParsedEpisode>, val link: String? = null)

/** For small documents such as OPML. No DTD, entity declarations, external resources or unbounded XML. */
internal fun safeXml(document: String): Element {
    // A decoded file may still start with a byte order mark, which the XML parser rejects as content.
    val xml = document.removePrefix("\uFEFF")
    if (xml.toByteArray(Charsets.UTF_8).size > DocumentSizeLimit) throw InvalidOpml(OpmlProblem.TooLarge)
    if (forbiddenDeclaration.containsMatchIn(xml)) throw InvalidOpml(OpmlProblem.Declarations)
    val factory = DocumentBuilderFactory.newInstance()
    factory.isNamespaceAware = true
    factory.isExpandEntityReferences = false
    // Android and the JVM expose different JAXP features. The declaration guard and resolver
    // remain mandatory on both; disable external loading wherever the provider supports it.
    for ((name, value) in listOf("http://apache.org/xml/features/disallow-doctype-decl" to true,
        "http://xml.org/sax/features/external-general-entities" to false,
        "http://xml.org/sax/features/external-parameter-entities" to false,
        "http://apache.org/xml/features/nonvalidating/load-external-dtd" to false)) {
        runCatching { factory.setFeature(name, value) }
    }
    val builder = factory.newDocumentBuilder()
    builder.setEntityResolver { _, _ -> throw IllegalArgumentException("External entities are forbidden") }
    builder.setErrorHandler(object : org.xml.sax.helpers.DefaultHandler() {
        override fun error(e: org.xml.sax.SAXParseException) { throw e }
        override fun fatalError(e: org.xml.sax.SAXParseException) { throw e }
    })
    return builder.parse(InputSource(StringReader(xml))).documentElement
}
internal fun Element.children(name: String): List<Element> = (0 until childNodes.length).mapNotNull { childNodes.item(it) as? Element }.filter { it.tagName == name }

fun parseDuration(raw: String?): Double? {
    if (raw == null) return null
    val parts = raw.split(':')
    if (parts.size > 3) return null
    val values = parts.map { if (it.isBlank()) 0.0 else it.trim().toDoubleOrNull() ?: return null }
    if (values.any { !it.isFinite() || it < 0 }) return null
    return values.fold(0.0) { total, part -> total * 60 + part }.takeIf { it.isFinite() }
}
private val rfc2822Formatters = listOf(
    DateTimeFormatter.ofPattern("d MMM yyyy HH:mm:ss Z", Locale.US),
    DateTimeFormatter.ofPattern("d MMM yyyy HH:mm Z", Locale.US),
    DateTimeFormatter.ofPattern("d MMM yyyy HH:mm:ss z", Locale.US),
    DateTimeFormatter.ofPattern("d MMM yyyy HH:mm:ss XXX", Locale.US),
    java.time.format.DateTimeFormatterBuilder()
        .appendPattern("d MMM ")
        .appendValueReduced(java.time.temporal.ChronoField.YEAR, 2, 2, 1950)
        .appendPattern(" HH:mm:ss Z")
        .toFormatter(Locale.US)
)

private fun Char.isAsciiLetter(): Boolean = (this in 'A'..'Z') || (this in 'a'..'z')

private fun skipWeekday(raw: String): Int {
    if (raw.length > 4 && raw[3] == ',' && raw[0].isAsciiLetter() && raw[1].isAsciiLetter() && raw[2].isAsciiLetter()) {
        var idx = 4
        while (idx < raw.length && raw[idx].isWhitespace()) idx++
        return idx
    }
    return 0
}

private fun parse2Digits(s: String, pos: Int): Int {
    if (pos + 1 >= s.length) return -1
    val d1 = s[pos] - '0'
    val d2 = s[pos + 1] - '0'
    if (d1 !in 0..9 || d2 !in 0..9) return -1
    return d1 * 10 + d2
}

private fun parse4Digits(s: String, pos: Int): Int {
    if (pos + 3 >= s.length) return -1
    val hi = parse2Digits(s, pos)
    val lo = parse2Digits(s, pos + 2)
    if (hi < 0 || lo < 0) return -1
    return hi * 100 + lo
}

private fun parseMonth3(s: String, pos: Int): Int {
    if (pos + 2 >= s.length) return -1
    val c0 = s[pos]
    val c1 = s[pos + 1]
    val c2 = s[pos + 2]
    return when (c0) {
        'J' -> when {
            c1 == 'a' && c2 == 'n' -> 1
            c1 == 'u' && c2 == 'n' -> 6
            c1 == 'u' && c2 == 'l' -> 7
            else -> -1
        }
        'F' -> if (c1 == 'e' && c2 == 'b') 2 else -1
        'M' -> when {
            c1 == 'a' && c2 == 'r' -> 3
            c1 == 'a' && c2 == 'y' -> 5
            else -> -1
        }
        'A' -> when {
            c1 == 'p' && c2 == 'r' -> 4
            c1 == 'u' && c2 == 'g' -> 8
            else -> -1
        }
        'S' -> if (c1 == 'e' && c2 == 'p') 9 else -1
        'O' -> if (c1 == 'c' && c2 == 't') 10 else -1
        'N' -> if (c1 == 'o' && c2 == 'v') 11 else -1
        'D' -> if (c1 == 'e' && c2 == 'c') 12 else -1
        else -> -1
    }
}

private fun parseRfc2822Fast(raw: String, start: Int): Long? {
    val len = raw.length
    var p = start
    if (p >= len) return null
    val d0 = raw[p] - '0'
    if (d0 !in 0..9) return null
    p++
    val day = if (p < len && raw[p] in '0'..'9') {
        val d = d0 * 10 + (raw[p] - '0')
        p++
        d
    } else d0
    if (day !in 1..31 || p >= len || raw[p] != ' ') return null
    p++
    val month = parseMonth3(raw, p)
    if (month < 0) return null
    p += 3
    if (p >= len || raw[p] != ' ') return null
    p++
    val year = parse4Digits(raw, p)
    if (year < 0) return null
    p += 4
    if (p >= len || raw[p] != ' ') return null
    p++
    val hour = parse2Digits(raw, p)
    if (hour !in 0..23) return null
    p += 2
    if (p >= len || raw[p] != ':') return null
    p++
    val minute = parse2Digits(raw, p)
    if (minute !in 0..59) return null
    p += 2
    val second = if (p < len && raw[p] == ':') {
        p++
        val s = parse2Digits(raw, p)
        if (s !in 0..59) return null
        p += 2
        s
    } else 0
    if (p >= len || raw[p] != ' ') return null
    p++
    val remaining = len - p
    val offsetSeconds = when {
        remaining == 5 && (raw[p] == '+' || raw[p] == '-') -> {
            val sign = if (raw[p] == '+') 1 else -1
            val oh = parse2Digits(raw, p + 1)
            val om = parse2Digits(raw, p + 3)
            if (oh !in 0..18 || om !in 0..59 || (oh == 18 && om != 0)) return null
            sign * (oh * 3600 + om * 60)
        }
        remaining == 6 && (raw[p] == '+' || raw[p] == '-') && raw[p + 3] == ':' -> {
            val sign = if (raw[p] == '+') 1 else -1
            val oh = parse2Digits(raw, p + 1)
            val om = parse2Digits(raw, p + 4)
            if (oh !in 0..18 || om !in 0..59 || (oh == 18 && om != 0)) return null
            sign * (oh * 3600 + om * 60)
        }
        remaining == 3 && (raw.regionMatches(p, "GMT", 0, 3) || raw.regionMatches(p, "UTC", 0, 3)) -> 0
        else -> return null
    }
    val epochDay = try {
        LocalDate.of(year, month, day).toEpochDay()
    } catch (_: DateTimeException) {
        return null
    }
    return epochDay * 86_400_000L + (hour * 3600L + minute * 60L + second - offsetSeconds) * 1000L
}

private fun parseIsoDate(raw: String): Long? {
    if (raw.length == 10) {
        runCatching { return LocalDate.parse(raw).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }
    }
    if (raw[raw.length - 1] == 'Z') {
        runCatching { return Instant.parse(raw).toEpochMilli() }
    }
    runCatching { return OffsetDateTime.parse(raw).toInstant().toEpochMilli() }
    runCatching { return Instant.parse(raw).toEpochMilli() }
    runCatching { return LocalDate.parse(raw).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }
    return null
}

private fun parseDate(raw: String?): Long {
    if (raw.isNullOrEmpty()) return 0
    if (raw.length >= 10 && raw[4] == '-' && raw[7] == '-') {
        parseIsoDate(raw)?.let { return it }
    }
    val start = skipWeekday(raw)
    parseRfc2822Fast(raw, start)?.let { return it }
    val withoutWeekday = if (start == 0) raw else raw.substring(start)
    for (formatter in rfc2822Formatters) {
        runCatching { return ZonedDateTime.parse(withoutWeekday, formatter).toInstant().toEpochMilli() }
    }
    parseIsoDate(raw)?.let { return it }
    return 0
}
/** Bounded, non-validating RSS tokenization; DTDs never reach an XML/entity resolver. */
fun parseFeed(xml: String): ParsedFeed {
    require(utf8Size(xml) <= FeedSizeLimit) { "XML is too large" }
    val handler = FeedHandler()
    FeedXml(xml).read(handler::startElement, handler::endElement, handler::text)
    return handler.feed()
}
private fun utf8Size(text: String): Long {
    var size = 0L
    for (i in 0 until text.length) {
        val c = text[i]
        val code = c.code
        size += when {
            code < 0x80 -> 1L
            code < 0x800 || c.isSurrogate() -> 2L
            else -> 3L
        }
    }
    return size
}

/** One element's fields: only the first of each name counts, and only its own text, not nested markup. */
private class Fields(private val wanted: Set<String>, private val attributes: Map<String, String>) {
    private val seen = HashSet<String>()
    private val values = HashMap<String, String>()
    fun open(name: String, read: (String) -> String?): Boolean {
        if ((name !in wanted && name !in attributes) || !seen.add(name)) return false
        attributes[name]?.let { attribute -> read(attribute)?.takeIf { it.isNotEmpty() }?.let { values[name] = it } }
        return name in wanted
    }
    fun set(name: String, value: String) { if (value.isNotEmpty()) values[name] = value }
    operator fun get(name: String): String? = values[name]
}
private val channelText = setOf("link", "title", "itunes:author", "itunes:owner", "description", "itunes:summary")
private val channelAttributes = mapOf("itunes:image" to "href")
private val imageText = setOf("url")
private val itemText = setOf("link", "guid", "title", "itunes:title", "content:encoded", "description", "itunes:summary", "pubDate", "itunes:duration")
private val itemAttributes = mapOf("enclosure" to "url", "itunes:image" to "href", "podcast:chapters" to "url")
private class FeedHandler {
    private var root: String? = null
    private var depth = 0
    private var channelSeen = false
    private var inChannel = false
    private val channel = Fields(channelText, channelAttributes)
    private var imageSeen = false
    private var inImage = false
    private val image = Fields(imageText, emptyMap())
    private var item: Fields? = null
    private val episodes = ArrayList<ParsedEpisode>()
    private var target: Fields? = null
    private var field: String? = null
    private var fieldDepth = 0
    private val value = StringBuilder()
    fun startElement(qName: String, attributes: Map<String, String>) {
        depth++
        if (field != null) return
        val fields = when {
            depth == 1 -> { root = qName; null }
            depth == 2 -> { if (qName == "channel" && !channelSeen) { channelSeen = true; inChannel = true }; null }
            inChannel && depth == 3 -> when {
                qName == "item" -> { item = Fields(itemText, itemAttributes); null }
                qName == "image" && !imageSeen -> { imageSeen = true; inImage = true; null }
                else -> channel
            }
            depth == 4 -> item ?: image.takeIf { inImage }
            else -> null
        } ?: return
        if (fields.open(qName) { attributes[it] }) { target = fields; field = qName; fieldDepth = depth; value.setLength(0) }
    }
    fun text(text: String) { if (field != null && depth == fieldDepth) value.append(text) }
    fun endElement(qName: String) {
        if (field != null && depth == fieldDepth) { target!!.set(field!!, value.toString()); field = null; target = null }
        if (inChannel && depth == 3 && qName == "item") { item?.let(::finishItem); item = null }
        if (inChannel && depth == 3 && qName == "image") inImage = false
        if (inChannel && depth == 2) inChannel = false
        depth--
    }
    private fun finishItem(item: Fields) {
        val audio = item["enclosure"] ?: return
        episodes += ParsedEpisode(item["guid"] ?: audio, item["title"] ?: item["itunes:title"] ?: "Untitled episode",
            item["content:encoded"] ?: item["description"] ?: item["itunes:summary"] ?: "",
            parseDate(item["pubDate"]), parseDuration(item["itunes:duration"]), audio, item["itunes:image"], item["podcast:chapters"], item["link"])
    }
    fun feed(): ParsedFeed {
        require(root == "rss") { "Not an RSS feed" }
        require(channelSeen) { "No channel" }
        val title = requireNotNull(channel["title"]) { "The feed has no title" }
        return ParsedFeed(title, channel["itunes:author"] ?: channel["itunes:owner"], channel["description"] ?: channel["itunes:summary"],
            channel["itunes:image"] ?: image["url"], episodes, channel["link"])
    }
}
