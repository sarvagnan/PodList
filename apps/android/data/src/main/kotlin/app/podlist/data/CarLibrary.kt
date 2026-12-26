package app.podlist.data

import app.podlist.domain.ProtocolJson
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort

data class CarFolder(val id: String, val name: String)
data class CarEpisode(val id: String, val title: String?, val podcast: String?, val artwork: String?)

/** What a car's media browser reads. Lists are short, so every read is a bounded SQL page:
 * never State, never a whole View or Playlist, never Chapters. */
interface CarSource {
    fun playlists(offset: Int, limit: Int): List<CarFolder>
    fun views(offset: Int, limit: Int): List<CarFolder>
    /** Null when the Playlist is gone. */
    fun playlistEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>?
    /** Null when the View is gone. */
    fun viewEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>?
    fun playlistName(id: String): String?
    fun viewName(id: String): String?
    /** The Episode when it is an Entry of that Playlist. */
    fun entry(playlist: String, episode: String): CarEpisode?
    fun episode(id: String): CarEpisode?
    /** The newest [CarLibrary.Cap] Episodes matching [query] by title, description or Podcast. */
    fun search(query: String): List<CarEpisode>
    fun activePlaylist(): String?
}

object CarLibrary {
    /** A car list shows at most this many rows (Android for Cars lists are short). */
    const val Cap = 50

    /** A browse page as SQL offset and limit, both within [Cap]. */
    fun window(page: Int, pageSize: Int): Pair<Int, Int> {
        val offset = (page.toLong() * pageSize).coerceIn(0, Cap.toLong()).toInt()
        return offset to minOf(pageSize, Cap - offset).coerceAtLeast(0)
    }

    /** A View's page: its own query, at most [Cap] rows and the View's limit, with LIMIT and OFFSET in SQL. */
    fun viewPage(
        view: View, now: Long, offset: Int, limit: Int, searchReady: Boolean = true,
        hasRows: ((String) -> Boolean)? = null,
    ): CompiledQuery {
        val total = minOf(view.limit ?: Long.MAX_VALUE, Cap.toLong())
        val rows = (total - offset).coerceIn(0, limit.toLong())
        val compiled = ViewQuery.compile(view.filter, view.sort, rows, now, searchReady, hasRows)
        return CompiledQuery(compiled.sql + " OFFSET ?", compiled.params + offset)
    }

    fun searchView(query: String): View? = query.trim().takeIf { it.isNotEmpty() }
        ?.let { View("car-search", it, ViewFilter(text = it), ViewSort.PublishedDesc, Cap.toLong()) }

    /** Episode Artwork, else its Podcast's. */
    fun episode(row: Row) = CarEpisode(row["id"] as String, row["title"] as? String, row["podcast"] as? String,
        row["artwork_url"] as? String ?: row["podcast_artwork_url"] as? String)
}

class DatabaseCarSource(private val db: LocalDatabase, private val now: () -> Long = System::currentTimeMillis) : CarSource {
    private val episodeColumns = "e.title, e.artwork_url, s.title AS podcast, s.artwork_url AS podcast_artwork_url"

    private fun folders(table: String, offset: Int, limit: Int) =
        db.query("SELECT id, json_extract(doc, '$.name') AS name FROM $table ORDER BY ordinal LIMIT ? OFFSET ?", listOf(limit, offset))
            .map { CarFolder(it["id"] as String, it["name"] as? String ?: "") }
    private fun name(table: String, id: String) =
        db.query("SELECT json_extract(doc, '$.name') AS name FROM $table WHERE id = ?", listOf(id)).firstOrNull()?.let { it["name"] as? String ?: "" }
    private fun view(id: String) = db.query("SELECT doc FROM view WHERE id = ?", listOf(id)).firstOrNull()
        ?.let { ProtocolJson.decodeFromString(View.serializer(), it["doc"] as String) }

    override fun playlists(offset: Int, limit: Int) = folders("playlist", offset, limit)
    override fun views(offset: Int, limit: Int) = folders("view", offset, limit)
    override fun playlistName(id: String) = name("playlist", id)
    override fun viewName(id: String) = name("view", id)

    override fun playlistEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>? =
        db.readEntries(id, offset + limit)?.takeIf { it.totalCount > 0 }?.let { page ->
            val here = db.pagedRows(page).rows.associateBy { it["id"] }
            // Entries whose Episode has not synced yet still show, as pending.
            page.ids.drop(offset).map { entry -> here[entry]?.let(CarLibrary::episode) ?: CarEpisode(entry, null, null, null) }
        } ?: kotlinPlaylistEpisodes(id, offset, limit)

    private fun kotlinPlaylistEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>? = db.transaction {
        if (name("playlist", id) == null) return@transaction null
        // Entries whose Episode has not synced yet still show, as pending.
        query("""SELECT x.episode_id AS id, $episodeColumns FROM entry_index x
            LEFT JOIN episode e ON e.id = x.episode_id LEFT JOIN subscription s ON s.id = e.subscription_id
            WHERE x.playlist_id = ? ORDER BY x.ordinal LIMIT ? OFFSET ?""", listOf(id, limit, offset)).map(CarLibrary::episode)
    }

    override fun viewEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>? {
        val view = view(id) ?: return null
        val end = minOf(offset + limit, CarLibrary.Cap)
        // A car can only play what is here, so this never asks the server.
        val page = db.readPage(view.copy(limit = minOf(view.limit ?: Long.MAX_VALUE, end.toLong())), now(), end, local = true)
        return page?.let { db.pagedRows(it).rows.drop(offset).map(CarLibrary::episode) } ?: kotlinViewEpisodes(id, offset, limit)
    }

    private fun kotlinViewEpisodes(id: String, offset: Int, limit: Int): List<CarEpisode>? = db.transaction {
        val view = view(id) ?: return@transaction null
        val page = CarLibrary.viewPage(view, now(), offset, limit, canSearchIndex(view.filter)) { query(it).isNotEmpty() }
        query(page.sql, page.params).map(CarLibrary::episode)
    }

    override fun entry(playlist: String, episode: String): CarEpisode? =
        db.query("""SELECT x.episode_id AS id, $episodeColumns FROM entry_index x
            LEFT JOIN episode e ON e.id = x.episode_id LEFT JOIN subscription s ON s.id = e.subscription_id
            WHERE x.playlist_id = ? AND x.episode_id = ?""", listOf(playlist, episode)).firstOrNull()?.let(CarLibrary::episode)

    override fun episode(id: String): CarEpisode? =
        db.query("SELECT e.id, $episodeColumns FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE e.id = ?", listOf(id))
            .firstOrNull()?.let(CarLibrary::episode)

    override fun search(query: String): List<CarEpisode> {
        val view = CarLibrary.searchView(query) ?: return emptyList()
        val page = db.readPage(view, now(), CarLibrary.Cap, local = true)
        return (page?.let { db.pagedRows(it).rows } ?: db.evaluate(view, now())).map(CarLibrary::episode)
    }

    override fun activePlaylist(): String? =
        db.query("SELECT json_extract(value, '$') AS id FROM setting WHERE key = 'activePlaylistId'").firstOrNull()?.get("id") as? String
}
