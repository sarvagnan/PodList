package app.podlist.data

import app.podlist.domain.Chapter
import app.podlist.domain.ProtocolJson
import uniffi.podlist_core_ffi.coreId3TagSize
import uniffi.podlist_core_ffi.coreParseId3ChaptersJson
import java.io.File

const val Id3InitialProbeBytes = 16 * 1024
const val Id3ProbeBytes = 512 * 1024

/** Returns the total ID3v2.3/v2.4 tag size in bytes (10-byte header + syncsafe body + optional v2.4 footer),
 * or null when [bytes] does not start with a supported ID3v2 header. Backed by Rust `packages/core`. */
internal fun id3TagSize(bytes: ByteArray): Long? = coreId3TagSize(bytes)?.toLong()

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

/** Bounded ID3v2.3/v2.4 CHAP parser backed by Rust `packages/core`. */
fun id3Chapters(bytes: ByteArray): List<Chapter> =
    ProtocolJson.decodeFromString(coreParseId3ChaptersJson(bytes))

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
