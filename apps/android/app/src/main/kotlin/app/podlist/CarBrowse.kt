package app.podlist

import app.podlist.data.CarEpisode
import app.podlist.data.CarLibrary
import app.podlist.data.CarSource
import java.net.URLDecoder
import java.net.URLEncoder

/** The Android Auto browse tree as plain data: root -> Playlists | Views -> Episodes.
 * Each media id carries its node. Every read is one bounded page from [CarSource]; PlaybackService
 * maps items to Media3 and Artwork to car URIs. Browsing never reads Chapters.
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
    data class Labels(val root: String, val playlists: String, val views: String, val pending: String)

    /** What a car's play request asks for. */
    sealed interface Play {
        data class Start(val node: Node) : Play
        /** An empty voice request, or an id that names nothing playable: carry on with the current Entry. */
        data object Resume : Play
        /** A voice request that matches no Episode: nothing changes. */
        data object NoMatch : Play
    }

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

    /** One page of [parent]'s children, at most [CarLibrary.Cap] in all, or null for an id that names nothing. */
    fun children(parent: Node, source: CarSource, labels: Labels, page: Int = 0, pageSize: Int = CarLibrary.Cap): List<Item>? {
        val (offset, limit) = CarLibrary.window(page, pageSize)
        return when (parent) {
            Node.Root -> listOf(Item(Node.Playlists, labels.playlists), Item(Node.Views, labels.views)).drop(offset).take(limit)
            Node.Playlists -> source.playlists(offset, limit).map { Item(Node.Playlist(it.id), it.name) }
            Node.Views -> source.views(offset, limit).map { Item(Node.SavedView(it.id), it.name) }
            is Node.Playlist -> source.playlistEpisodes(parent.id, offset, limit)?.map { episodeItem(Node.Entry(parent.id, it.id), it, labels) }
            is Node.SavedView -> source.viewEpisodes(parent.id, offset, limit)?.map { episodeItem(Node.Episode(it.id), it, labels) }
            is Node.Entry, is Node.Episode -> null
        }
    }

    /** The item a media id names, or null when it names nothing now. */
    fun item(node: Node, source: CarSource, labels: Labels): Item? = when (node) {
        Node.Root -> Item(Node.Root, labels.root)
        Node.Playlists -> Item(node, labels.playlists)
        Node.Views -> Item(node, labels.views)
        is Node.Playlist -> source.playlistName(node.id)?.let { Item(node, it) }
        is Node.SavedView -> source.viewName(node.id)?.let { Item(node, it) }
        is Node.Entry -> source.entry(node.playlist, node.episode)?.let { episodeItem(node, it, labels) }
        is Node.Episode -> source.episode(node.episode)?.let { episodeItem(node, it, labels) }
    }

    fun searchResults(found: List<CarEpisode>, labels: Labels) = found.map { episodeItem(Node.Episode(it.id), it, labels) }

    /** A browsed id plays its node. A voice request (an empty id with a query) plays the first match,
     * resumes when the query is empty, and changes nothing when no Episode matches. */
    suspend fun play(mediaId: String, voiceQuery: String?, search: suspend (String) -> List<CarEpisode>): Play {
        parse(mediaId)?.takeIf { it is Node.Entry || it is Node.Episode }?.let { return Play.Start(it) }
        if (mediaId.isNotEmpty() || voiceQuery.isNullOrBlank()) return Play.Resume
        return search(voiceQuery).firstOrNull()?.let { Play.Start(Node.Episode(it.id)) } ?: Play.NoMatch
    }

    private fun episodeItem(node: Node, info: CarEpisode, labels: Labels) =
        Item(node, info.title ?: labels.pending, info.podcast, info.artwork)

    private fun encode(value: String) = URLEncoder.encode(value, "UTF-8")
    private fun decode(value: String) = URLDecoder.decode(value, "UTF-8")
}
