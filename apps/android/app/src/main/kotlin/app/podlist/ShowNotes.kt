package app.podlist

import android.text.Html
import android.util.LruCache
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.LinkAnnotation
import androidx.compose.ui.text.ParagraphStyle
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLinkStyles
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextIndent
import androidx.compose.ui.unit.em
import uniffi.podlist_core_ffi.coreNoteTimes

/** Keep episode actions out of the shared HTML cache. Existing publisher links win. */
@Composable
internal fun timedNotes(notes: AnnotatedString, duration: Double?, seek: (Double) -> Unit): AnnotatedString {
    val currentSeek = rememberUpdatedState(seek)
    val color = MaterialTheme.colorScheme.primary
    return remember(notes, duration, color) {
        val links = TextLinkStyles(style = SpanStyle(color = color, textDecoration = TextDecoration.Underline))
        val result = AnnotatedString.Builder().apply { append(notes) }
        for (mark in coreNoteTimes(notes.text, duration)) {
            if (notes.getLinkAnnotations(mark.start, mark.end).isNotEmpty()) continue
            result.addLink(LinkAnnotation.Clickable("seek:${mark.seconds}", links) {
                currentSeek.value(mark.seconds.toDouble())
            }, mark.start, mark.end)
        }
        result.toAnnotatedString()
    }
}

private data class ShowNotesCacheKey(
    val html: String,
    val typography: Typography,
    val links: TextLinkStyles,
)

private const val ShowNotesCacheMaxBytes = 4 * 1024 * 1024 // 4 MiB
private const val ShowNotesCacheMaxEntryBytes = 128 * 1024 // 128 KiB

internal fun estimateShowNotesEntryBytes(html: String, value: AnnotatedString): Int {
    val htmlBytes = html.length.toLong() * 2L
    val textBytes = value.text.length.toLong() * 2L
    val spanCount = value.spanStyles.size.toLong() +
        value.paragraphStyles.size.toLong() +
        value.getLinkAnnotations(0, value.length).size.toLong()
    val total = 256L + htmlBytes + textBytes + spanCount * 96L
    return total.coerceIn(1L, Int.MAX_VALUE.toLong()).toInt()
}

private val showNotesCache = object : LruCache<ShowNotesCacheKey, AnnotatedString>(ShowNotesCacheMaxBytes) {
    override fun sizeOf(key: ShowNotesCacheKey, value: AnnotatedString): Int =
        estimateShowNotesEntryBytes(key.html, value)
}
private val EmptyAnnotatedString = AnnotatedString("")

internal fun clearShowNotesCache() {
    showNotesCache.evictAll()
}

internal fun showNotesCacheSizeBytes(): Int = showNotesCache.size()

@Composable
internal fun showNotes(html: String): AnnotatedString {
    if (html.isEmpty()) return EmptyAnnotatedString
    val typography = MaterialTheme.typography
    val primary = MaterialTheme.colorScheme.primary
    return remember(html, typography, primary) {
        val links = TextLinkStyles(style = SpanStyle(color = primary, textDecoration = TextDecoration.Underline))
        formatShowNotes(html, typography, links)
    }
}

/** Native text only: publisher layout, images, embedded content and executable links never reach the UI. */
internal fun formatShowNotes(html: String, typography: Typography, links: TextLinkStyles): AnnotatedString {
    if (html.isEmpty()) return EmptyAnnotatedString
    val cacheableHtml = html.length.toLong() * 2L <= ShowNotesCacheMaxEntryBytes
    val key = if (cacheableHtml) ShowNotesCacheKey(html, typography, links) else null
    if (key != null) {
        showNotesCache.get(key)?.let { return it }
    }
    val parsed = parseShowNotesHtml(html, typography, links)
    if (key != null && estimateShowNotesEntryBytes(html, parsed) <= ShowNotesCacheMaxEntryBytes) {
        showNotesCache.put(key, parsed)
    }
    return parsed
}

private class StyleRange(val start: Int, val end: Int, val style: SpanStyle)
private class ParagraphRange(val start: Int, val end: Int, val style: ParagraphStyle)
private class LinkRange(val start: Int, val end: Int, val url: String)
private class ListState(val ordered: Boolean, var next: Int = 1)
private class OpenHeading(val level: Int, val start: Int)
private class OpenLink(val start: Int, val url: String?)

