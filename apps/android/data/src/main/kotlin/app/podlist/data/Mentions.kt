package app.podlist.data

/** Unicode 17: NFD, full default non-Turkic case fold, NFD, remove accent marks, replace
 * undecomposable accented letters (mentions-fold.py lists both). Vowel signs and kana voicing stay.
 * Generated scalar mappings keep Android/JVM Unicode versions out of the contract.
 */
object Mentions {
    private const val LowTableSize = 0x2000
    private val lowMappings = arrayOfNulls<String>(LowTableSize)
    private val highMappings = HashMap<Int, String>(2048)

    init {
        val sb = StringBuilder(8)
        for (chunk in mentionsFoldData) {
            val len = chunk.length
            var pos = 0
            while (pos < len) {
                var end = chunk.indexOf(';', pos)
                if (end < 0) end = len
                val sep = chunk.indexOf(':', pos)
                val cp = parseHex(chunk, pos, sep)
                val mapped = if (sep + 1 == end) "" else {
                    sb.setLength(0)
                    var cur = sep + 1
                    while (cur < end) {
                        var comma = chunk.indexOf(',', cur)
                        if (comma < 0 || comma > end) comma = end
                        sb.appendCodePoint(parseHex(chunk, cur, comma))
                        cur = comma + 1
                    }
                    sb.toString()
                }
                if (cp < LowTableSize) lowMappings[cp] = mapped else highMappings[cp] = mapped
                pos = end + 1
            }
        }
    }

    private fun parseHex(s: String, start: Int, end: Int): Int {
        var value = 0
        for (i in start until end) {
            val c = s[i]
            val digit = when {
                c in '0'..'9' -> c.code - '0'.code
                c in 'a'..'f' -> c.code - 'a'.code + 10
                else -> c.code - 'A'.code + 10
            }
            value = (value shl 4) or digit
        }
        return value
    }

    fun fold(text: String): String {
        val len = text.length
        var i = 0
        while (i < len) {
            val c = text[i]
            if (c.code >= 0x80 || (c >= 'A' && c <= 'Z')) break
            i++
        }
        if (i == len) return text

        var out = CharArray(len)
        text.toCharArray(out, 0, 0, i)
        var outLen = i

        fun ensureCapacity(needed: Int) {
            if (needed > out.size) {
                out = out.copyOf(maxOf(needed, out.size + (out.size ushr 1) + 16))
            }
        }

        while (i < len) {
            val c = text[i]
            val code = c.code
            if (code < 0x80) {
                ensureCapacity(outLen + 1)
                out[outLen++] = if (c >= 'A' && c <= 'Z') (code + 32).toChar() else c
                i++
            } else {
                val cp = if (Character.isHighSurrogate(c) && i + 1 < len && Character.isLowSurrogate(text[i + 1])) {
                    val low = text[i + 1]
                    i += 2
                    Character.toCodePoint(c, low)
                } else {
                    i++
                    code
                }
                if (cp in 0xac00..0xd7a3) {
                    val syllable = cp - 0xac00
                    val trail = syllable % 28
                    ensureCapacity(outLen + if (trail != 0) 3 else 2)
                    out[outLen++] = (0x1100 + syllable / 588).toChar()
                    out[outLen++] = (0x1161 + (syllable % 588) / 28).toChar()
                    if (trail != 0) out[outLen++] = (0x11a7 + trail).toChar()
                } else {
                    val mapped = if (cp < LowTableSize) lowMappings[cp] else highMappings[cp]
                    if (mapped != null) {
                        val mLen = mapped.length
                        if (mLen == 1) {
                            ensureCapacity(outLen + 1)
                            out[outLen++] = mapped[0]
                        } else if (mLen > 1) {
                            ensureCapacity(outLen + mLen)
                            mapped.toCharArray(out, outLen, 0, mLen)
                            outLen += mLen
                        }
                    } else if (cp < 0x10000) {
                        ensureCapacity(outLen + 1)
                        out[outLen++] = cp.toChar()
                    } else {
                        ensureCapacity(outLen + 2)
                        outLen += Character.toChars(cp, out, outLen)
                    }
                }
            }
        }
        return String(out, 0, outLen)
    }
}
