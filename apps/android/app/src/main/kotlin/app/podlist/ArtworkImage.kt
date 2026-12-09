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
import androidx.compose.material3.Text
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.dp
import app.podlist.data.LibrarySource
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.onSubscription
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URI
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.zip.GZIPInputStream

private val artworkMemory = object : LruCache<String, Bitmap>(8 * 1024 * 1024) {
    override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
}

private val artworkLoaded = MutableSharedFlow<String>(extraBufferCapacity = 64,
    onBufferOverflow = BufferOverflow.DROP_OLDEST)

private val inFlightArtwork = ConcurrentHashMap<String, CompletableFuture<Bitmap?>>()

private val ArtworkSizeBuckets = intArrayOf(64, 96, 128, 192, 256, 384, 512)

internal fun bucketArtworkPixels(pixels: Int): Int {
    val clamped = pixels.coerceAtLeast(1)
    return ArtworkSizeBuckets.firstOrNull { it >= clamped } ?: ArtworkSizeBuckets.last()
}

private fun availableArtwork(identity: String): Bitmap? = artworkMemory.snapshot().asSequence()
    .filter { it.key.startsWith("$identity#") }.map { it.value }.maxByOrNull { it.width * it.height }

private const val ArtworkByteLimit = 16 * 1024 * 1024

/** Decodes AVIF, WebP, JPEG, or PNG with ImageDecoder at the smallest size covering [pixels]. */
private fun decodeArtwork(bytes: ByteArray, pixels: Int): Bitmap? = runCatching {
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

internal fun artworkEndpoint(source: LibrarySource, url: String, pixels: Int, direct: Boolean): String {
    val bucket = bucketArtworkPixels(pixels)
    return if (direct || source.server == null) url else source.artwork(url, bucket)
}

/** The disk cache file for Artwork at bucketed [pixels]. */
internal fun artworkCacheFile(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): File {
    val bucket = bucketArtworkPixels(pixels)
    val cacheKey = "${artworkEndpoint(source, url, bucket, direct)}#$bucket"
    val key = MessageDigest.getInstance("SHA-256").digest(cacheKey.toByteArray()).joinToString("") { "%02x".format(it) }
    return File(File(context.cacheDir, "artwork"), key)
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

/** Blocking: the cached Artwork, else fetched (deduplicated across concurrent callers), decoded at bucketed [pixels] and stored as WebP. Null when unavailable. */
internal fun fetchArtwork(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): Bitmap? {
    val bucket = bucketArtworkPixels(pixels)
    val publisherSource = direct || source.server == null
    val endpoint = artworkEndpoint(source, url, bucket, direct)
    val requestKey = "${source.key}#$endpoint#$bucket"
    return runCatching {
        singleFlight(inFlightArtwork, requestKey) {
            runCatching {
                val file = artworkCacheFile(context, source, url, bucket, direct)
                val directory = file.parentFile!!.also { it.mkdirs() }
                val cached = if (file.exists()) BitmapFactory.decodeFile(file.path) else null
                cached ?: run {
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
                        var total = 0L
                        directory.listFiles().orEmpty().sortedByDescending { it.lastModified() }.forEach {
                            total += it.length()
                            if (total > 64 * 1024 * 1024) it.delete()
                        }
                        decoded
                    } finally {
                        if (!keepAlive) connection.disconnect()
                    }
                }
            }.getOrNull()
        }
    }.getOrNull()
}

/** Server Library Artwork uses its proxy; publisher and directory Artwork load directly. */
@Composable
internal fun ArtworkImage(session: Session, url: String?, size: androidx.compose.ui.unit.Dp = 40.dp, direct: Boolean = false, placeholderTitle: String? = null) {
    val context = LocalContext.current
    val pixels = bucketArtworkPixels(with(androidx.compose.ui.platform.LocalDensity.current) { size.roundToPx().coerceAtLeast(1) })
    val identity = "${session.source.key}#$url"
    val available by key(identity) { produceState<Bitmap?>(null, identity) {
        if (url == null) return@produceState
        artworkLoaded.onSubscription { emit(identity) }.filter { it == identity }.collectLatest {
            value = withContext(Dispatchers.Default) { availableArtwork(identity) }
        }
    } }
    val bitmap by key(identity) { produceState<Bitmap?>(null, direct, pixels) {
        if (url == null) return@produceState
        val memoryKey = "$identity#$pixels"
        val loaded = withContext(Dispatchers.IO) {
            artworkMemory.get(memoryKey) ?: fetchArtwork(context, session.source, url, pixels, direct)?.also { artworkMemory.put(memoryKey, it) }
        }
        if (loaded != null) {
            value = loaded
            artworkLoaded.tryEmit(identity)
        }
    } }
    val shown = bitmap ?: available
    Box(Modifier.size(size).clip(RoundedCornerShape(4.dp)).background(MaterialTheme.colorScheme.secondaryContainer), contentAlignment = Alignment.Center) {
        if (shown != null) Image(shown.asImageBitmap(), contentDescription = null, modifier = Modifier.size(size), contentScale = ContentScale.Crop)
        else {
            val title = placeholderTitle?.takeIf { it.isNotBlank() } ?: stringResource(R.string.app_name)
            val initials = title.trim().split(Regex("\\s+")).take(2).joinToString("") { it.take(1) }.uppercase(androidx.compose.ui.platform.LocalConfiguration.current.locales[0])
            // Artwork is decorative; its lettering scales with the tile, independently of body text.
            val density = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(density.density, 1f)) {
                Text(initials, modifier = Modifier.clearAndSetSemantics {}, color = MaterialTheme.colorScheme.onSecondaryContainer, fontSize = (size.value * .34f).sp,
                    fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold, maxLines = 1, softWrap = false)
            }
        }
    }
}
