package app.podlist

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.ImageDecoder
import android.util.LruCache
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.podlist.data.LibrarySource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URI
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import java.util.zip.GZIPInputStream

@Immutable
internal class ArtworkEntry(
    val bitmap: Bitmap,
    val imageBitmap: ImageBitmap,
    val byteCount: Int,
) {
    constructor(bitmap: Bitmap) : this(bitmap, bitmap.asImageBitmap(), bitmap.allocationByteCount.coerceAtLeast(1))
}

private val artworkByIdentity = ConcurrentHashMap<String, ConcurrentHashMap<Int, ArtworkEntry>>()

private val artworkMemory = object : LruCache<String, ArtworkEntry>(16 * 1024 * 1024) {
    override fun sizeOf(key: String, value: ArtworkEntry): Int = value.byteCount
    override fun entryRemoved(evicted: Boolean, key: String, oldValue: ArtworkEntry, newValue: ArtworkEntry?) {
        if (newValue == null) {
            val sep = key.lastIndexOf('#')
            if (sep > 0) {
                val identity = key.substring(0, sep)
                val bucket = key.substring(sep + 1).toIntOrNull()
                if (bucket != null) {
                    artworkByIdentity[identity]?.let { map ->
                        map.remove(bucket, oldValue)
                        if (map.isEmpty()) artworkByIdentity.remove(identity, map)
                    }
                }
            }
        }
    }
}

private val inFlightArtwork = ConcurrentHashMap<String, CompletableFuture<ArtworkEntry?>>()
private val diskPruneCounter = AtomicInteger(0)

private val ArtworkSizeBuckets = intArrayOf(64, 96, 128, 192, 256, 384, 512)
private val HexChars = "0123456789abcdef".toCharArray()
private val sha256Local = ThreadLocal.withInitial { MessageDigest.getInstance("SHA-256") }

internal fun sha256Hex(value: String): String {
    val digest = sha256Local.get()!!.digest(value.toByteArray())
    val chars = CharArray(digest.size * 2)
    for (i in digest.indices) {
        val b = digest[i].toInt() and 0xFF
        chars[i * 2] = HexChars[b ushr 4]
        chars[i * 2 + 1] = HexChars[b and 0x0F]
    }
    return String(chars)
}

internal fun bucketArtworkPixels(pixels: Int): Int {
    val clamped = pixels.coerceAtLeast(1)
    for (bucket in ArtworkSizeBuckets) {
        if (bucket >= clamped) return bucket
    }
    return ArtworkSizeBuckets[ArtworkSizeBuckets.lastIndex]
}

internal fun putArtworkMemory(identity: String, bucket: Int, entry: ArtworkEntry) {
    val memoryKey = "$identity#$bucket"
    artworkByIdentity.computeIfAbsent(identity) { ConcurrentHashMap(2) }[bucket] = entry
    artworkMemory.put(memoryKey, entry)
}

internal fun cachedArtwork(identity: String, pixels: Int): ArtworkEntry? {
    val bucket = bucketArtworkPixels(pixels)
    return artworkMemory.get("$identity#$bucket")
}

internal fun availableArtworkEntry(identity: String): ArtworkEntry? {
    val sizes = artworkByIdentity[identity] ?: return null
    var bestBucket = -1
    var bestEntry: ArtworkEntry? = null
    for ((bucket, entry) in sizes) {
        if (bucket > bestBucket) {
            bestBucket = bucket
            bestEntry = entry
        }
    }
    return bestEntry
}

internal fun clearArtworkMemoryCache() {
    artworkMemory.evictAll()
    artworkByIdentity.clear()
}

private const val ArtworkByteLimit = 16 * 1024 * 1024

internal fun computeSampleSize(width: Int, height: Int, targetPixels: Int): Int {
    var sample = 1
    val minDim = minOf(width, height)
    while (minDim / (sample * 2) >= targetPixels) {
        sample *= 2
    }
    return sample
}

/**
 * Decodes JPEG/PNG/WebP using BitmapFactory with power-of-2 [BitmapFactory.Options.inSampleSize]
 * downsampling directly into native decoder memory, falling back to ImageDecoder for AVIF or
 * formats BitmapFactory cannot decode.
 */
