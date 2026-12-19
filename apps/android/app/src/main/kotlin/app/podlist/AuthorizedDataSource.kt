@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.net.Uri
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.TransferListener
import app.podlist.data.DeviceAuthorization

/**
 * Attaches the paired device's Bearer token only to requests targeting the
 * configured PodList server's `/api/` endpoints, never to third-party podcast
 * publishers or redirect targets.
 */
internal class AuthorizedHttpDataSourceFactory(
    private val originProvider: () -> String?,
    private val connectTimeoutMs: Int = 10_000,
    private val readTimeoutMs: Int = 15_000,
) : DataSource.Factory {
    private val publicFactory = DefaultHttpDataSource.Factory()
        .setUserAgent("PodList Android")
        .setConnectTimeoutMs(connectTimeoutMs)
        .setReadTimeoutMs(readTimeoutMs)
        .setAllowCrossProtocolRedirects(true)

    private val serverFactory = DefaultHttpDataSource.Factory()
        .setUserAgent("PodList Android")
        .setConnectTimeoutMs(connectTimeoutMs)
        .setReadTimeoutMs(readTimeoutMs)
        .setAllowCrossProtocolRedirects(false)

    override fun createDataSource(): DataSource = AuthorizedHttpDataSource(
        originProvider = originProvider,
        publicSource = publicFactory.createDataSource(),
        serverSource = serverFactory.createDataSource(),
    )
}

internal fun authorizedAudioDataSpec(dataSpec: DataSpec, origin: String?): Pair<Boolean, DataSpec> {
    val url = dataSpec.uri.toString()
    if (origin == null || !url.startsWith("$origin/api/")) return false to dataSpec
    val token = DeviceAuthorization.lookup(origin) ?: return true to dataSpec
    val headers = LinkedHashMap(dataSpec.httpRequestHeaders).apply {
        put("Authorization", "Bearer $token")
    }
    return true to dataSpec.buildUpon().setHttpRequestHeaders(headers).build()
}

private class AuthorizedHttpDataSource(
    private val originProvider: () -> String?,
    private val publicSource: DefaultHttpDataSource,
    private val serverSource: DefaultHttpDataSource,
) : DataSource {
    private var active: DataSource? = null

    override fun addTransferListener(transferListener: TransferListener) {
        publicSource.addTransferListener(transferListener)
        serverSource.addTransferListener(transferListener)
    }

    override fun open(dataSpec: DataSpec): Long {
        val (isServer, prepared) = authorizedAudioDataSpec(dataSpec, originProvider())
        val delegate = if (isServer) serverSource else publicSource
        active = delegate
        return delegate.open(prepared)
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int =
        active?.read(buffer, offset, length) ?: -1

    override fun getUri(): Uri? = active?.uri

    override fun getResponseHeaders(): Map<String, List<String>> =
        active?.responseHeaders ?: emptyMap()

    override fun close() {
        val delegate = active
        active = null
        delegate?.close()
    }
}
