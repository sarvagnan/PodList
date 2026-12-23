package app.podlist.domain

sealed interface SleepTimer {
    data class Until(val elapsedRealtimeMillis: Long) : SleepTimer
    data class ChapterEnd(val position: Double) : SleepTimer
    data object EpisodeEnd : SleepTimer
}
data class PlaybackTarget(val playlist: Playlist, val entry: Entry)

/** The queue as it stood when the loaded Entry became Played. Played moves the Cursor while up to
 * a threshold of audio is left, so this records which Cursor was automatic and where the Entry sat. */
data class FinishedEntry(
    val playlistId: String, val episodeId: String,
    val before: List<String>, val next: String?, val edits: Set<PlaylistEdit>
)

/** What to load and where it starts. Reports, Played, ends, Sleep and prefetching are decided by the
 * shared Rust contract. Clocks, audio, files and durable Operations are adapter boundaries. */
object PlaybackPolicy {
    fun target(state: State): PlaybackTarget? {
        val playlist = state.playlists.find { it.id == state.activePlaylistId } ?: return null
        val entry = playlist.entries.find { it.episodeId == playlist.cursor } ?: return null
        return PlaybackTarget(playlist, entry)
    }
    /** Capture before recording Played. A Cursor someone already moved elsewhere is not automatic. */
    fun finishing(state: State, playlistId: String, episodeId: String): FinishedEntry? {
        val playlist = state.playlists.find { it.id == playlistId } ?: return null
        val index = playlist.entries.indexOfFirst { it.episodeId == episodeId }
        if (index < 0 || playlist.cursor != episodeId) return null
        return FinishedEntry(playlistId, episodeId, playlist.entries.take(index).map { it.episodeId },
            playlist.entries.getOrNull(index + 1)?.episodeId, playlist.edits.orEmpty().toSet())
    }

    /** A sync can deliver both the completion and the reorder in one refresh. Use the
     * pre-sync location, but take the automatic successor from the actual history event. */
    fun remoteFinish(state: State, loaded: FinishedEntry?): FinishedEntry? {
        loaded ?: return null
        val played = state.episodeStates[loaded.episodeId]?.played ?: return null
        if (played.source != PlayedSource.Playback(loaded.playlistId)) return null
        val playlist = state.playlists.find { it.id == loaded.playlistId } ?: return null
        val item = playlist.history.firstOrNull() ?: return null
        if (item.episodeId != loaded.episodeId || item.finishedAt != played.at) return null
        return loaded.copy(next = item.followingId())
    }

    /** What the end of the audio still has to record before advancing, or null when the Cursor is right.
     *
     * A Cursor still on the ended Entry would load it again: Played came from a person, was undone
     * before the end, or was never saved. Otherwise only an Entry move since [finished] can make the
     * automatic Cursor stale. The Entry now following the finished one's place plays next. */
    fun atEnd(state: State, playlistId: String, episodeId: String, finished: FinishedEntry?): Change? {
        val playlist = state.playlists.find { it.id == playlistId } ?: return null
        val entries = playlist.entries
        if (playlist.cursor == episodeId) return if (entries.none { it.episodeId == episodeId }) null
            else Change.MarkPlayed(episodeId, PlayedSource.Playback(playlistId))
        if (finished == null || finished.playlistId != playlistId || finished.episodeId != episodeId ||
            playlist.cursor != finished.next) return null
        // Compare by identity, since another Device's clock may be behind this one's.
        val moved = playlist.edits.orEmpty().filter { it.kind == "moved" && it !in finished.edits }.mapTo(HashSet()) { it.episodeId }
        if (moved.isEmpty()) return null
        val index = entries.withIndex().associate { (index, entry) -> entry.episodeId to index }
        val place = index[episodeId] ?: finished.before.asReversed().firstNotNullOfOrNull { id -> index[id].takeIf { id !in moved } } ?: -1
        val next = entries.getOrNull(place + 1)?.episodeId ?: return null
        return if (next == playlist.cursor) null else Change.SetCursor(playlistId, next)
    }

    /** The Entry that plays after the loaded one, by the same rule its end will use. */
    fun upcoming(state: State, playlistId: String, episodeId: String, finished: FinishedEntry?): PlaybackTarget? {
        val change = atEnd(state, playlistId, episodeId, finished)
        return target(if (change == null) state else StateRules.apply(state, change, 0))?.takeIf { it.entry.episodeId != episodeId }
    }

    fun startPosition(position: Double, duration: Double?, skipIntro: Double): Double =
        if (skipIntro > 0 && position < skipIntro && (duration == null || duration > skipIntro)) skipIntro else position

    fun holdLoaded(playing: Boolean, finished: Boolean, ended: Boolean) = playing || (finished && !ended)
    fun sources(stored: String?, host: String?, proxy: String?): List<String> = if (stored != null) listOf(stored) else listOfNotNull(host, proxy).distinct()
    fun settings(global: PlaybackSettings, override: PlaybackSettingsOverride) = PlaybackSettings(
        override.speed ?: global.speed, override.skipIntro ?: global.skipIntro, override.skipOutro ?: global.skipOutro, override.volumeBoost ?: global.volumeBoost
    )
    fun chapterIndex(chapters: List<Chapter>, position: Double) = chapters.indexOfLast { it.start <= position }
    fun artwork(chapters: List<Chapter>, position: Double, episode: String?, podcast: String?): String? =
        chapters.getOrNull(chapterIndex(chapters, position))?.artwork?.url ?: episode ?: podcast
    fun chapterSleep(chapters: List<Chapter>, position: Double): SleepTimer =
        chapters.firstOrNull { it.start > position }?.let { SleepTimer.ChapterEnd(it.start) } ?: SleepTimer.EpisodeEnd
}
