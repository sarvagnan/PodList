package app.podlist.data

import app.podlist.domain.*
import kotlinx.serialization.encodeToString
import java.io.File
import java.io.IOException
import java.net.URLEncoder
import java.security.MessageDigest
import java.util.UUID
import java.util.concurrent.Callable
import java.util.concurrent.CancellationException
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutionException
import java.util.concurrent.Executors
import java.util.concurrent.Future
import java.util.concurrent.ThreadFactory
import java.util.concurrent.atomic.AtomicInteger

/** One boundary for everything a server ordinarily supplies. State edits always use the local DB. */
interface LibrarySource {
    val key: String
    val server: ServerAddress?
    fun refresh()
    /** Checks every active feed that is due under the Library's interval (feed-polling.json). */
    fun refreshAllFeeds(): RefreshSummary
    /** Checks one feed if it is due; otherwise reports it in [RefreshSummary.skipped]. */
    fun refreshSubscription(id: String): RefreshSummary
    fun search(query: String): List<DirectoryResult>
    fun readPodcast(feedUrl: String): ParsedFeed
    fun bringEpisode(feedUrl: String, guid: String): String
    fun subscribe(feedUrl: String): Subscription
    fun unsubscribe(id: String)
    /** Finds an Episode's Chapters: call only when it starts playing or its download lands, never
     * to show an Episode, since each lookup can be a request to its publisher. [stored] is the
     * downloaded audio, read in place of the publisher's copy. */
    fun chapters(episodeId: String, stored: File? = null): List<Chapter>
    fun artwork(url: String, size: Int): String
    fun importOpml(xml: String): ImportSummary
    fun exportOpml(): String
    fun audioFallback(episodeId: String): String?
}
class ServerLibrary(private val db: LocalDatabase, override val server: ServerAddress, private val http: SyncTransport = HttpTransport(server), private val initialPage: (Int) -> Unit = {}, onFailure: (Exception) -> Unit = {}) : LibrarySource {
    private val sync = SyncClient(db, http, onFailure)
    /** The server may have been updated since it last said what it supports, so the next sync asks. */
    val needsHealthRefresh get() = healthAnswered < healthAsked.get()
    fun askHealthAgain() { healthAsked.incrementAndGet() }
    private val healthAsked = AtomicInteger(1)
    @Volatile private var healthAnswered = 0
    override val key = server.origin
    override fun refresh() {
        val checkHealth = needsHealthRefresh || db.getMeta("serverProtocolVersion") == null
        // Whoever asks from here on wants a later answer than this sync's.
        val asked = healthAsked.get()
        try {
            sync.sync(refreshHealth = checkHealth, initialPage = initialPage)
            if (checkHealth && sync.lastHealthRefreshed) healthAnswered = asked
        } catch (error: Exception) {
            askHealthAgain()
            throw error
        }
    }
    override fun refreshAllFeeds(): RefreshSummary =
        ProtocolJson.decodeFromString(http.request("POST", "/api/library/refresh", null))

    override fun refreshSubscription(id: String): RefreshSummary {
        val encoded = URLEncoder.encode(id, "UTF-8").replace("+", "%20")
        return try {
            when (val result = ProtocolJson.decodeFromString<SubscriptionRefreshResult>(
                http.request("POST", "/api/subscriptions/$encoded/refresh", null)
            )) {
                is SubscriptionRefreshResult.Updated -> RefreshSummary(1, 1, 0, 0)
                SubscriptionRefreshResult.NotModified -> RefreshSummary(1, 0, 1, 0)
                is SubscriptionRefreshResult.NotDue -> RefreshSummary(0, 0, 0, 0, listOf(SkippedFeed(id, result.checkedAt)))
            }
        } catch (error: HttpFailure) {
            throw when (error.status) {
                404 -> SubscriptionNotFound(error)
                502 -> PublisherRefreshFailed(error)
                else -> error
            }
        }
    }

