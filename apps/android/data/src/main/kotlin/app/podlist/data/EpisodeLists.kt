package app.podlist.data

import app.podlist.domain.PodcastFilter
import app.podlist.domain.PodcastMode
import app.podlist.domain.ProtocolJson
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort
import java.util.concurrent.CancellationException
import java.util.concurrent.Executors
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import kotlinx.serialization.encodeToString
import uniffi.podlist_core_ffi.CoreCancelToken
import uniffi.podlist_core_ffi.CoreEpisodeList
import uniffi.podlist_core_ffi.CoreEpisodeRow
import uniffi.podlist_core_ffi.CoreListAnswer
import uniffi.podlist_core_ffi.CoreListChange
import uniffi.podlist_core_ffi.CoreListRequest
import uniffi.podlist_core_ffi.CoreListStage
import uniffi.podlist_core_ffi.CoreListState
import uniffi.podlist_core_ffi.CoreListUpdate
import uniffi.podlist_core_ffi.CoreReadFailure
import uniffi.podlist_core_ffi.coreListBlockSize

/** One read of a list. Cancel it from any thread, and it stops waiting for the server at once. */
class ListRead {
    private val loads = HashSet<ListLoad>()
    private val tokens = HashSet<CoreCancelToken>()
    private var cancelled = false

    fun cancel() = synchronized(this) {
        cancelled = true
        // Here, because a token can't be used once its work is done.
        tokens.forEach { it.cancel() }
        loads.toList()
    }.forEach { it.cancel() }

    /** Work that a [cancel] stops by its token. Then this throws, whatever the work returned. */
    internal fun <T> stoppable(work: (CoreCancelToken) -> T): T {
        val token = synchronized(this) { check(); CoreCancelToken().also { tokens += it } }
        try { return work(token).also { check() } }
        finally { synchronized(this) { tokens -= token; token.destroy() } }
    }

    val isCancelled: Boolean @Synchronized get() = cancelled
    @Synchronized internal fun check() { if (cancelled) throw CancellationException("No longer needed") }
    @Synchronized internal fun add(load: ListLoad) { check(); loads += load }
    @Synchronized internal fun remove(load: ListLoad) { loads -= load }
}

/** One request of the browser on its way. */
internal class ListLoad(private val request: CoreListRequest) {
    val usesNetwork = request.usesNetwork()
    private var finished = false
    /** It was given up because it took too long. */
    var late = false
        private set
    private var result: Result<CoreListAnswer>? = null
    /** Only once it has run. */
    val answer get() = checkNotNull(result)

    @Synchronized fun cancel(late: Boolean = false) {
        // Once it's finished the request can be destroyed.
        if (finished) return
        if (late) this.late = true
        request.cancel()
    }

    fun run(millis: Long?, load: (CoreListRequest) -> CoreListAnswer) {
        val deadline = millis?.let { timer.schedule({ cancel(late = true) }, it, TimeUnit.MILLISECONDS) }
        result = runCatching { load(request) }
        synchronized(this) { finished = true }
        deadline?.cancel(false)
        request.destroy()
    }

    fun destroy() { answer.getOrNull()?.destroy() }

    private companion object {
        val timer = Executors.newSingleThreadScheduledExecutor { Thread(it, "podlist-list-deadline").apply { isDaemon = true } }
    }
}

/**
 * Loads a list's requests side by side, so that the server can show the first matches of a search
 * while this Device is still working through it. Belongs to the one thread that reads the list.
 */
internal class ListLoads(private val read: ListRead, private val load: (CoreListRequest) -> CoreListAnswer) : AutoCloseable {
    private val out = HashSet<ListLoad>()
    private val done = LinkedBlockingQueue<ListLoad>()
    val isFull get() = out.size >= 3

    /** [millis] limits how long it may take. */
    fun start(request: CoreListRequest, millis: Long?) {
        val next = ListLoad(request)
        try { read.add(next) } catch (error: CancellationException) { request.destroy(); throw error }
        out += next
        threads.execute {
            try { next.run(millis, load) } finally { read.remove(next); done.put(next) }
        }
    }

    /** Waits for the next answer, in any order. Null if nothing is on its way. */
    fun next(): ListLoad? = if (out.isEmpty()) null else done.take().also { out -= it }

