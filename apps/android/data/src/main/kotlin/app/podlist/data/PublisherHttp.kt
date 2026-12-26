package app.podlist.data

import java.io.IOException
import java.net.HttpURLConnection
import java.net.URI

data class PublisherResponse(val status: Int, val body: String, val etag: String? = null, val lastModified: String? = null, val bytes: ByteArray? = null)
fun interface PublisherTransport { fun get(url: String, headers: Map<String, String>): PublisherResponse }
internal fun URI.isPublisherAddress() = scheme?.lowercase() in listOf("http", "https") && host != null && userInfo == null

private val ByteRangePattern = Regex("^bytes=(\\d+)-(\\d+)$")

/** Bytes of a file, as many as it has. */
internal fun PublisherTransport.range(url: String, offset: Int, length: Int): ByteArray {
    val response = get(url, mapOf("Range" to "bytes=$offset-${offset + length - 1}"))
    if (response.status !in 200..299) throw IOException("No audio: ${response.status}")
    val bytes = response.bytes ?: byteArrayOf()
    // A host that doesn't know ranges starts at the beginning.
    return if (response.status == HttpURLConnection.HTTP_PARTIAL || offset == 0) bytes
    else bytes.copyOfRange(minOf(offset, bytes.size), minOf(offset + length, bytes.size))
}

/** The longest tag that is read (`packages/core` decides), and the most of an answer without a usable range. */
private const val RangeLimitBytes = 32L * 1024 * 1024
internal const val UnrangedLimitBytes = 512 * 1024

internal fun rangeByteLimit(headers: Map<String, String>, status: Int): Int {
    val range = headers.entries.firstOrNull { it.key.equals("Range", ignoreCase = true) }?.value ?: return UnrangedLimitBytes
    val match = ByteRangePattern.matchEntire(range.trim()) ?: return UnrangedLimitBytes
    val start = match.groupValues[1].toLongOrNull() ?: return UnrangedLimitBytes
    val end = match.groupValues[2].toLongOrNull() ?: return UnrangedLimitBytes
    if (end < start) return UnrangedLimitBytes
    val requested = if (status == HttpURLConnection.HTTP_PARTIAL) end - start + 1 else end + 1
    return minOf(requested, RangeLimitBytes).toInt()
}

/** Publisher-only boundary: bounded bodies, bounded redirects, no credentials, generic identity. */
class PublisherHttp : PublisherTransport {
    override fun get(url: String, headers: Map<String, String>): PublisherResponse {
        var target = url
        val ranged = headers.keys.any { it.equals("Range", ignoreCase = true) }
        val hasAcceptEncoding = headers.keys.any { it.equals("Accept-Encoding", ignoreCase = true) }
        repeat(6) {
            val uri = URI(target)
            require(uri.isPublisherAddress())
            val connection = uri.toURL().openConnection() as HttpURLConnection
            var keepAlive = false
            try {
                connection.connectTimeout = 10_000
                connection.readTimeout = 20_000
                connection.instanceFollowRedirects = false
                connection.setRequestProperty("User-Agent", "PodList Android")
                if (!ranged && !hasAcceptEncoding) connection.setRequestProperty("Accept-Encoding", "gzip")
                headers.forEach { (key, value) -> connection.setRequestProperty(key, value) }
                val status = connection.responseCode
                if (status in listOf(301, 302, 303, 307, 308)) {
                    target = uri.resolve(requireNotNull(connection.getHeaderField("Location"))).toString()
                    runCatching {
                        connection.inputStream.use { input ->
                            val drained = input.readNBytes(4096)
                            if (drained.size < 4096 || input.read() == -1) keepAlive = true
                        }
                    }
                } else {
                    val bytes = when (status) {
                        in 200..299 -> connection.decodedInputStream().use { input ->
                            if (ranged) {
                                val limit = rangeByteLimit(headers, status)
                                val contentLength = connection.contentLengthLong
                                val buf = input.readNBytes(limit)
                                val atEof = buf.size < limit || (contentLength >= 0 && !connection.isGzipped() && buf.size.toLong() >= contentLength) || input.read() == -1
                                if (atEof) keepAlive = true
                                buf
                            } else {
                                input.readNBytes(FeedSizeLimit + 1).also {
                                    require(it.size <= FeedSizeLimit) { "Response is too large" }
                                    keepAlive = true
                                }
                            }
                        }
                        HttpURLConnection.HTTP_NOT_MODIFIED -> {
                            runCatching { connection.inputStream.close() }
                            keepAlive = true
                            byteArrayOf()
                        }
                        else -> byteArrayOf()
                    }
                    return PublisherResponse(status, if (ranged) "" else bytes.toString(Charsets.UTF_8), connection.getHeaderField("ETag"), connection.getHeaderField("Last-Modified"), bytes.takeIf { ranged })
                }
            } finally {
                if (!keepAlive) connection.disconnect()
            }
        }
        error("Too many redirects")
    }
}