    fun retrySync() {
        askHealthAgain()
        sync.retry()
    }
    override fun search(query: String): List<DirectoryResult> = ProtocolJson.decodeFromString(http.request("GET", "/api/directory/search?q=${URLEncoder.encode(query, "UTF-8")}", null))
    override fun readPodcast(feedUrl: String): ParsedFeed = ProtocolJson.decodeFromString(http.request("POST", "/api/podcasts/read", ProtocolJson.encodeToString(mapOf("feedUrl" to feedUrl))))
    override fun bringEpisode(feedUrl: String, guid: String): String {
        val result = ProtocolJson.decodeFromString<BroughtEpisode>(http.request("POST", "/api/podcasts/episodes", ProtocolJson.encodeToString(mapOf("feedUrl" to feedUrl, "guid" to guid))))
        // Use the ordinary catalogue path before any Entry operation can refer to this id.
        sync.sync()
        check(db.query("SELECT id FROM episode WHERE id = ?", listOf(result.episodeId)).isNotEmpty())
        return result.episodeId
    }
    override fun subscribe(feedUrl: String): Subscription = ProtocolJson.decodeFromString<Subscription>(http.request("POST", "/api/subscriptions", ProtocolJson.encodeToString(mapOf("feedUrl" to feedUrl)))).also {
        db.upsertLibrary(listOf(it), emptyList()); db.notifyChanged()
    }
    override fun unsubscribe(id: String) {
        val subscription = ProtocolJson.decodeFromString<Subscription>(http.request("DELETE", "/api/subscriptions/${URLEncoder.encode(id, "UTF-8")}", null))
        db.upsertLibrary(listOf(subscription), emptyList()); db.notifyChanged()
    }
    override fun importOpml(xml: String): ImportSummary = ProtocolJson.decodeFromString(http.request("POST", "/api/subscriptions/import", ProtocolJson.encodeToString(mapOf("opml" to xml))))
    override fun exportOpml(): String = http.request("GET", "/api/subscriptions/export", null)
    override fun chapters(episodeId: String, stored: File?): List<Chapter> {
        // Saved Chapters (the server's, with art and links, or an earlier lookup's) already answer.
        val row = db.query("SELECT chapters, chapters_fetched_at, audio_url, audio_updated_at FROM episode WHERE id = ?", listOf(episodeId)).firstOrNull()
        val saved = row?.get("chapters") as? String
        saved?.let { ProtocolJson.decodeFromString<List<Chapter>>(it) }?.takeIf { it.isNotEmpty() }?.let { return it }
        // A stored file answers first; the server is asked only when the file holds none. Catalogue
        // rows carry no chapters_url to tell feed JSON apart (pod-b91).
        val fromFile = stored?.let { runCatching { storedChapters(it) } }
        val chapters = fromFile?.getOrNull().orEmpty().ifEmpty {
            // A later download can add embedded Chapters, but an empty server answer
            // remains valid until catalogue sync invalidates it for replacement audio.
            if (row?.get("chapters_fetched_at") != null) return emptyList()
            // Nothing found because a source couldn't be asked is not an answer: retry at the next play or download.
            ProtocolJson.decodeFromString<List<Chapter>>(http.request("GET", episodePath(episodeId) + "/chapters", null))
                .ifEmpty { fromFile?.getOrThrow().orEmpty() }
        }
        // Catalogue sync may replace the recording while the server or file is being read.
        if (row == null) return chapters
        val storedAnswer = db.transaction {
            execute(
                """UPDATE episode SET chapters = ?, chapters_fetched_at = ?
                   WHERE id = ? AND audio_url = ? AND audio_updated_at IS ?""",
                listOf(ProtocolJson.encodeToString(chapters), System.currentTimeMillis(), episodeId, row["audio_url"], row["audio_updated_at"]),
            )
            query("SELECT changes() AS saved").single()["saved"] == 1L
        }
        if (!storedAnswer) return emptyList()
        db.notifyChanged()
        return chapters
    }
    override fun artwork(url: String, size: Int) = server.artwork(url, size)
    override fun audioFallback(episodeId: String) = server.audio(episodeId)
}

private const val SQL_SELECT_DEVICE_EPISODES = """SELECT id, guid, audio_url, title, published, duration, chapters_url, audio_updated_at, chapters_fetched_at
FROM episode WHERE subscription_id = ?"""

private const val SQL_UPSERT_DEVICE_EPISODE = """INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, description_folded, published, duration, audio_url, artwork_url, chapters_url, audio_updated_at, chapters_fetched_at, website_url)
VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET guid = excluded.guid, title = excluded.title, title_folded = excluded.title_folded,
description = excluded.description, description_folded = excluded.description_folded, published = excluded.published, duration = excluded.duration, audio_url = excluded.audio_url,
artwork_url = excluded.artwork_url, chapters_url = excluded.chapters_url, audio_updated_at = excluded.audio_updated_at, chapters_fetched_at = excluded.chapters_fetched_at, website_url = excluded.website_url"""

private val hexDigits = "0123456789abcdef".toCharArray()

