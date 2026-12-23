package app.podlist.data

import kotlinx.serialization.Serializable
import java.util.Locale

@Serializable data class BroughtEpisode(val subscriptionId: String, val episodeId: String)

fun podcastIsSubscribed(subscription: Row?): Boolean = subscription != null && subscription["unsubscribed_at"] == null

/** Local rows include retained Episodes even after Unsubscribe, regardless of Library visibility. */
fun LocalDatabase.podcastEpisodes(subscriptionId: String, limit: Int? = null): List<Row> {
    val limitSql = if (limit != null) " LIMIT ?" else ""
    val params: List<Any?> = if (limit != null) listOf(subscriptionId, limit) else listOf(subscriptionId)
    return query("""
        SELECT e.id, e.subscription_id, e.guid, e.title, e.description, e.published, e.duration,
          e.artwork_url, e.audio_url, e.audio_url <> '' AS has_audio, e.website_url,
          s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
          st.played_at, COALESCE(st.starred, 0) AS starred
        FROM episode e JOIN subscription s ON s.id = e.subscription_id
        LEFT JOIN episode_state st ON st.episode_id = e.id
        WHERE s.id = ? ORDER BY e.published DESC, e.id$limitSql
    """.trimIndent(), params)
}

fun LocalDatabase.podcastEpisodeTotalCount(subscriptionId: String): Int =
    (query("SELECT COUNT(*) AS total FROM episode WHERE subscription_id = ?", listOf(subscriptionId)).single()["total"] as Number).toInt()

fun podcastEpisodeRows(feed: ParsedFeed): List<Row> = feed.episodes.distinctBy { it.guid }.sortedByDescending { it.published }.map { e -> mapOf(
    "id" to "podcast:${e.guid}", "guid" to e.guid, "title" to e.title, "description" to e.description,
    "published" to e.published, "duration" to e.duration, "artwork_url" to e.artworkUrl,
    "audio_url" to e.audioUrl, "website_url" to e.link, "podcast_website_url" to feed.link,
    "podcast" to feed.title, "podcast_artwork_url" to feed.artworkUrl
) }

/** Feed order wins, and retained local-only Episodes follow in their existing order. */
fun mergePodcastEpisodeRows(local: List<Row>, feed: List<Row>?): List<Row> {
    if (feed == null) return local
    val localByGuid = local.associateBy { it["guid"] }
    val feedGuids = feed.mapTo(HashSet()) { it["guid"] }
    // The feed has its own row for an Episode that the first import still has to bring.
    return feed.map { localByGuid[it["guid"]] ?: it } + local.filter { it["guid"] !in feedGuids && !it.isWaitingForImport }
}

fun filterPodcastEpisodes(rows: List<Row>, query: String): List<Row> {
    val text = query.trim().lowercase(Locale.ROOT)
    return if (text.isEmpty()) rows else rows.filter {
        (it["title"] as? String).orEmpty().lowercase(Locale.ROOT).contains(text) ||
            (it["description"] as? String).orEmpty().lowercase(Locale.ROOT).contains(text)
    }
}

data class PodcastEpisodeCount(val shown: Int, val total: Int, val filtered: Boolean)
fun podcastEpisodeCount(rows: List<Row>, query: String) = PodcastEpisodeCount(filterPodcastEpisodes(rows, query).size, rows.size, query.isNotBlank())
