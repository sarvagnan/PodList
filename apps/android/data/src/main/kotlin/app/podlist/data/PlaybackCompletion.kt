package app.podlist.data

import app.podlist.domain.*

/** Record a playback batch. When it marks the loaded Entry Played, return the queue it left behind. */
fun LocalDatabase.recordPlayback(changes: List<Change>, at: Long, triggerSync: Boolean = true): FinishedEntry? = synchronized(this) {
    val played = changes.firstNotNullOfOrNull { it as? Change.MarkPlayed }
    val playlist = (played?.source as? PlayedSource.Playback)?.playlistId
    val finished = if (playlist == null) null else PlaybackPolicy.finishing(loadState(), playlist, played.episodeId)
    // Fan out only a local playback completion. Never expand a replayed operation
    // or copy listening time, positions or stars between the two feed identities.
    val batch = if (played != null && playlist != null) changes + matchingCopies(played) else changes
    recordAll(batch, at, triggerSync = triggerSync)
    finished
}

private fun LocalDatabase.matchingCopies(played: Change.MarkPlayed): List<Change.MarkPlayed> {
    // Probe the unique (subscription_id, guid) index once per feed, rather
    // than scanning the catalogue. A queued copy can be an intentional replay.
    val rows = query("""
        SELECT copy.id FROM episode original
        CROSS JOIN subscription s
        CROSS JOIN episode copy ON copy.subscription_id = s.id AND copy.guid = original.guid
        WHERE original.id = ? AND s.id <> original.subscription_id
          AND trim(original.guid) <> '' AND trim(original.audio_url) <> ''
          AND copy.audio_url = original.audio_url
          AND NOT EXISTS (SELECT 1 FROM entry_index WHERE episode_id = copy.id)
          AND NOT EXISTS (SELECT 1 FROM episode_state WHERE episode_id = copy.id AND played_at IS NOT NULL)
    """.trimIndent(), listOf(played.episodeId))
    return rows.map { played.copy(episodeId = it["id"] as String) }
}

/** Settle the Cursor at the end of the audio. The check and its Operation see the same State. */
fun LocalDatabase.completeEntry(playlistId: String, episodeId: String, finished: FinishedEntry?, at: Long): Change? = synchronized(this) {
    PlaybackPolicy.atEnd(loadState(), playlistId, episodeId, finished)?.also { recordPlayback(listOf(it), at) }
}
