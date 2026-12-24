package app.podlist

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.podlist.data.ListRead
import app.podlist.data.LocalDatabase
import app.podlist.data.Row
import app.podlist.data.latestSubscribed
import app.podlist.data.listAll
import app.podlist.data.pendingEpisodes
import app.podlist.data.pendingRows
import app.podlist.data.withPlaybackDurations
import app.podlist.domain.Entry
import app.podlist.domain.Playlist
import app.podlist.domain.View

private const val PreviewSize = 8

internal fun View.forPreview() = copy(limit = minOf(limit ?: Long.MAX_VALUE, PreviewSize.toLong()))

private fun Playlist.previewEntries(limit: Int = PreviewSize): List<Entry> {
    val index = if (cursor == null) -1 else entries.indexOfFirst { it.episodeId == cursor }
    val start = if (index < limit) 0 else minOf(index, entries.size - limit)
    return entries.subList(start, minOf(start + limit, entries.size))
}

internal fun Playlist.previewRows(limit: Int = PreviewSize, fetch: (List<String>) -> List<Row>): List<Row> {
    val ids = previewEntries(limit).map { it.episodeId }
    if (ids.isEmpty()) return emptyList()
    // SQL IN has no ordering guarantee. Preserve the listener's Entry order.
    val rows = fetch(ids).associateBy { it["id"] }
    return ids.mapNotNull(rows::get)
}

internal data class PreviewRows(val episodes: List<Row>, val showLatest: Boolean = false, val positions: Map<String, Double> = emptyMap())

// A saved View can be empty for days. Label suggestions separately so they
// cannot be mistaken for matching Episodes.
internal fun previewRowsOrLatest(rows: List<Row>, latest: () -> List<Row>): PreviewRows {
    if (rows.isNotEmpty()) return PreviewRows(rows)
    val suggestions = latest()
    return PreviewRows(suggestions, showLatest = suggestions.isNotEmpty())
}

private fun LocalDatabase.latestSubscribedEpisodes(read: ListRead) = latestSubscribed(PreviewSize, System.currentTimeMillis(), read) ?: query("""
    SELECT $episodeSummaryColumns
    $episodeSummaryTables
    WHERE s.unsubscribed_at IS NULL
    ORDER BY e.published DESC, e.id LIMIT ?
""".trimIndent(), listOf(PreviewSize.toLong()))

private const val CompactPreviewSize = 3

@Composable
private fun rememberDirectoryRows(destination: Destination, data: ScreenData, session: Session, limit: Int = PreviewSize): PreviewRows? {
    val view = data.state.views.firstOrNull()
    val playlist = data.playlistsById[data.state.activePlaylistId]
    // The directory is replaced after its revision has loaded. Keying on both
    // would launch an extra query with the preceding revision's Playlist.
    val preview by produceState<PreviewRows?>(null, data, session, destination, limit) {
        value = readList { read ->
            val rows = when (destination) {
                Destination.Views -> session.db.listAll(checkNotNull(view).forPreview(), System.currentTimeMillis(), read)
                Destination.Playlists -> checkNotNull(playlist).previewRows(limit) { ids ->
                    val pending = session.db.pendingEpisodes(ids, read)
                    val here = session.db.episodeSummaryRows(ids)
                    here + session.db.pendingRows(ids - here.mapTo(HashSet()) { it["id"] as String }, pending)
                }
                Destination.Library -> session.db.latestSubscribedEpisodes(read)
            }
            val result = if (destination == Destination.Library || data.activeSubscriptions.isEmpty()) PreviewRows(rows)
            else previewRowsOrLatest(rows) { session.db.latestSubscribedEpisodes(read) }
            val positions = if (destination == Destination.Playlists && !result.showLatest)
                playlist?.previewEntries(limit)?.associate { it.episodeId to it.position }.orEmpty() else emptyMap()
            result.copy(episodes = session.db.withPlaybackDurations(result.episodes.take(limit)), positions = positions)
        }
    }
    return preview
}

@Composable
private fun PreviewEpisode(row: Row, data: ScreenData, session: Session, queue: Playlist?, open: (String) -> Unit,
    positions: Map<String, Double>) {
    val model = LocalAppModel.current
    val playback = model.playback.collectAsStateWithLifecycle()
    val playing by remember(playback, queue?.id) {
        derivedStateOf { playback.value?.takeIf { it.playing && it.playlistId == queue?.id }?.metadata?.episodeId }
    }
    val episode = row["id"] as String
    // A preview does not own the open directory's selection or Entry menu.
    CompositionLocalProvider(LocalEpisodeSelection provides null) {
        if (queue == null) {
            EpisodeRow(row, data, session) { open("episode:$episode") }
        } else {
            val current = episode == queue.cursor
            val pause = playing == episode
            val label = stringResource(if (pause) R.string.cursor_now else R.string.cursor_here)
            EpisodeRow(row, data, session, position = positions[episode], entryPlaylist = queue.id,
                entryLabel = label.takeIf { current }, previewEntry = true,
                pauseEntry = if (pause) ({ model.pauseEntry(queue.id, episode) }) else null,
                modifier = if (current) Modifier.background(MaterialTheme.colorScheme.surfaceTint.copy(alpha = .05f)) else Modifier,
                onClick = { open("episode:$episode") })
        }
    }
}

