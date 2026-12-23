package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.*

/** The entire HTTP boundary; fake transports exercise the real wire decoder and SQLite commits. */
fun interface SyncTransport {
    fun request(method: String, path: String, body: String?): String
}

@Serializable data class Health(val status: String, val protocolVersion: Int, val release: String? = null)
@Serializable data class PullPage(val cursor: Long, val snapshot: State?, val operations: List<Operation>)
@Serializable data class LibraryPage(
    val cursor: Long,
    val subscriptions: List<Subscription>,
    val episodes: List<Episode>,
    val more: Boolean,
    val referencedSubscriptions: List<Subscription>? = null,
)
@Serializable private data class PushBody(val operations: List<Operation>)
@Serializable private data class PushResult(val cursor: Long, val accepted: Long)

/** Blocking, platform-independent protocol owner. Calls are serialized; edits can commit during HTTP. */
@Serializable
class SyncCompatibilityFailure(val _tag: String, val minimumProtocolVersion: Int? = null, val serverProtocolVersion: Int? = null) : Exception(
    if (_tag == "UpdateRequired") "Update PodList to keep syncing" else "Update the PodList server to keep syncing"
)

class SyncClient(private val db: LocalDatabase, private val transport: SyncTransport, private val onFailure: (Exception) -> Unit = {}) {
    private var blocked: SyncCompatibilityFailure? = null
    @Volatile internal var lastHealthRefreshed: Boolean = false
        private set

    // Offline edits use the last confirmed capability. Push still checks the live server.
    fun health(): Health = checkHealth(transport).also {
        db.setMeta("serverProtocolVersion", it.protocolVersion.toString())
    }
    fun retry() = synchronized(db.syncLock) { blocked = null }

    fun sync(refreshHealth: Boolean = false, initialPage: (Int) -> Unit = {}): Unit = synchronized(db.syncLock) {
        blocked?.let { throw it }
        val portable = db.portable
        if (portable == null) db.requireKotlinOwner()
        var checkedVersion: Int? = null
        if (refreshHealth) {
            checkedVersion = runCatching { health().protocolVersion }.getOrNull()
            lastHealthRefreshed = checkedVersion != null
        }
        if (portable != null) {
            try { portable.sync(initialPage) } catch (error: SyncCompatibilityFailure) { blocked = error; throw error }
            return
        }
        if (db.getMeta("registered") != "true") {
            val device = db.installation()
            val registered = ProtocolJson.decodeFromString<Device>(transport.request("POST", "/api/devices", ProtocolJson.encodeToString(device)))
            require(registered.id == device.id) { "Registration returned a different Device" }
            db.setMeta("registered", "true")
        }
        var stateFailure: Exception? = null
        try { syncState(checkedVersion) } catch (error: Exception) { if (error is SyncCompatibilityFailure) blocked = error; stateFailure = error; onFailure(error) }
        try { syncLibrary(initialPage) } catch (error: Exception) {
            if (stateFailure is SyncCompatibilityFailure) throw stateFailure
            stateFailure?.let { error.addSuppressed(it) }
            throw error
        }
        stateFailure?.let { throw it }
    }

