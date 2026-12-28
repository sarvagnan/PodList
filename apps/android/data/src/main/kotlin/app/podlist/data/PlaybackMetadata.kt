package app.podlist.data

import app.podlist.domain.*
import uniffi.podlist_core_ffi.coreNoteTimes
import uniffi.podlist_core_ffi.corePlainShowNotes
import java.net.URLEncoder
import java.security.MessageDigest
import java.util.Base64

data class PlaybackMetadata(
    val episodeId: String, val subscriptionId: String?, val title: String?, val podcast: String?,
    val audioUrl: String?, val duration: Double?, val episodeArtwork: String?, val podcastArtwork: String?,
    val chapters: List<Chapter>, val override: PlaybackSettingsOverride, val playedThreshold: Double?,
    val published: Long? = null,
    val audioUpdatedAt: Long? = null,
)

// Device-local playback hints. A publisher can replace an enclosure without changing
// its Episode ID. Retain only a fingerprint, since enclosure URLs can carry credentials.
private fun enclosureFingerprint(url: String, updatedAt: Long?): String =
    Base64.getEncoder().encodeToString(MessageDigest.getInstance("SHA-256").digest("$updatedAt\n$url".toByteArray()))

fun LocalDatabase.rememberDuration(metadata: PlaybackMetadata, seconds: Double) {
    val url = metadata.audioUrl?.takeIf { it.isNotBlank() } ?: return
    if (!seconds.isFinite() || seconds <= 0) return
    val key = "measuredDuration:${metadata.episodeId}"
    val value = "${enclosureFingerprint(url, metadata.audioUpdatedAt)}:$seconds"
    if (getMeta(key) != value) setMeta(key, value)
}

private fun measuredDuration(saved: String?, url: String?, updatedAt: Long?): Double? {
    if (saved == null || url.isNullOrBlank()) return null
    if (saved.substringBefore(':') != enclosureFingerprint(url, updatedAt)) return null
    return saved.substringAfter(':').toDoubleOrNull()?.takeIf { it.isFinite() && it > 0 }
}

/** Apply device measurements after filtering and sorting. A View keeps its feed
 * semantics and its row order. Read hints in batches, never from composition. */
fun LocalDatabase.withPlaybackDurations(rows: List<Row>): List<Row> {
    if (rows.isEmpty()) return rows
    val ids = rows.mapNotNull { it["id"] as? String }.distinct()
    val durations = mutableMapOf<String, Double>()
    for (batch in ids.chunked(500)) {
        val matches = query("""
            SELECT e.id, e.audio_url, e.audio_updated_at, m.value
            FROM episode e JOIN sync_meta m ON m.key = 'measuredDuration:' || e.id
            WHERE e.id IN (${batch.joinToString(",") { "?" }})
        """.trimIndent(), batch)
        for (match in matches) {
            val seconds = measuredDuration(match["value"] as? String, match["audio_url"] as? String,
                (match["audio_updated_at"] as? Number)?.toLong()) ?: continue
            durations[match["id"] as String] = seconds
        }
    }
    if (durations.isEmpty()) return rows
    return rows.map { row -> durations[row["id"]]?.let { row + ("duration" to it) } ?: row }
}

fun noteChapters(description: String, duration: Double?): List<Chapter> {
    if (':' !in description) return emptyList()
    return coreNoteTimes(corePlainShowNotes(description), duration).mapNotNull { time ->
        time.title?.let { Chapter(time.seconds.toDouble(), it, null, null) }
    }
}

fun LocalDatabase.playbackMetadata(episodeId: String): PlaybackMetadata = readTransaction {
    val row = query("""SELECT e.*, s.title AS podcast, s.artwork_url AS podcast_artwork,
        s.playback_settings, s.played_threshold FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE e.id = ?""", listOf(episodeId)).firstOrNull()
    val pending = pendingSubscriptionOverrides().lastOrNull { it.subscriptionId == row?.get("subscription_id") }
    val url = (row?.get("audio_url") as? String)?.takeIf { it.isNotBlank() }
    val updatedAt = (row?.get("audio_updated_at") as? Number)?.toLong()
    val duration = measuredDuration(getMeta("measuredDuration:$episodeId"), url, updatedAt) ?: (row?.get("duration") as? Number)?.toDouble()
    PlaybackMetadata(episodeId, row?.get("subscription_id") as? String, row?.get("title") as? String, row?.get("podcast") as? String,
        url, duration,
        row?.get("artwork_url") as? String, row?.get("podcast_artwork") as? String,
        (row?.get("chapters") as? String)?.let { ProtocolJson.decodeFromString<List<Chapter>>(it) }.orEmpty()
            .ifEmpty { noteChapters(row?.get("description") as? String ?: "", duration) },
        pending?.playbackSettings ?: (row?.get("playback_settings") as? String)?.let { ProtocolJson.decodeFromString<PlaybackSettingsOverride>(it) } ?: PlaybackSettingsOverride(),
        if (pending != null) pending.playedThreshold else (row?.get("played_threshold") as? Number)?.toDouble(),
        published = (row?.get("published") as? Number)?.toLong(), audioUpdatedAt = updatedAt)
}

fun episodePath(episodeId: String) = "/api/episodes/${URLEncoder.encode(episodeId, "UTF-8").replace("+", "%20")}" 
fun ServerAddress.audio(episodeId: String) = origin + episodePath(episodeId) + "/audio"