    /** A cancelled load returns at once, so this doesn't wait for the server. */
    override fun close() {
        out.forEach { it.cancel() }
        while (true) (next() ?: break).destroy()
    }

    private companion object {
        val threads = Executors.newCachedThreadPool { Thread(it, "podlist-list").apply { isDaemon = true } }
    }
}

/** Episodes in order, some of which this Device may have no row for yet. */
class EpisodePage internal constructor(
    internal val ids: List<String>,
    /** As Rust describes them. Empty for a list that is all here. */
    internal val described: Map<String, CoreEpisodeRow>,
    val totalCount: Int,
    /** Only the first rows of a list that is still being read. [totalCount] can still grow. */
    val partial: Boolean,
    internal val stage: CoreListStage,
)

/** Collects the first [limit] rows of a list from the browser's updates. */
internal class ListAnswers(private val limit: Int, private val network: Boolean) : AutoCloseable {
    private val size = coreListBlockSize().toLong()
    private val blocks = HashMap<Long, List<CoreEpisodeRow>>()
    private val asked = HashSet<Long>()
    private val requests = ArrayList<CoreListRequest>()
    private var list: CoreListState? = null
    private var partialTaken = false
    var failure: CoreReadFailure? = null
        private set
    val stage get() = list?.stage

    fun take(update: CoreListUpdate) {
        if (update.change == CoreListChange.REPLACED || update.list.generation != list?.generation) { blocks.clear(); asked.clear() }
        list = update.list
        for (block in update.blocks) blocks[block.offset.toLong()] = block.rows
        requests += update.requests
        failure = update.failure
    }

    private val wanted get() = minOf(limit.toLong(), list?.total?.toLong() ?: 0)
    private val missing get() = (0 until wanted step size).firstOrNull { it !in blocks }
    /** A preview's order can still change. */
    private val settled get() = when (stage) {
        CoreListStage.COMPLETE, CoreListStage.ENTRIES -> true
        CoreListStage.SERVER -> list?.waiting == false
        else -> false
    }

    /** [select] gives the ids of a list whose order is known, which needs no rows. */
    fun page(select: (generation: ULong, count: ULong) -> List<String>?): EpisodePage? {
        val list = list ?: return null
        if (!settled) return null
        // Without the server, Entries that aren't here have an id and a place but no row.
        if (list.stage == CoreListStage.COMPLETE || list.stage == CoreListStage.ENTRIES && !network) {
            val ids = if (wanted == 0L) emptyList() else select(list.generation, wanted.toULong()) ?: return null
            return EpisodePage(ids, emptyMap(), list.total.toInt(), false, list.stage)
        }
        return if (missing == null) rows(list, partial = false) else null
    }

    /** The first rows of a list that is still being read. Only once, and never none. */
    fun partial(): EpisodePage? {
        val list = list ?: return null
        if (partialTaken || list.stage != CoreListStage.PREVIEW && list.stage != CoreListStage.SERVER) return null
        return rows(list, partial = true).takeIf { it.ids.isNotEmpty() }?.also { partialTaken = true }
    }

    private fun rows(list: CoreListState, partial: Boolean): EpisodePage {
        val rows = (0 until wanted step size).asSequence().map { blocks[it] }.takeWhile { it != null }.flatMap { it!! }.take(wanted.toInt()).toList()
        return EpisodePage(rows.map { it.id }, rows.associateBy { it.id }, list.total.toInt(), partial, list.stage)
    }

    /** A row to ask the browser for, once. A search preview comes with all of its rows. */
    fun missingRow(): ULong? = missing?.takeIf {
        (settled && stage != CoreListStage.COMPLETE || list?.searchPreview == true) && asked.add(it)
    }?.toULong()

    /** This Device's own reads first: they may make the server's answer unnecessary. */
    fun nextRequest(): CoreListRequest? =
        (requests.firstOrNull { !it.usesNetwork() } ?: requests.firstOrNull()?.takeIf { network })?.also { requests -= it }

    override fun close() { requests.forEach { it.destroy() }; requests.clear() }
}

/** From Rust when it has this Library. Null otherwise, and when Rust can't: Kotlin's own query then
 * reads the same rows. Don't call it in a transaction. */