private fun parseShowNotesHtml(html: String, typography: Typography, links: TextLinkStyles): AnnotatedString {
    val n = html.length
    val text = StringBuilder(n.coerceAtMost(16_384))
    val styleRanges = ArrayList<StyleRange>(16)
    val paragraphRanges = ArrayList<ParagraphRange>(16)
    val linkRanges = ArrayList<LinkRange>(8)
    val lists = ArrayList<ListState>(4)
    val headings = ArrayList<OpenHeading>(2)
    val openLinks = ArrayList<OpenLink>(2)

    val boldSpan = SpanStyle(fontWeight = FontWeight.Bold)
    val italicSpan = SpanStyle(fontStyle = FontStyle.Italic)
    var boldDepth = 0
    var boldStart = -1
    var italicDepth = 0
    var italicStart = -1

    var activeListItemStart = -1
    var activeListItemIndent = 0
    var pendingNewlines = 0
    var pendingSpace = false

    fun flushBreaksForText() {
        if (text.isEmpty()) {
            pendingNewlines = 0
            pendingSpace = false
            return
        }
        if (pendingNewlines > 0) {
            var trailing = 0
            var k = text.length - 1
            while (k >= 0 && text[k] == '\n') {
                trailing++
                k--
            }
            val needed = (pendingNewlines - trailing).coerceAtLeast(0)
            repeat(needed) { text.append('\n') }
            pendingNewlines = 0
            pendingSpace = false
        } else if (pendingSpace) {
            val last = text[text.length - 1]
            if (last != '\n' && last != ' ' && last != '\u00a0') {
                text.append(' ')
            }
            pendingSpace = false
        }
    }

    fun closeListItemLine() {
        if (activeListItemStart >= 0) {
            val end = text.length
            if (end > activeListItemStart) {
                paragraphRanges.add(
                    ParagraphRange(
                        activeListItemStart,
                        end,
                        ParagraphStyle(textIndent = TextIndent(restLine = (1.25f + activeListItemIndent).em))
                    )
                )
            }
            activeListItemStart = -1
        }
    }

    fun requestNewlines(count: Int) {
        if (text.isNotEmpty() && pendingNewlines < count) {
            pendingNewlines = count
        }
        pendingSpace = false
    }

    fun closeHeading(level: Int) {
        val idx = headings.indexOfLast { it.level == level }
        if (idx < 0) return
        val open = headings.removeAt(idx)
        val end = text.length
        if (end > open.start) {
            val style = when (open.level) {
                1, 2 -> typography.titleLarge
                3, 4 -> typography.titleMedium
                else -> typography.titleSmall
            }
            styleRanges.add(StyleRange(open.start, end, style.toSpanStyle()))
            styleRanges.add(StyleRange(open.start, end, boldSpan))
            paragraphRanges.add(ParagraphRange(open.start, end, ParagraphStyle(lineHeight = style.lineHeight)))
        }
    }

    val lastGtIndex = html.lastIndexOf('>')
    var i = 0
    while (i < n) {
        val ch = html[i]
        if (ch == '<') {
            // HTML comment <!-- ... -->
            if (i + 3 < n && html[i + 1] == '!' && html[i + 2] == '-' && html[i + 3] == '-') {
                val endComment = html.indexOf("-->", i + 4)
                i = if (endComment >= 0) endComment + 3 else n
                continue
            }
            val closing = i + 1 < n && html[i + 1] == '/'
            val nameStart = if (closing) i + 2 else i + 1
            if (i < lastGtIndex && nameStart < n && isAsciiLetter(html[nameStart])) {
                var p = nameStart + 1
                while (p < n && isTagNameChar(html[p])) p++
                val nameEnd = p
                val validBoundary = nameEnd < n && (html[nameEnd] == '>' || html[nameEnd] == '/' || isAsciiSpace(html[nameEnd]))
                if (validBoundary) {
                    // Scan to closing '>' while respecting quoted attributes; require a terminating '>'.
                    val attrStart = p
                    var quote = '\u0000'
                    while (p < n) {
                        val c = html[p]
                        if (quote != '\u0000') {
                            if (c == quote) quote = '\u0000'
                        } else if (c == '"' || c == '\'') {
                            quote = c
                        } else if (c == '>') {
                            break
                        }
                        p++
                    }
                    if (p < n && html[p] == '>') {
                        val tagCloseIdx = p
                        val selfClosing = !closing && tagCloseIdx > attrStart && html[tagCloseIdx - 1] == '/'
                        val nextIndex = tagCloseIdx + 1

                        val tagLen = nameEnd - nameStart
                        if (!closing && isHiddenTag(html, nameStart, tagLen)) {
                            i = if (selfClosing) nextIndex else skipHiddenContent(html, nameStart, tagLen, nextIndex)
                            continue
                        }

                        when (classifyTag(html, nameStart, tagLen)) {
                            TagKind.H1, TagKind.H2, TagKind.H3, TagKind.H4, TagKind.H5, TagKind.H6 -> {
                                val level = html[nameStart + 1] - '0'
                                closeListItemLine()
                                if (!closing) {
                                    requestNewlines(2)
                                    headings.add(OpenHeading(level, text.length))
                                } else {
                                    closeHeading(level)
                                    requestNewlines(2)
                                }
                            }
                            TagKind.BLOCK -> {
                                closeListItemLine()
                                requestNewlines(2)
                            }
                            TagKind.BR -> {
                                if (!closing) {
                                    closeListItemLine()
                                    if (text.isNotEmpty()) {
                                        flushBreaksForText()
                                        text.append('\n')
                                    }
                                    pendingSpace = false
                                }
                            }
                            TagKind.BOLD -> {
                                if (!closing) {
                                    if (boldDepth == 0) boldStart = text.length
                                    boldDepth++
                                } else if (boldDepth > 0) {
                                    boldDepth--
                                    if (boldDepth == 0 && text.length > boldStart) {
                                        styleRanges.add(StyleRange(boldStart, text.length, boldSpan))
                                    }
                                }
                            }
                            TagKind.ITALIC -> {
                                if (!closing) {
                                    if (italicDepth == 0) italicStart = text.length
                                    italicDepth++
                                } else if (italicDepth > 0) {
                                    italicDepth--
                                    if (italicDepth == 0 && text.length > italicStart) {
                                        styleRanges.add(StyleRange(italicStart, text.length, italicSpan))
                                    }
                                }
                            }
                            TagKind.UL, TagKind.OL -> {
                                closeListItemLine()
                                requestNewlines(1)
                                if (!closing) {
                                    lists.add(ListState(ordered = html[nameStart].lowercaseChar() == 'o'))
                                } else if (lists.isNotEmpty()) {
                                    lists.removeAt(lists.lastIndex)
                                }
                            }
                            TagKind.LI -> {
                                closeListItemLine()
                                if (!closing) {
                                    if (text.isNotEmpty()) {
                                        if (pendingNewlines < 1 && text[text.length - 1] != '\n') {
                                            text.append('\n')
                                        } else if (pendingNewlines > 0) {
                                            flushBreaksForText()
                                        }
                                    }
                                    pendingNewlines = 0
                                    pendingSpace = false
                                    val indent = (lists.size - 1).coerceAtLeast(0)
                                    activeListItemStart = text.length
                                    activeListItemIndent = indent
                                    repeat(indent) { text.append("\u00a0\u00a0") }
                                    val list = lists.lastOrNull()
                                    if (list?.ordered == true) {
                                        text.append(list.next++).append(". ")
                                    } else {
                                        text.append("• ")
                                    }
                                } else {
                                    requestNewlines(1)
                                }
                            }
                            TagKind.LINK -> {
                                if (!closing) {
                                    val rawHref = extractHref(html, attrStart, tagCloseIdx)
                                    val safeUrl = rawHref?.let { decodeEntities(it).trim() }?.takeIf(::isSafeLinkUrl)
                                    openLinks.add(OpenLink(text.length, safeUrl))
                                } else if (openLinks.isNotEmpty()) {
                                    val open = openLinks.removeAt(openLinks.lastIndex)
                                    if (open.url != null && text.length > open.start) {
                                        linkRanges.add(LinkRange(open.start, text.length, open.url))
                                    }
                                }
                            }
                            TagKind.OTHER -> Unit
                        }
                        i = nextIndex
                        continue
                    }
                }
            }
            // Literal '<' in plain text (e.g. "x < limit", "<3", or unterminated "<foo")
            flushBreaksForText()
            text.append('<')
            i++
            continue
        }

        if (ch == '&') {
            val endSemi = findEntityEnd(html, i + 1, n)
            if (endSemi > i + 1) {
                val decoded = decodeEntityToken(html, i + 1, endSemi)
                if (decoded != null) {
                    if (decoded == " ") {
                        pendingSpace = true
                    } else {
                        flushBreaksForText()
                        text.append(decoded)
                    }
                    i = endSemi + 1
                    continue
                }
            }
            flushBreaksForText()
            text.append('&')
            i++
            continue
        }

        if (isAsciiSpace(ch)) {
            pendingSpace = true
            i++
            while (i < n && isAsciiSpace(html[i])) i++
            continue
        }

        // Bulk copy contiguous run of ordinary text characters
        flushBreaksForText()
        val runStart = i
        i++
        while (i < n) {
            val c = html[i]
            if (c == '<' || c == '&' || isAsciiSpace(c)) break
            i++
        }
        text.append(html, runStart, i)
    }

    // Close any unclosed formatting / heading / link / list item spans at EOF
    closeListItemLine()
    if (boldDepth > 0 && text.length > boldStart) {
        styleRanges.add(StyleRange(boldStart, text.length, boldSpan))
    }
    if (italicDepth > 0 && text.length > italicStart) {
        styleRanges.add(StyleRange(italicStart, text.length, italicSpan))
    }
    while (headings.isNotEmpty()) {
        closeHeading(headings.last().level)
    }
    while (openLinks.isNotEmpty()) {
        val open = openLinks.removeAt(openLinks.lastIndex)
        if (open.url != null && text.length > open.start) {
            linkRanges.add(LinkRange(open.start, text.length, open.url))
        }
    }

    val value = text.toString().trimEnd()
    if (value.isEmpty()) return EmptyAnnotatedString

    return AnnotatedString.Builder(value).apply {
        val limit = value.length
        for (idx in 0 until styleRanges.size) {
            val r = styleRanges[idx]
            var start = r.start.coerceIn(0, limit)
            val end = r.end.coerceIn(start, limit)
            while (start < end && value[start] == '\n') start++
            if (end > start) addStyle(r.style, start, end)
        }
        if (paragraphRanges.isNotEmpty()) {
            // Ensure ParagraphStyle ranges are non-overlapping as required by Compose AnnotatedString.
            paragraphRanges.sortWith(compareBy<ParagraphRange> { it.start }.thenByDescending { it.end })
            var lastEnd = 0
            for (idx in 0 until paragraphRanges.size) {
                val r = paragraphRanges[idx]
                var start = r.start.coerceIn(0, limit)
                var end = r.end.coerceIn(start, limit)
                while (start < end && value[start] == '\n') start++
                while (end > start && value[end - 1] == '\n') end--
                if (start < lastEnd) start = lastEnd
                if (end > start) {
                    addStyle(r.style, start, end)
                    lastEnd = end
                }
            }
        }
        for (idx in 0 until linkRanges.size) {
            val r = linkRanges[idx]
            var start = r.start.coerceIn(0, limit)
            val end = r.end.coerceIn(start, limit)
            while (start < end && value[start] == '\n') start++
            if (end > start) addLink(LinkAnnotation.Url(r.url, links), start, end)
        }
    }.toAnnotatedString()
}

