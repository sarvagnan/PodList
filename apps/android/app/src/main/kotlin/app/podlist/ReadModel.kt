package app.podlist

import androidx.compose.runtime.Immutable
import app.podlist.data.*
import app.podlist.domain.*
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.ConcurrentHashMap

internal const val DefaultEpisodePageSize = 200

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
    val serverSupportsAudio: Boolean,
    val totalEpisodeCount: Int,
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
        serverSupportsAudio: Boolean = false,
        totalEpisodeCount: Int = episodes.size,
    ) : this(
        state = state,
        subscriptions = subscriptions.map { it.toMap() },
        episodes = episodes.map { it.toMap() },
        hasState = hasState,
        hasLibrary = hasLibrary,
        gettingStarted = gettingStarted,
        listeningStats = listeningStats,
        episodePositions = episodePositions.toMap(),
        serverSupportsAudio = serverSupportsAudio,
        totalEpisodeCount = totalEpisodeCount,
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
        serverSupportsAudio: Boolean = this.serverSupportsAudio,
        totalEpisodeCount: Int = if (episodes === this.episodes) this.totalEpisodeCount else episodes.size,
    ): ScreenData = ScreenData(
        state = state,
        subscriptions = if (subscriptions === this.subscriptions) subscriptions else subscriptions.map { it.toMap() },
        episodes = if (episodes === this.episodes) episodes else episodes.map { it.toMap() },
        hasState = hasState,
        hasLibrary = hasLibrary,
        gettingStarted = gettingStarted,
        listeningStats = listeningStats,
        episodePositions = if (episodePositions === this.episodePositions) episodePositions else episodePositions.toMap(),
        serverSupportsAudio = serverSupportsAudio,
        totalEpisodeCount = totalEpisodeCount,
        privateTag = Unit,
    )

    /** A sync notification can leave thousands of visible Episode rows unchanged. */
    fun reuseIfUnchanged(previous: ScreenData?): ScreenData =
        if (previous != null && previous == this) previous else this

    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is ScreenData) return false
        return state == other.state &&
            subscriptions == other.subscriptions &&
            episodes == other.episodes &&
            hasState == other.hasState &&
            hasLibrary == other.hasLibrary &&
            gettingStarted == other.gettingStarted &&
            serverSupportsAudio == other.serverSupportsAudio &&
            listeningStats == other.listeningStats &&
            episodePositions == other.episodePositions &&
            totalEpisodeCount == other.totalEpisodeCount
    }

    override fun hashCode(): Int {
        var result = state.hashCode()
        result = 31 * result + subscriptions.hashCode()
        result = 31 * result + episodes.hashCode()
        result = 31 * result + hasState.hashCode()
        result = 31 * result + hasLibrary.hashCode()
        result = 31 * result + gettingStarted.hashCode()
        result = 31 * result + serverSupportsAudio.hashCode()
        result = 31 * result + (listeningStats?.hashCode() ?: 0)
        result = 31 * result + episodePositions.hashCode()
        result = 31 * result + totalEpisodeCount
        return result
    }

    override fun toString(): String =
        "ScreenData(state=$state, subscriptions=$subscriptions, episodes=$episodes, hasState=$hasState, " +
            "hasLibrary=$hasLibrary, gettingStarted=$gettingStarted, listeningStats=$listeningStats, episodePositions=$episodePositions, serverSupportsAudio=$serverSupportsAudio)"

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

    companion object {
        /** Only this path owns every row. LocalDatabase.query creates fresh maps per call,
         * and the subscription overrides are applied before any row leaves the transaction.
         * Callers supplying their own rows go through the defensive constructor or copy(). */
        fun read(
            db: LocalDatabase,
            route: String?,
            addFlowOpen: Boolean? = null,
            episodeLimit: Int = DefaultEpisodePageSize,
        ): ScreenData {
            // Player reads cannot declare an Add flow closed. Finish onboarding writes before
            // the read transaction to avoid upgrading a WAL snapshot to a write transaction.
            val adding = addFlowOpen != false
            if (db.needsGettingStartedMutation(addFlowOpen = adding)) {
                db.gettingStartedVisible(addFlowOpen = adding)
            }
            val data = db.readTransaction {
                val state = loadState()
                val starterViewsMade = getMeta("starterViewsMade") != null
                val (rows, totalCount) = screenEpisodes(state, route, episodeLimit)
                ScreenData(
                    state = state,
                    subscriptions = subscriptionRows(),
                    episodes = withPlaybackDurations(rows),
                    hasState = starterViewsMade || getMeta("userCursor") != null,
                    hasLibrary = hasCompletedLibrarySync(),
                    gettingStarted = readGettingStartedVisible(addFlowOpen = adding),
                    listeningStats = null,
                    episodePositions = emptyMap(),
                    // Resolve before publishing Settings so the server notice never inserts above a live row.
                    serverSupportsAudio = when (route?.substringBefore(':')) {
                        "settings", "appearance", "subscription-settings" ->
                            (getMeta("serverProtocolVersion")?.toIntOrNull() ?: 0) >= SyncProtocol.minimumVersions.getValue("SetAudioSettings")
                        else -> false
                    },
                    totalEpisodeCount = totalCount,
                    privateTag = Unit,
                )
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
    }
}

// Saved Views always execute the shared compiler, never a cached id list.
private fun LocalDatabase.screenEpisodes(state: State, route: String?, episodeLimit: Int): Pair<List<Row>, Int> {
    val id = route?.substringAfter(':', "")
    return when {
        route?.startsWith("view:") == true -> {
            val view = state.views.find { it.id == id } ?: return emptyList<Row>() to 0
            val paged = evaluatePaged(view, System.currentTimeMillis(), episodeLimit)
            paged.rows to paged.totalCount
        }
        // PodcastPageScreen loads and filters its own local/remote podcast rows.
        route?.startsWith("subscription:") == true -> emptyList<Row>() to 0
        (route?.startsWith("playlist:") == true || route?.startsWith("playlist-settings:") == true) -> {
            val playlist = state.playlists.find { it.id == id }
            val ids = (playlist?.entries.orEmpty().map { it.episodeId } + playlist?.history.orEmpty().map { it.episodeId } + playlist?.timeline.orEmpty().map { it.episodeId } + playlist?.edits.orEmpty().map { it.episodeId }).distinct()
            val rows = ids.chunked(500).flatMap { chunk -> episodeSummaryRows(chunk) }
            rows to rows.size
        }
        route == "listening-stats" -> {
            val rows = query("SELECT e.id FROM episode_state st JOIN episode e ON e.id = st.episode_id WHERE st.played_source IS NOT NULL")
            rows to rows.size
        }
        route?.startsWith("episode:") == true -> {
            val rows = episodeRows(listOf(id!!))
            rows to rows.size
        }
        else -> emptyList<Row>() to 0
    }
}

internal const val episodeSummaryColumns = """e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url, e.audio_url <> '' AS has_audio,
      s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
      st.played_at, COALESCE(st.starred, 0) AS starred"""
internal const val episodeSummaryTables = """FROM episode e JOIN subscription s ON s.id = e.subscription_id
    LEFT JOIN episode_state st ON st.episode_id = e.id"""

internal fun LocalDatabase.episodeSummaryRows(ids: List<String>): List<Row> = query("""
    SELECT $episodeSummaryColumns
    $episodeSummaryTables
    WHERE e.id IN (${ids.joinToString(",") { "?" }})
""".trimIndent(), ids)

private fun LocalDatabase.episodeRows(ids: List<String>): List<Row> = query("""
    SELECT e.*, s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
      st.played_at, COALESCE(st.starred, 0) AS starred
    FROM episode e JOIN subscription s ON s.id = e.subscription_id
    LEFT JOIN episode_state st ON st.episode_id = e.id
    WHERE e.id IN (${ids.joinToString(",") { "?" }})
""".trimIndent(), ids)
