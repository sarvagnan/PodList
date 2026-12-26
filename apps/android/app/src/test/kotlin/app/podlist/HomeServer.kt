package app.podlist

import app.podlist.data.LibraryPage
import app.podlist.data.PullPage
import app.podlist.data.ServerAddress
import app.podlist.domain.Change
import app.podlist.domain.Operation
import app.podlist.domain.ProtocolJson
import com.sun.net.httpserver.HttpServer
import java.net.InetSocketAddress
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.jsonObject

/** A server on this machine with an ordered log and no podcasts, for Kotlin's and Rust's sync. */
internal class HomeServer(@Volatile var protocol: Int) : AutoCloseable {
    val log = CopyOnWriteArrayList<Operation>()
    /** The path and the token of every request. */
    val requests = CopyOnWriteArrayList<Pair<String, String?>>()
    /** Runs before the answer. */
    @Volatile var before: (String) -> Unit = {}
    private val threads = Executors.newCachedThreadPool()
    private val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
        executor = threads
        createContext("/") { exchange ->
            val path = exchange.requestURI.path
            val body = exchange.requestBody.readBytes().decodeToString()
            requests += path to exchange.requestHeaders.getFirst("Authorization")
            before(path)
            val since = exchange.requestURI.query.orEmpty().substringAfter("since=", "0").toIntOrNull() ?: 0
            val reply = when (path) {
                "/api/health" -> """{"status":"ok","protocolVersion":$protocol}"""
                "/api/devices" -> body
                "/api/sync/push" -> {
                    val sent = ProtocolJson.decodeFromJsonElement<List<Operation>>(Json.parseToJsonElement(body).jsonObject.getValue("operations"))
                    log += sent.filter { new -> log.none { it.id == new.id } }
                    """{"cursor":${log.size},"accepted":${sent.size}}"""
                }
                "/api/sync/pull" -> ProtocolJson.encodeToString(PullPage(log.size.toLong(), null, log.drop(since)))
                "/api/library/changes" -> ProtocolJson.encodeToString(LibraryPage(0, emptyList(), emptyList(), false))
                else -> null
            }?.toByteArray()
            exchange.sendResponseHeaders(if (reply == null) 404 else 200, reply?.size?.toLong() ?: -1)
            exchange.responseBody.use { if (reply != null) it.write(reply) }
        }
        start()
    }
    val origin = "http://127.0.0.1:${server.address.port}"
    /** The app itself only allows HTTP to the emulator's host. */
    val address: ServerAddress = ServerAddress::class.java.getDeclaredConstructor(String::class.java).apply { isAccessible = true }.newInstance(origin)

    /** As another Device would. */
    fun record(change: Change) { log += Operation("other-${log.size}", "mac", log.size.toLong(), 1_000L + log.size, change) }

    override fun close() { server.stop(0); threads.shutdownNow() }
}