private enum class TagKind { H1, H2, H3, H4, H5, H6, BLOCK, BR, BOLD, ITALIC, UL, OL, LI, LINK, OTHER }

private fun isAsciiSpace(c: Char): Boolean = c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\u000c'
private fun isAsciiLetter(c: Char): Boolean = (c in 'a'..'z') || (c in 'A'..'Z')
private fun isTagNameChar(c: Char): Boolean = isAsciiLetter(c) || (c in '0'..'9') || c == '-'

private fun regionEqualsIgnoreCase(src: String, start: Int, len: Int, target: String): Boolean {
    if (len != target.length) return false
    for (k in 0 until len) {
        if (src[start + k].lowercaseChar() != target[k]) return false
    }
    return true
}

private fun isHiddenTag(src: String, start: Int, len: Int): Boolean = when (len) {
    3 -> regionEqualsIgnoreCase(src, start, len, "svg")
    5 -> regionEqualsIgnoreCase(src, start, len, "style")
    6 -> regionEqualsIgnoreCase(src, start, len, "script") ||
        regionEqualsIgnoreCase(src, start, len, "iframe") ||
        regionEqualsIgnoreCase(src, start, len, "object")
    else -> false
}

private fun skipHiddenContent(html: String, tagStart: Int, tagLen: Int, from: Int): Int {
    val n = html.length
    var i = from
    while (i < n) {
        val lt = html.indexOf('<', i)
        if (lt < 0) return n
        if (lt + 2 + tagLen <= n && html[lt + 1] == '/') {
            var match = true
            for (k in 0 until tagLen) {
                if (html[lt + 2 + k].lowercaseChar() != html[tagStart + k].lowercaseChar()) {
                    match = false
                    break
                }
            }
            if (match) {
                var p = lt + 2 + tagLen
                while (p < n && isAsciiSpace(html[p])) p++
                if (p < n && html[p] == '>') return p + 1
            }
        }
        i = lt + 1
    }
    return n
}

