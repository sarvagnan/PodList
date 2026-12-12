package app.podlist

import androidx.compose.runtime.Immutable
import app.podlist.data.*
import app.podlist.domain.*
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.ConcurrentHashMap

@Immutable
internal class ScreenData private constructor(
    val state: State,
    val subscriptions: List<Row>,
    val episodes: List<Row>,
    val hasState: Boolean,
    val hasLibrary: Boolean,
    val gettingStarted: Boolean,
    val listeningStats: ListeningStats?,
    val episodePositions: Map<String, Double>,
    @Suppress("UNUSED_PARAMETER") privateTag: Unit,
) {
    constructor(
        state: State,
        subscriptions: List<Row>,
        episodes: List<Row>,
        hasState: Boolean,
        hasLibrary: Boolean,
        gettingStarted: Boolean = false,
        listeningStats: ListeningStats? = null,
        episodePositions: Map<String, Double> = emptyMap(),
    ) : this(
        state = state,
        subscriptions = subscriptions.map { it.toMap() },
        episodes = episodes.map { it.toMap() },
        hasState = hasState,
        hasLibrary = hasLibrary,
        gettingStarted = gettingStarted,
        listeningStats = listeningStats,
        episodePositions = episodePositions.toMap(),
        privateTag = Unit,
    )

    fun copy(
        state: State = this.state,
        subscriptions: List<Row> = this.subscriptions,
        episodes: List<Row> = this.episodes,
        hasState: Boolean = this.hasState,
        hasLibrary: Boolean = this.hasLibrary,
        gettingStarted: Boolean = this.gettingStarted,
        listeningStats: ListeningStats? = this.listeningStats,
        episodePositions: Map<String, Double> = this.episodePositions,
    ): ScreenData = ScreenData(
        state = state,
        subscriptions = if (subscriptions === this.subscriptions) subscriptions else subscriptions.map { it.toMap() },
        episodes = if (episodes === this.episodes) episodes else episodes.map { it.toMap() },
        hasState = hasState,
        hasLibrary = hasLibrary,
        gettingStarted = gettingStarted,
        listeningStats = listeningStats,
        episodePositions = if (episodePositions === this.episodePositions) episodePositions else episodePositions.toMap(),
        privateTag = Unit,
    )

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is ScreenData) return false
        return state == other.state &&
            subscriptions == other.subscriptions &&
            episodes == other.episodes &&
            hasState == other.hasState &&
            hasLibrary == other.hasLibrary &&
            gettingStarted == other.gettingStarted &&
            listeningStats == other.listeningStats &&
            episodePositions == other.episodePositions
    }

    override fun hashCode(): Int {
        var result = state.hashCode()
        result = 31 * result + subscriptions.hashCode()
        result = 31 * result + episodes.hashCode()
        result = 31 * result + hasState.hashCode()
        result = 31 * result + hasLibrary.hashCode()
        result = 31 * result + gettingStarted.hashCode()
        result = 31 * result + (listeningStats?.hashCode() ?: 0)
        result = 31 * result + episodePositions.hashCode()
        return result
    }

    override fun toString(): String =
        "ScreenData(state=$state, subscriptions=$subscriptions, episodes=$episodes, hasState=$hasState, " +
            "hasLibrary=$hasLibrary, gettingStarted=$gettingStarted, listeningStats=$listeningStats, episodePositions=$episodePositions)"

    // Lazily materialized O(1) lookup tables cached per immutable ScreenData snapshot.
    val playlistsById: Map<String, Playlist> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<String, Playlist>(state.playlists.size * 2).apply {
            for (playlist in state.playlists) put(playlist.id, playlist)
        }
    }
    val viewsById: Map<String, View> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<String, View>(state.views.size * 2).apply {
            for (view in state.views) put(view.id, view)
        }
    }
    val subscriptionsById: Map<String, Row> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<String, Row>(subscriptions.size * 2).apply {
            for (sub in subscriptions) (sub["id"] as? String)?.let { put(it, sub) }
        }
    }
    val subscriptionsByFeedUrl: Map<String, Row> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<String, Row>(subscriptions.size * 2).apply {
            for (sub in subscriptions) (sub["feed_url"] as? String)?.let { put(it, sub) }
        }
    }
    val activeSubscriptions: List<Row> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        subscriptions.filter { it["unsubscribed_at"] == null }
    }
    val episodesById: Map<String, Row> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<String, Row>(episodes.size * 2).apply {
            for (row in episodes) (row["id"] as? String)?.let { put(it, row) }
        }
    }
    val playlistEntriesByEpisodeId: Map<String, List<Pair<Playlist, Entry>>> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        val map = HashMap<String, MutableList<Pair<Playlist, Entry>>>()
        for (playlist in state.playlists) {
            for (entry in playlist.entries) {
                map.getOrPut(entry.episodeId) { ArrayList(2) }.add(playlist to entry)
            }
        }
        map
    }
    private val downloadRulesByKey: Map<Pair<String, String>, DownloadRule> by lazy(LazyThreadSafetyMode.PUBLICATION) {
        HashMap<Pair<String, String>, DownloadRule>(state.downloadRules.size * 2).apply {
            for (rule in state.downloadRules) put(rule.deviceId to rule.subscriptionId, rule)
        }
    }
    private val groupedByDevice = ConcurrentHashMap<String, Map<DownloadMode, List<Row>>>()

    fun downloadRuleFor(subscriptionId: String, deviceId: String): DownloadRule? =
        downloadRulesByKey[deviceId to subscriptionId]

    fun subscriptionsByDownloadMode(deviceId: String): Map<DownloadMode, List<Row>> =
        groupedByDevice.computeIfAbsent(deviceId) { dev ->
            val never = ArrayList<Row>()
            val onEntry = ArrayList<Row>()
            val allNew = ArrayList<Row>()
            for (sub in activeSubscriptions) {
                val subId = sub["id"] as String
                when (downloadRulesByKey[dev to subId]?.mode ?: DownloadMode.Never) {
                    DownloadMode.Never -> never.add(sub)
                    DownloadMode.OnEntry -> onEntry.add(sub)
                    DownloadMode.AllNew -> allNew.add(sub)
                }
            }
            mapOf(
                DownloadMode.Never to never,
                DownloadMode.OnEntry to onEntry,
                DownloadMode.AllNew to allNew,
            )
        }
}

