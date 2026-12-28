package app.podlist.domain

import uniffi.podlist_core_ffi.coreUndoRewind

/** Readable stretches, finishes and deliberate edits. Equal-time events keep reverse arrival order. */
data class TimelineEvent(val kind: String, val episodeId: String, val at: Long, val end: Long = at, val from: Double = 0.0, val to: Double = from) {
    val moment: Long get() = if (kind == "finished") at - 1 else at
}

data class RewindPreview(val cursor: String?, val position: Double, val unplayed: List<String>, val restored: List<String>)

object TimelinePresentation {
    /** Compare the displayed Positions too: subsecond stretches must not read 12:34–12:34. */
    fun positionLabel(from: String, to: String): String = if (from == to) from else "$from–$to"

    fun events(playlist: Playlist): List<TimelineEvent> {
        val events = mutableListOf<TimelineEvent>()
        var run: TimelineEvent? = null
        for (point in playlist.timeline) {
            val current = run
            if (current != null && current.episodeId == point.episodeId && point.at - current.end <= 600_000) {
                run = current.copy(end = point.at, to = point.position)
            } else {
                current?.let(events::add)
                run = TimelineEvent("listened", point.episodeId, point.at, from = point.position)
            }
        }
        run?.let(events::add)
        events += playlist.history.map { TimelineEvent("finished", it.episodeId, it.finishedAt) }
        events += playlist.edits.orEmpty().distinctBy { Triple(it.kind, it.episodeId, it.at) }.map { TimelineEvent(it.kind, it.episodeId, it.at) }
        return events.withIndex().sortedWith(compareByDescending<IndexedValue<TimelineEvent>> { it.value.at }.thenByDescending { it.index }).map { it.value }
    }

    fun preview(before: State, playlistId: String, to: Long, at: Long): RewindPreview? {
        val was = before.playlists.find { it.id == playlistId } ?: return null
        if (TimelineRules.pointAt(was, to) == null) return null
        val after = Rewind.apply(before, playlistId, to, at)
        val now = after.playlists.first { it.id == playlistId }
        return RewindPreview(now.cursor, now.entries.find { it.episodeId == now.cursor }?.position ?: 0.0,
            before.episodeStates.keys.filter { before.episodeStates[it]?.played != null && after.episodeStates[it]?.played == null },
            now.entries.map { it.episodeId }.filter { id -> was.entries.none { it.episodeId == id } })
    }
}

/** Retain only what the Rewind replaced. Plan the undo against the current queues so a
 * playback mark that clears an Entry elsewhere puts it back where it is now. */
class RewindUndo(before: State, after: State, val change: Change.Rewind) {
    private val was = before.playlists.single { it.id == change.playlistId }
    private val rewound = after.playlists.single { it.id == change.playlistId }
    private val finished = was.history.filter { it.finishedAt > change.to }.map { it.episodeId }.toSet()
    private val marks = finished.associateWith { before.episodeStates[it]?.played }
    private val expected = finished.associateWith { after.episodeStates[it]?.played }

    val name: String get() = was.name

    fun edits(current: State, at: Long): List<Pair<Change, Long>> {
        val now = current.playlists.single { it.id == change.playlistId }
        check(now.history == rewound.history && now.entries.map { it.episodeId } == rewound.entries.map { it.episodeId })
        check(expected.all { (id, mark) -> current.episodeStates[id]?.played == mark })

        // The planner needs the queues and the affected facts, never the entire Library.
        val facts = finished.mapNotNull { current.episodeStates[it] }.associateBy { it.episodeId }
        val original = marks.mapNotNull { (id, mark) ->
            val starred = facts[id]?.starred == true
            if (mark != null || starred) id to EpisodeState(id, mark, starred) else null
        }.toMap()
        val source = State.initial().copy(playlists = current.playlists, episodeStates = facts)
        // A later report on an Entry the Rewind left alone still belongs to that Entry.
        val positions = rewound.entries.associate { it.episodeId to it.position }
        val latest = now.entries.associateBy { it.episodeId }
        val restored = was.copy(entries = was.entries.map { entry ->
            if (positions[entry.episodeId] == entry.position) latest.getValue(entry.episodeId) else entry
        })
        val target = source.copy(playlists = current.playlists.map { if (it.id == was.id) restored else it }, episodeStates = original)
        val plan = coreUndoRewind(target.encode(), source.encode(), was.id, at)
        return checkNotNull(plan).map { ProtocolJson.decodeFromString<Change>(it.changeJson) to (it.at ?: at) }
    }
}
