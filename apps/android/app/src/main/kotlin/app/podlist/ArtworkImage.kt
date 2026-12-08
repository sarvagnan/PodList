package app.podlist

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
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
import java.security.MessageDigest

private val artworkMemory = object : LruCache<String, Bitmap>(8 * 1024 * 1024) {
    override fun sizeOf(key: String, value: Bitmap) = value.allocationByteCount
}

private val artworkLoaded = MutableSharedFlow<String>(extraBufferCapacity = 64,
    onBufferOverflow = BufferOverflow.DROP_OLDEST)

private fun availableArtwork(identity: String): Bitmap? = artworkMemory.snapshot().asSequence()
    .filter { it.key.startsWith("$identity#") }.map { it.value }.maxByOrNull { it.width * it.height }

private const val ArtworkByteLimit = 16 * 1024 * 1024

/** Decodes at the smallest size that still covers the drawn size, so 3000px Artwork can't exhaust memory. */
private fun decodeArtwork(bytes: ByteArray, pixels: Int): Bitmap? {
    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
    if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
    var sample = 1
    while (minOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= pixels) sample *= 2
    return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
}

private fun artworkEndpoint(source: LibrarySource, url: String, pixels: Int, direct: Boolean) =
    if (direct || pixels > 512) url else source.artwork(url, pixels)

/** The disk cache file for Artwork at [pixels]: publisher Artwork arrives full size, so one URL has an entry for each size drawn. */
internal fun artworkCacheFile(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): File {
    val cacheKey = "${artworkEndpoint(source, url, pixels, direct)}#$pixels"
    val key = MessageDigest.getInstance("SHA-256").digest(cacheKey.toByteArray()).joinToString("") { "%02x".format(it) }
    return File(File(context.cacheDir, "artwork"), key)
}

/** Blocking: the cached Artwork, else fetched, decoded at [pixels] and stored as WebP. Null when unavailable. */
internal fun fetchArtwork(context: Context, source: LibrarySource, url: String, pixels: Int, direct: Boolean = false): Bitmap? = runCatching {
    val publisherSource = direct || pixels > 512
    val endpoint = artworkEndpoint(source, url, pixels, direct)
    val file = artworkCacheFile(context, source, url, pixels, direct)
    val directory = file.parentFile!!.also { it.mkdirs() }
    val cached = if (file.exists()) BitmapFactory.decodeFile(file.path) else null
    cached ?: run {
        val connection = URI(endpoint).toURL().openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 10_000
            connection.readTimeout = 10_000
            connection.instanceFollowRedirects = publisherSource || source.server == null
            connection.setRequestProperty("User-Agent", "PodList Android")
            if (connection.responseCode != 200) return@run null
            val bytes = connection.inputStream.use { it.readNBytes(ArtworkByteLimit + 1) }
            if (bytes.size > ArtworkByteLimit) return@run null
            val decoded = decodeArtwork(bytes, pixels) ?: return@run null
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
        } finally { connection.disconnect() }
    }
}.getOrNull()

/** Server Library Artwork uses its proxy; publisher and directory Artwork load directly. */
@Composable
internal fun ArtworkImage(session: Session, url: String?, size: androidx.compose.ui.unit.Dp = 40.dp, direct: Boolean = false, placeholderTitle: String? = null) {
    val context = LocalContext.current
    val pixels = with(androidx.compose.ui.platform.LocalDensity.current) { size.roundToPx().coerceAtLeast(1) }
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