/** One consistent local read. Saved Views always execute the shared compiler, never a cached id list.
 * Background player reads cannot declare an Add flow closed; navigation supplies its actual state. */
internal fun readScreen(db: LocalDatabase, route: String?, addFlowOpen: Boolean? = null): ScreenData {
    val effectiveAddFlowOpen = addFlowOpen != false
    // Run onboarding mutations in an immediate write transaction before opening a deferred read snapshot,
    // so readTransaction never attempts to upgrade from a read snapshot (which triggers SQLITE_BUSY_SNAPSHOT in WAL).
    if (db.needsGettingStartedMutation(addFlowOpen = effectiveAddFlowOpen)) {
        db.gettingStartedVisible(addFlowOpen = effectiveAddFlowOpen)
    }
    val data = db.readTransaction {
        val state = loadState()
        val subscriptionRows = query("""
            SELECT s.*, f.failures AS refresh_failures, f.checked_at AS refresh_checked_at,
              COALESCE(ec.cnt, 0) AS episode_count, rm.value AS refreshed_at_raw
            FROM subscription s
            LEFT JOIN feed_state f ON f.subscription_id = s.id
            LEFT JOIN (SELECT subscription_id, count(*) AS cnt FROM episode GROUP BY subscription_id) ec ON ec.subscription_id = s.id
            LEFT JOIN sync_meta rm ON rm.key = 'feedRefreshed:' || s.id
            ORDER BY s.title COLLATE NOCASE, s.id
        """.trimIndent())
        val overrides = pendingSubscriptionOverrides()
        val overridesBySub = if (overrides.isEmpty()) emptyMap() else overrides.associateBy { it.subscriptionId }
        val subscriptions = subscriptionRows.map { original ->
            val subId = original["id"] as String
            val refreshedAt = (original["refreshed_at_raw"] as? String)?.toLongOrNull()
            val override = overridesBySub[subId]
            val mutable = LinkedHashMap<String, Any?>(original.size + 2)
            mutable.putAll(original)
            mutable.remove("refreshed_at_raw")
            mutable["refreshed_at"] = refreshedAt
            if (override != null) {
                mutable["playback_settings"] = ProtocolJson.encodeToString(PlaybackSettingsOverride.serializer(), override.playbackSettings)
                mutable["played_threshold"] = override.playedThreshold
            }
            mutable
        }
        val id = route?.substringAfter(':', "")
        val episodes = when {
            route?.startsWith("view:") == true -> state.views.find { it.id == id }?.let { evaluate(it, System.currentTimeMillis()) }.orEmpty()
            route?.startsWith("subscription:") == true -> podcastEpisodes(id!!)
            (route?.startsWith("playlist:") == true || route?.startsWith("playlist-settings:") == true) -> {
                val playlist = state.playlists.find { it.id == id }
                val ids = (playlist?.entries.orEmpty().map { it.episodeId } + playlist?.history.orEmpty().map { it.episodeId } + playlist?.timeline.orEmpty().map { it.episodeId } + playlist?.edits.orEmpty().map { it.episodeId }).distinct()
                ids.chunked(500).flatMap { chunk -> episodeSummaryRows(chunk) }
            }
            route == "listening-stats" -> query("SELECT e.id FROM episode_state st JOIN episode e ON e.id = st.episode_id WHERE st.played_source IS NOT NULL")
            route?.startsWith("episode:") == true -> episodeRows(listOf(id!!))
            else -> emptyList()
        }
        // Android opens the Views overview. Its detail Views keep their own empty states.
        val introduction = readGettingStartedVisible(addFlowOpen = effectiveAddFlowOpen) && (route == null || addFlowOpen == true)
        val starterViewsMade = getMeta("starterViewsMade") != null
        ScreenData(state, subscriptions, episodes, starterViewsMade || getMeta("userCursor") != null, starterViewsMade || getMeta("catalogueCursor") != null, introduction)
    }
    val positions = buildMap {
        for (playlist in data.state.playlists) for (entry in playlist.entries) {
            val previous = this[entry.episodeId] ?: entry.position
            put(entry.episodeId, maxOf(previous, entry.position))
        }
    }
    val stats = if (route == "listening-stats") {
        val played = ListeningStats.playedForStoredEpisodes(data.state.episodeStates, data.episodes.mapNotNull { it["id"] as? String }.toSet())
        ListeningStats.calculate(data.state.listeningLog.orEmpty(), played, Instant.now(), ZoneId.systemDefault())
    } else null
    return data.copy(episodePositions = positions, listeningStats = stats)
}

private fun LocalDatabase.episodeSummaryRows(ids: List<String>): List<Row> = query("""
    SELECT e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url, e.audio_url <> '' AS has_audio,
      s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
      st.played_at, COALESCE(st.starred, 0) AS starred
    FROM episode e JOIN subscription s ON s.id = e.subscription_id
    LEFT JOIN episode_state st ON st.episode_id = e.id
    WHERE e.id IN (${ids.joinToString(",") { "?" }})
""".trimIndent(), ids)

private fun LocalDatabase.episodeRows(ids: List<String>): List<Row> = query("""
    SELECT e.*, s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
      st.played_at, COALESCE(st.starred, 0) AS starred
    FROM episode e JOIN subscription s ON s.id = e.subscription_id
    LEFT JOIN episode_state st ON st.episode_id = e.id
    WHERE e.id IN (${ids.joinToString(",") { "?" }})
""".trimIndent(), ids)
