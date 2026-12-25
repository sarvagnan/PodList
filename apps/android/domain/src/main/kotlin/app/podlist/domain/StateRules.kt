package app.podlist.domain

/** Arrival order is authoritative; the seen set persists across incremental replays. */
data class Replayed(val state: State, val applied: Set<String>)

object StateRules {
    fun replay(
        state: State,
        operations: Iterable<Operation>,
        applied: Set<String> = emptySet(),
        onTimelinePoint: ((Operation) -> Unit)? = null,
    ): Replayed {
        val seen = LinkedHashSet<String>(applied)
        var current = state
        var episodeStatesDraft: LinkedHashMap<String, EpisodeState>? = null
        var playlistEpisodes: HashSet<String>? = null
        var playlistEpisodesValid = false

        fun materializeEpisodeStates(): State {
            val draft = episodeStatesDraft ?: return current
            current = current.copy(episodeStates = LinkedHashMap(draft))
            return current
        }

        fun ensureDraft(): LinkedHashMap<String, EpisodeState> {
            return episodeStatesDraft ?: LinkedHashMap(current.episodeStates).also { episodeStatesDraft = it }
        }

        fun updateDraftFact(episodeId: String, played: Played?, starred: Boolean) {
            val draft = ensureDraft()
            if (played == null && !starred) draft.remove(episodeId)
            else draft[episodeId] = EpisodeState(episodeId, played, starred)
        }

        fun ensurePlaylistEpisodes(): HashSet<String> {
            if (playlistEpisodesValid && playlistEpisodes != null) return playlistEpisodes!!
            val set = HashSet<String>()
            for (playlist in current.playlists) {
                for (entry in playlist.entries) set.add(entry.episodeId)
            }
            playlistEpisodes = set
            playlistEpisodesValid = true
            return set
        }

        fun pruneTrash(s: State, at: Long): State {
            val trash = s.trash ?: return s
            val cutoff = at - (s.trashDays ?: 30L) * 86_400_000.0
            if (trash.all { it.deletedAt >= cutoff }) return s
            return s.copy(trash = trash.filter { it.deletedAt >= cutoff })
        }

        for (operation in operations) {
            if (!seen.add(operation.id)) continue
            val change = operation.change
            val at = operation.recordedAt
            when (change) {
                is Change.SetStar -> {
                    val prev = if (episodeStatesDraft != null) episodeStatesDraft!![change.episodeId] else current.episodeStates[change.episodeId]
                    updateDraftFact(change.episodeId, prev?.played, change.starred)
                    current = pruneTrash(current, at)
                }
                is Change.MarkUnplayed -> {
                    val prev = if (episodeStatesDraft != null) episodeStatesDraft!![change.episodeId] else current.episodeStates[change.episodeId]
                    updateDraftFact(change.episodeId, null, prev?.starred ?: false)
                    current = pruneTrash(current, at)
                }
                is Change.MarkPlayed -> {
                    val prev = if (episodeStatesDraft != null) episodeStatesDraft!![change.episodeId] else current.episodeStates[change.episodeId]
                    updateDraftFact(change.episodeId, Played(at, change.source), prev?.starred ?: false)
                    val epSet = ensurePlaylistEpisodes()
                    if (change.episodeId in epSet) {
                        val updatedPlaylists = applyMarkPlayedToPlaylists(current.playlists, change, at)
                        if (updatedPlaylists !== current.playlists) {
                            current = current.copy(playlists = updatedPlaylists)
                            playlistEpisodesValid = false
                        }
                    }
                    current = pruneTrash(current, at)
                }
                is Change.Rewind -> {
                    current = materializeEpisodeStates()
                    episodeStatesDraft = null
                    current = apply(current, change, at)
                    playlistEpisodesValid = false
                }
                else -> {
                    val beforePlaylists = current.playlists
                    current = apply(current, change, at)
                    if (current.playlists !== beforePlaylists) playlistEpisodesValid = false
                    if (onTimelinePoint != null && change is Change.ReportPosition) {
                        val before = beforePlaylists.find { it.id == change.playlistId }?.timeline
                        val after = current.playlists.find { it.id == change.playlistId }?.timeline
                        if (before !== after) onTimelinePoint(operation)
                    }
                }
            }
        }
        val finalDraft = episodeStatesDraft
        val finalState = if (finalDraft != null) current.copy(episodeStates = finalDraft) else current
        return Replayed(finalState, seen)
    }

