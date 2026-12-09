package app.podlist.data

import app.podlist.domain.Chapter
import java.io.File

const val Id3InitialProbeBytes = 16 * 1024
const val Id3ProbeBytes = 512 * 1024

/** Returns the total ID3v2.3/v2.4 tag size in bytes (10-byte header + syncsafe body + optional v2.4 footer),
 * or null when [bytes] does not start with a supported ID3v2 header. */
internal fun id3TagSize(bytes: ByteArray): Long? {
    if (bytes.size < 10) return null
    if (bytes[0] != 'I'.code.toByte() || bytes[1] != 'D'.code.toByte() || bytes[2] != '3'.code.toByte()) return null
    val version = bytes[3].toInt() and 0xFF
    val flags = bytes[5].toInt() and 0xFF
    if (version !in 3..4 || (flags and 0xC0) != 0) return null
    if ((6..9).any { (bytes[it].toInt() and 0x80) != 0 }) return null
    val bodySize = (0..3).fold(0L) { n, index -> (n shl 7) or (bytes[6 + index].toLong() and 127) }
    val footer = if (version == 4 && (flags and 0x10) != 0) 10L else 0L
    return 10L + bodySize + footer
}

/** Two-stage adaptive ID3 range probe: fetches 16 KiB first and only issues a second
 * range request when a valid ID3v2.3/v2.4 tag extends past stage 1 (capped at 512 KiB). */
fun probeId3Chapters(audioUrl: String, http: PublisherTransport): List<Chapter> {
    val first = http.get(audioUrl, mapOf("Range" to "bytes=0-${Id3InitialProbeBytes - 1}"))
    require(first.status in 200..299)
    val stage1 = first.bytes ?: byteArrayOf()
    val tagSize = id3TagSize(stage1) ?: return emptyList()
    val target = minOf(tagSize, Id3ProbeBytes.toLong()).toInt()
    if (target <= stage1.size || stage1.size < Id3InitialProbeBytes) return id3Chapters(stage1)
    val second = http.get(audioUrl, mapOf("Range" to "bytes=${stage1.size}-${target - 1}"))
    require(second.status in 200..299)
    val stage2 = second.bytes ?: byteArrayOf()
    val combined = if (second.status == 206) stage1 + stage2 else stage2
    return id3Chapters(combined)
}

/** Bounded ID3v2.3/v2.4 CHAP probe, matching the server's fallback after JSON Chapters. */
fun id3Chapters(bytes: ByteArray): List<Chapter> {
    fun ascii(at: Int, count: Int) = String(bytes, at, count, Charsets.ISO_8859_1)
    fun u32(at: Int): Long = (0..3).fold(0L) { n, index -> (n shl 8) or (bytes[at + index].toLong() and 255) }
    fun syncsafe(at: Int): Long = (0..3).fold(0L) { n, index -> (n shl 7) or (bytes[at + index].toLong() and 127) }
    if (bytes.size < 10 || ascii(0, 3) != "ID3") return emptyList()
    val version = bytes[3].toInt()
    if (version !in 3..4 || (bytes[5].toInt() and 0xC0) != 0) return emptyList()
    val end = minOf(bytes.size.toLong(), Id3ProbeBytes.toLong(), 10 + syncsafe(6)).toInt()
    fun size(at: Int) = if (version == 4) syncsafe(at) else u32(at)
    val chapters = mutableListOf<Chapter>()
    var at = 10
    while (at + 10 <= end) {
        val id = ascii(at, 4)
        val length = size(at + 4)
        if (!Regex("[A-Z0-9]{4}").matches(id) || length <= 0 || at + 10L + length > end) break
        val body = at + 10
        val bodyEnd = (body + length).toInt()
        if (id == "CHAP" && bytes[at + 9].toInt() == 0) {
            var idEnd = body
            while (idEnd < bodyEnd && bytes[idEnd].toInt() != 0) idEnd++
            if (idEnd + 17 <= bodyEnd) {
                val start = u32(idEnd + 1) / 1000.0
                var title = ""
                var sub = idEnd + 17
                while (sub + 10 <= bodyEnd) {
                    val subSize = size(sub + 4)
                    if (subSize <= 0 || sub + 10L + subSize > bodyEnd) break
                    if (ascii(sub, 4) == "TIT2" && bytes[sub + 9].toInt() == 0) {
                        val encoding = bytes[sub + 10].toInt()
                        val charset = when (encoding) { 1 -> Charsets.UTF_16; 2 -> Charsets.UTF_16BE; 3 -> Charsets.UTF_8; else -> Charsets.ISO_8859_1 }
                        title = String(bytes, sub + 11, subSize.toInt() - 1, charset).substringBefore('\u0000')
                    }
                    sub = (sub + 10L + subSize).toInt()
                }
                chapters += Chapter(start, title, null, null)
            }
        }
        at = bodyEnd
    }
    return chapters.sortedBy { it.start }
}

/** The ID3 Chapters at the start of downloaded audio. */
fun storedChapters(file: File): List<Chapter> = file.inputStream().use { input ->
    val bytes = ByteArray(minOf(file.length(), Id3ProbeBytes.toLong()).toInt())
    var read = 0
    while (read < bytes.size) {
        val count = input.read(bytes, read, bytes.size - read)
        if (count < 0) break
        read += count
    }
    id3Chapters(bytes.copyOf(read))
}