private fun classifyTag(src: String, start: Int, len: Int): TagKind = when (len) {
    1 -> when (src[start].lowercaseChar()) {
        'p' -> TagKind.BLOCK
        'b' -> TagKind.BOLD
        'i' -> TagKind.ITALIC
        'a' -> TagKind.LINK
        else -> TagKind.OTHER
    }
    2 -> {
        val c0 = src[start].lowercaseChar()
        val c1 = src[start + 1].lowercaseChar()
        when {
            c0 == 'b' && c1 == 'r' -> TagKind.BR
            c0 == 'e' && c1 == 'm' -> TagKind.ITALIC
            c0 == 'u' && c1 == 'l' -> TagKind.UL
            c0 == 'o' && c1 == 'l' -> TagKind.OL
            c0 == 'l' && c1 == 'i' -> TagKind.LI
            c0 == 'h' && c1 in '1'..'6' -> when (c1) {
                '1' -> TagKind.H1
                '2' -> TagKind.H2
                '3' -> TagKind.H3
                '4' -> TagKind.H4
                '5' -> TagKind.H5
                else -> TagKind.H6
            }
            else -> TagKind.OTHER
        }
    }
    3 -> if (regionEqualsIgnoreCase(src, start, len, "div")) TagKind.BLOCK else TagKind.OTHER
    6 -> if (regionEqualsIgnoreCase(src, start, len, "strong")) TagKind.BOLD else TagKind.OTHER
    7 -> if (regionEqualsIgnoreCase(src, start, len, "section") || regionEqualsIgnoreCase(src, start, len, "article")) TagKind.BLOCK else TagKind.OTHER
    else -> TagKind.OTHER
}

