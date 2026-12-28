@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import android.net.Uri
import androidx.core.net.toUri
import androidx.media3.common.C
import androidx.media3.common.PriorityTaskManager
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.CacheWriter
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap

private const val MB = 1024L * 1024

/** At most 200 MB, about three hours at 128 kbps, and never more than a twentieth of the free space. */
internal fun streamCacheLimit(freeBytes: Long): Long = (freeBytes / 20).coerceIn(0, 200 * MB)

/** Bytes worth having before the next Entry starts. A resumed Entry needs its header, then the audio
 * around its Position, which is only an estimate from the average bitrate. */
internal fun prefetchRanges(start: Double, duration: Double?, total: Long?): List<Pair<Long, Long>> {
    val whole = total ?: Long.MAX_VALUE
    if (start < 1) return listOf(0L to minOf(2 * MB, whole))
    val header = 0L to minOf(MB / 2, whole)
    if (total == null || duration == null || duration <= start) return listOf(header)
    val offset = (total * (start / duration)).toLong().minus(MB / 8).coerceAtLeast(header.second)
    return if (offset >= total) listOf(header) else listOf(header, offset to minOf(2 * MB, total - offset))
}

/** Which response the bytes came from. Null when the host gives nothing to compare. */
internal fun streamIdentity(headers: Map<String, List<String>>): Pair<String?, Long?>? {
    fun header(name: String) = headers.entries.firstOrNull { it.key.equals(name, ignoreCase = true) }?.value?.firstOrNull()
    val total = header("Content-Range")?.substringAfterLast('/')?.toLongOrNull()
        ?: header("Content-Length")?.toLongOrNull().takeIf { header("Content-Range") == null }
    val validator = header("ETag")?.takeUnless { it.startsWith("W/") } ?: header("Last-Modified")
    return if (total == null && validator == null) null else validator to total
}

/** Streamed audio kept on disk for the player service's lifetime, so going back doesn't fetch it again.
 *
 * Every service starts empty and deletes what an earlier process left. Files live in the system's cache
 * directory, separate from Downloads. Keys hash the Library, enclosure and its update time: another
 * account can't read them, and no address or token is stored in one. Authorization is added below this
 * layer. A host that serves different bytes for one address is streamed without the cache. */