// This section is part of the directory's own scroll surface. The controls
// above it are always reachable, even when a compact window is resized.
@Composable
internal fun CompactDirectoryPreview(destination: Destination, data: ScreenData, session: Session, open: (String) -> Unit) {
    val view = data.state.views.firstOrNull()
    val playlist = data.playlistsById[data.state.activePlaylistId]
    if (destination == Destination.Views && (view == null || data.gettingStarted)) return
    if (destination == Destination.Playlists && playlist == null) return
    val result = rememberDirectoryRows(destination, data, session, CompactPreviewSize) ?: return
    if (result.episodes.isEmpty()) {
        if (destination == Destination.Views && data.activeSubscriptions.isEmpty()) {
            EmptyState(R.string.no_subscriptions, R.string.add_podcasts) { open("add-podcasts") }
        } else if (destination == Destination.Views) {
            EmptyState(R.string.no_matches, R.string.edit_conditions) { open("view-edit:${checkNotNull(view).id}") }
        }
        return
    }
    val queue = playlist?.takeIf { destination == Destination.Playlists && !result.showLatest }
    val title = when {
        result.showLatest -> stringResource(R.string.preview_latest)
        queue != null -> stringResource(R.string.preview_playlist, queue.name)
        else -> stringResource(R.string.preview_view, checkNotNull(view).name)
    }
    Column {
        Section(title)
        for (row in result.episodes) key(row["id"]) {
            PreviewEpisode(row, data, session, queue, open, result.positions)
        }
    }
}

/** Give the same content the same heading, regardless of which directory suggested it. */
@Composable
internal fun DirectoryPreviewHeader(title: String, destination: Destination, useLatest: Boolean,
                                    route: String?, open: (String) -> Unit) {
    Box(Modifier.fillMaxWidth().heightIn(min = 64.dp).padding(horizontal = 16.dp, vertical = 8.dp),
        contentAlignment = Alignment.CenterStart) {
        Text(if (useLatest) stringResource(R.string.preview_latest) else title,
            Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
    }
    if (route != null && !useLatest) {
        ContentTextButton(onClick = { open(route) }, modifier = Modifier.padding(horizontal = 16.dp)) {
            Text(stringResource(if (destination == Destination.Views) R.string.preview_open_view else R.string.preview_open_playlist))
        }
    }
}

/** The spare pane is a shortcut into real content. It never writes a selection or pushes history on resize. */
@Composable
internal fun DirectoryPreview(destination: Destination, data: ScreenData?, session: Session, open: (String) -> Unit) {
    if (data == null) return
    if (destination == Destination.Library && data.activeSubscriptions.isEmpty()) {
        LazyColumn(Modifier.fillMaxSize().safeDrawingPadding().paneContent(), contentPadding = PaddingValues(16.dp)) {
            item {
                Text(stringResource(R.string.find_podcasts), Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                Text(stringResource(R.string.empty_library_search_help), Modifier.padding(vertical = 12.dp))
                Text(stringResource(R.string.import_existing_subscriptions), color = MaterialTheme.colorScheme.onSurfaceVariant)
                ContentTextButton(onClick = { open(app.podlist.domain.SettingsPage.Playlists.route) }) { Text(stringResource(R.string.settings)) }
            }
        }
        return
    }
    if (destination == Destination.Views && data.gettingStarted) {
        LazyColumn(Modifier.fillMaxSize().safeDrawingPadding().paneContent()) {
            item { GettingStarted(data, session, open) }
        }
        return
    }
    val model = LocalAppModel.current
    val view = data.state.views.firstOrNull()
    val playlist = data.playlistsById[data.state.activePlaylistId]
    val route = when (destination) {
        Destination.Views -> "view:${view?.id ?: return}"
        Destination.Playlists -> "playlist:${playlist?.id ?: return}"
        Destination.Library -> null
    }
    val title = when (destination) {
        Destination.Views -> stringResource(R.string.preview_view, checkNotNull(view).name)
        Destination.Playlists -> stringResource(R.string.preview_playlist, checkNotNull(playlist).name)
        Destination.Library -> stringResource(R.string.preview_latest)
    }
    key(session, destination, route) {
        val preview = rememberDirectoryRows(destination, data, session)
        val queue = playlist?.takeIf { destination == Destination.Playlists && preview?.showLatest == false }
        LazyColumn(Modifier.fillMaxSize().safeDrawingPadding().paneContent(), contentPadding = PaddingValues(bottom = 12.dp)) {
            val result = preview
            val suggestForView = result?.showLatest == true && destination == Destination.Views
            item(key = "preview-header") {
                DirectoryPreviewHeader(title, destination, suggestForView, route, open)
            }
            if (result == null) {
                item { Loading() }
                return@LazyColumn
            }
            if (!suggestForView && (result.episodes.isEmpty() || result.showLatest)) item {
                when {
                    destination == Destination.Playlists -> EmptyState(R.string.no_entries, R.string.find_episodes) {
                        model.requestReveal(Reveal("search"))
                    }
                    data.activeSubscriptions.isEmpty() -> EmptyState(R.string.no_subscriptions, R.string.add_podcasts) {
                        open("add-podcasts")
                    }
                    destination == Destination.Views -> EmptyState(R.string.no_matches, R.string.edit_conditions) {
                        open("view-edit:${checkNotNull(view).id}")
                    }
                    else -> EmptyState(R.string.preview_no_episodes, R.string.add_podcasts) { open("add-podcasts") }
                }
            }
            if (result.showLatest && !suggestForView) item { Section(stringResource(R.string.preview_latest)) }
            items(result.episodes, key = { it["id"] as String }, contentType = { "episode" }) { row ->
                PreviewEpisode(row, data, session, queue, open, result.positions)
            }
        }
    }
}
