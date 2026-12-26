package app.podlist.data

import app.podlist.domain.ProtocolJson
import java.io.IOException
import java.util.concurrent.CancellationException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArraySet
import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import javax.net.ssl.SSLException
import kotlinx.serialization.encodeToString
import uniffi.podlist_core_ffi.CoreBrowserServer
import uniffi.podlist_core_ffi.CoreCancelToken
import uniffi.podlist_core_ffi.CoreEpisodeList
import uniffi.podlist_core_ffi.CoreEpisodeRow
import uniffi.podlist_core_ffi.CoreFfiException
import uniffi.podlist_core_ffi.CoreLibrary
import uniffi.podlist_core_ffi.CoreLibraryBrowser
import uniffi.podlist_core_ffi.CoreListSource
import uniffi.podlist_core_ffi.CoreListStage
import uniffi.podlist_core_ffi.CorePlaying
import uniffi.podlist_core_ffi.CorePlayingHost
import uniffi.podlist_core_ffi.CoreReadFailure
import uniffi.podlist_core_ffi.CoreRowRange
import uniffi.podlist_core_ffi.CoreSearchIndexListener
import uniffi.podlist_core_ffi.CoreSearchIndexProgress
import uniffi.podlist_core_ffi.CoreSecretsStore
import uniffi.podlist_core_ffi.CoreSelection
import uniffi.podlist_core_ffi.CoreSyncEnd
import uniffi.podlist_core_ffi.CoreSyncListener
import uniffi.podlist_core_ffi.CoreSyncProgress
import uniffi.podlist_core_ffi.CoreSyncStep

/** Rust couldn't use the Library on this Device. Not a failure of the server or the network. */
class PortableLibraryFailure(message: String, cause: Throwable? = null) : Exception(message, cause)

private const val UserAgent = "PodList Android"

/** Rust only reads the token, which stays where pairing put it. */
private class DeviceToken(val token: String?) : CoreSecretsStore {
    override fun read(account: String): String? =
        token?.let { ProtocolJson.encodeToString(mapOf("token" to it, "serverId" to "")) }
    override fun write(account: String, secret: String) = Unit
    override fun delete(account: String) = Unit
}

/**
 * Rust's side of a Library the app has open: it syncs, indexes and lists, while [LocalDatabase]
 * goes on making every edit in its own transactions. See PortableHandoff.kt for who may write what.
 *
 * Edits stay in Kotlin because one tap often commits several changes, its undo and a form draft
 * together, and Rust can only record one change at a time.
 */