private inline fun <T : Any> LocalDatabase.fromRust(read: ListRead, list: (PortableLibrary) -> T): T? =
    try { portable?.let(list) }
    catch (error: PortableLibraryFailure) { onListFailure?.invoke(error); null }
    // The Library was closed or returned meanwhile, which isn't a reason to stop this caller.
    catch (error: CancellationException) { if (read.isCancelled) throw error; null }

private fun View.asList(now: Long) = CoreEpisodeList.View(ProtocolJson.encodeToString(this), now, null)

/**
 * The first [limit] Episodes of a View, or null if [LocalDatabase.evaluatePaged] has to read them.
 * [early] gets the first rows if the complete order takes longer, on this thread. A [local] read
 * lists only what this Device has.
 */
fun LocalDatabase.readPage(view: View, now: Long, limit: Int, read: ListRead = ListRead(), local: Boolean = false,
    early: ((EpisodePage) -> Unit)? = null): EpisodePage? = fromRust(read) { it.list(view.asList(now), limit, read, local, early) }

internal const val SummaryColumns = """e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url, e.audio_url <> '' AS has_audio,
            s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
            st.played_at, COALESCE(st.starred, 0) AS starred"""

/** [page] with this Device's own facts, in the columns of [LocalDatabase.evaluatePaged]. */
fun LocalDatabase.pagedRows(page: EpisodePage): LocalDatabase.PagedRows {
    val known = page.ids.chunked(500).flatMap { ids ->
        query("""SELECT $SummaryColumns
            FROM episode e JOIN subscription s ON s.id = e.subscription_id
            LEFT JOIN episode_state st ON st.episode_id = e.id
            WHERE e.id IN (${ids.joinToString(",") { "?" }})""", ids)
    }.associateBy { it["id"] }
    // One that was removed since it was listed has neither.
    val rows = page.ids.mapNotNull { known[it] ?: page.described[it]?.waitingForImport() }
    return LocalDatabase.PagedRows(rows, page.totalCount - (page.ids.size - rows.size), page.partial)
}

private const val WaitingForImport = "waiting_for_import"

/** The server described this Episode. It can't be played until the first import brings its own row. */
val Row.isWaitingForImport get() = this[WaitingForImport] == true

private fun CoreEpisodeRow.waitingForImport(): Row = mapOf(
    "id" to id, "subscription_id" to subscriptionId, "title" to title, "published" to published, "duration" to duration,
    "artwork_url" to artworkUrl, "has_audio" to 0L, "podcast" to podcast, "podcast_artwork_url" to null,
    "podcast_website_url" to null, "feed_url" to null, "played_at" to if (played) published else null,
    "starred" to if (starred) 1L else 0L, WaitingForImport to true)

/** Whether lists can show more than this Device has, because the first import is still running. */
fun LocalDatabase.browsesDuringImport(): Boolean =
    portable != null && getMeta("userCursor") != null && !hasCompletedLibrarySync()

/** [readPage] and [pagedRows], or Kotlin's own query. */
fun LocalDatabase.listPaged(view: View, now: Long, limit: Int, read: ListRead = ListRead(),
    early: ((LocalDatabase.PagedRows) -> Unit)? = null): LocalDatabase.PagedRows =
    readPage(view, now, limit, read, early = early?.let { show -> { show(pagedRows(it)) } })?.let(::pagedRows)
        ?: evaluatePaged(view, now, limit)

/** Every match of [text] in the Library, newest first, or everything without it. Unlike a View with the same text, a long
 * search can get its first matches from the server. */
fun LocalDatabase.searchPaged(text: String?, now: Long, limit: Int, read: ListRead = ListRead(),
    early: ((LocalDatabase.PagedRows) -> Unit)? = null): LocalDatabase.PagedRows =
    fromRust(read) { it.list(CoreEpisodeList.Search(text.orEmpty()), limit, read, early = early?.let { show -> { show(pagedRows(it)) } }) }?.let(::pagedRows)
        ?: evaluatePaged(View("search", "", ViewFilter(text = text), ViewSort.PublishedDesc, null), now, limit)

/** Every Episode of a View. For one with a small limit, such as a preview. */
fun LocalDatabase.listAll(view: View, now: Long, read: ListRead = ListRead()): List<Row> =
    readPage(view, now, Int.MAX_VALUE, read)?.let { pagedRows(it).rows } ?: evaluate(view, now)

fun LocalDatabase.countEpisodes(view: View, now: Long, read: ListRead = ListRead()): Int =
    readPage(view, now, 0, read)?.totalCount ?: evaluate(view, now).size

