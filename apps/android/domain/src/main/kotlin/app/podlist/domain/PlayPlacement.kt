package app.podlist.domain

/** Where Play puts an Episode. Each Device keeps its own choice; it isn't synced. */
enum class PlayPlacement(val key: String) {
    BeforeCurrent("beforeCurrent"), Top("top");

    companion object {
        val Default = BeforeCurrent
        fun of(key: String?): PlayPlacement = entries.find { it.key == key } ?: Default
    }
}

object PlayRules {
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