    fun apply(state: State, change: Change, at: Long): State {
        val next = applyChange(state, change, at)
        val trash = next.trash ?: return next
        val cutoff = at - (next.trashDays ?: 30L) * 86_400_000.0
        if (trash.all { it.deletedAt >= cutoff }) return next
        return next.copy(trash = trash.filter { it.deletedAt >= cutoff })
    }

    private fun withPlaylist(state: State, id: String, transform: (Playlist) -> Playlist): State {
        val before = state.playlists.find { it.id == id } ?: return state
        val after = transform(before)
        return if (after === before) state else state.copy(playlists = state.playlists.map { if (it.id == id) after else it })
    }

    private fun edited(before: Playlist, after: Playlist, kind: String, episodeId: String, at: Long): Playlist =
        if (before === after) before else TimelineRules.recordEdit(after, kind, episodeId, at)

    private fun applyMarkPlayedToPlaylists(playlists: List<Playlist>, change: Change.MarkPlayed, at: Long): List<Playlist> {
        var changed = false
        val mapped = ArrayList<Playlist>(playlists.size)
        for (playlist in playlists) {
            val hasEntry = playlist.entries.any { it.episodeId == change.episodeId }
            if (!hasEntry) {
                mapped.add(playlist)
                continue
            }
            val next = PlayedRules.onPlayed(
                playlist,
                change.episodeId,
                (change.source as? PlayedSource.Playback)?.playlistId == playlist.id,
                at
            )
            val result = if (change.source == PlayedSource.User) TimelineRules.recordEdit(next, "markedPlayed", change.episodeId, at) else next
            if (result !== playlist) changed = true
            mapped.add(result)
        }
        return if (changed) mapped else playlists
    }

    internal fun episodeFacts(state: State, episodeId: String, played: Played?, starred: Boolean): Map<String, EpisodeState> {
        val existing = state.episodeStates[episodeId]
        if (played == null && !starred) {
            if (existing == null) return state.episodeStates
            val copy = LinkedHashMap(state.episodeStates)
            copy.remove(episodeId)
            return copy
        }
        val next = EpisodeState(episodeId, played, starred)
        if (existing == next) return state.episodeStates
        val copy = LinkedHashMap<String, EpisodeState>(state.episodeStates.size + 1)
        copy.putAll(state.episodeStates)
        copy[episodeId] = next
        return copy
    }