fun LocalDatabase.downloadPlan(deviceId: String, now: Long): DownloadPlan = transaction {
    val state = loadState()
    val entries = DownloadPlanner.activeEntries(state)
    val stored = query("SELECT episode_id, manual FROM download").map { StoredDownload(it["episode_id"] as String, (it["manual"] as Number).toInt() == 1) }
    val allNewSubs = state.downloadRules
        .filter { it.deviceId == deviceId && it.mode == DownloadMode.AllNew }
        .map { it.subscriptionId }
        .distinct()
    val neededIds = (entries + stored.map { it.episodeId }).distinct()
    val episodeRows = LinkedHashMap<String, Row>()
    for (chunk in neededIds.chunked(500)) {
        for (row in query("SELECT id, subscription_id, published FROM episode WHERE id IN (${chunk.joinToString(",") { "?" }})", chunk)) {
            episodeRows[row["id"] as String] = row
        }
    }
    for (chunk in allNewSubs.chunked(500)) {
        for (row in query("SELECT id, subscription_id, published FROM episode WHERE subscription_id IN (${chunk.joinToString(",") { "?" }})", chunk)) {
            episodeRows[row["id"] as String] = row
        }
    }
    val episodes = episodeRows.values.map {
        val id = it["id"] as String
        DownloadEpisode(id, it["subscription_id"] as String, (it["published"] as Number).toLong(), id in entries, state.episodeStates[id]?.played != null, state.episodeStates[id]?.starred == true)
    }.toMutableList()
    stored.filter { s -> episodes.none { it.id == s.episodeId } }.forEach {
        episodes += DownloadEpisode(it.episodeId, "", 0, it.episodeId in entries, state.episodeStates[it.episodeId]?.played != null, state.episodeStates[it.episodeId]?.starred == true)
    }
    val legacyRows = query("SELECT key, value FROM sync_meta WHERE key LIKE 'ruleSince:%'")
    val legacy = legacyRows.associate { (it["key"] as String).removePrefix("ruleSince:") to (it["value"] as String).toLong() }
    val plan = DownloadPlanner.plan(deviceId, state.downloadRules, episodes, stored, legacy, now)
    for (row in legacyRows) execute("DELETE FROM sync_meta WHERE key = ?", listOf(row["key"]))
    plan.legacySince.forEach { (subscription, since) -> setMeta("ruleSince:$subscription", since.toString()) }
    plan
}

/** Podcasting 2.0 Chapter JSON: hidden entries are omitted; starts clamp to zero and sort. */
fun jsonChapters(body: String): List<Chapter> {
    val root = ProtocolJson.parseToJsonElement(body) as kotlinx.serialization.json.JsonObject
    val rows = root["chapters"] as kotlinx.serialization.json.JsonArray
    return rows.mapNotNull { value ->
        val row = value as kotlinx.serialization.json.JsonObject
        fun text(key: String) = (row[key] as? kotlinx.serialization.json.JsonPrimitive)?.takeUnless { it is kotlinx.serialization.json.JsonNull }?.content
        if (text("toc") == "false") return@mapNotNull null
        val start = requireNotNull(text("startTime")?.toDoubleOrNull()).also { require(it.isFinite()) }
        Chapter(start.coerceAtLeast(0.0), text("title") ?: "", text("img")?.let(::Artwork), text("url"))
    }.sortedBy { it.start }
}

/** Server overrides are metadata intentions, projected locally until their outbox is acknowledged. */
fun LocalDatabase.pendingSubscriptionOverrides(): List<Change.SetSubscriptionOverrides> =
    query("SELECT operation FROM outbox WHERE operation LIKE ? ORDER BY seq", listOf("%SetSubscriptionOverrides%"))
        .mapNotNull { Operation.decode(it["operation"] as String).change as? Change.SetSubscriptionOverrides }

data class PlaybackQueueSummary(
    val playlistName: String? = null,
    val nextCount: Int = 0,
    val activePlaylistName: String? = null,
    val activeNextCount: Int = 0,
    val entryNumber: Int? = null,
)

/** Read the two playlist headers and their entry counts without decoding playlist history or State. */
fun LocalDatabase.playbackQueueSummary(playlistId: String, episodeId: String): PlaybackQueueSummary {
    val rows = query("""
        WITH active(id) AS (SELECT json_extract(value, '$') FROM setting WHERE key = 'activePlaylistId')
        SELECT p.id, json_extract(p.doc, '$.name') AS name, p.id = (SELECT id FROM active) AS active,
            (SELECT count(*) FROM entry_index WHERE playlist_id = p.id) AS entries,
            (SELECT ordinal FROM entry_index WHERE playlist_id = p.id AND episode_id = ?) AS episode_index,
            (SELECT ordinal FROM entry_index WHERE playlist_id = p.id AND episode_id = json_extract(p.doc, '$.cursor')) AS cursor_index
        FROM playlist p WHERE p.id IN (?, (SELECT id FROM active))
    """.trimIndent(), listOf(episodeId, playlistId))
    fun Row.index(key: String) = (this[key] as? Number)?.toInt()
    val loaded = rows.find { it["id"] == playlistId }
    val active = rows.find { it.index("active") == 1 }
    val next = loaded?.let { row ->
        val entries = row.index("entries") ?: 0
        row.index("episode_index")?.let { entries - it - 1 } ?: row.index("cursor_index")?.let { entries - it } ?: 0
    } ?: 0
    val activeNext = active?.let { row -> row.index("cursor_index")?.let { (row.index("entries") ?: 0) - it - 1 } } ?: 0
    return PlaybackQueueSummary(loaded?.get("name") as? String, next, active?.get("name") as? String, activeNext,
        entryNumber = loaded?.index("episode_index")?.plus(1))
}