class PortableLibrary private constructor(
    private val db: LocalDatabase,
    private val origin: String?,
    /** False for a Library that was lent earlier and goes back as soon as nothing is unfinished. */
    val keep: Boolean,
) : AutoCloseable {
    private class Rust(val library: CoreLibrary, val browser: CoreLibraryBrowser, val token: String?) {
        fun close() {
            browser.cancelAll()
            browser.destroy()
            library.destroy()
        }
    }

    private val opening = Any()
    private var rust: Rust? = null
    @Volatile private var closed = false
    private val running = CopyOnWriteArraySet<CoreCancelToken>()
    private val listing = ReentrantLock()
    @Volatile private var askServerAfter = System.nanoTime()
    /** How long a list waits for the server before it shows what is here. */
    @Volatile internal var serverListMillis = 4_000L

    /** Rust remembers the token it first read, so pairing again needs a new one. */
    private fun rust(): Rust = synchronized(opening) {
        if (closed) throw CancellationException("The Library was closed")
        val token = origin?.let(DeviceAuthorization.lookup)
        rust?.let { if (it.token == token) return it }
        val library = calling { CoreLibrary.open(db.path, DeviceToken(token)) }
        val browser = library.browser(origin?.let(::serverAt))
        rust?.close()
        Rust(library, browser, token).also { rust = it }
    }

    /**
     * Call with [LocalDatabase.syncLock] held. Every page is saved with the place to go on from, so
     * after a failure or [stop] the next one continues there. Run [index] afterwards in every case.
     */
    internal fun sync(initialPage: (Int) -> Unit) {
        val server = checkNotNull(origin) { "A standalone Library has no server" }
        val library = rust().library
        // Before, in case the app is killed. After, because Rust also sends edits made meanwhile.
        db.coalesceOutbox()
        db.markOutboxPushAttempted()
        val initial = !db.hasCompletedLibrarySync()
        val end = try {
            running { token -> calling { library.syncInPages(serverAt(server), UserAgent, "android", token, object : CoreSyncListener {
                private var notified = System.nanoTime()
                override fun progressed(progress: CoreSyncProgress) {
                    if (progress.step == CoreSyncStep.STATE) return db.notifyChanged()
                    if (initial) initialPage(progress.received.toInt())
                    // Lists read again for each of these, so not for every page.
                    if (System.nanoTime() - notified < NotifyNanos) return
                    notified = System.nanoTime()
                    db.notifyChanged()
                }
            }) } }
        } finally {
            db.markOutboxPushAttempted()
            db.notifyChanged()
        }
        when (end) {
            CoreSyncEnd.Complete -> askServerAfter = System.nanoTime()
            CoreSyncEnd.Cancelled -> throw CancellationException("The sync was stopped")
            is CoreSyncEnd.Failed -> throw syncFailure(end.failure)
        }
    }

    /**
     * This Device among the others that play from this Library. It keeps the token it starts with, so
     * make another after pairing again. The caller stops and destroys it.
     */
    fun playing(deviceId: String, host: CorePlayingHost): CorePlaying =
        calling { rust().library.playing(origin?.let(::serverAt), deviceId, host) }

    /** Ends a sync or index that is running, without waiting for the server. A later one goes on from there. */
    fun stop() = running.forEach { runCatching { it.cancel() } }

    private inline fun <T> running(work: (CoreCancelToken) -> T): T {
        val token = CoreCancelToken()
        running += token
        try {
            if (closed) token.cancel()
            return work(token)
        } finally {
            running -= token
            token.destroy()
        }
    }

    /**
     * Indexes what an import left for later, until [canContinue] says no. True once nothing waits.
     * A Library on its way back to Kotlin is returned then.
     */
    fun index(canContinue: () -> Boolean): Boolean {
        if (closed || !canContinue()) return false
        val finished = running { token ->
            calling { rust().library.indexSearch(token, object : CoreSearchIndexListener {
                override fun progressed(progress: CoreSearchIndexProgress) {
                    if (!canContinue()) token.cancel()
                    // SQLite's write lock isn't fair. Without this an edit could wait for the whole index.
                    var pauses = 0
                    while (db.waitingWriters.get() > 0 && pauses++ < 250) Thread.sleep(1)
                }
            }) }.waiting == 0UL
        }
        if (finished && !keep) giveBack()
        return finished
    }

    /** False if something is unfinished. The Library then stays lent, and works as before. */
    private fun giveBack(): Boolean = synchronized(db.syncLock) {
        if (closed) return false
        try { db.returnFromPortableLibrary() } catch (_: PortableHandoffRefused) { return false }
        db.joinedLoan = null
        db.portable = null
        close()
        true
    }

    /**
     * The first [limit] Episodes of a list in order. From the server while the first import runs,
     * unless it has to be [local]. Otherwise from this Device. Don't call it in a transaction: it
     * can wait for the network, and for another list that needs the connection.
     */
    internal fun list(list: CoreEpisodeList, limit: Int, read: ListRead, local: Boolean = false, early: ((EpisodePage) -> Unit)? = null): EpisodePage {
        val online = !local && serverMayAnswer() && !db.hasCompletedLibrarySync()
        return (if (online) null else start(list, limit, read)) ?: browsing(read) { browser ->
            (if (online) browser.pages(list, CoreListSource.AUTOMATIC, limit, read, early) else null)
                ?: browser.pages(list, CoreListSource.DEVICE, limit, read, early)
                ?: throw PortableLibraryFailure("Rust couldn't read this list")
        }
    }

    /** [list] without its complete order, which nothing here needs. Null if only the browser can read it. */
    private fun start(list: CoreEpisodeList, limit: Int, read: ListRead): EpisodePage? {
        check(!Thread.holdsLock(db)) { "A list can't be read in a transaction" }
        val start = read.stoppable { token -> calling { rust().library.listStart(list, limit.toULong(), token) } } ?: return null
        return EpisodePage(start.episodeIds, emptyMap(), start.total.toInt(), false, CoreListStage.COMPLETE)
    }

    /** What the server said about Episodes that aren't here. Asked once, not for every page of the import. */
    private val described = ConcurrentHashMap<String, CoreEpisodeRow>()

    /** What is known of these Episodes beyond this Device's own rows. See [pendingEpisodes]. */
    internal fun describe(ids: List<String>, read: ListRead, ask: Boolean, asking: () -> Unit): Map<String, CoreEpisodeRow> {
        if (ids.isEmpty()) return emptyMap()
        return browsing(read) { browser ->
            // Downloads is the browser's name for a list of given Episodes.
            val list = browser.pages(CoreEpisodeList.Downloads(ids), CoreListSource.DEVICE, 0, read, null)
                ?: throw PortableLibraryFailure("Rust couldn't read these Episodes")
            // After the import, an Episode that isn't here isn't on the server either.
            if (db.hasCompletedLibrarySync()) described.clear()
            else if (list.stage == CoreListStage.ENTRIES && ask && serverMayAnswer()) {
                val here = ids.chunked(500).flatMapTo(HashSet()) { some ->
                    db.query("SELECT id FROM episode WHERE id IN (${some.joinToString(",") { "?" }})", some).map { it["id"] as String }
                }
                val missing = ids.filter { it !in here && !described.containsKey(it) }.take(DescribedAtOnce)
                if (missing.isNotEmpty()) {
                    asking()
                    browser.pages(CoreEpisodeList.Downloads(missing), CoreListSource.DEVICE, missing.size, read, null)?.let { described += it.described }
                }
            }
            ids.mapNotNull { described[it] }.associateBy { it.id }
        }
    }

    private fun serverMayAnswer() = origin != null && System.nanoTime() - askServerAfter >= 0

    /** The browser has one list at a time. */
    private inline fun <T> browsing(read: ListRead, use: (CoreLibraryBrowser) -> T): T {
        check(!Thread.holdsLock(db)) { "A list can't be read in a transaction" }
        while (!listing.tryLock(ListWaitMillis, TimeUnit.MILLISECONDS)) read.check()
        try {
            read.check()
            val browser = rust().browser
            try { return calling { use(browser) } } finally { runCatching { browser.cancelAll() } }
        } finally { listing.unlock() }
    }

    /** Null if a list couldn't be read from this source. */
    private fun CoreLibraryBrowser.pages(list: CoreEpisodeList, source: CoreListSource, limit: Int, read: ListRead, early: ((EpisodePage) -> Unit)?): EpisodePage? {
        val needsServer = source == CoreListSource.AUTOMATIC || list is CoreEpisodeList.Downloads
        // The server can also show the first matches of a search that is still running here.
        val network = needsServer || early != null && serverMayAnswer()
        var previews = 0
        ListAnswers(limit, network).use { answers -> ListLoads(read, ::load).use { loads ->
            answers.take(open(list, 0UL, source))
            while (true) {
                read.check()
                answers.page { generation, count -> firstIds(generation, count) }?.let { return it }
                val row = answers.missingRow()
                if (row != null) { answers.take(want(row)); continue }
                if (early != null) answers.partial()?.let(early)
                // The browser reads the order again when an edit overtakes it. Kotlin's query can't be overtaken.
                if (answers.stage == CoreListStage.PREVIEW && ++previews > MaxPreviews) return null
                while (!loads.isFull) {
                    val request = answers.nextRequest() ?: break
                    loads.start(request, if (request.usesNetwork()) serverListMillis else null)
                }
                val loaded = loads.next() ?: return null
                if (loaded.late) loaded.destroy()
                else loaded.answer.getOrThrow().let { answer -> try { answers.take(apply(answer, 0UL)) } finally { answer.destroy() } }
                if (!loaded.usesNetwork) continue
                val failure = if (loaded.late) null else answers.failure ?: continue
                // Every screen would otherwise wait again while the server is out of reach. A list it
                // refuses says nothing about the next one.
                if ((failure as? CoreReadFailure.Refused)?.status?.toInt() !in RefusedLists)
                    askServerAfter = System.nanoTime() + ServerPauseNanos
                if (needsServer) return null
            }
        } }
    }

    private fun CoreLibraryBrowser.firstIds(generation: ULong, count: ULong): List<String>? =
        when (val chosen = select(generation, listOf(CoreRowRange(0UL, count)))) {
            is CoreSelection.Ready -> chosen.episodeIds
            else -> { chosen.destroy(); null }
        }

    /** The Library stays lent. */
    override fun close() {
        closed = true
        stop()
        synchronized(opening) { rust?.close(); rust = null }
    }

    companion object {
        private const val NotifyNanos = 3_000_000_000L
        private const val ListWaitMillis = 20L
        private const val ServerPauseNanos = 30_000_000_000L
        private const val MaxPreviews = 4
        private val RefusedLists = setOf(400, 404, 422)
        /** Three requests. The rest follow with the next pages of the import. */
        private const val DescribedAtOnce = 192

        /**
         * Lends this Library to Rust if [keep], and sets [LocalDatabase.portable]. Without [keep] it
         * only finishes with a Library that was lent earlier, which then goes back to Kotlin.
         *
         * Returns null if Kotlin keeps the Library for now: it is still being indexed or brought
         * over. Repeat the call later. If it throws, look at [LocalDatabase.portable]: when that is
         * null too the Library is unchanged and Kotlin goes on with it.
         */
        fun attach(db: LocalDatabase, server: ServerAddress?, keep: Boolean): PortableLibrary? = attach(db, server?.origin, keep)

        internal fun attach(db: LocalDatabase, origin: String?, keep: Boolean): PortableLibrary? = synchronized(db.syncLock) {
            db.portable?.let { return it }
            if (db.owner() == Writer.Kotlin) {
                if (!keep || db.bringOverPending()) return null
                db.installation()
            }
            if (!db.prepareForPortableLibrary()) return null
            db.joinLoan()
            db.markOutboxPushAttempted()
            val portable = PortableLibrary(db, origin, keep)
            // Attach even if Rust can't open it, so that edits and drafts still work on a lent Library.
            db.portable = portable
            try { portable.rust() } catch (error: PortableLibraryFailure) {
                portable.giveBack()
                throw error
            }
            if (!keep) portable.giveBack()
            db.portable
        }
    }
}