internal class StreamCache(
    context: Context, private val http: DataSource.Factory,
    // Optional streaming writes must fit without reclaiming other apps' caches.
    private val freeSpace: () -> Long = { android.os.StatFs(context.cacheDir.absolutePath).availableBytes },
) : DataSource.Factory {
    private val root = File(context.cacheDir, "streams")
    private val directory = File(root, UUID.randomUUID().toString())
    private val database = StandaloneDatabaseProvider(context)
    private val cache = SimpleCache(directory, LeastRecentlyUsedCacheEvictor(streamCacheLimit(freeSpace())), database)
    private val ready by lazy { runCatching { cache.checkInitialization() }.isSuccess }
    private val identities = ConcurrentHashMap<String, Pair<String?, Long?>>()
    private val unstable = ConcurrentHashMap.newKeySet<String>()
    private val priorities = PriorityTaskManager()
    @Volatile private var writer: CacheWriter? = null

    val playbackPriorities get() = priorities
    val bytes get() = cache.cacheSpace

    fun key(library: String, url: String, updatedAt: Long?): String? =
        if (url.toUri().scheme !in setOf("http", "https")) null else sha256Hex("$library\n$updatedAt\n$url")

    private val validated = DataSource.Factory { ValidatedSource(http.createDataSource()) }
    private fun cached(write: Boolean) = CacheDataSource.Factory().setCache(cache).setUpstreamDataSourceFactory(validated)
        .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
        .apply { if (!write) setCacheWriteDataSinkFactory(null) }

    override fun createDataSource(): DataSource = StreamSource()

    /** Blocking. Yields to the player's own loading and stops at [cancelPrefetch] or an interrupt. */
    fun prefetch(url: String, key: String, start: Double, duration: Double?) {
        if (!ready || freeSpace() < ReservedBytes || key in unstable) return
        val source = cached(write = true).setUpstreamPriorityTaskManager(priorities).setUpstreamPriority(C.PRIORITY_DOWNLOAD)
        priorities.add(C.PRIORITY_DOWNLOAD)
        try {
            var index = 0
            while (true) {
                // The first response supplies the total that locates a resumed Position.
                val (offset, length) = prefetchRanges(start, duration, identities[key]?.second).getOrNull(index++) ?: break
                val spec = DataSpec.Builder().setUri(url).setPosition(offset).setLength(length).setKey(key).build()
                val next = CacheWriter(source.createDataSource(), spec, null, null).also { writer = it }
                while (true) {
                    if (Thread.interrupted()) throw InterruptedException()
                    priorities.proceed(C.PRIORITY_DOWNLOAD)
                    try { next.cache(); break } catch (_: PriorityTaskManager.PriorityTooLowException) { }
                }
            }
        } finally {
            writer = null
            priorities.remove(C.PRIORITY_DOWNLOAD)
        }
    }
    fun cancelPrefetch() { writer?.cancel() }
    fun cachedBytes(key: String): Long = cache.getCachedBytes(key, 0, C.LENGTH_UNSET.toLong())

    /** Off the main thread. */
    fun deleteEarlier() {
        root.listFiles().orEmpty().filter { it != directory }.forEach { SimpleCache.delete(it, database); it.deleteRecursively() }
    }
    fun clear() {
        if (ready) cache.keys.toList().forEach(cache::removeResource)
        identities.clear()
        unstable.clear()
    }
    fun release() {
        cache.release()
        SimpleCache.delete(directory, database)
        directory.deleteRecursively()
        database.close()
    }

    private fun changed(key: String): Nothing {
        // Bytes from both responses would splice two recordings. Drop them, let the player's
        // retry reopen this Position, and leave this address out of the cache from here on.
        unstable += key
        cache.removeResource(key)
        throw IOException("Streamed audio changed on its host")
    }

    /** Chooses per request, so low storage or an unstable address falls back without reloading. */
    private inner class StreamSource : DataSource {
        private val listeners = mutableListOf<TransferListener>()
        private var active: DataSource? = null
        override fun addTransferListener(transferListener: TransferListener) { listeners += transferListener }
        override fun open(dataSpec: DataSpec): Long {
            val key = dataSpec.key
            val source = if (key == null || key in unstable || !ready) http.createDataSource()
                else cached(write = freeSpace() >= ReservedBytes).createDataSource()
            listeners.forEach(source::addTransferListener)
            active = source
            val length = source.open(dataSpec)
            // Opening a prefetched prefix can read entirely from cache. Media3
            // then reports LENGTH_UNSET even though the range response gave us
            // the full file size. MP3 seeking needs that size on the first open.
            if (length != C.LENGTH_UNSET.toLong() || key == null || key in unstable) return length
            val total = identities[key]?.second ?: return length
            return if (total > dataSpec.position) total - dataSpec.position else length
        }
        override fun read(buffer: ByteArray, offset: Int, length: Int) = checkNotNull(active).read(buffer, offset, length)
        override fun getUri(): Uri? = active?.uri
        override fun getResponseHeaders(): Map<String, List<String>> = active?.responseHeaders ?: emptyMap()
        override fun close() { active.also { active = null }?.close() }
    }

    private inner class ValidatedSource(private val source: DataSource) : DataSource by source {
        // Interface delegation leaves Java default methods to the interface.
        override fun getResponseHeaders(): Map<String, List<String>> = source.responseHeaders
        override fun open(dataSpec: DataSpec): Long {
            val length = source.open(dataSpec)
            val key = dataSpec.key ?: return length
            val identity = streamIdentity(source.responseHeaders)
            if (identity == null) unstable += key
            else {
                val known = identities.putIfAbsent(key, identity)
                if (known != null && known != identity) changed(key)
            }
            return length
        }
    }

    private companion object { const val ReservedBytes = 300 * MB }
}