private fun sha256Hex24(digest: MessageDigest, input: String): String {
    digest.reset()
    val bytes = digest.digest(input.toByteArray(Charsets.UTF_8))
    val chars = CharArray(24)
    for (i in 0 until 12) {
        val b = bytes[i].toInt()
        chars[i * 2] = hexDigits[(b ushr 4) and 0x0f]
        chars[i * 2 + 1] = hexDigits[b and 0x0f]
    }
    return String(chars)
}

class DeviceLibrary(
    private val db: LocalDatabase,
    private val http: PublisherTransport = PublisherHttp(),
    private val now: () -> Long = System::currentTimeMillis
) : LibrarySource {
    override val key = "standalone"
    override val server: ServerAddress? = null
    private val lock = Any()
    private val inFlightFeeds = HashMap<String, CompletableFuture<FeedOutcome>>()
    private val feedGenerations = HashMap<String, Long>()
    override fun artwork(url: String, size: Int) = url
    override fun audioFallback(episodeId: String): String? = null
    override fun search(query: String) = PodcastDirectory(http).search(query)
    private fun subscription(id: String): Subscription {
        val s = db.query("SELECT * FROM subscription WHERE id = ?", listOf(id)).single()
        return Subscription(id, s["feed_url"] as String, s["title"] as String, s["author"] as? String, s["description"] as? String,
            (s["artwork_url"] as? String)?.let(::Artwork), (s["subscribed_at"] as Number).toLong(), (s["unsubscribed_at"] as? Number)?.toLong(),
            (s["played_threshold"] as? Number)?.toDouble(), ProtocolJson.decodeFromString(s["playback_settings"] as String))
    }
    override fun readPodcast(feedUrl: String): ParsedFeed {
        val response = http.get(feedUrl, mapOf("Accept" to "application/rss+xml, application/xml, text/xml"))
        if (response.status !in 200..299) throw HttpFailure(response.status)
        return readPodcastFeed(response.body)
    }
    override fun bringEpisode(feedUrl: String, guid: String): String = synchronized(lock) {
        db.query("SELECT e.id FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE s.feed_url = ? AND e.guid = ?", listOf(feedUrl, guid)).firstOrNull()?.let { return@synchronized it["id"] as String }
        val feed = readPodcast(feedUrl)
        val episode = feed.episodes.find { it.guid == guid } ?: throw IllegalArgumentException("Episode is no longer in this feed")
        val id = db.transaction {
            execute("""INSERT INTO subscription (id, feed_url, title, title_folded, author, description, artwork_url, subscribed_at, unsubscribed_at)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(feed_url) DO NOTHING""",
                listOf("sub_${UUID.randomUUID()}", feedUrl, feed.title, Mentions.fold(feed.title), feed.author, feed.description, feed.artworkUrl, now(), now()))
            val subscriptionId = query("SELECT id FROM subscription WHERE feed_url = ?", listOf(feedUrl)).single()["id"] as String
            // Match only the feed/guid identity. A one-Episode subset cannot decide that a guid changed.
            execute("""INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, description_folded, published, duration, audio_url, artwork_url, chapters_url)
                VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(subscription_id, guid) DO NOTHING""",
                listOf("ep_${UUID.randomUUID()}", subscriptionId, episode.guid, episode.title, Mentions.fold(episode.title), episode.description,
                    Mentions.fold(episode.description), episode.published, episode.duration, episode.audioUrl, episode.artworkUrl, episode.chaptersUrl))
            query("SELECT id FROM episode WHERE subscription_id = ? AND guid = ?", listOf(subscriptionId, guid)).single()["id"] as String
        }
        db.notifyChanged()
        id
    }
    override fun subscribe(feedUrl: String): Subscription = synchronized(lock) {
        db.query("SELECT id, unsubscribed_at FROM subscription WHERE feed_url = ?", listOf(feedUrl)).firstOrNull()?.let {
            val id = it["id"] as String
            if (it["unsubscribed_at"] != null && db.query("SELECT subscription_id FROM ${db.owner().feedChecks} WHERE subscription_id = ?", listOf(id)).isEmpty()) {
                val feed = readPodcast(feedUrl)
                db.transaction { store(id, feed); remember(id, null, null) }
            }
            db.execute("UPDATE subscription SET unsubscribed_at = NULL WHERE id = ?", listOf(id))
            bumpGeneration(id)
            db.notifyChanged()
            return@synchronized subscription(id)
        }
        val fetched = fetchAndParse(feedUrl, null, null, requireBody = true)
        val feed = checkNotNull(fetched.feed)
        val id = "sub_${UUID.randomUUID()}"
        db.transaction {
            execute("INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at) VALUES (?, ?, ?, ?, ?)", listOf(id, feedUrl, feed.title, Mentions.fold(feed.title), now()))
            store(id, feed)
            remember(id, fetched.etag, fetched.lastModified)
        }
        bumpGeneration(id)
        db.notifyChanged()
        subscription(id)
    }
    override fun unsubscribe(id: String) = synchronized(lock) {
        subscription(id) // Missing ids fail before changing anything.
        db.execute("UPDATE subscription SET unsubscribed_at = coalesce(unsubscribed_at, ?) WHERE id = ?", listOf(now(), id))
        bumpGeneration(id)
        db.notifyChanged()
    }
    fun subscriptions() = db.query("SELECT id FROM subscription ORDER BY title").map { subscription(it["id"] as String) }
    override fun importOpml(xml: String): ImportSummary {
        val urls = Opml.parse(xml)
        val known = subscriptions().filter { it.unsubscribedAt == null }.map { it.feedUrl }.toSet()
        val failures = urls.filterNot { it in known }.mapNotNull { url ->
            try { subscribe(url); null } catch (e: Exception) { ImportFailure(url, error = classifyLookup(e)) }
        }
        return ImportSummary(urls.count { it !in known } - failures.size, urls.count { it in known }, failures)
    }
    override fun exportOpml() = Opml.generate(subscriptions())
    /** The scheduled pass. Every check, scheduled or manual, obeys the same rule. */
    override fun refresh() {
        pollFeeds()
    }

    override fun refreshAllFeeds() = pollFeeds(awaitInFlight = true)

    override fun refreshSubscription(id: String): RefreshSummary {
        val skipped = mutableListOf<SkippedFeed>()
        val updated = pollFeed(id, intervalMinutes()) { skipped += SkippedFeed(id, it) } ?: return RefreshSummary(0, 0, 0, 0, skipped)
        return if (updated) RefreshSummary(1, 1, 0, 0) else RefreshSummary(1, 0, 1, 0)
    }

    /** The Library's synced feed check interval, read without loading the whole State. */
    private fun intervalMinutes(): Long =
        (db.query("SELECT value FROM setting WHERE key = 'feedRefreshMinutes'").firstOrNull()?.get("value") as? String)
            ?.let { ProtocolJson.decodeFromString<Long>(it) } ?: FeedPolling.DefaultMinutes

    private data class FeedStateSnapshot(
        val checkedAt: Long?,
        val failures: Int,
        val etag: String?,
        val lastModified: String?,
        val lastError: String?,
    )

    private data class DueFeed(
        val id: String,
        val url: String,
        val generation: Long,
        val snapshot: FeedStateSnapshot,
    )

    private data class ClaimedFeed(
        val target: DueFeed,
        val future: CompletableFuture<FeedOutcome>,
    )

    private data class FetchedFeed(
        val feed: ParsedFeed?,
        val etag: String?,
        val lastModified: String?,
    )

    private sealed interface FeedOutcome {
        data object Updated : FeedOutcome
        data object NotModified : FeedOutcome
        data object Missing : FeedOutcome
        data object Stale : FeedOutcome
        data class Failed(val cause: Exception) : FeedOutcome
    }

    private fun bumpGeneration(id: String) {
        feedGenerations[id] = (feedGenerations[id] ?: 0L) + 1L
    }

    private fun isStillCurrentLocked(id: String, generation: Long, snapshot: FeedStateSnapshot): Boolean {
        if ((feedGenerations[id] ?: 0L) != generation) return false
        val owner = db.owner()
        val row = db.query(
            "SELECT checked_at, COALESCE(failures, 0) AS failures, etag, last_modified, ${owner.feedError} AS last_error FROM ${owner.feedChecks} WHERE subscription_id = ?",
            listOf(id)
        ).firstOrNull()
        val current = FeedStateSnapshot(
            checkedAt = (row?.get("checked_at") as? Number)?.toLong(),
            failures = (row?.get("failures") as? Number)?.toInt() ?: 0,
            etag = row?.get("etag") as? String,
            lastModified = row?.get("last_modified") as? String,
            lastError = row?.get("last_error") as? String,
        )
        return current == snapshot
    }

    private fun fetchAndParse(
        url: String,
        etag: String?,
        lastModified: String?,
        requireBody: Boolean = false,
    ): FetchedFeed {
        val headers = mutableMapOf("Accept" to "application/rss+xml, application/xml, text/xml")
        etag?.let { headers["If-None-Match"] = it }
        lastModified?.let { headers["If-Modified-Since"] = it }
        var response: PublisherResponse? = http.get(url, headers)
        val status = response!!.status
        val responseEtag = response.etag
        val responseLastModified = response.lastModified
        val feed = when {
            !requireBody && status == 304 -> {
                response = null
                null
            }
            status in 200..299 -> {
                val body = response.body
                response = null
                readPodcastFeed(body)
            }
            else -> throw HttpFailure(status)
        }
        return FetchedFeed(
            feed = feed,
            etag = if (status == 304) etag else responseEtag,
            lastModified = if (status == 304) lastModified else responseLastModified,
        )
    }

    private fun executeClaimedTarget(target: DueFeed, future: CompletableFuture<FeedOutcome>): FeedOutcome {
        var result: FeedOutcome? = null
        var failure: Throwable? = null
        try {
            val fetched = try {
                fetchAndParse(target.url, target.snapshot.etag, target.snapshot.lastModified)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                var notified = false
                val outcome = synchronized(lock) {
                    db.transaction {
                        val active = db.query("SELECT 1 FROM subscription WHERE id = ? AND unsubscribed_at IS NULL", listOf(target.id)).isNotEmpty()
                        if (!active) return@transaction FeedOutcome.Missing
                        if (!isStillCurrentLocked(target.id, target.generation, target.snapshot)) return@transaction FeedOutcome.Stale
                        val checks = db.requireWriter().feedChecks
                        db.execute(
                            """INSERT INTO $checks (subscription_id, checked_at, failures) VALUES (?, ?, 1)
                            ON CONFLICT(subscription_id) DO UPDATE SET checked_at = excluded.checked_at, failures = $checks.failures + 1""",
                            listOf(target.id, now())
                        )
                        if (checks == Writer.Kotlin.feedChecks)
                            db.execute("UPDATE feed_state SET last_error = ? WHERE subscription_id = ?", listOf(e.message, target.id))
                        bumpGeneration(target.id)
                        notified = true
                        FeedOutcome.Failed(e)
                    }
                }
                if (notified) db.notifyChanged()
                result = outcome
                return outcome
            }

            var notified = false
            val outcome = synchronized(lock) {
                db.transaction {
                    val active = db.query("SELECT 1 FROM subscription WHERE id = ? AND unsubscribed_at IS NULL", listOf(target.id)).isNotEmpty()
                    if (!active) return@transaction FeedOutcome.Missing
                    if (!isStillCurrentLocked(target.id, target.generation, target.snapshot)) return@transaction FeedOutcome.Stale
                    if (fetched.feed != null) store(target.id, fetched.feed)
                    remember(target.id, fetched.etag, fetched.lastModified)
                    bumpGeneration(target.id)
                    notified = true
                    if (fetched.feed != null) FeedOutcome.Updated else FeedOutcome.NotModified
                }
            }
            if (notified) db.notifyChanged()
            result = outcome
            return outcome
        } catch (t: Throwable) {
            failure = t
            throw t
        } finally {
            synchronized(lock) {
                if (inFlightFeeds[target.id] === future) inFlightFeeds.remove(target.id)
            }
            when {
                result != null -> future.complete(result)
                failure != null -> future.completeExceptionally(failure)
                else -> future.cancel(false)
            }
        }
    }

    private fun pollFeeds(awaitInFlight: Boolean = false): RefreshSummary {
        val interval = intervalMinutes()
        val skipped = mutableListOf<SkippedFeed>()
        val claimed = mutableListOf<ClaimedFeed>()
        val inProgress = mutableListOf<CompletableFuture<FeedOutcome>>()
        synchronized(lock) {
            val owner = db.owner()
            val rows = db.query("""SELECT s.id, s.feed_url, f.etag, f.last_modified, f.checked_at, COALESCE(f.failures, 0) AS failures, ${owner.feedError} AS last_error
                FROM subscription s LEFT JOIN ${owner.feedChecks} f ON f.subscription_id = s.id
                WHERE s.unsubscribed_at IS NULL""")
            val currentTime = now()
            for (row in rows) {
                val id = row["id"] as String
                val checked = (row["checked_at"] as? Number)?.toLong()
                val failures = (row["failures"] as Number).toInt()
                val existing = inFlightFeeds[id]
                if (existing != null) {
                    if (awaitInFlight) inProgress += existing
                } else if (!FeedPolling.decide(checked, failures, currentTime, interval).due) {
                    skipped += SkippedFeed(id, checkNotNull(checked))
                } else {
                    val future = CompletableFuture<FeedOutcome>()
                    inFlightFeeds[id] = future
                    val snapshot = FeedStateSnapshot(
                        checkedAt = checked,
                        failures = failures,
                        etag = row["etag"] as? String,
                        lastModified = row["last_modified"] as? String,
                        lastError = row["last_error"] as? String,
                    )
                    claimed += ClaimedFeed(
                        target = DueFeed(id, row["feed_url"] as String, feedGenerations[id] ?: 0L, snapshot),
                        future = future,
                    )
                }
            }
        }
        val outcomes: List<FeedOutcome> = try {
            if (claimed.isEmpty()) {
                emptyList()
            } else if (claimed.size == 1) {
                val item = claimed[0]
                listOf(executeClaimedTarget(item.target, item.future))
            } else {
                val poolSize = minOf(PollConcurrency, claimed.size)
                val executor = Executors.newFixedThreadPool(poolSize, ThreadFactory { r ->
                    Thread(r, "podlist-feed-poll").apply { isDaemon = true }
                })
                try {
                    val futures = claimed.map { item ->
                        executor.submit(Callable { executeClaimedTarget(item.target, item.future) })
                    }
                    try {
                        futures.map { it.awaitOutcome() }
                    } catch (error: Throwable) {
                        futures.forEach { it.cancel(true) }
                        throw error
                    }
                } finally {
                    executor.shutdownNow()
                }
            }
        } finally {
            // Release any claimed feeds that were cancelled before their worker task began.
            synchronized(lock) {
                for (item in claimed) {
                    if (!item.future.isDone) {
                        if (inFlightFeeds[item.target.id] === item.future) inFlightFeeds.remove(item.target.id)
                        item.future.cancel(false)
                    }
                }
            }
        }

        var updated = 0
        var notModified = 0
        var failed = 0
        for (outcome in outcomes + inProgress.map { it.awaitOutcome() }) {
            when (outcome) {
                FeedOutcome.Updated -> updated++
                FeedOutcome.NotModified -> notModified++
                is FeedOutcome.Failed -> failed++
                FeedOutcome.Missing, FeedOutcome.Stale -> Unit
            }
        }
        return RefreshSummary(updated + notModified + failed, updated, notModified, failed, skipped)
    }

    private fun Future<FeedOutcome>.awaitOutcome(): FeedOutcome = try {
        get()
    } catch (e: ExecutionException) {
        throw (e.cause ?: e)
    }

    /** True when the feed changed, false when it didn't, null when it wasn't due (reported to [notDue]). */
    private fun pollFeed(id: String, intervalMinutes: Long, notDue: (checkedAt: Long) -> Unit): Boolean? {
        var existingFuture: CompletableFuture<FeedOutcome>? = null
        var claimed: ClaimedFeed? = null
        var notDueCheckedAt: Long? = null
        synchronized(lock) {
            val active = db.query("SELECT feed_url FROM subscription WHERE id = ? AND unsubscribed_at IS NULL", listOf(id))
                .firstOrNull()?.get("feed_url") as? String ?: throw SubscriptionNotFound()
            existingFuture = inFlightFeeds[id]
            if (existingFuture == null) {
                val state = db.query("SELECT * FROM ${db.owner().feedChecks} WHERE subscription_id = ?", listOf(id)).firstOrNull()
                val checked = (state?.get("checked_at") as? Number)?.toLong()
                val failures = (state?.get("failures") as? Number)?.toInt() ?: 0
                if (!FeedPolling.decide(checked, failures, now(), intervalMinutes).due) {
                    notDueCheckedAt = checkNotNull(checked)
                } else {
                    val future = CompletableFuture<FeedOutcome>()
                    inFlightFeeds[id] = future
                    val snapshot = FeedStateSnapshot(
                        checkedAt = checked,
                        failures = failures,
                        etag = state?.get("etag") as? String,
                        lastModified = state?.get("last_modified") as? String,
                        lastError = state?.get("last_error") as? String,
                    )
                    claimed = ClaimedFeed(DueFeed(id, active, feedGenerations[id] ?: 0L, snapshot), future)
                }
            }
        }
        notDueCheckedAt?.let {
            notDue(it)
            return null
        }

        val outcome = if (existingFuture != null) {
            existingFuture.awaitOutcome()
        } else {
            val item = checkNotNull(claimed)
            executeClaimedTarget(item.target, item.future)
        }

        return when (outcome) {
            FeedOutcome.Updated -> true
            FeedOutcome.NotModified -> false
            FeedOutcome.Missing -> throw SubscriptionNotFound()
            is FeedOutcome.Failed -> throw PublisherRefreshFailed(outcome.cause)
            FeedOutcome.Stale -> {
                val checked = synchronized(lock) {
                    (db.query("SELECT checked_at FROM ${db.owner().feedChecks} WHERE subscription_id = ?", listOf(id))
                        .firstOrNull()?.get("checked_at") as? Number)?.toLong()
                }
                if (checked != null) {
                    notDue(checked)
                    null
                } else {
                    false
                }
            }
        }
    }
    private fun remember(id: String, etag: String?, lastModified: String?) {
        val checks = db.requireWriter().feedChecks
        val current = now()
        db.setMeta("feedRefreshed:$id", current.toString())
        db.execute("""INSERT INTO $checks (subscription_id, etag, last_modified, checked_at, failures) VALUES (?, ?, ?, ?, 0)
        ON CONFLICT(subscription_id) DO UPDATE SET etag = excluded.etag, last_modified = excluded.last_modified, checked_at = excluded.checked_at, failures = 0""", listOf(id, etag, lastModified, current))
        if (checks == Writer.Kotlin.feedChecks) db.execute("UPDATE feed_state SET last_error = NULL WHERE subscription_id = ?", listOf(id))
    }

    private class ExistingEpisode(
        val id: String,
        var guid: String,
        var audioUrl: String,
        var title: String,
        var published: Long,
        var duration: Double?,
        var chaptersUrl: String?,
        var audioUpdatedAt: Long?,
        var chaptersFetchedAt: Long?,
    )

    private fun store(id: String, feed: ParsedFeed) {
        db.execute("UPDATE subscription SET title = ?, title_folded = ?, author = ?, description = ?, artwork_url = ?, website_url = ? WHERE id = ?", listOf(feed.title, Mentions.fold(feed.title), feed.author, feed.description, feed.artworkUrl, feed.link, id))
        val guids = HashSet<String>(feed.episodes.size * 2)
        for (e in feed.episodes) guids.add(e.guid)

        val existingEpisodes = db.withCachedStatement(SQL_SELECT_DEVICE_EPISODES) { stmt ->
            stmt.bindText(1, id)
            buildList {
                while (stmt.step()) {
                    add(
                        ExistingEpisode(
                            id = stmt.getText(0),
                            guid = stmt.getText(1),
                            audioUrl = stmt.getText(2),
                            title = stmt.getText(3),
                            published = stmt.getLong(4),
                            duration = if (stmt.isNull(5)) null else stmt.getDouble(5),
                            chaptersUrl = if (stmt.isNull(6)) null else stmt.getText(6),
                            audioUpdatedAt = if (stmt.isNull(7)) null else stmt.getLong(7),
                            chaptersFetchedAt = if (stmt.isNull(8)) null else stmt.getLong(8),
                        )
                    )
                }
            }
        }

        val byGuid = HashMap<String, ExistingEpisode>(existingEpisodes.size * 2 + feed.episodes.size)
        val byAudio = HashMap<String, MutableList<ExistingEpisode>>(existingEpisodes.size * 2)
        val byTitlePublished = HashMap<Pair<String, Long>, MutableList<ExistingEpisode>>(existingEpisodes.size * 2)
        for (ep in existingEpisodes) {
            byGuid[ep.guid] = ep
            if (ep.guid !in guids) {
                byAudio.getOrPut(ep.audioUrl) { ArrayList(2) }.add(ep)
                byTitlePublished.getOrPut(ep.title to ep.published) { ArrayList(2) }.add(ep)
            }
        }

        val sha256 = MessageDigest.getInstance("SHA-256")
        for (e in feed.episodes) {
            var existing = byGuid[e.guid]
            if (existing == null) {
                var match: ExistingEpisode? = null
                var ambiguous = false
                val audioHits = byAudio[e.audioUrl]
                if (audioHits != null) {
                    for (cand in audioHits) {
                        if (cand.guid in guids) continue
                        if (match == null) match = cand
                        else if (match.id != cand.id) { ambiguous = true; break }
                    }
                }
                if (!ambiguous) {
                    val tpHits = byTitlePublished[e.title to e.published]
                    if (tpHits != null) {
                        for (cand in tpHits) {
                            if (cand.guid in guids) continue
                            if (match == null) match = cand
                            else if (match.id != cand.id) { ambiguous = true; break }
                        }
                    }
                }
                existing = if (ambiguous) null else match
            }

            val episodeId = existing?.id ?: ("ep_" + sha256Hex24(sha256, "$id\n${e.guid}"))
            val replaced = existing?.duration?.let { old -> e.duration?.let { kotlin.math.abs(old - it) > 30 } } == true
            val resetChapters = replaced || existing?.chaptersUrl != e.chaptersUrl
            val nextAudioUpdatedAt = if (replaced) now() else existing?.audioUpdatedAt
            val nextChaptersFetchedAt = if (resetChapters) null else existing?.chaptersFetchedAt
            val titleFolded = Mentions.fold(e.title)
            val descriptionFolded = Mentions.fold(e.description)

            db.withCachedStatement(SQL_UPSERT_DEVICE_EPISODE) { stmt ->
                stmt.bindText(1, episodeId)
                stmt.bindText(2, id)
                stmt.bindText(3, e.guid)
                stmt.bindText(4, e.title)
                stmt.bindText(5, titleFolded)
                stmt.bindText(6, e.description)
                stmt.bindText(7, descriptionFolded)
                stmt.bindLong(8, e.published)
                if (e.duration == null) stmt.bindNull(9) else stmt.bindDouble(9, e.duration)
                stmt.bindText(10, e.audioUrl)
                if (e.artworkUrl == null) stmt.bindNull(11) else stmt.bindText(11, e.artworkUrl)
                if (e.chaptersUrl == null) stmt.bindNull(12) else stmt.bindText(12, e.chaptersUrl)
                if (nextAudioUpdatedAt == null) stmt.bindNull(13) else stmt.bindLong(13, nextAudioUpdatedAt)
                if (nextChaptersFetchedAt == null) stmt.bindNull(14) else stmt.bindLong(14, nextChaptersFetchedAt)
                if (e.link == null) stmt.bindNull(15) else stmt.bindText(15, e.link)
                stmt.step()
            }

            if (existing != null) {
                if (existing.guid != e.guid) byGuid.remove(existing.guid)
                existing.guid = e.guid
                existing.audioUrl = e.audioUrl
                existing.title = e.title
                existing.published = e.published
                existing.duration = e.duration
                existing.chaptersUrl = e.chaptersUrl
                existing.audioUpdatedAt = nextAudioUpdatedAt
                existing.chaptersFetchedAt = nextChaptersFetchedAt
                byGuid[e.guid] = existing
            } else {
                byGuid[e.guid] = ExistingEpisode(
                    episodeId, e.guid, e.audioUrl, e.title, e.published, e.duration,
                    e.chaptersUrl, nextAudioUpdatedAt, nextChaptersFetchedAt
                )
            }
        }
    }
    override fun chapters(episodeId: String, stored: File?): List<Chapter> = synchronized(lock) {
        val row = db.query("SELECT chapters, chapters_url, chapters_fetched_at, audio_url FROM episode WHERE id = ?", listOf(episodeId)).single()
        if (row["chapters_fetched_at"] != null) return@synchronized ProtocolJson.decodeFromString(row["chapters"] as String)
        val url = row["chapters_url"] as? String
        // A phone is often offline at first play, so only a completed lookup is remembered.
        var failed = false
        val fromJson = if (url == null) emptyList() else runCatching {
            val response = http.get(url, mapOf("Accept" to "application/json"))
            require(response.status in 200..299)
            jsonChapters(response.body)
        }.getOrElse { failed = true; emptyList() }
        val chapters = fromJson.ifEmpty {
            // A download answers for the audio; the publisher's copy has the same bytes.
            if (stored != null) return@ifEmpty runCatching { storedChapters(stored) }.getOrElse { failed = true; emptyList() }
            runCatching {
                probeId3Chapters(row["audio_url"] as String, http)
            }.getOrElse { failed = true; emptyList() }
        }
        // Nothing found because a source couldn't be asked is not an answer: the caller retries at
        // the next play or download. Chapters found despite a failure are kept meanwhile.
        if (failed && chapters.isEmpty()) throw IOException("Could not read Chapters")
        db.execute("UPDATE episode SET chapters = ?, chapters_fetched_at = ? WHERE id = ?", listOf(ProtocolJson.encodeToString(chapters), if (failed) null else now(), episodeId))
        db.notifyChanged()
        chapters
    }
    companion object {
        /** How often the device wakes to check feeds: the shortest interval, so every choice is honoured. */
        const val PollMillis = FeedPolling.MinimumMillis
        private const val PollConcurrency = 3
    }
}