private inline fun <T> calling(work: () -> T): T = try { work() }
    catch (error: CancellationException) { throw error }
    catch (error: CoreFfiException) { throw libraryFailure(error) }
    // What the bindings throw for an object that was destroyed, here because the Library was reopened or returned.
    catch (error: IllegalStateException) { throw PortableLibraryFailure("Rust's library was closed meanwhile", error) }

/** Uses `detail`, because `CoreFfiException.message` puts a prefix before the text. */
internal fun libraryFailure(error: CoreFfiException): Exception = when (error) {
    is CoreFfiException.ServerTooOld -> serverTooOld(error.minimumVersion, error.serverVersion)
    is CoreFfiException.UpdateRequired -> updateRequired(error.minimumVersion)
    is CoreFfiException.Message -> PortableLibraryFailure(error.detail, error)
}

private fun serverTooOld(minimum: Long?, server: Long?) =
    SyncCompatibilityFailure("UnsupportedOperation", minimum?.toInt(), server?.toInt())
private fun updateRequired(minimum: Long?) = SyncCompatibilityFailure("UpdateRequired", minimum?.toInt())

/** [ServerAddress] has decided already where plain HTTP is allowed. */
private fun serverAt(origin: String) = CoreBrowserServer(origin, UserAgent, origin.startsWith("http://"))

/** The same failures as Kotlin's own sync, for the same notices and retries. */
internal fun syncFailure(failure: CoreReadFailure): Exception = when (failure) {
    CoreReadFailure.PairingRequired -> HttpFailure(401)
    is CoreReadFailure.Refused -> HttpFailure(failure.status.toInt())
    is CoreReadFailure.ServerTooOld -> serverTooOld(failure.minimumVersion, failure.serverVersion)
    is CoreReadFailure.UpdateRequired -> updateRequired(failure.minimumVersion)
    // rustls names TLS too when the server just went away: "closed connection without sending TLS close_notify".
    is CoreReadFailure.Offline -> if (listOf("certificate", "tls").any { it in failure.detail.lowercase() } && "close_notify" !in failure.detail)
        SSLException(failure.detail) else IOException(failure.detail)
    is CoreReadFailure.Unusable -> SyncResponseFailure()
    is CoreReadFailure.Device -> PortableLibraryFailure(failure.detail)
}
