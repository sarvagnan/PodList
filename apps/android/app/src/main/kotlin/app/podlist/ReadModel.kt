package app.podlist

import androidx.compose.runtime.Immutable
import app.podlist.data.*
import app.podlist.data.LocalDatabase.PagedRows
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
    /** [episodes] are the first of a list that is still being read. */
    val partial: Boolean,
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
        partial: Boolean = false,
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
        partial = partial,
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
        partial: Boolean = episodes === this.episodes && this.partial,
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
        partial = partial,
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
            totalEpisodeCount == other.totalEpisodeCount &&
            partial == other.partial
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
        result = 31 * result + partial.hashCode()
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
         * Callers supplying their own rows go through the defensive constructor or copy().
         *
         * A Playlist asks the server for Episodes that the first import still has to bring only if
         * there is a [read] to cancel. [early] gets what can be shown before the list is complete. */
        fun read(
            db: LocalDatabase,
            route: String?,
            addFlowOpen: Boolean? = null,
            episodeLimit: Int = DefaultEpisodePageSize,
            read: ListRead? = null,
            early: ((ScreenData) -> Unit)? = null,
        ): ScreenData {
            // Player reads cannot declare an Add flow closed. Finish onboarding writes before
            // the read transaction to avoid upgrading a WAL snapshot to a write transaction.
            val adding = addFlowOpen != false
            if (db.needsGettingStartedMutation(addFlowOpen = adding)) {
                db.gettingStartedVisible(addFlowOpen = adding)
            }
            // Rust lists from its own connection, and can wait for the server.
            val id = route?.substringAfter(':', "")
            fun load(listed: Listed?) = snapshot(db, route, adding, episodeLimit, listed)
            val listed = when (route?.substringBefore(':')) {
                "view" -> db.loadState().views.find { it.id == id }?.let { view ->
                    db.readPage(view, System.currentTimeMillis(), episodeLimit, read ?: ListRead(), early = early?.let { show -> { show(load(Listed.InView(view, it))) } })
                        ?.let { Listed.InView(view, it) }
                }
                "playlist", "playlist-settings" -> if (db.portable == null) null else db.loadState().playlists.find { it.id == id }?.let { playlist ->
                    Listed.InPlaylist(db.pendingEpisodes(playlist.idsFromCursor(), read) { early?.invoke(load(null)) })
                }
                else -> null
            }
            return load(listed)
        }

        private fun snapshot(db: LocalDatabase, route: String?, adding: Boolean, episodeLimit: Int, listed: Listed?): ScreenData {
            val data = db.readTransaction {
                val state = loadState()
                val starterViewsMade = getMeta("starterViewsMade") != null
                val subscriptions = subscriptionRows()
                val (rows, totalCount, partial) = screenEpisodes(state, route, episodeLimit, listed)
                ScreenData(
                    state = state,
                    subscriptions = subscriptions,
                    episodes = withPlaybackDurations(rows),
                    hasState = starterViewsMade || getMeta("userCursor") != null,
                    hasLibrary = hasCompletedLibrarySync() || (browsesDuringImport() && subscriptions.isNotEmpty()),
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
                    partial = partial,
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

/** What Rust read for a screen before its transaction. */
private sealed interface Listed {
    class InView(val view: View, val page: EpisodePage) : Listed
    class InPlaylist(val pending: PendingEpisodes) : Listed
}

private fun Playlist.episodeIds() =
    (entries.map { it.episodeId } + history.map { it.episodeId } + timeline.map { it.episodeId } + edits.orEmpty().map { it.episodeId }).distinct()

/** The Entries that a Playlist opens at come first. */
private fun Playlist.idsFromCursor(): List<String> {
    val from = entries.indexOfFirst { it.episodeId == cursor }.coerceAtLeast(0)
    return (entries.drop(from).map { it.episodeId } + episodeIds()).distinct()
}

// Saved Views always execute the shared compiler, never a cached id list.
private fun LocalDatabase.screenEpisodes(state: State, route: String?, episodeLimit: Int, listed: Listed?): PagedRows {
    fun all(rows: List<Row>) = PagedRows(rows, rows.size)
    val id = route?.substringAfter(':', "")
    return when {
        route?.startsWith("view:") == true -> {
            val view = state.views.find { it.id == id } ?: return all(emptyList())
            // The View may have been edited since it was listed.
            (listed as? Listed.InView)?.takeIf { it.view == view }?.let { pagedRows(it.page) }
                ?: evaluatePaged(view, System.currentTimeMillis(), episodeLimit)
        }
        // PodcastPageScreen loads and filters its own local/remote podcast rows.
        route?.startsWith("subscription:") == true -> all(emptyList())
        (route?.startsWith("playlist:") == true || route?.startsWith("playlist-settings:") == true) -> {
            // The Playlist itself decides the order. A row only describes its Episode.
            val ids = state.playlists.find { it.id == id }?.episodeIds().orEmpty()
            val rows = ids.chunked(500).flatMap { chunk -> episodeSummaryRows(chunk) }
            val pending = (listed as? Listed.InPlaylist)?.pending ?: return all(rows)
            all(rows + pendingRows(ids - rows.mapTo(HashSet()) { it["id"] as String }, pending))
        }
        route == "listening-stats" -> {
            all(query("SELECT e.id FROM episode_state st JOIN episode e ON e.id = st.episode_id WHERE st.played_source IS NOT NULL"))
        }
        route?.startsWith("episode:") == true -> {
            all(episodeRows(listOf(id!!)))
        }
        else -> all(emptyList())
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