private fun extractHref(html: String, start: Int, end: Int): String? {
    var p = start
    while (p < end) {
        while (p < end && (isAsciiSpace(html[p]) || html[p] == '/')) p++
        if (p >= end) return null
        val nameStart = p
        while (p < end && !isAsciiSpace(html[p]) && html[p] != '=' && html[p] != '>') p++
        val nameLen = p - nameStart
        while (p < end && isAsciiSpace(html[p])) p++
        if (p < end && html[p] == '=') {
            p++
            while (p < end && isAsciiSpace(html[p])) p++
            if (p >= end) return null
            val valStart: Int
            val valEnd: Int
            val q = html[p]
            if (q == '"' || q == '\'') {
                p++
                valStart = p
                while (p < end && html[p] != q) p++
                valEnd = p
                if (p < end) p++
            } else {
                valStart = p
                while (p < end && !isAsciiSpace(html[p]) && html[p] != '>') p++
                valEnd = p
            }
            if (nameLen == 4 && regionEqualsIgnoreCase(html, nameStart, 4, "href")) {
                return html.substring(valStart, valEnd)
            }
        }
    }
    return null
}

private fun isSafeLinkUrl(url: String): Boolean {
    if (url.length < 6) return false
    return url.startsWith("https:", ignoreCase = true) ||
        url.startsWith("http:", ignoreCase = true) ||
        url.startsWith("mailto:", ignoreCase = true)
}

private fun findEntityEnd(src: String, start: Int, limit: Int): Int {
    val maxEnd = (start + 32).coerceAtMost(limit)
    var p = start
    while (p < maxEnd) {
        val c = src[p]
        if (c == ';') return p
        if (c == '&' || c == '<' || isAsciiSpace(c)) return -1
        p++
    }
    return -1
}

private fun decodeEntities(value: String): String {
    val firstAmp = value.indexOf('&')
    if (firstAmp < 0) return value
    val sb = StringBuilder(value.length)
    sb.append(value, 0, firstAmp)
    var i = firstAmp
    val n = value.length
    while (i < n) {
        if (value[i] == '&') {
            val semi = findEntityEnd(value, i + 1, n)
            if (semi > i + 1) {
                val decoded = decodeEntityToken(value, i + 1, semi)
                if (decoded != null) {
                    sb.append(decoded)
                    i = semi + 1
                    continue
                }
            }
        }
        sb.append(value[i])
        i++
    }
    return sb.toString()
}