    private fun syncState(checkedVersion: Int?) {
        val sent = db.coalesceOutbox()
        val minimum = sent.maxOfOrNull { SyncProtocol.minimumVersion(it.change) } ?: SyncProtocol.LegacyVersion
        if (minimum > SyncProtocol.LegacyVersion) {
            val version = checkedVersion ?: health().protocolVersion
            if (version < minimum) throw SyncCompatibilityFailure("UnsupportedOperation", serverProtocolVersion = version)
        }
        if (sent.isNotEmpty()) {
            db.markOutboxPushAttempted(sent.last().id)
            // accepted=0 is normal on retries; the push cursor must never become the pull cursor.
            ProtocolJson.decodeFromString<PushResult>(transport.request("POST", "/api/sync/push", ProtocolJson.encodeToString(PushBody(sent))))
        }
        val since = db.getMeta("userCursor")?.toLong() ?: 0
        val text = transport.request("GET", "/api/sync/pull?since=$since", null)
        val pull = try {
            ProtocolJson.decodeFromString<PullPage>(text)
        } catch (error: kotlinx.serialization.SerializationException) {
            val hasUnknownTag = runCatching {
                val operations = ProtocolJson.parseToJsonElement(text).jsonObject["operations"] as? JsonArray
                operations.orEmpty().any { operation ->
                    val tag = (operation as? JsonObject)?.get("change")?.let { it as? JsonObject }?.get("_tag")?.jsonPrimitive?.content
                    tag != null && tag !in SyncProtocol.minimumVersions
                }
            }.getOrDefault(false)
            if (hasUnknownTag) throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion = SyncProtocol.Version + 1)
            throw error
        }
        require(pull.cursor >= since) { "State cursor moved backwards" }
        db.commitPull(pull, sent)
    }

    private fun syncLibrary(initialPage: (Int) -> Unit) {
        var received = 0
        // Rows already mirrored as an older reader may now carry publisher links.
        val hadCursor = db.getMeta("catalogueCursor") != null
        val resumingInitial = db.getMeta("catalogueInitialSyncPending") == "true"
        val initialSync = (!hadCursor && db.getMeta("catalogueInitialSyncComplete") != "true") || resumingInitial
        var cursor = if (db.getMeta("catalogueReaderV6") == "true") {
            db.getMeta("catalogueCursor")?.toLong() ?: 0
        } else 0
        // Pre-v7 servers can send Episodes before their Subscription. Keep the saved
        // cursor before any waiting Episodes so a restart fetches them again.
        var waiting = emptyList<Episode>()
        var deferredSearch = false
        var lastNotifiedAt = System.nanoTime()
        var dirty = false
        while (true) {
            val page = ProtocolJson.decodeFromString<LibraryPage>(transport.request("GET", "/api/library/changes?since=$cursor", null))
            require(page.cursor >= cursor && (!page.more || page.cursor > cursor)) { "Library cursor did not advance" }
            if (initialSync && page.more && !deferredSearch) {
                db.deferEpisodeSearchForBulkSync()
                deferredSearch = true
            }
            val subscriptions = page.subscriptions + page.referencedSubscriptions.orEmpty()
            val ready = if (page.referencedSubscriptions != null && waiting.isEmpty()) {
                page.episodes
            } else {
                val known = db.query("SELECT id FROM subscription").map { it["id"] as String }.toSet() + subscriptions.map { it.id }
                val (resolved, unknown) = (waiting + page.episodes).partition { it.subscriptionId in known }
                waiting = unknown
                resolved
            }
            val pendingFlag = when {
                !page.more && waiting.isEmpty() -> false
                initialSync && page.more -> true
                else -> null
            }
            db.upsertLibrary(subscriptions, ready, page.cursor.takeIf { waiting.isEmpty() }, initialSyncPending = pendingFlag)
            if (initialSync) {
                // Progress only. Do not invalidate all UI readers for each page.
                received += ready.size
                initialPage(received)
            }
            dirty = true
            cursor = page.cursor
            if (!page.more) break
            // Avoid a per-page UI query storm on multi-page syncs. During initial
            // sync, hold notifications until the full catalogue (including newest
            // episodes) arrives; during incremental catch-up, throttle to 3s.
            if (!initialSync) {
                val now = System.nanoTime()
                if (now - lastNotifiedAt >= 3_000_000_000L) {
                    db.notifyChanged()
                    lastNotifiedAt = now
                    dirty = false
                }
            }
        }
        if (waiting.isNotEmpty()) throw SyncResponseFailure()
        if (dirty) db.notifyChanged()
    }
}

class SyncResponseFailure : Exception("Invalid PodList response")

fun checkHealth(transport: SyncTransport): Health = ProtocolJson.decodeFromString<Health>(transport.request("GET", "/api/health", null)).also {
    if (it.status != "ok") throw SyncResponseFailure()
    // Older servers are usable for the operation versions they implement.
}