internal fun decodeArtwork(bytes: ByteArray, pixels: Int): Bitmap? {
    val fast = runCatching {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        val width = bounds.outWidth
        val height = bounds.outHeight
        if (width <= 0 || height <= 0) return@runCatching null
        val options = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(width, height, pixels)
            inPreferredConfig = if (bounds.outMimeType == "image/jpeg") Bitmap.Config.RGB_565 else Bitmap.Config.ARGB_8888
        }
        val decoded = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return@runCatching null
        val decodedMin = minOf(decoded.width, decoded.height)
        if (decodedMin > pixels) {
            val scale = pixels.toDouble() / decodedMin.toDouble()
            val targetW = (decoded.width * scale).toInt().coerceAtLeast(1)
            val targetH = (decoded.height * scale).toInt().coerceAtLeast(1)
            val scaled = Bitmap.createScaledBitmap(decoded, targetW, targetH, true)
            if (scaled !== decoded) decoded.recycle()
            scaled
        } else {
            decoded
        }
    }.getOrNull()
    if (fast != null) return fast

    return runCatching {
        val source = ImageDecoder.createSource(ByteBuffer.wrap(bytes))
        ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            val width = info.size.width
            val height = info.size.height
            if (width > 0 && height > 0) {
                val minDim = minOf(width, height)
                if (minDim > pixels) {
                    val scale = pixels.toDouble() / minDim.toDouble()
                    decoder.setTargetSize((width * scale).toInt().coerceAtLeast(1), (height * scale).toInt().coerceAtLeast(1))
                }
            }
            // Software allocation allows compressing to WebP for the disk cache and reading allocationByteCount.
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        }
    }.getOrNull()
}

private fun decodeArtworkFile(file: File, pixels: Int): Bitmap? = runCatching {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.path, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@runCatching null
    val options = BitmapFactory.Options().apply {
        inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, pixels)
    }
    BitmapFactory.decodeFile(file.path, options)
}.getOrNull()

internal fun artworkEndpoint(source: LibrarySource, url: String, pixels: Int, direct: Boolean): String {
    val bucket = bucketArtworkPixels(pixels)
    return if (direct || source.server == null) url else source.artwork(url, bucket)
}

/** The disk cache file for Artwork at bucketed [pixels]. */
internal fun artworkCacheFile(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): File {
    val bucket = bucketArtworkPixels(pixels)
    val cacheKey = "${artworkEndpoint(source, url, bucket, direct)}#$bucket"
    return File(File(context.cacheDir, "artwork"), sha256Hex(cacheKey))
}

internal fun <T> singleFlight(inFlight: ConcurrentHashMap<String, CompletableFuture<T>>, key: String, block: () -> T): T {
    val own = CompletableFuture<T>()
    val existing = inFlight.putIfAbsent(key, own)
    if (existing != null) return existing.get()
    return try {
        block().also { own.complete(it) }
    } catch (error: Throwable) {
        own.completeExceptionally(error)
        throw error
    } finally {
        inFlight.remove(key, own)
    }
}

private fun pruneDiskCacheIfNeeded(directory: File) {
    if (diskPruneCounter.incrementAndGet() % 32 != 0) return
    val files = directory.listFiles() ?: return
    var total = 0L
    for (f in files) total += f.length()
    if (total <= 64L * 1024L * 1024L) return
    files.sortByDescending { it.lastModified() }
    total = 0L
    for (f in files) {
        total += f.length()
        if (total > 64L * 1024L * 1024L) f.delete()
    }
}