// HTML5 Windows-1252 C1 replacement table for numeric character references 0x80..0x9F.
private val Windows1252C1Table = intArrayOf(
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021,
    0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
    0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
)

// Complete HTML4 named entity set (case-sensitive per HTML spec).
private val HtmlNamedEntities: Map<String, String> = hashMapOf(
    "quot" to "\"", "amp" to "&", "apos" to "'", "lt" to "<", "gt" to ">",
    "nbsp" to "\u00A0", "iexcl" to "\u00A1", "cent" to "\u00A2", "pound" to "\u00A3",
    "curren" to "\u00A4", "yen" to "\u00A5", "brvbar" to "\u00A6", "sect" to "\u00A7",
    "uml" to "\u00A8", "copy" to "\u00A9", "ordf" to "\u00AA", "laquo" to "\u00AB",
    "not" to "\u00AC", "shy" to "\u00AD", "reg" to "\u00AE", "macr" to "\u00AF",
    "deg" to "\u00B0", "plusmn" to "\u00B1", "sup2" to "\u00B2", "sup3" to "\u00B3",
    "acute" to "\u00B4", "micro" to "\u00B5", "para" to "\u00B6", "middot" to "\u00B7",
    "cedil" to "\u00B8", "sup1" to "\u00B9", "ordm" to "\u00BA", "raquo" to "\u00BB",
    "frac14" to "\u00BC", "frac12" to "\u00BD", "frac34" to "\u00BE", "iquest" to "\u00BF",
    "Agrave" to "\u00C0", "Aacute" to "\u00C1", "Acirc" to "\u00C2", "Atilde" to "\u00C3",
    "Auml" to "\u00C4", "Aring" to "\u00C5", "AElig" to "\u00C6", "Ccedil" to "\u00C7",
    "Egrave" to "\u00C8", "Eacute" to "\u00C9", "Ecirc" to "\u00CA", "Euml" to "\u00CB",
    "Igrave" to "\u00CC", "Iacute" to "\u00CD", "Icirc" to "\u00CE", "Iuml" to "\u00CF",
    "ETH" to "\u00D0", "Ntilde" to "\u00D1", "Ograve" to "\u00D2", "Oacute" to "\u00D3",
    "Ocirc" to "\u00D4", "Otilde" to "\u00D5", "Ouml" to "\u00D6", "times" to "\u00D7",
    "Oslash" to "\u00D8", "Ugrave" to "\u00D9", "Uacute" to "\u00DA", "Ucirc" to "\u00DB",
    "Uuml" to "\u00DC", "Yacute" to "\u00DD", "THORN" to "\u00DE", "szlig" to "\u00DF",
    "agrave" to "\u00E0", "aacute" to "\u00E1", "acirc" to "\u00E2", "atilde" to "\u00E3",
    "auml" to "\u00E4", "aring" to "\u00E5", "aelig" to "\u00E6", "ccedil" to "\u00E7",
    "egrave" to "\u00E8", "eacute" to "\u00E9", "ecirc" to "\u00EA", "euml" to "\u00EB",
    "igrave" to "\u00EC", "iacute" to "\u00ED", "icirc" to "\u00EE", "iuml" to "\u00EF",
    "eth" to "\u00F0", "ntilde" to "\u00F1", "ograve" to "\u00F2", "oacute" to "\u00F3",
    "ocirc" to "\u00F4", "otilde" to "\u00F5", "ouml" to "\u00F6", "divide" to "\u00F7",
    "oslash" to "\u00F8", "ugrave" to "\u00F9", "uacute" to "\u00FA", "ucirc" to "\u00FB",
    "uuml" to "\u00FC", "yacute" to "\u00FD", "thorn" to "\u00FE", "yuml" to "\u00FF",
    "OElig" to "\u0152", "oelig" to "\u0153", "Scaron" to "\u0160", "scaron" to "\u0161",
    "Yuml" to "\u0178", "fnof" to "\u0192", "circ" to "\u02C6", "tilde" to "\u02DC",
    "Alpha" to "\u0391", "Beta" to "\u0392", "Gamma" to "\u0393", "Delta" to "\u0394",
    "Epsilon" to "\u0395", "Zeta" to "\u0396", "Eta" to "\u0397", "Theta" to "\u0398",
    "Iota" to "\u0399", "Kappa" to "\u039A", "Lambda" to "\u039B", "Mu" to "\u039C",
    "Nu" to "\u039D", "Xi" to "\u039E", "Omicron" to "\u039F", "Pi" to "\u03A0",
    "Rho" to "\u03A1", "Sigma" to "\u03A3", "Tau" to "\u03A4", "Upsilon" to "\u03A5",
    "Phi" to "\u03A6", "Chi" to "\u03A7", "Psi" to "\u03A8", "Omega" to "\u03A9",
    "alpha" to "\u03B1", "beta" to "\u03B2", "gamma" to "\u03B3", "delta" to "\u03B4",
    "epsilon" to "\u03B5", "zeta" to "\u03B6", "eta" to "\u03B7", "theta" to "\u03B8",
    "iota" to "\u03B9", "kappa" to "\u03BA", "lambda" to "\u03BB", "mu" to "\u03BC",
    "nu" to "\u03BD", "xi" to "\u03BE", "omicron" to "\u03BF", "pi" to "\u03C0",
    "rho" to "\u03C1", "sigmaf" to "\u03C2", "sigma" to "\u03C3", "tau" to "\u03C4",
    "upsilon" to "\u03C5", "phi" to "\u03C6", "chi" to "\u03C7", "psi" to "\u03C8",
    "omega" to "\u03C9", "thetasym" to "\u03D1", "upsih" to "\u03D2", "piv" to "\u03D6",
    "ensp" to "\u2002", "emsp" to "\u2003", "thinsp" to "\u2009", "zwnj" to "\u200C",
    "zwj" to "\u200D", "lrm" to "\u200E", "rlm" to "\u200F", "ndash" to "\u2013",
    "mdash" to "\u2014", "lsquo" to "\u2018", "rsquo" to "\u2019", "sbquo" to "\u201A",
    "ldquo" to "\u201C", "rdquo" to "\u201D", "bdquo" to "\u201E", "dagger" to "\u2020",
    "Dagger" to "\u2021", "bull" to "\u2022", "hellip" to "\u2026", "permil" to "\u2030",
    "prime" to "\u2032", "Prime" to "\u2033", "lsaquo" to "\u2039", "rsaquo" to "\u203A",
    "oline" to "\u203E", "frasl" to "\u2044", "euro" to "\u20AC", "image" to "\u2111",
    "weierp" to "\u2118", "real" to "\u211C", "trade" to "\u2122", "alefsym" to "\u2135",
    "larr" to "\u2190", "uarr" to "\u2191", "rarr" to "\u2192", "darr" to "\u2193",
    "harr" to "\u2194", "crarr" to "\u21B5", "lArr" to "\u21D0", "uArr" to "\u21D1",
    "rArr" to "\u21D2", "dArr" to "\u21D3", "hArr" to "\u21D4", "forall" to "\u2200",
    "part" to "\u2202", "exist" to "\u2203", "empty" to "\u2205", "nabla" to "\u2207",
    "isin" to "\u2208", "notin" to "\u2209", "ni" to "\u220B", "prod" to "\u220F",
    "sum" to "\u2211", "minus" to "\u2212", "lowast" to "\u2217", "radic" to "\u221A",
    "prop" to "\u221D", "infin" to "\u221E", "ang" to "\u2220", "and" to "\u2227",
    "or" to "\u2228", "cap" to "\u2229", "cup" to "\u222A", "int" to "\u222B",
    "there4" to "\u2234", "sim" to "\u223C", "cong" to "\u2245", "asymp" to "\u2248",
    "ne" to "\u2260", "equiv" to "\u2261", "le" to "\u2264", "ge" to "\u2265",
    "sub" to "\u2282", "sup" to "\u2283", "nsub" to "\u2284", "sube" to "\u2286",
    "supe" to "\u2287", "oplus" to "\u2295", "otimes" to "\u2297", "perp" to "\u22A5",
    "sdot" to "\u22C5", "lceil" to "\u2308", "rceil" to "\u2309", "lfloor" to "\u230A",
    "rfloor" to "\u230B", "lang" to "\u2329", "rang" to "\u232A", "loz" to "\u25CA",
    "spades" to "\u2660", "clubs" to "\u2663", "hearts" to "\u2665", "diams" to "\u2666",
)