    private fun applyChange(state: State, change: Change, at: Long): State = when (change) {
        is Change.AddEntry -> withPlaylist(state, change.playlistId) {
            edited(it, PlaylistRules.addEntry(it, change.episodeId, change.placement, at), "added", change.episodeId, at)
        }
        is Change.MoveEntry -> withPlaylist(state, change.playlistId) {
            edited(it, PlaylistRules.moveEntry(it, change.episodeId, change.after), "moved", change.episodeId, at)
        }
        is Change.RemoveEntry -> withPlaylist(state, change.playlistId) {
            edited(it, PlaylistRules.removeEntry(it, change.episodeId), "removed", change.episodeId, at)
        }
        is Change.SetCursor -> withPlaylist(state, change.playlistId) { PlaylistRules.setCursor(it, change.episodeId) }
        is Change.CreatePlaylist -> if (state.playlists.any { it.id == change.playlistId }) state else state.copy(
            playlists = state.playlists + Playlist(change.playlistId, change.name, false, change.clearOnPlayed,
                emptyList(), null, emptyList(), emptyList())
        )
        is Change.RenamePlaylist -> withPlaylist(state, change.playlistId) { if (it.isDefault) it else it.copy(name = change.name) }
        is Change.SetClearOnPlayed -> withPlaylist(state, change.playlistId) { it.copy(clearOnPlayed = change.clearOnPlayed) }
        is Change.DeletePlaylist -> {
            val playlist = state.playlists.find { it.id == change.playlistId }
            if (playlist == null || playlist.isDefault) state else state.copy(
                playlists = state.playlists.filterNot { it.id == change.playlistId },
                activePlaylistId = if (state.activePlaylistId == change.playlistId) DefaultPlaylistId else state.activePlaylistId,
                trash = (state.trash ?: emptyList()).filterNot { it.playlist.id == change.playlistId } + TrashedPlaylist(playlist, at)
            )
        }
        is Change.RestorePlaylist -> {
            val trashed = state.trash?.find { it.playlist.id == change.playlistId }
            if (trashed == null || trashed.deletedAt < at - (state.trashDays ?: 30L) * 86_400_000.0 ||
                state.playlists.any { it.id == change.playlistId }) state
            else state.copy(playlists = state.playlists + trashed.playlist, trash = state.trash.filterNot { it === trashed })
        }
        is Change.PurgePlaylist -> state.copy(trash = state.trash?.filterNot { it.playlist.id == change.playlistId })
        is Change.SetTrashDays -> state.copy(trashDays = change.days)
        is Change.SetFeedRefreshInterval -> state.copy(feedRefreshMinutes = change.minutes)
        is Change.SetActivePlaylist -> if (state.playlists.none { it.id == change.playlistId }) state else state.copy(activePlaylistId = change.playlistId)
        is Change.SetStar -> state.copy(episodeStates = episodeFacts(state, change.episodeId, state.episodeStates[change.episodeId]?.played, change.starred))
        is Change.MarkPlayed -> state.copy(
            episodeStates = episodeFacts(state, change.episodeId, Played(at, change.source), state.episodeStates[change.episodeId]?.starred ?: false),
            playlists = applyMarkPlayedToPlaylists(state.playlists, change, at)
        )
        is Change.MarkUnplayed -> state.copy(episodeStates = episodeFacts(state, change.episodeId, null, state.episodeStates[change.episodeId]?.starred ?: false))
        is Change.SaveView -> state.copy(views = if (state.views.any { it.id == change.view.id })
            state.views.map { if (it.id == change.view.id) change.view else it } else state.views + change.view)
        is Change.DeleteView -> state.copy(views = state.views.filterNot { it.id == change.viewId })
        is Change.SetDownloadRule -> {
            val previous = state.downloadRules.find { it.subscriptionId == change.rule.subscriptionId && it.deviceId == change.rule.deviceId }
            val since = if (change.rule.mode == DownloadMode.AllNew) {
                if (previous?.mode == DownloadMode.AllNew) previous.since else at
            } else null
            state.copy(downloadRules = state.downloadRules.filterNot {
                it.subscriptionId == change.rule.subscriptionId && it.deviceId == change.rule.deviceId
            } + change.rule.copy(since = since))
        }
        is Change.SetAudioSettings -> state.copy(audioSettings =
            (state.audioSettings ?: AudioSettings.Empty).updated(change.subscriptionId, change.settings))
        is Change.SetPlayChoices -> state.copy(playChoices = PlayChoices.update(state.playChoices, change.choices, change.ifUnset))
        is Change.SetPlaybackSettings -> state.copy(playbackSettings = change.settings)
        is Change.RecordListening -> if (change.amounts.isEmpty()) state else state.copy(listeningLog = Listening.add(state.listeningLog ?: emptyMap(), change.amounts))
        is Change.ReportPosition -> {
            val withListening = if (change.listening.isNullOrEmpty()) state else
                state.copy(listeningLog = Listening.add(state.listeningLog ?: emptyMap(), change.listening))
            withPlaylist(withListening, change.playlistId) { playlist ->
                val entry = playlist.entries.find { it.episodeId == change.episodeId }
                if (entry == null) playlist else {
                    val recorded = TimelineRules.record(playlist, change.episodeId, change.position, change.listenedAt)
                    if (change.listenedAt < entry.positionAt) recorded else recorded.copy(entries = recorded.entries.map {
                        if (it === entry) it.copy(position = change.position, positionAt = change.listenedAt) else it
                    })
                }
            }
        }
        is Change.Rewind -> Rewind.apply(state, change.playlistId, change.to, at)
        // These intentions need the Library. The server or Standalone Device expands them.
        is Change.MarkSubscriptionPlayed, is Change.SetSubscriptionOverrides -> state
    }
}
