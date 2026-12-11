package app.podlist

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.FileNotFoundException

/** Serves the app's Artwork cache. Car browse URIs can fetch on first read and are granted
 * to the browsing car app. Now Playing URIs point to existing cache files.
 */
class CarArtworkProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw SecurityException("Read only")
        val context = checkNotNull(context)
        val segments = uri.pathSegments
        if (segments.firstOrNull() == CachedPath) {
            val key = segments.getOrNull(1)?.takeIf { segments.size == 2 && CacheKey.matches(it) }
                ?: throw FileNotFoundException(uri.toString())
            return ParcelFileDescriptor.open(File(artworkCacheDirectory(context), key), ParcelFileDescriptor.MODE_READ_ONLY)
        }
        val url = uri.getQueryParameter("url") ?: throw FileNotFoundException(uri.toString())
        val pixels = uri.getQueryParameter("size")?.toIntOrNull()?.takeIf { it in 1..512 } ?: throw FileNotFoundException(uri.toString())
        // Only a running app serves Artwork; a provider read never starts the app model.
        val app = context.applicationContext as PodListApplication
        val session = (if (app.modelInitialized) app.model.session.value else null) ?: throw FileNotFoundException(uri.toString())
        val file = ensureArtworkCacheFile(context, session.source, url, pixels)
            ?: throw FileNotFoundException(uri.toString())
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri) = "image/webp"
    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0

    companion object {
        private const val CachedPath = "cached"
        private val CacheKey = Regex("[0-9a-f]{64}")

        /** Browse Artwork for a car at 256 px; the car's Now Playing uses the 512 px player Artwork. */
        const val BrowsePixels = 256

        internal fun cachedUri(context: Context, file: File): Uri = Uri.Builder().scheme("content")
            .authority("${context.packageName}.artwork").appendPath(CachedPath).appendPath(file.name).build()

        fun uri(context: Context, url: String, pixels: Int = BrowsePixels): Uri = Uri.Builder().scheme("content")
            .authority("${context.packageName}.artwork").appendPath("car")
            .appendQueryParameter("url", url).appendQueryParameter("size", pixels.toString()).build()

        /** Lets [packageName] read [uri]; the app reads its own provider without a grant. */
        fun grant(context: Context, packageName: String, uri: Uri) {
            if (packageName != context.packageName) context.grantUriPermission(packageName, uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
    }
}