private val rareEntityFallbackCache = LruCache<String, String>(256)

private fun decodeEntityToken(src: String, start: Int, end: Int): String? {
    val len = end - start
    if (src[start] == '#') {
        if (len < 2) return null
        val rawCodePoint = if (src[start + 1] == 'x' || src[start + 1] == 'X') {
            parseHex(src, start + 2, end)
        } else {
            parseDecimal(src, start + 1, end)
        }
        if (rawCodePoint < 0) return null
        val codePoint = when {
            rawCodePoint == 0 || rawCodePoint in 0xD800..0xDFFF || rawCodePoint > 0x10FFFF -> 0xFFFD
            rawCodePoint in 0x80..0x9F -> Windows1252C1Table[rawCodePoint - 0x80]
            else -> rawCodePoint
        }
        return if (codePoint <= 0xFFFF) codePoint.toChar().toString() else String(Character.toChars(codePoint))
    }
    // Allocation-free fast path for the most frequent HTML/XML entities
    when (len) {
        2 -> when {
            src.regionMatches(start, "lt", 0, 2, ignoreCase = true) -> return "<"
            src.regionMatches(start, "gt", 0, 2, ignoreCase = true) -> return ">"
        }
        3 -> when {
            src.regionMatches(start, "amp", 0, 3, ignoreCase = true) -> return "&"
            src.regionMatches(start, "reg", 0, 3) -> return "\u00AE"
            src.regionMatches(start, "yen", 0, 3) -> return "\u00A5"
            src.regionMatches(start, "shy", 0, 3) -> return "\u00AD"
        }
        4 -> when {
            src.regionMatches(start, "quot", 0, 4, ignoreCase = true) -> return "\""
            src.regionMatches(start, "apos", 0, 4, ignoreCase = true) -> return "'"
            src.regionMatches(start, "nbsp", 0, 4, ignoreCase = true) -> return "\u00A0"
            src.regionMatches(start, "copy", 0, 4) -> return "\u00A9"
            src.regionMatches(start, "bull", 0, 4) -> return "\u2022"
            src.regionMatches(start, "euro", 0, 4) -> return "\u20AC"
            src.regionMatches(start, "cent", 0, 4) -> return "\u00A2"
        }
        5 -> when {
            src.regionMatches(start, "mdash", 0, 5) -> return "\u2014"
            src.regionMatches(start, "ndash", 0, 5) -> return "\u2013"
            src.regionMatches(start, "lsquo", 0, 5) -> return "\u2018"
            src.regionMatches(start, "rsquo", 0, 5) -> return "\u2019"
            src.regionMatches(start, "ldquo", 0, 5) -> return "\u201C"
            src.regionMatches(start, "rdquo", 0, 5) -> return "\u201D"
            src.regionMatches(start, "trade", 0, 5) -> return "\u2122"
        }
        6 -> when {
            src.regionMatches(start, "hellip", 0, 6) -> return "\u2026"
            src.regionMatches(start, "middot", 0, 6) -> return "\u00B7"
        }
    }
    for (p in start until end) {
        val c = src[p]
        if (!isAsciiLetter(c) && c !in '0'..'9') return null
    }
    val name = src.substring(start, end)
    HtmlNamedEntities[name]?.let { return it }
    val cached = rareEntityFallbackCache.get(name)
    if (cached != null) return cached.ifEmpty { null }
    val token = "&$name;"
    val decoded = runCatching { Html.fromHtml(token, Html.FROM_HTML_MODE_COMPACT).toString() }.getOrNull()
    val resolved = if (decoded != null && decoded != token && decoded.isNotEmpty()) decoded else ""
    rareEntityFallbackCache.put(name, resolved)
    return resolved.ifEmpty { null }
}

private fun parseDecimal(src: String, start: Int, end: Int): Int {
    if (start >= end) return -1
    var acc = 0
    for (p in start until end) {
        val d = src[p] - '0'
        if (d !in 0..9) return -1
        acc = acc * 10 + d
        if (acc > 0x10FFFF) return -1
    }
    return acc
}

private fun parseHex(src: String, start: Int, end: Int): Int {
    if (start >= end) return -1
    var acc = 0
    for (p in start until end) {
        val c = src[p]
        val d = when (c) {
            in '0'..'9' -> c - '0'
            in 'a'..'f' -> c - 'a' + 10
            in 'A'..'F' -> c - 'A' + 10
            else -> return -1
        }
        acc = (acc shl 4) or d
        if (acc > 0x10FFFF) return -1
    }
    return acc
}
