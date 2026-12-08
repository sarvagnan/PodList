package app.podlist

import app.podlist.data.Row
import app.podlist.domain.State
import app.podlist.domain.View
import app.podlist.domain.ViewFilter
import app.podlist.domain.ViewSort
import java.net.URLDecoder
import java.net.URLEncoder

/** The Android Auto browse tree as plain data: root -> Playlists | Views -> Episodes.
 * Each media id carries its node. PlaybackService maps items to Media3 and Artwork to car URIs.
 * Browsing reads stored titles and Artwork only, never Chapters.
 */
internal object CarBrowse {
    sealed interface Node {
        data object Root : Node
        data object Playlists : Node
        data object Views : Node
        data class Playlist(val id: String) : Node
        data class SavedView(val id: String) : Node
        /** Plays this Entry in its Playlist. */
        data class Entry(val playlist: String, val episode: String) : Node
        /** From a View or a search: Play Now in the active Playlist. */
        data class Episode(val episode: String) : Node
    }
    data class Item(val node: Node, val title: String, val subtitle: String? = null, val artwork: String? = null) {
        val mediaId get() = id(node)
        val playable get() = node is Node.Entry || node is Node.Episode
    }
    data class EpisodeInfo(val id: String, val title: String?, val podcast: String?, val artwork: String?)
    data class Labels(val root: String, val playlists: String, val views: String, val pending: String)
    /** Episode details for the given ids; ids it does not know are left out. */
    fun interface Episodes { fun find(ids: List<String>): Map<String, EpisodeInfo> }

    private const val SearchLimit = 50L

    fun id(node: Node): String = when (node) {
        Node.Root -> "root"
        Node.Playlists -> "playlists"
        Node.Views -> "views"
        is Node.Playlist -> "playlist:${encode(node.id)}"
        is Node.SavedView -> "view:${encode(node.id)}"
        is Node.Entry -> "entry:${encode(node.playlist)}:${encode(node.episode)}"
        is Node.Episode -> "episode:${encode(node.episode)}"
    }

    fun parse(mediaId: String): Node? {
        val parts = runCatching { mediaId.split(':').map(::decode) }.getOrNull() ?: return null
        return when {
            mediaId == "root" -> Node.Root
            mediaId == "playlists" -> Node.Playlists
            mediaId == "views" -> Node.Views
            parts.size == 2 && parts[0] == "playlist" -> Node.Playlist(parts[1])
            parts.size == 2 && parts[0] == "view" -> Node.SavedView(parts[1])
            parts.size == 3 && parts[0] == "entry" -> Node.Entry(parts[1], parts[2])
            parts.size == 2 && parts[0] == "episode" -> Node.Episode(parts[1])
            else -> null
        }
    }

    /** A View's or search's row: Episode Artwork, else its Podcast's. */
    fun episode(row: Row) = EpisodeInfo(row["id"] as String, row["title"] as? String, row["podcast"] as? String,
        row["artwork_url"] as? String ?: row["podcast_artwork_url"] as? String)

    /** One page of [parent]'s children, or null for an id that names nothing. [view] runs a saved View. */
    fun children(parent: Node, state: State, labels: Labels, episodes: Episodes, view: (View) -> List<EpisodeInfo>, page: Int = 0, pageSize: Int = Int.MAX_VALUE): List<Item>? {
        val offset = (page.toLong() * pageSize).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()
        fun <T> List<T>.page() = asSequence().drop(offset).take(pageSize).toList()
        return when (parent) {
            Node.Root -> listOf(Item(Node.Playlists, labels.playlists), Item(Node.Views, labels.views)).page()
            Node.Playlists -> state.playlists.page().map { Item(Node.Playlist(it.id), it.name) }
            Node.Views -> state.views.page().map { Item(Node.SavedView(it.id), it.name) }
            is Node.Playlist -> state.playlists.find { it.id == parent.id }?.let { playlist ->
                val ids = playlist.entries.page().map { it.episodeId }
                val found = episodes.find(ids)
                ids.map { episodeItem(Node.Entry(playlist.id, it), found[it], labels) }
            }
            is Node.SavedView -> state.views.find { it.id == parent.id }?.let { view(it).page().map { info -> episodeItem(Node.Episode(info.id), info, labels) } }
            is Node.Entry, is Node.Episode -> null
        }
    }

    /** The item a media id names, or null when it names nothing in [state]. */
    fun item(node: Node, state: State, labels: Labels, episodes: Episodes): Item? = when (node) {
        Node.Root -> Item(Node.Root, labels.root)
        Node.Playlists -> Item(node, labels.playlists)
        Node.Views -> Item(node, labels.views)
        is Node.Playlist -> state.playlists.find { it.id == node.id }?.let { Item(node, it.name) }
        is Node.SavedView -> state.views.find { it.id == node.id }?.let { Item(node, it.name) }
        is Node.Entry -> state.playlists.find { it.id == node.playlist }?.entries?.find { it.episodeId == node.episode }
            ?.let { episodeItem(node, episodes.find(listOf(node.episode))[node.episode], labels) }
        is Node.Episode -> episodes.find(listOf(node.episode))[node.episode]?.let { episodeItem(node, it, labels) }
    }

    /** Car search runs the shared View compiler over titles, descriptions and Podcast names. */
    fun searchView(query: String): View? = query.trim().takeIf { it.isNotEmpty() }
        ?.let { View("car-search", it, ViewFilter(text = it), ViewSort.PublishedDesc, SearchLimit) }

    fun searchResults(rows: List<Row>, labels: Labels) = rows.map { episode(it) }.map { episodeItem(Node.Episode(it.id), it, labels) }

    private fun episodeItem(node: Node, info: EpisodeInfo?, labels: Labels) =
        Item(node, info?.title ?: labels.pending, info?.podcast, info?.artwork)

    private fun encode(value: String) = URLEncoder.encode(value, "UTF-8")
    private fun decode(value: String) = URLDecoder.decode(value, "UTF-8")
}
