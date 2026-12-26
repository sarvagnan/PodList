package app.podlist.data

import app.podlist.domain.SyncProtocol
import app.podlist.domain.ProtocolJson
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URLEncoder
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream

/** Only origins are stored: no credentials, paths, fragments or query parameters. */
class ServerAddress private constructor(val origin: String) {
    companion object {
        fun parse(input: String, debug: Boolean): ServerAddress {
            val uri = try { URI(input.trim()) } catch (error: Exception) { throw IllegalArgumentException("Invalid origin", error) }
            require(uri.host != null && uri.userInfo == null && uri.rawQuery == null && uri.rawFragment == null)
            require(uri.rawPath.isNullOrEmpty() || uri.rawPath == "/")
            require(uri.port == -1 || uri.port in 1..65535)
            val scheme = uri.scheme?.lowercase()
            require(scheme == "https" || (debug && scheme == "http" && uri.host == "10.0.2.2"))
            return ServerAddress(URI(scheme, null, uri.host.lowercase(), uri.port, null, null, null).toASCIIString())
        }
    }
    fun artwork(url: String, size: Int = 128): String = "$origin/api/artwork?url=${URLEncoder.encode(url, "UTF-8")}&size=$size"
}

class HttpFailure(val status: Int) : IOException("HTTP $status")

internal const val GzipRequestThresholdBytes = 1024

internal fun HttpURLConnection.isGzipped(): Boolean =
    contentEncoding?.split(',')?.any { it.trim().equals("gzip", ignoreCase = true) } == true

internal fun HttpURLConnection.decodedInputStream(): InputStream =
    if (isGzipped()) GZIPInputStream(inputStream) else inputStream

internal fun HttpURLConnection.decodedErrorStream(): InputStream? =
    errorStream?.let { if (isGzipped()) GZIPInputStream(it) else it }

internal fun gzipBytes(input: ByteArray): ByteArray {
    val output = ByteArrayOutputStream(maxOf(64, input.size / 2))
    GZIPOutputStream(output).use { it.write(input) }
    return output.toByteArray()
}

object DeviceAuthorization {
    @Volatile var lookup: (String) -> String? = { null }
    fun apply(connection: HttpURLConnection, origin: String) {
        require(!connection.instanceFollowRedirects && connection.url.toString().startsWith("$origin/api/"))
        lookup(origin)?.let { connection.setRequestProperty("Authorization", "Bearer $it") }
    }
}
class HttpTransport internal constructor(
    private val origin: String,
    private val subscriptionReadTimeoutMillis: Int = 2_000
) : SyncTransport {
    constructor(address: ServerAddress, subscriptionReadTimeoutMillis: Int = 2_000) : this(address.origin, subscriptionReadTimeoutMillis)

    private data class CachedResponse(val etag: String, val body: String)

    @Volatile private var serverAcceptsGzip = false
    private val responseCache = object : LinkedHashMap<String, CachedResponse>(32, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, CachedResponse>?): Boolean = size > 128
    }

    private fun isCacheableGet(method: String, path: String): Boolean =
        method.equals("GET", ignoreCase = true) && (
            path.startsWith("/api/directory/search?") ||
                (path.startsWith("/api/episodes/") && path.substringBefore('?').endsWith("/chapters"))
            )

    private fun observeGzipSupport(connection: HttpURLConnection) {
        val advertised = connection.headerFields.entries
            .filter { it.key.equals("Accept-Encoding", ignoreCase = true) }
            .flatMap { it.value.orEmpty() }
            .flatMap { it.split(',') }
            .any { it.trim().substringBefore(';').trim().equals("gzip", ignoreCase = true) }
        if (advertised) serverAcceptsGzip = true
    }

    override fun request(method: String, path: String, body: String?): String {
        require(path.startsWith("/api/"))
        val cacheable = isCacheableGet(method, path)
        val cached = if (cacheable) synchronized(responseCache) { responseCache[path] } else null
        val connection = URI(origin + path).toURL().openConnection() as HttpURLConnection
        var keepAlive = false
        try {
            connection.requestMethod = method
            connection.connectTimeout = 10_000
            connection.readTimeout = serverReadTimeoutMillis(method, path, subscriptionReadTimeoutMillis)
            connection.instanceFollowRedirects = false
            DeviceAuthorization.apply(connection, origin)
            connection.setRequestProperty("User-Agent", "PodList Android")
            connection.setRequestProperty("Accept", "application/json")
            connection.setRequestProperty("Accept-Encoding", "gzip")
            connection.setRequestProperty(SyncProtocol.Header, SyncProtocol.Version.toString())
            if (cached != null) connection.setRequestProperty("If-None-Match", cached.etag)
            if (body != null) {
                val raw = body.toByteArray(Charsets.UTF_8)
                val compress = method.equals("POST", ignoreCase = true) && serverAcceptsGzip && raw.size >= GzipRequestThresholdBytes
                val payload = if (compress) gzipBytes(raw) else raw
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
                if (compress) connection.setRequestProperty("Content-Encoding", "gzip")
                connection.setFixedLengthStreamingMode(payload.size)
                connection.outputStream.use { it.write(payload) }
            }
            val status = connection.responseCode
            if (connection.getHeaderField("X-PodList-Pairing") == "required") throw HttpFailure(401)
            observeGzipSupport(connection)
            if (status == HttpURLConnection.HTTP_NOT_MODIFIED) {
                runCatching { connection.inputStream.close() }
                keepAlive = true
                if (cached != null) {
                    val refreshedEtag = connection.getHeaderField("ETag")?.takeIf { it.isNotBlank() }
                    if (refreshedEtag != null && refreshedEtag != cached.etag) {
                        synchronized(responseCache) { responseCache[path] = cached.copy(etag = refreshedEtag) }
                    }
                    return cached.body
                }
                throw HttpFailure(status)
            }
            if (status !in 200..299) {
                if (status in listOf(426, 422)) {
                    val text = connection.decodedErrorStream()?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }
                    val failure = text?.let { runCatching { ProtocolJson.decodeFromString<SyncCompatibilityFailure>(it) }.getOrNull() }
                    if (failure?._tag in listOf("UpdateRequired", "UnsupportedOperation")) throw checkNotNull(failure)
                }
                throw HttpFailure(status)
            }
            val text = connection.decodedInputStream().bufferedReader(Charsets.UTF_8).use { it.readText() }
            keepAlive = true
            if (cacheable) {
                connection.getHeaderField("ETag")?.takeIf { it.isNotBlank() }?.let { etag ->
                    synchronized(responseCache) { responseCache[path] = CachedResponse(etag, text) }
                }
            }
            return text
        } finally {
            if (!keepAlive) connection.disconnect()
        }
    }
}

internal fun serverReadTimeoutMillis(method: String, path: String, subscriptionReadTimeoutMillis: Int): Int = when {
    // Refresh replies arrive after publishers respond, potentially in several batches.
    method == "POST" && path == "/api/library/refresh" -> 600_000
    method == "POST" && path.startsWith("/api/subscriptions/") && path.endsWith("/refresh") -> 30_000
    path == "/api/subscriptions/import" -> 120_000
    path == "/api/podcasts/read" || path == "/api/podcasts/episodes" -> 30_000
    path.startsWith("/api/sync/") || path.startsWith("/api/library/changes") -> 30_000
    // The server may have to read a whole tag from the publisher first.
    path.startsWith("/api/episodes/") && path.endsWith("/chapters") -> 40_000
    path == "/api/subscriptions" -> subscriptionReadTimeoutMillis
    else -> 2_000
}
