package app.podlist

import android.util.LruCache
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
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

private data class ShowNotesCacheKey(
    val html: String,
    val typography: Typography,
    val links: TextLinkStyles,
)

private val showNotesCache = LruCache<ShowNotesCacheKey, AnnotatedString>(128)
private val EmptyAnnotatedString = AnnotatedString("")

internal fun clearShowNotesCache() {
    showNotesCache.evictAll()
}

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
    val key = ShowNotesCacheKey(html, typography, links)
    showNotesCache.get(key)?.let { return it }
    val parsed = parseShowNotesHtml(html, typography, links)
    showNotesCache.put(key, parsed)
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
            var p = i + 1
            while (p < n && isAsciiSpace(html[p])) p++
            val closing = p < n && html[p] == '/'
            if (closing) {
                p++
                while (p < n && isAsciiSpace(html[p])) p++
            }
            val nameStart = p
            if (p < n && isAsciiLetter(html[p])) {
                p++
                while (p < n && isTagNameChar(html[p])) p++
                val nameEnd = p
                // Scan to closing '>' while respecting quoted attributes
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
                val tagCloseIdx = p
                val selfClosing = !closing && tagCloseIdx > attrStart && html[tagCloseIdx - 1] == '/'
                val nextIndex = if (tagCloseIdx < n) tagCloseIdx + 1 else n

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
            } else {
                // Lone '<' in plain text
                flushBreaksForText()
                text.append('<')
                i++
                continue
            }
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
    val maxEnd = (start + 12).coerceAtMost(limit)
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

private fun decodeEntityToken(src: String, start: Int, end: Int): String? {
    val len = end - start
    if (len <= 0) return null
    if (src[start] == '#') {
        if (len < 2) return null
        val codePoint = if (src[start + 1] == 'x' || src[start + 1] == 'X') {
            parseHex(src, start + 2, end)
        } else {
            parseDecimal(src, start + 1, end)
        }
        if (codePoint < 0 || !Character.isValidCodePoint(codePoint)) return null
        return if (codePoint <= 0xFFFF) codePoint.toChar().toString() else String(Character.toChars(codePoint))
    }
    return when (len) {
        2 -> when {
            src.regionMatches(start, "lt", 0, 2, ignoreCase = true) -> "<"
            src.regionMatches(start, "gt", 0, 2, ignoreCase = true) -> ">"
            else -> null
        }
        3 -> when {
            src.regionMatches(start, "amp", 0, 3, ignoreCase = true) -> "&"
            src.regionMatches(start, "reg", 0, 3, ignoreCase = true) -> "\u00AE"
            src.regionMatches(start, "yen", 0, 3, ignoreCase = true) -> "\u00A5"
            src.regionMatches(start, "shy", 0, 3, ignoreCase = true) -> "\u00AD"
            else -> null
        }
        4 -> when {
            src.regionMatches(start, "quot", 0, 4, ignoreCase = true) -> "\""
            src.regionMatches(start, "apos", 0, 4, ignoreCase = true) -> "'"
            src.regionMatches(start, "nbsp", 0, 4, ignoreCase = true) -> "\u00A0"
            src.regionMatches(start, "copy", 0, 4, ignoreCase = true) -> "\u00A9"
            src.regionMatches(start, "bull", 0, 4, ignoreCase = true) -> "\u2022"
            src.regionMatches(start, "euro", 0, 4, ignoreCase = true) -> "\u20AC"
            src.regionMatches(start, "cent", 0, 4, ignoreCase = true) -> "\u00A2"
            else -> null
        }
        5 -> when {
            src.regionMatches(start, "mdash", 0, 5, ignoreCase = true) -> "\u2014"
            src.regionMatches(start, "ndash", 0, 5, ignoreCase = true) -> "\u2013"
            src.regionMatches(start, "lsquo", 0, 5, ignoreCase = true) -> "\u2018"
            src.regionMatches(start, "rsquo", 0, 5, ignoreCase = true) -> "\u2019"
            src.regionMatches(start, "ldquo", 0, 5, ignoreCase = true) -> "\u201C"
            src.regionMatches(start, "rdquo", 0, 5, ignoreCase = true) -> "\u201D"
            src.regionMatches(start, "trade", 0, 5, ignoreCase = true) -> "\u2122"
            src.regionMatches(start, "times", 0, 5, ignoreCase = true) -> "\u00D7"
            src.regionMatches(start, "pound", 0, 5, ignoreCase = true) -> "\u00A3"
            src.regionMatches(start, "laquo", 0, 5, ignoreCase = true) -> "\u00AB"
            src.regionMatches(start, "raquo", 0, 5, ignoreCase = true) -> "\u00BB"
            else -> null
        }
        6 -> when {
            src.regionMatches(start, "hellip", 0, 6, ignoreCase = true) -> "\u2026"
            src.regionMatches(start, "middot", 0, 6, ignoreCase = true) -> "\u00B7"
            else -> null
        }
        else -> null
    }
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
