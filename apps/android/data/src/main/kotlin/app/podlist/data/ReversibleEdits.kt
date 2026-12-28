package app.podlist.data

import app.podlist.domain.*

data class NamedViewEdit(val problem: Names.Problem?, val inverse: List<Change>)

/** Naming is checked against current local State, atomically with the accepted edit. */
fun LocalDatabase.reversibleNamedView(view: View, at: Long): NamedViewEdit = transaction {
    val problem = ViewNames.validate(view.name, loadState().views, view.id)
    val inverse = if (problem == null) {
        val inverse = reversibleEdit(listOf(Change.SaveView(view.copy(name = view.name.trim()))), at)
        val drafts = FormDraftStore(this)
        drafts.finishRename("view-rename:${view.id}/name", view.name)
        // Creation and releasing its pending identity commit together, including process death.
        if (drafts.load()["new-view/id"] == view.id) drafts.finishNewView(view.id)
        inverse
    } else emptyList()
    NamedViewEdit(problem, inverse)
}

/** The queued UI must keep its recovery state until this entire transaction commits. */
fun LocalDatabase.reversibleNamedPlaylist(id: String, name: String, at: Long): NamedViewEdit = transaction {
    val problem = PlaylistNames.validate(name, loadState().playlists, id)
    val inverse = if (problem == null) {
        val inverse = reversibleEdit(listOf(Change.RenamePlaylist(id, name.trim())), at)
        FormDraftStore(this).finishRename("playlist:$id/rename", name)
        inverse
    } else emptyList()
    NamedViewEdit(problem, inverse)
}

/** Apply only the selected effect to the latest choices. Two taps can share the same rendered frame. */
fun LocalDatabase.reversibleAudioEdit(
    id: String?, at: Long, update: (AudioChoices) -> AudioChoices
): Pair<Change.SetAudioSettings, List<Change>> = transaction {
    val current = (loadState().audioSettings ?: AudioSettings.Empty).choices(id)
    val change = Change.SetAudioSettings(id, update(current))
    change to if (change.settings == current) emptyList() else reversibleEdit(listOf(change), at)
}

private fun LocalDatabase.subscriptionForEdit(id: String): Subscription {
    val row = query("SELECT * FROM subscription WHERE id = ?", listOf(id)).single()
    val pending = pendingSubscriptionOverrides().lastOrNull { it.subscriptionId == id }
    return Subscription(id, row["feed_url"] as String, row["title"] as String, null, null, null, 0, null,
        if (pending != null) pending.playedThreshold else (row["played_threshold"] as? Number)?.toDouble(),
        pending?.playbackSettings ?: ProtocolJson.decodeFromString(row["playback_settings"] as String))
}

/** Read inside the serialized edit so quick taps cannot persist out of order. */
fun LocalDatabase.reversibleSpeedEdit(id: String?, speed: Double?, at: Long): Pair<Change, List<Change>> = transaction {
    if (id == null) {
        val current = loadState().playbackSettings
        val change = Change.SetPlaybackSettings(current.copy(speed = requireNotNull(speed)))
        change to if (change.settings == current) emptyList() else reversibleEdit(listOf(change), at)
    } else {
        val current = subscriptionForEdit(id)
        val change = Change.SetSubscriptionOverrides(id, current.playbackSettings.copy(speed = speed), current.playedThreshold)
        change to if (change.playbackSettings == current.playbackSettings) emptyList() else reversibleEdit(listOf(change), at)
    }
}

/** Capture each inverse from current State and commit the whole edit atomically. */
fun LocalDatabase.reversibleEdit(changes: List<Change>, at: Long): List<Change> = transaction {
    var inverse = emptyList<Change>()
    for ((index, change) in changes.withIndex()) {
        val before = loadState()
        val subscription = (change as? Change.SetSubscriptionOverrides)?.let { subscriptionForEdit(it.subscriptionId) }
        // A rename immediately preceding deletion belongs to the trashed snapshot. Re-restoring
        // that snapshot must choose a free name again rather than replay an old suffix over a new owner.
        val deletedLater = change is Change.RenamePlaylist && changes.drop(index + 1).any { it is Change.DeletePlaylist && it.playlistId == change.playlistId }
        if (!deletedLater) inverse = EditUndo.inverse(before, change, at + 1, subscription) + inverse
        when (change) {
            is Change.ReportPosition -> record(change.copy(listenedAt = at), at)
            is Change.PlayedChange -> {
                // Another Device may have queued this Episode since the inverse was captured.
                val source = change.source as? PlayedSource.Playback
                if (change.restoreAt != null) for (playlist in before.playlists) {
                    if (!playlist.clearOnPlayed && playlist.id != source?.playlistId) continue
                    if (playlist.entries.none { it.episodeId == change.episodeId }) continue
                    check(playlist.id != source?.playlistId)
                    check(changes.subList(index + 1, changes.size).any {
                        it is Change.AddEntry && it.playlistId == playlist.id && it.episodeId == change.episodeId
                    })
                }
                val mark = when (change) {
                    is Change.MarkPlayed -> change.copy(restoreAt = null)
                    is Change.FinishEntry -> change.copy(restoreAt = null)
                }
                record(mark, change.restoreAt ?: at)
            }
            else -> record(change, at)
        }
    }
    inverse
}

fun LocalDatabase.reversibleRewind(change: Change.Rewind, at: Long): RewindUndo? = transaction {
    val before = loadState()
    val playlist = before.playlists.find { it.id == change.playlistId } ?: return@transaction null
    if (TimelineRules.pointAt(playlist, change.to) == null) return@transaction null
    record(change, at)
    RewindUndo(before, loadState(), change)
}

fun LocalDatabase.undoRewind(undo: RewindUndo, at: Long) = transaction {
    for ((change, time) in undo.edits(loadState(), at)) record(change, time)
}