/** The newest Episodes of subscribed Podcasts, without those a mark or an Entry keeps after Unsubscribe.
 * Null if Rust doesn't have this Library. */
fun LocalDatabase.latestSubscribed(count: Int, now: Long, read: ListRead = ListRead()): List<Row>? {
    if (portable == null) return null
    val left = query("SELECT id FROM subscription WHERE unsubscribed_at IS NOT NULL").map { it["id"] as String }
    val filter = ViewFilter(podcasts = left.takeIf { it.isNotEmpty() }?.let { PodcastFilter(PodcastMode.Exclude, it) })
    return readPage(View("latest", "", filter, ViewSort.PublishedDesc, count.toLong()), now, count, read)?.let { pagedRows(it).rows }
}

/** The first [limit] Entries of a Playlist, never from the server. [EpisodePage.ids] has those that
 * aren't here too. Without a server Rust leaves them out: null then, so that Kotlin's query shows them. */
internal fun LocalDatabase.readEntries(playlistId: String, limit: Int): EpisodePage? {
    val page = fromRust(ListRead()) { it.list(CoreEpisodeList.Playlist(playlistId, null), limit, ListRead(), local = true) } ?: return null
    val entries = query("SELECT count(*) AS n FROM entry_index WHERE playlist_id = ?", listOf(playlistId)).single()["n"] as Long
    return page.takeIf { it.totalCount.toLong() == entries }
}

/** During the first import a Podcast page asks the server for this many Episodes, and shows older
 * ones as they arrive. */
private const val PodcastServerRows = 960

/** [podcastEpisodes] in Rust's order, with what Unsubscribe retained. */
fun LocalDatabase.listPodcast(subscriptionId: String, read: ListRead = ListRead()): List<Row> {
    // After Unsubscribe the server lists only what is Starred or an Entry, so that is read here.
    val askServer = browsesDuringImport() &&
        query("SELECT 1 FROM subscription WHERE id = ? AND unsubscribed_at IS NULL", listOf(subscriptionId)).isNotEmpty()
    val page = fromRust(read) {
        if (askServer) it.list(CoreEpisodeList.Podcast(subscriptionId, ""), PodcastServerRows, read)
        else it.list(CoreEpisodeList.RetainedPodcast(subscriptionId), Int.MAX_VALUE, read, local = true)
    }
    val here = podcastEpisodes(subscriptionId)
    if (page == null) return here
    val rest = here.associateByTo(LinkedHashMap()) { it["id"] }
    // The page finds its rows by guid, which only the import brings.
    return page.ids.mapNotNull { id -> rest.remove(id) ?: page.described[id]?.waitingForImport()?.plus("guid" to "waiting:$id") } + rest.values
}

/** What the server says about Episodes that a Playlist names before the first import brings them. */
class PendingEpisodes internal constructor(internal val described: Map<String, CoreEpisodeRow>)

/**
 * Has Rust list these Episodes, most wanted first. The Playlist decides their order, so this only
 * adds rows for those that aren't here. It asks the server for a few of them if there is a [read],
 * and calls [asking] before it does.
 */
fun LocalDatabase.pendingEpisodes(ids: List<String>, read: ListRead?, asking: () -> Unit = {}): PendingEpisodes {
    val reader = read ?: ListRead()
    return PendingEpisodes(fromRust(reader) { it.describe(ids.distinct(), reader, ask = read != null, asking) }.orEmpty())
}

/** Rows for those [ids] that aren't here. An Episode the server doesn't know stays without one. */
fun LocalDatabase.pendingRows(ids: Collection<String>, pending: PendingEpisodes): List<Row> {
    val described = ids.mapNotNull { pending.described[it] }.filter { it.title.isNotEmpty() }
    // The State arrives before the catalogue, and includes edits made here since the server answered.
    val states = described.chunked(500).flatMap { rows ->
        query("SELECT episode_id, played_at, starred FROM episode_state WHERE episode_id IN (${rows.joinToString(",") { "?" }})", rows.map { it.id })
    }.associateBy { it["episode_id"] }
    return described.map { it.waitingForImport() + mapOf("played_at" to states[it.id]?.get("played_at"), "starred" to (states[it.id]?.get("starred") ?: 0L)) }
}