internal fun fetchArtworkEntry(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): ArtworkEntry? {
    val bucket = bucketArtworkPixels(pixels)
    val identity = "${source.key}#$url"
    cachedArtwork(identity, bucket)?.let { return it }

    val publisherSource = direct || source.server == null
    val endpoint = artworkEndpoint(source, url, bucket, direct)
    val requestKey = "${source.key}#$endpoint#$bucket"
    return runCatching {
        singleFlight(inFlightArtwork, requestKey) {
            cachedArtwork(identity, bucket)?.let { return@singleFlight it }
            runCatching {
                val file = artworkCacheFile(context, source, url, bucket, direct)
                val directory = file.parentFile!!.also { if (!it.exists()) it.mkdirs() }
                val cached = if (file.exists()) decodeArtworkFile(file, bucket) else null
                val bitmap = cached ?: run {
                    val connection = URI(endpoint).toURL().openConnection() as HttpURLConnection
                    var keepAlive = false
                    try {
                        connection.connectTimeout = 10_000
                        connection.readTimeout = 10_000
                        connection.instanceFollowRedirects = publisherSource
                        connection.setRequestProperty("User-Agent", "PodList Android")
                        connection.setRequestProperty("Accept", "image/avif, image/webp, image/*;q=0.8")
                        connection.setRequestProperty("Accept-Encoding", "gzip")
                        if (connection.responseCode != 200) return@run null
                        val gzipped = connection.contentEncoding?.split(',')?.any { it.trim().equals("gzip", ignoreCase = true) } == true
                        val stream = if (gzipped) GZIPInputStream(connection.inputStream) else connection.inputStream
                        val bytes = stream.use { it.readNBytes(ArtworkByteLimit + 1) }
                        if (bytes.size > ArtworkByteLimit) return@run null
                        keepAlive = true
                        val decoded = decodeArtwork(bytes, bucket) ?: return@run null
                        val temporary = File.createTempFile("artwork-", ".part", directory)
                        try {
                            temporary.outputStream().use { decoded.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it) }
                            temporary.renameTo(file)
                        } finally { temporary.delete() }
                        pruneDiskCacheIfNeeded(directory)
                        decoded
                    } finally {
                        if (!keepAlive) connection.disconnect()
                    }
                }
                bitmap?.let { bmp ->
                    ArtworkEntry(bmp).also { putArtworkMemory(identity, bucket, it) }
                }
            }.getOrNull()
        }
    }.getOrNull()
}

/** Blocking: the cached Artwork, else fetched (deduplicated across concurrent callers), decoded at bucketed [pixels] and stored as WebP. Null when unavailable. */
internal fun fetchArtwork(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): Bitmap? =
    fetchArtworkEntry(context, source, url, pixels, direct)?.bitmap

private fun placeholderInitials(title: String, locale: Locale): String {
    val sb = StringBuilder(2)
    var inWord = false
    for (i in 0 until title.length) {
        val c = title[i]
        if (c.isWhitespace()) {
            inWord = false
        } else if (!inWord) {
            sb.append(c)
            if (sb.length == 2) break
            inWord = true
        }
    }
    return sb.toString().uppercase(locale)
}

/** Server Library Artwork uses its proxy; publisher and directory Artwork load directly. */
@Composable
internal fun ArtworkImage(session: Session, url: String?, size: Dp = 40.dp, direct: Boolean = false, placeholderTitle: String? = null) {
    val density = LocalDensity.current
    val pixels = bucketArtworkPixels(with(density) { size.roundToPx().coerceAtLeast(1) })
    val identity = if (url != null) "${session.source.key}#$url" else null
    // Synchronous memory cache hit avoids launching a coroutine, hopping to IO, or flashing the placeholder.
    val immediate = remember(identity, pixels) {
        if (identity != null) cachedArtwork(identity, pixels) else null
    }
    val shown: ArtworkEntry? = if (immediate != null || url == null) {
        immediate
    } else {
        val context = LocalContext.current
        val loaded by produceState<ArtworkEntry?>(
            initialValue = remember(identity) { availableArtworkEntry(identity!!) },
            identity, direct, pixels
        ) {
            val fetched = withContext(Dispatchers.IO) {
                fetchArtworkEntry(context, session.source, url, pixels, direct)
            }
            if (fetched != null) value = fetched
        }
        loaded
    }
    Box(Modifier.size(size).clip(RoundedCornerShape(4.dp)).background(MaterialTheme.colorScheme.secondaryContainer), contentAlignment = Alignment.Center) {
        if (shown != null) {
            Image(shown.imageBitmap, contentDescription = null, modifier = Modifier.size(size), contentScale = ContentScale.Crop)
        } else {
            val title = placeholderTitle?.takeIf { it.isNotBlank() } ?: stringResource(R.string.app_name)
            val locale = LocalConfiguration.current.locales[0]
            val initials = remember(title, locale) { placeholderInitials(title, locale) }
            // Artwork is decorative; its lettering scales with the tile, independently of body text.
            CompositionLocalProvider(LocalDensity provides Density(density.density, 1f)) {
                Text(initials, modifier = Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.onSecondaryContainer, fontSize = (size.value * .34f).sp,
                    fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
            }
        }
    }
}
