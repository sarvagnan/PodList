package app.podlist.data

import app.podlist.domain.*

/** Parameters carry every user value; folded columns provide Mentions and SQLite provides binary ties. */
data class CompiledQuery(val sql: String, val params: List<Any?>)

object ViewQuery {
    private const val InEntry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)"
    // LIMIT 1 keeps SQLite's membership check ahead of the subscription and state joins.
    private const val HasPosition = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id AND x.position > 0 LIMIT 1)"
    private val ProgressOnly = ViewFilter(played = PlayedFilter.InProgress)
    private val whitespace = Regex("[\\s\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]+")
    private val trimWhitespace = Regex("^${whitespace.pattern}|${whitespace.pattern}$")
    private fun escapeLike(text: String) = text.replace("\\", "\\\\").replace("%", "\\%").replace("_", "\\_")
    private fun ftsLiteral(text: String) = "\"${text.replace("\"", "\"\"")}\""

    fun compile(view: View, now: Long): CompiledQuery = compile(view.filter, view.sort, view.limit, now)

    // The compact FTS index stores membership, not positions. Probe a bounded
    // set of complete Unicode trigrams and keep LIKE as the exact phrase check.
    private fun candidates(word: String, length: Int): String =
        listOf(0, (length - 3) / 2, length - 3).distinct().joinToString(" AND ") { start ->
            ftsLiteral(word.substring(word.offsetByCodePoints(0, start), word.offsetByCodePoints(0, start + 3)))
        }

    private fun buildWhere(
        filter: ViewFilter, now: Long, searchReady: Boolean, orderedProgress: Boolean = false,
    ): Pair<List<String>, List<Any?>> {
        val where = mutableListOf<String>()
        // In Progress already requires a playlist entry, which keeps even unsubscribed episodes visible.
        if (filter.played != PlayedFilter.InProgress) {
            where += "(s.unsubscribed_at IS NULL OR st.starred = 1 OR $InEntry)"
        }
        val params = mutableListOf<Any?>()
        when (val published = filter.published) {
            is PublishedFilter.LastDays -> { where += "e.published >= ?"; params += now - published.days * 86_400_000L }
            is PublishedFilter.Between -> {
                published.from?.let { where += "e.published >= ?"; params += it }
                published.to?.let { where += "e.published <= ?"; params += it }
            }
            null -> Unit
        }
        filter.podcasts?.let {
            val mode = if (it.mode == PodcastMode.Include) "IN" else "NOT IN"
            where += "e.subscription_id $mode (${it.subscriptionIds.joinToString(", ") { "?" }})"
            params.addAll(it.subscriptionIds)
        }
        filter.text?.let { text ->
            // ECMAScript whitespace, including BOM/NBSP. An empty word yields LIKE '%%'.
            val trimmed = text.replace(trimWhitespace, "")
            for (word in trimmed.split(whitespace)) {
                val folded = Mentions.fold(word)
                val length = folded.codePointCount(0, folded.length)
                if (searchReady && length >= 3 && '\u0000' !in folded) {
                    where += """e.rowid IN (
                        SELECT rowid FROM episode_search WHERE episode_search MATCH ?
                        UNION
                        SELECT ep.rowid FROM episode ep
                        JOIN subscription sub ON sub.id = ep.subscription_id
                        WHERE sub.rowid IN (SELECT rowid FROM subscription_search WHERE subscription_search MATCH ?)
                    )"""
                    params += candidates(folded, length)
                    params += ftsLiteral(folded)
                }
                where += "(e.title_folded LIKE ? ESCAPE '\\' OR e.description_folded LIKE ? ESCAPE '\\' OR s.title_folded LIKE ? ESCAPE '\\')"
                val pattern = "%${escapeLike(folded)}%"
                params.addAll(listOf(pattern, pattern, pattern))
            }
        }
        when (filter.played) {
            PlayedFilter.Unplayed -> where += "st.played_at IS NULL"
            PlayedFilter.Played -> where += "st.played_at IS NOT NULL"
            PlayedFilter.InProgress -> {
                where += "st.played_at IS NULL"
                where += if (orderedProgress) HasPosition else "e.id IN (SELECT x.episode_id FROM entry_index x WHERE x.position > 0)"
            }
            null -> Unit
        }
        filter.starred?.let { where += if (it) "st.starred = 1" else "COALESCE(st.starred, 0) = 0" }
        if (filter.notInAnyPlaylist == true) where += "NOT $InEntry"
        filter.minDuration?.let { where += "e.duration >= ?"; params += it }
        filter.maxDuration?.let { where += "e.duration <= ?"; params += it }
        return where to params
    }

    private fun scanHint(filter: ViewFilter, searchReady: Boolean): String =
        if (!searchReady && filter.text != null && filter == ViewFilter(text = filter.text) &&
            filter.text.orEmpty().trim().length >= 3) " NOT INDEXED" else ""

    fun compileCount(filter: ViewFilter, now: Long, searchReady: Boolean = true): CompiledQuery {
        val (where, params) = buildWhere(filter, now, searchReady)
        val scan = scanHint(filter, searchReady)
        val sql = """SELECT COUNT(*) AS total
            FROM episode e$scan JOIN subscription s ON s.id = e.subscription_id
            LEFT JOIN episode_state st ON st.episode_id = e.id
            WHERE ${where.joinToString("\nAND ")}""".trimIndent()
        return CompiledQuery(sql, params)
    }

    // A short page can stop early in episode order when matches are common near the front.
    // Skip the probe during index backfill. Android and Rust name the partial index differently.
    // First check for 512 positive entries using that index. Then look for eight
    // distinct, unplayed matches among the first 256 episodes. Neither probe limits results.
    private fun denseProgress(order: String) = """SELECT 1
        WHERE EXISTS (SELECT 1 FROM sqlite_schema WHERE name IN ('entry_index_in_progress', 'entry_in_progress'))
        AND EXISTS (SELECT 1 FROM entry_index WHERE position > 0 LIMIT 1 OFFSET 511)
        AND EXISTS (
            SELECT 1 FROM (SELECT e.id FROM episode e ORDER BY $order LIMIT 256) e
            LEFT JOIN episode_state st ON st.episode_id = e.id
            WHERE st.played_at IS NULL AND $HasPosition LIMIT 1 OFFSET 7
        )"""

    fun compile(
        filter: ViewFilter, sort: ViewSort, limit: Long?, now: Long, searchReady: Boolean = true,
        hasRows: ((String) -> Boolean)? = null,
    ): CompiledQuery {
        val order = when (sort) {
            ViewSort.PublishedAsc -> "e.published ASC"
            ViewSort.PublishedDesc -> "e.published DESC"
            ViewSort.DurationAsc -> "e.duration ASC NULLS LAST"
            ViewSort.DurationDesc -> "e.duration DESC NULLS LAST"
        }
        val orderedProgress = filter == ProgressOnly && limit != null && limit in 1L..512L &&
            hasRows?.invoke(denseProgress(order)) == true
        val (where, rawParams) = buildWhere(filter, now, searchReady, orderedProgress)
        val params = rawParams.toMutableList()
        // During backfill a rare word can require reading every description.
        // Visit the table in storage order instead of fetching one record at
        // a time through the publication index. Keep filtered Views selective.
        val scan = scanHint(filter, searchReady)
        var sql = """SELECT e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url, e.audio_url <> '' AS has_audio,
            s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url AS feed_url,
            st.played_at, COALESCE(st.starred, 0) AS starred
            FROM episode e$scan JOIN subscription s ON s.id = e.subscription_id
            LEFT JOIN episode_state st ON st.episode_id = e.id
            WHERE ${where.joinToString("\nAND ")}
            ORDER BY $order, e.id""".trimIndent()
        if (limit != null) { sql += "\nLIMIT ?"; params += limit }
        return CompiledQuery(sql, params)
    }
}
