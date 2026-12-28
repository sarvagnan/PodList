package app.podlist.domain

import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import uniffi.podlist_core_ffi.coreIsFinished

object PlayedRules {
    const val DefaultPlayedThreshold = 30.0
    const val HistoryLimit = 500

    fun isFinished(position: Double, duration: Double?, threshold: Double?): Boolean =
        coreIsFinished(position, duration, threshold)

    fun visibleHistory(playlist: Playlist): List<HistoryItem> =
        playlist.history.subList(0, minOf(HistoryLimit, playlist.history.size))

    internal fun retainHistory(history: List<HistoryItem>, newestPoint: Long?): List<HistoryItem> {
        if (history.size <= HistoryLimit) return history
        // A fast Device clock must not invalidate a moment still on the Timeline.
        val cutoff = (newestPoint ?: history.maxOf { it.finishedAt }) - TimelineRules.RetentionMillis
        return history.filterIndexed { index, item -> index < HistoryLimit || item.finishedAt >= cutoff }
    }

    fun onPlayed(playlist: Playlist, episodeId: String, finishedHere: Boolean, at: Long, retainForRewind: Boolean = true): Playlist {
        val index = playlist.entries.indexOfFirst { it.episodeId == episodeId }
        if (index == -1) return playlist
        var next = playlist
        if (finishedHere) {
            val following = playlist.entries.getOrNull(index + 1)?.episodeId
            val history = listOf(HistoryItem(episodeId, at, following?.let(::JsonPrimitive) ?: JsonNull)) + playlist.history
            val extended = retainForRewind || playlist.rewindHistory == true
            next = next.copy(
                rewindHistory = if (extended) true else playlist.rewindHistory,
                history = when {
                    history.size <= HistoryLimit -> history
                    !extended -> history.take(HistoryLimit)
                    else -> retainHistory(history, playlist.timeline.maxOfOrNull { it.at })
                }
            )
            if (!playlist.clearOnPlayed) {
                next = next.copy(
                    entries = next.entries.map { if (it.episodeId == episodeId) it.copy(position = 0.0, positionAt = at) else it },
                    cursor = if (next.cursor == episodeId) following else next.cursor
                )
            }
        }
        return if (playlist.clearOnPlayed) PlaylistRules.removeEntry(next, episodeId) else next
    }
}
