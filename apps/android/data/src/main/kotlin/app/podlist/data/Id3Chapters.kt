package app.podlist.data

import app.podlist.domain.Artwork
import app.podlist.domain.Chapter
import app.podlist.domain.ProtocolJson
import kotlinx.serialization.Serializable
import uniffi.podlist_core_ffi.coreId3TagSize
import uniffi.podlist_core_ffi.corePictureInAudio
import uniffi.podlist_core_ffi.coreReadId3TagJson
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile

const val Id3InitialProbeBytes = 16 * 1024

/** The ID3v2.3/v2.4 tag at the start of audio, read by Rust `packages/core`. [artwork] is the cover inside the audio. */
@Serializable
data class Id3Tag(val chapters: List<Chapter>, val artwork: Artwork? = null)

/** How long the tag is that audio starting with [bytes] has, or null without one. Fails for one that is too long to read. */
internal fun id3TagSize(bytes: ByteArray): Int? = coreId3TagSize(bytes)?.toInt()

/** Fails if [bytes] ends before the tag does: its Chapters wouldn't be all of them. */
fun readId3Tag(bytes: ByteArray, audioUrl: String): Id3Tag = ProtocolJson.decodeFromString(coreReadId3TagJson(bytes, audioUrl))

/** Reads 16 KiB first, and the rest only of a tag that is longer. */
fun publishedId3Tag(audioUrl: String, http: PublisherTransport): Id3Tag {
    val start = http.range(audioUrl, 0, Id3InitialProbeBytes)
    val size = id3TagSize(start) ?: 0
    val rest = if (size > start.size) http.range(audioUrl, start.size, size - start.size) else byteArrayOf()
    return readId3Tag(start + rest, audioUrl)
}

fun storedId3Tag(file: File, audioUrl: String): Id3Tag = file.inputStream().use { input ->
    val start = input.readNBytes(Id3InitialProbeBytes)
    val size = id3TagSize(start) ?: 0
    readId3Tag(if (size > start.size) start + input.readNBytes(size - start.size) else start, audioUrl)
}

/** A picture inside an audio file. Its Artwork address is the audio's, with the bytes it is at. */
class PictureInAudio private constructor(val audioUrl: String, private val offset: Int, private val length: Int) {
    fun read(file: File): ByteArray = RandomAccessFile(file, "r").use { audio ->
        audio.seek(offset.toLong())
        ByteArray(length).also(audio::readFully)
    }
    fun read(http: PublisherTransport): ByteArray =
        http.range(audioUrl, offset, length).also { if (it.size != length) throw IOException("The audio ends inside a picture") }

    companion object {
        fun at(artworkUrl: String): PictureInAudio? =
            corePictureInAudio(artworkUrl)?.let { PictureInAudio(it.audioUrl, it.offset.toInt(), it.length.toInt()) }
        /** The SQL condition that [column] is the address of one. */
        internal fun isOne(column: String) = "coalesce(instr($column, '#podlist-picture='), 0) > 0"
    }
}
