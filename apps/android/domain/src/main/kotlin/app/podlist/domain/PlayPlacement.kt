package app.podlist.domain

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/** Where Play puts an Episode. All Devices share the choice ([PlayChoices]). */
@Serializable enum class PlayPlacement(val key: String) {
    @SerialName("beforeCurrent") BeforeCurrent("beforeCurrent"), @SerialName("top") Top("top");

    companion object {
        val Default = BeforeCurrent
        fun of(key: String?): PlayPlacement = entries.find { it.key == key } ?: Default
    }
}

/**
 * What playing an Episode from its row in a Playlist does to the order. All Devices share
 * the choice ([PlayChoices]). Play from here, and next and previous, always keep the order.
 */
@Serializable enum class PlaylistPlay(val key: String) {
    @SerialName("keep") Keep("keep"), @SerialName("beforeCurrent") BeforeCurrent("beforeCurrent"), @SerialName("top") Top("top");

    companion object {
        val Default = Keep
        fun of(key: String?): PlaylistPlay = entries.find { it.key == key } ?: Default
    }
}

object PlayRules {
    /**
     * What playing from a row records, once its Playlist is the Active one: a move if the order
     * changes, then the Cursor. The current Episode never moves, and with no current Episode
     * there is nothing to go before, so the order stays.
     *
     * Record these together. Only a move makes this a step to Undo.
     */
    fun rowChanges(playlist: Playlist, episode: String, play: PlaylistPlay): List<Change> {
        val order = playlist.entries.map { it.episodeId }
        val from = order.indexOf(episode)
        if (from < 0 || playlist.cursor == episode) return emptyList()
        val to = when (play) {
            PlaylistPlay.Keep -> null
            PlaylistPlay.BeforeCurrent -> order.indexOf(playlist.cursor).takeIf { it >= 0 }
            PlaylistPlay.Top -> 0
        }
        return buildList {
            // Already there: right before the current Episode, or first.
            if (to != null && to != from && to != from + 1) add(Change.MoveEntry(playlist.id, episode, order.getOrNull(to - 1)))
            add(Change.SetCursor(playlist.id, episode))
        }
    }

    /**
     * What Play records for an Episode that isn't started from a Playlist row. The Episode
     * becomes the Cursor either way. Playing the current Episode again leaves it where it is.
     *
     * Record these together, as one step to Undo.
     */
    fun changes(playlist: Playlist, episode: String, place: PlayPlacement): List<Change> {
        val add = Change.AddEntry(playlist.id, episode, Placement.Now)
        if (place == PlayPlacement.BeforeCurrent || playlist.cursor == episode) return listOf(add)
        // Moving an Entry that is first already would only add a line to the Listening Timeline.
        val first = PlaylistRules.addEntry(playlist, episode, Placement.Now, 0).entries.firstOrNull()
        return if (first?.episodeId == episode) listOf(add) else listOf(add, Change.MoveEntry(playlist.id, episode, null))
    }
}
