package app.podlist

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.graphics.Paint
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
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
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
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import app.podlist.data.LibrarySource
import app.podlist.data.PictureInAudio
import app.podlist.data.PublisherHttp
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

private val artworkMemory = object : LruCache<String, ArtworkEntry>(16 * 1024 * 1024) {
    override fun sizeOf(key: String, value: ArtworkEntry): Int = value.byteCount
}

private val inFlightArtwork = ConcurrentHashMap<String, CompletableFuture<ArtworkEntry?>>()
private val diskPruneCounter = AtomicInteger(0)

private const val BrowseArtworkPixels = 256
internal const val LargeArtworkPixels = 512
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

internal fun bucketArtworkPixels(pixels: Int): Int =
    if (pixels <= BrowseArtworkPixels) BrowseArtworkPixels else LargeArtworkPixels

internal fun putArtworkMemory(identity: String, bucket: Int, entry: ArtworkEntry) {
    val memoryKey = "$identity#$bucket"
    if (entry.byteCount > artworkMemory.maxSize()) {
        artworkMemory.remove(memoryKey)
    } else {
        artworkMemory.put(memoryKey, entry)
    }
}

internal fun cachedArtwork(identity: String, pixels: Int): ArtworkEntry? {
    val bucket = bucketArtworkPixels(pixels)
    return artworkMemory.get("$identity#$bucket")
        ?: if (bucket == BrowseArtworkPixels) artworkMemory.get("$identity#$LargeArtworkPixels") else null
}

