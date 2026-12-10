package app.podlist

import app.podlist.data.*
import app.podlist.domain.*
import java.time.Instant
import java.time.ZoneId

internal data class ScreenData(
    val state: State, val subscriptions: List<Row>, val episodes: List<Row>, val hasState: Boolean,
    val hasLibrary: Boolean, val gettingStarted: Boolean = false, val listeningStats: ListeningStats? = null,
    val episodePositions: Map<String, Double> = emptyMap(),
)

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
    SELECT e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url,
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