internal fun clearArtworkMemoryCache() {
    artworkMemory.evictAll()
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

/** Parses the EXIF Orientation tag (1..8) from a JPEG APP1 segment, or 1 if absent/invalid. */
internal fun readJpegExifOrientation(bytes: ByteArray): Int {
    val len = bytes.size
    if (len < 4 || (bytes[0].toInt() and 0xFF) != 0xFF || (bytes[1].toInt() and 0xFF) != 0xD8) return 1
    var pos = 2
    while (pos + 1 < len) {
        if ((bytes[pos].toInt() and 0xFF) != 0xFF) return 1
        while (pos < len && (bytes[pos].toInt() and 0xFF) == 0xFF) pos++
        if (pos >= len) return 1
        val marker = bytes[pos++].toInt() and 0xFF
        if (marker == 0xD9 || marker == 0xDA) return 1 // EOI or SOS
        if (marker == 0x01 || marker in 0xD0..0xD8) continue // standalone marker
        if (pos + 2 > len) return 1
        val segLen = ((bytes[pos].toInt() and 0xFF) shl 8) or (bytes[pos + 1].toInt() and 0xFF)
        if (segLen < 2 || pos + segLen > len) return 1
        val payloadStart = pos + 2
        val payloadLen = segLen - 2
        if (marker == 0xE1 && payloadLen >= 14 &&
            bytes[payloadStart] == 'E'.code.toByte() &&
            bytes[payloadStart + 1] == 'x'.code.toByte() &&
            bytes[payloadStart + 2] == 'i'.code.toByte() &&
            bytes[payloadStart + 3] == 'f'.code.toByte() &&
            bytes[payloadStart + 4] == 0.toByte() &&
            bytes[payloadStart + 5] == 0.toByte()
        ) {
            val tiffStart = payloadStart + 6
            val tiffEnd = payloadStart + payloadLen
            val littleEndian = when {
                bytes[tiffStart] == 'I'.code.toByte() && bytes[tiffStart + 1] == 'I'.code.toByte() -> true
                bytes[tiffStart] == 'M'.code.toByte() && bytes[tiffStart + 1] == 'M'.code.toByte() -> false
                else -> return 1
            }
            fun u16(off: Int): Int {
                val b0 = bytes[off].toInt() and 0xFF
                val b1 = bytes[off + 1].toInt() and 0xFF
                return if (littleEndian) b0 or (b1 shl 8) else (b0 shl 8) or b1
            }
            fun u32(off: Int): Long {
                val b0 = (bytes[off].toInt() and 0xFF).toLong()
                val b1 = (bytes[off + 1].toInt() and 0xFF).toLong()
                val b2 = (bytes[off + 2].toInt() and 0xFF).toLong()
                val b3 = (bytes[off + 3].toInt() and 0xFF).toLong()
                return if (littleEndian) b0 or (b1 shl 8) or (b2 shl 16) or (b3 shl 24)
                else (b0 shl 24) or (b1 shl 16) or (b2 shl 8) or b3
            }
            if (u16(tiffStart + 2) != 0x002A) return 1
            val ifdOffset = u32(tiffStart + 4)
            if (ifdOffset < 8L || tiffStart + ifdOffset + 2L > tiffEnd) return 1
            val ifdStart = (tiffStart + ifdOffset).toInt()
            val entryCount = u16(ifdStart)
            var entryPos = ifdStart + 2
            for (k in 0 until entryCount) {
                if (entryPos + 12 > tiffEnd) break
                val tag = u16(entryPos)
                if (tag == 0x0112) {
                    val value = u16(entryPos + 8)
                    return if (value in 1..8) value else 1
                }
                entryPos += 12
            }
            return 1
        }
        pos += segLen
    }
    return 1
}

private fun applyExifOrientation(bitmap: Bitmap, orientation: Int): Bitmap {
    val w = bitmap.width
    val h = bitmap.height
    val swapAxes = orientation in 5..8
    val outW = if (swapAxes) h else w
    val outH = if (swapAxes) w else h
    val matrix = Matrix()
    when (orientation) {
        2 -> {
            matrix.setScale(-1f, 1f)
            matrix.postTranslate(w.toFloat(), 0f)
        }
        3 -> {
            matrix.setRotate(180f)
            matrix.postTranslate(w.toFloat(), h.toFloat())
        }
        4 -> {
            matrix.setScale(1f, -1f)
            matrix.postTranslate(0f, h.toFloat())
        }
        5 -> {
            matrix.setRotate(90f)
            matrix.postScale(-1f, 1f)
        }
        6 -> {
            matrix.setRotate(90f)
            matrix.postTranslate(h.toFloat(), 0f)
        }
        7 -> {
            matrix.setRotate(270f)
            matrix.postScale(-1f, 1f)
            matrix.postTranslate(h.toFloat(), w.toFloat())
        }
        8 -> {
            matrix.setRotate(270f)
            matrix.postTranslate(0f, w.toFloat())
        }
        else -> return bitmap
    }
    val config = bitmap.config ?: Bitmap.Config.ARGB_8888
    val transformed = createBitmap(outW, outH, config)
    Canvas(transformed).drawBitmap(bitmap, matrix, Paint(Paint.FILTER_BITMAP_FLAG))
    bitmap.recycle()
    return transformed
}

/**
 * Decodes JPEG/PNG/WebP using BitmapFactory with power-of-2 [BitmapFactory.Options.inSampleSize]
 * downsampling directly into native decoder memory, preserving JPEG EXIF orientation, and falling
 * back to ImageDecoder for AVIF or formats BitmapFactory cannot decode.
 */
internal fun decodeArtwork(bytes: ByteArray, pixels: Int): Bitmap? {
    val fast = runCatching {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        val width = bounds.outWidth
        val height = bounds.outHeight
        if (width <= 0 || height <= 0) return@runCatching null
        val isJpeg = bounds.outMimeType == "image/jpeg" ||
            (bytes.size >= 2 && (bytes[0].toInt() and 0xFF) == 0xFF && (bytes[1].toInt() and 0xFF) == 0xD8)
        val orientation = readJpegExifOrientation(bytes)
        val options = BitmapFactory.Options().apply {
            inSampleSize = computeSampleSize(width, height, pixels)
            inPreferredConfig = if (isJpeg) Bitmap.Config.RGB_565 else Bitmap.Config.ARGB_8888
        }
        val decoded = BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options) ?: return@runCatching null
        val scaled = scaleDecodedArtwork(decoded, pixels)
        if (orientation in 2..8) applyExifOrientation(scaled, orientation) else scaled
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

private fun scaleDecodedArtwork(decoded: Bitmap, pixels: Int): Bitmap {
    val minDim = minOf(decoded.width, decoded.height)
    if (minDim <= pixels) return decoded
    val scale = pixels.toDouble() / minDim.toDouble()
    val width = (decoded.width * scale).toInt().coerceAtLeast(1)
    val height = (decoded.height * scale).toInt().coerceAtLeast(1)
    return decoded.scale(width, height, filter = true).also { if (it !== decoded) decoded.recycle() }
}

private fun decodeArtworkFile(file: File, pixels: Int): Bitmap? = runCatching {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFile(file.path, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return@runCatching null
    val options = BitmapFactory.Options().apply {
        inSampleSize = computeSampleSize(bounds.outWidth, bounds.outHeight, pixels)
    }
    BitmapFactory.decodeFile(file.path, options)?.let { scaleDecodedArtwork(it, pixels) }
}.getOrNull()

private fun artworkEndpointForBucket(source: LibrarySource, url: String, bucket: Int, direct: Boolean): String =
    if (direct || source.server == null) url else source.artwork(url, bucket)

internal fun artworkEndpoint(source: LibrarySource, url: String, pixels: Int, direct: Boolean): String =
    artworkEndpointForBucket(source, url, bucketArtworkPixels(pixels), direct)

/** The disk cache file for Artwork at bucketed [pixels]. */
internal fun artworkCacheFile(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): File =
    artworkCacheFileForBucket(context, source, url, bucketArtworkPixels(pixels), direct)

internal fun artworkCacheDirectory(context: Context): File = File(context.cacheDir, "artwork")

private fun artworkCacheFileForBucket(context: Context, source: LibrarySource, url: String, bucket: Int, direct: Boolean): File {
    val cacheKey = "${artworkEndpointForBucket(source, url, bucket, direct)}#$bucket"
    return File(artworkCacheDirectory(context), sha256Hex(cacheKey))
}

private fun largerCachedArtworkFiles(context: Context, source: LibrarySource, url: String, bucket: Int, direct: Boolean): Sequence<File> {
    if (bucket == LargeArtworkPixels) return emptySequence()
    // 384 px was written by older versions. Probe the original hash without normalizing the bucket.
    return sequenceOf(384, LargeArtworkPixels)
        .map { artworkCacheFileForBucket(context, source, url, it, direct) }
        .filter { it.exists() }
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

private fun writeArtworkDiskFile(bitmap: Bitmap, file: File): Boolean {
    val directory = file.parentFile ?: return false
    if (!directory.exists()) directory.mkdirs()
    val temporary = File.createTempFile("artwork-", ".part", directory)
    return try {
        val ok = temporary.outputStream().use { bitmap.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it) }
        if (ok && temporary.renameTo(file)) {
            pruneDiskCacheIfNeeded(directory)
            true
        } else {
            false
        }
    } finally {
        temporary.delete()
    }
}

internal fun fetchArtworkEntry(
    context: Context,
    source: LibrarySource,
    url: String,
    pixels: Int,
    direct: Boolean = false,
    requireDiskFile: Boolean = false,
): ArtworkEntry? {
    val bucket = bucketArtworkPixels(pixels)
    val identity = "${source.key}#$url"
    val file = artworkCacheFile(context, source, url, bucket, direct)
    cachedArtwork(identity, bucket)?.let { warm ->
        if (!requireDiskFile || file.exists()) return warm
    }

    val publisherSource = direct || source.server == null
    val endpoint = artworkEndpoint(source, url, bucket, direct)
    val requestKey = "${source.key}#$endpoint#$bucket"
    return runCatching {
        singleFlight(inFlightArtwork, requestKey) {
            cachedArtwork(identity, bucket)?.let { warm ->
                if (!requireDiskFile || file.exists()) return@singleFlight warm
                if (!warm.bitmap.isRecycled && runCatching { writeArtworkDiskFile(warm.bitmap, file) }.getOrDefault(false) && file.exists()) {
                    return@singleFlight warm
                }
            }
            runCatching {
                val fromDisk = (if (file.exists()) decodeArtworkFile(file, bucket) else null)
                    ?: largerCachedArtworkFiles(context, source, url, bucket, direct)
                        .firstNotNullOfOrNull { decodeArtworkFile(it, bucket) }
                val inside = if (fromDisk == null) PictureInAudio.at(url) else null
                val bitmap = fromDisk ?: inside?.let { pictureBytes(context, source, it, publisherSource) }?.let { bytes ->
                    decodeArtwork(bytes, bucket)?.also { writeArtworkDiskFile(it, file) }
                } ?: if (inside != null && publisherSource) null else run {
                    val connection = URI(endpoint).toURL().openConnection() as HttpURLConnection
                    var keepAlive = false
                    try {
                        connection.connectTimeout = 10_000
                        connection.readTimeout = 10_000
                        connection.instanceFollowRedirects = publisherSource
                        if (!publisherSource) app.podlist.data.DeviceAuthorization.apply(connection, checkNotNull(source.server).origin)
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
                        writeArtworkDiskFile(decoded, file)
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

/** From the download, also offline, else from the publisher if no server can be asked. */
private fun pictureBytes(context: Context, source: LibrarySource, picture: PictureInAudio, fromPublisher: Boolean): ByteArray? =
    storedAudio(context, source, picture.audioUrl)?.let { runCatching { picture.read(it) }.getOrNull() }
        ?: if (fromPublisher) picture.read(PublisherHttp()) else null

/** The download of the audio at an address, in the Library that is open. */
private fun storedAudio(context: Context, source: LibrarySource, audioUrl: String): File? {
    val app = (context.applicationContext as? PodListApplication)?.takeIf { it.modelInitialized } ?: return null
    val session = app.model.session.value?.takeIf { it.source === source } ?: return null
    val episode = session.db.query(
        "SELECT episode.id FROM download JOIN episode ON episode.id = download.episode_id WHERE episode.audio_url = ?", listOf(audioUrl),
    ).firstOrNull()?.get("id") as String? ?: return null
    return app.model.audioFiles(session).stored(episode)
}

/** Guarantees the WebP disk cache file exists even when the bitmap is warm in memory after disk eviction. */
internal fun ensureArtworkCacheFile(
    context: Context,
    source: LibrarySource,
    url: String,
    pixels: Int,
    direct: Boolean = false,
): File? {
    val bucket = bucketArtworkPixels(pixels)
    val file = artworkCacheFile(context, source, url, bucket, direct)
    if (file.exists()) return file
    largerCachedArtworkFiles(context, source, url, bucket, direct).firstOrNull()?.let { return it }
    fetchArtworkEntry(context, source, url, bucket, direct, requireDiskFile = true)
    return file.takeIf { it.exists() } ?: largerCachedArtworkFiles(context, source, url, bucket, direct).firstOrNull()
}

/** Blocking: the cached Artwork, else fetched (deduplicated across concurrent callers), decoded at bucketed [pixels] and stored as WebP. Null when unavailable. */
internal fun fetchArtwork(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): Bitmap? =
    fetchArtworkEntry(context, source, url, pixels, direct)?.bitmap

// Keep a feed recognizable across the directory, the queue and playback.
// Initials remain legible in the clear centre, even on a small monochrome tile.
private val coverInks = listOf(
    Color(0xFF874021), Color(0xFF8D314D), Color(0xFF00635B), Color(0xFF644193),
    Color(0xFF395B31), Color(0xFF7A4A00), Color(0xFF385377), Color(0xFF274BAA),
)

internal data class CoverMark(val ink: Color, val motif: Int)

internal fun coverMark(key: String): CoverMark {
    val hash = key.hashCode()
    return CoverMark(coverInks[hash and 7], (hash ushr 8) and 3)
}

private fun Modifier.coverPattern(mark: CoverMark) = drawBehind {
    drawRect(mark.ink)
    val accent = Color.White.copy(alpha = .32f)
    val side = size.minDimension
    val stroke = Stroke(width = side * .056f)
    for (corner in listOf(Offset.Zero, Offset(size.width, size.height))) {
        val direction = if (corner.x == 0f) 1f else -1f
        for (step in 1..3) {
            val distance = side * (if (mark.motif == 2) .09f else .115f) * step
            when (mark.motif) {
                0 -> drawCircle(accent, distance, corner, style = stroke)
                1 -> drawLine(accent, corner + Offset(0f, direction * distance),
                    corner + Offset(direction * distance, 0f), stroke.width)
                2 -> drawRect(accent, corner - Offset(distance, distance), Size(distance * 2, distance * 2), style = stroke)
                else -> drawCircle(accent, side * .04f,
                    corner + Offset(direction * distance, direction * side * .1f))
            }
        }
    }
}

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

@Composable
internal fun rememberArtworkEntry(source: LibrarySource, url: String?, pixels: Int, direct: Boolean = false): ArtworkEntry? {
    val identity = if (url != null) "${source.key}#$url" else null
    // Synchronous memory cache hit avoids launching a coroutine, hopping to IO, or flashing the placeholder.
    val immediate = remember(identity, pixels) {
        if (identity != null) cachedArtwork(identity, pixels) else null
    }
    if (immediate != null || url == null) return immediate
    val context = LocalContext.current
    return key(identity) {
        val fallback = remember(identity) { cachedArtwork(identity!!, BrowseArtworkPixels) }
        val loaded by produceState<ArtworkEntry?>(
            initialValue = fallback,
            identity, direct, pixels
        ) {
            val fetched = withContext(Dispatchers.IO) {
                fetchArtworkEntry(context, source, url, pixels, direct)
            }
            if (fetched != null) value = fetched
        }
        loaded
    }
}

/** Server Library Artwork uses its proxy; publisher and directory Artwork load directly. */
@Composable
internal fun ArtworkImage(session: Session, url: String?, size: Dp = 40.dp, direct: Boolean = false, placeholderTitle: String? = null, subscriptionId: String? = null) {
    ArtworkImage(session.source, url, size, direct, placeholderTitle, subscriptionId)
}

@Composable
internal fun ArtworkImage(source: LibrarySource, url: String?, size: Dp = 40.dp, direct: Boolean = false, placeholderTitle: String? = null, subscriptionId: String? = null) {
    val density = LocalDensity.current
    val pixels = bucketArtworkPixels(with(density) { size.roundToPx().coerceAtLeast(1) })
    val shown = rememberArtworkEntry(source, url, pixels, direct)
    Box(Modifier.size(size).clip(RoundedCornerShape(4.dp)).background(MaterialTheme.colorScheme.secondaryContainer), contentAlignment = Alignment.Center) {
        if (shown != null) {
            Image(shown.imageBitmap, contentDescription = null, modifier = Modifier.size(size), contentScale = ContentScale.Crop)
        } else {
            val title = placeholderTitle?.takeIf { it.isNotBlank() } ?: stringResource(R.string.app_name)
            val locale = LocalConfiguration.current.locales[0]
            val initials = remember(title, locale) { placeholderInitials(title, locale) }
            // Artwork is decorative; its lettering scales with the tile, independently of body text.
            CompositionLocalProvider(LocalDensity provides Density(density.density, 1f)) {
                val mark = remember(subscriptionId, title) { coverMark(subscriptionId ?: title) }
                Box(Modifier.size(size).coverPattern(mark), contentAlignment = Alignment.Center) {
                    Text(initials, Modifier.clearAndSetSemantics {}, color = Color.White,
                        fontSize = (size.value * .34f).sp, lineHeight = (size.value * .4f).sp,
                        fontWeight = FontWeight.SemiBold, maxLines = 1, softWrap = false)
                }
            }
        }
    }
}
