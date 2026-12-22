package app.podlist

import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import app.podlist.domain.*
import app.podlist.domain.State
import kotlin.math.roundToInt

@Composable
internal fun PlaylistTabs(tab: Int, focusOnArrival: Boolean = false, select: (Int) -> Unit) {
    val focus = remember { FocusRequester() }
    val inputMode = LocalInputModeManager.current
    LaunchedEffect(Unit) {
        // On a two-pane window the disappearing Name field otherwise hands Enter to the rail.
        if (focusOnArrival && inputMode.inputMode == InputMode.Keyboard) focus.requestFocus()
    }
    val enlarged = androidx.compose.ui.platform.LocalDensity.current.fontScale >= 1.5f
    PrimaryScrollableTabRow(selectedTabIndex = tab, edgePadding = if (enlarged) 0.dp else 16.dp) {
        listOf(R.string.entries, R.string.history, R.string.timeline_tab).forEachIndexed { index, label ->
            val spokenLabel = stringResource(if (index == 2) R.string.timeline else label)
            val modifier = if (tab == index) Modifier.focusRequester(focus) else Modifier
            Tab(modifier = modifier.keyboardOutline(),
                unselectedContentColor = MaterialTheme.colorScheme.onSurfaceVariant, selected = tab == index,
                onClick = { select(index) }, text = { Text(stringResource(label), Modifier.clearAndSetSemantics { contentDescription = spokenLabel }, softWrap = false) })
        }
    }
}

@Composable
internal fun PlaylistPage(playlist: Playlist, data: ScreenData, session: Session, open: (String) -> Unit) {
    val model = LocalAppModel.current
    val started = LocalPlaybackStarted.current
    var tab by rememberPlaylistTab(playlist.id)
    var revealEpisode by rememberSaveable(playlist.id) { mutableStateOf<String?>(null) }
    var revealToken by rememberSaveable(playlist.id) { mutableLongStateOf(0L) }
    val reveal by model.entryReveal.collectAsStateWithLifecycle()
    LaunchedEffect(reveal?.token) {
        reveal?.takeIf { it.route == "playlist:${playlist.id}" }?.let { target ->
            revealEpisode = target.episode
            revealToken = target.token
            tab = 0
            model.entryReveal.compareAndSet(target, null)
        }
    }
    Column {
        Hint(listOfNotNull(if (playlist.id == data.state.activePlaylistId) stringResource(R.string.active) else null,
            if (playlist.entries.isEmpty()) null else pluralStringResource(R.plurals.entry_count, playlist.entries.size, playlist.entries.size), stringResource(if (playlist.clearOnPlayed) R.string.clear_on_played else R.string.keeps_entries)).joinToString(" · "))
        if (playlist.entries.isNotEmpty() && PlaylistRules.hasNoCurrentEntry(playlist)) Hint(stringResource(R.string.no_cursor))
        if (playlist.id != data.state.activePlaylistId) {
            val label = stringResource(R.string.make_playlist_active, playlist.name)
            ContentTextButton(onClick = { model.switchPlaylist(playlist.id); started() }, modifier = Modifier.padding(horizontal = 16.dp)) {
                Text(stringResource(R.string.make_active), Modifier.clearAndSetSemantics { contentDescription = label })
            }
        }
        PlaylistTabs(tab, focusOnArrival = playlist.entries.isEmpty() && playlist.history.isEmpty()) { tab = it }
        if (tab == 2) TimelineScreen(playlist, data, session, open) { tab = 0 }
        else if (tab == 0) {
            val swipeSettings by model.episodeSwipes.collectAsStateWithLifecycle()
            EntryList(playlist, data, session, { id -> open("episode:$id") },
                reveal = revealEpisode?.let { Reveal("playlist:${playlist.id}", it, revealToken) },
                swipeSettings = swipeSettings, revealConsumed = { revealEpisode = null })
        }
        else {
            val episodesById = data.episodesById
            LazyColumn(state = rememberBrowsingListState("history")) {
                if (playlist.history.isEmpty()) item(key = "empty", contentType = "empty") { EmptyState(R.string.no_history, R.string.show_entries) { tab = 0 } }
                itemsIndexed(playlist.history, key = { index, history -> "${history.episodeId}:${history.finishedAt}:$index" }, contentType = { _, _ -> "history" }) { _, history ->
                    ListItem(
                        colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
                        modifier = Modifier.clickable { open("episode:${history.episodeId}") },
                        content = { Text(episodesById[history.episodeId]?.get("title") as? String ?: stringResource(R.string.metadata_pending), style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) },
                        supportingContent = { Text(stringResource(R.string.finished_at, dateTime(history.finishedAt))) }
                    )
                }
            }
        }
    }
}

@Composable
internal fun EntryMenu(playlist: Playlist, episode: String, modifier: Modifier = Modifier, entryIndex: Int = -1) {
    val model = LocalAppModel.current
    val index = if (entryIndex >= 0) entryIndex else playlist.entries.indexOfFirst { it.episodeId == episode }
    var menu by remember { mutableStateOf(false) }
    val drag = LocalEntryDrag.current
    val moved: (() -> Unit)? = drag?.let { { it.retained = episode } }
    Row {
        Box {
        ActionIcon(R.drawable.ic_entry_actions, stringResource(R.string.entry_actions), modifier = modifier) { menu = true }
        PodListDropdownMenu(expanded = menu, onDismissRequest = { menu = false }) {
            val add = LocalAddEpisode.current
            DropdownMenuItem(text = { Text(stringResource(R.string.add_to_playlist)) }, onClick = { add(episode); menu = false })
            DropdownMenuItem(text = { Text(stringResource(R.string.remove_from_playlist)) }, onClick = { model.removeEntry(playlist.id, episode); menu = false })
            DropdownMenuItem(text = { Text(stringResource(R.string.move_up)) }, enabled = index > 0, onClick = { model.moveEntry(playlist.id, episode, index - 1, onMoved = moved); menu = false })
            DropdownMenuItem(text = { Text(stringResource(R.string.move_down)) }, enabled = index in 0 until playlist.entries.lastIndex, onClick = { model.moveEntry(playlist.id, episode, index + 1, onMoved = moved); menu = false })
        }
        }
    }
}

internal fun downloadActionLabel(phase: DownloadPhase?): Int = when (phase) {
    DownloadPhase.Stored -> R.string.remove_download
    DownloadPhase.Queued, DownloadPhase.Transferring -> R.string.cancel_download
    DownloadPhase.Failed -> R.string.retry_download
    null -> R.string.download
}

internal fun downloadActionIcon(phase: DownloadPhase?): Int = when (phase) {
    DownloadPhase.Stored -> R.drawable.ic_downloaded
    DownloadPhase.Failed -> R.drawable.ic_retry
    DownloadPhase.Queued, DownloadPhase.Transferring -> R.drawable.ic_close
    null -> R.drawable.ic_download
}

internal fun performDownloadAction(downloads: AndroidDownloads, episode: String, phase: DownloadPhase?) {
    when (phase) {
        DownloadPhase.Stored -> downloads.removeWithUndo(episode)
        DownloadPhase.Queued, DownloadPhase.Transferring -> { downloads.cancel(episode); downloads.offerRequestUndo(listOf(episode), true, R.string.download_stopped) }
        else -> { downloads.download(episode); downloads.offerRequestUndo(listOf(episode), false, R.string.m4_downloads_requested) }
    }
}

@Composable
internal fun RowScope.DownloadAction(episode: String, session: Session) {
    val downloads = LocalAppModel.current.downloads(session)
    val statuses = downloads.status.collectAsStateWithLifecycle()
    val phase by remember(statuses, episode) { derivedStateOf { statuses.value[episode]?.phase } }
    LabelledAction(downloadActionIcon(phase), stringResource(downloadActionLabel(phase))) { performDownloadAction(downloads, episode, phase) }
}

@Composable
internal fun DownloadStatus(episode: String, session: Session, modifier: Modifier = Modifier) {
    val downloads = LocalAppModel.current.downloads(session)
    val statuses = downloads.status.collectAsStateWithLifecycle()
    val status by remember(statuses, episode) { derivedStateOf { statuses.value[episode] } }
    val current = status ?: return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val message = stringResource(when (current.phase) {
            DownloadPhase.Stored -> R.string.download_stored
            DownloadPhase.Failed -> if (current.storageFull) R.string.download_storage_full else R.string.download_failed
            DownloadPhase.Queued -> R.string.download_queued
            DownloadPhase.Transferring -> R.string.download_in_progress
        })
        if (current.phase == DownloadPhase.Failed) InlineError(message)
        else Text(message, style = MaterialTheme.typography.bodyMedium)
        if (current.phase == DownloadPhase.Failed) {
            ContentTextButton(onClick = { performDownloadAction(downloads, episode, current.phase) }) { Text(stringResource(R.string.retry_download)) }
        }
        if (current.phase == DownloadPhase.Transferring) {
            val progressModifier = Modifier.fillMaxWidth().progressLabel(R.string.download_in_progress)
            if (current.total > 0) LinearProgressIndicator(progress = { (current.received.toFloat() / current.total).coerceIn(0f, 1f) }, modifier = progressModifier)
            else LinearProgressIndicator(modifier = progressModifier)
        }
    }
}

@Composable
internal fun PlaybackSettingsEditor(settings: PlaybackSettings, field: SettingKey? = null) {
    val model = LocalAppModel.current
    var sheet by rememberSaveable { mutableStateOf<Int?>(null) }
    val save = { next: PlaybackSettings ->
        sheet = null
        if (next != settings) model.edit(Change.SetPlaybackSettings(next))
    }
    Column(Modifier.fillMaxWidth()) {
        if (field == null) Hint(stringResource(R.string.settings_inheritance))
        if (field == null || field == SettingKey.Speed) ValueRow(stringResource(R.string.speed), speedSetting(settings.speed)) { sheet = 0 }
        if (field == null || field == SettingKey.SkipIntro) ValueRow(stringResource(R.string.m4_skip_intro), secondsSetting(settings.skipIntro)) { sheet = 1 }
        if (field == null || field == SettingKey.SkipOutro) ValueRow(stringResource(R.string.m4_skip_outro), secondsSetting(settings.skipOutro)) { sheet = 2 }
        if (field == null || field == SettingKey.VolumeBoost) SwitchRow(stringResource(R.string.volume_boost), settings.volumeBoost) { model.edit(Change.SetPlaybackSettings(settings.copy(volumeBoost = it))) }
    }
    val seconds = listOf(0.0, 15.0, 30.0, 45.0, 60.0, 90.0, 120.0)
    sheet?.let { which -> EditorSheet(stringResource(listOf(R.string.speed, R.string.m4_skip_intro, R.string.m4_skip_outro)[which]), { sheet = null }, immediateChoice = true) {
        when (which) {
            0 -> ChoiceRows(PlaybackSpeeds.map { it to speedSetting(it) }, settings.speed) { save(settings.copy(speed = it)) }
            1 -> ChoiceRows(seconds.map { it to secondsSetting(it) }, settings.skipIntro) { save(settings.copy(skipIntro = it)) }
            else -> ChoiceRows(seconds.map { it to secondsSetting(it) }, settings.skipOutro) { save(settings.copy(skipOutro = it)) }
        }
    } }
}


private val localizedTimeFormatters = java.util.concurrent.ConcurrentHashMap<Pair<java.util.Locale, java.time.ZoneId>, java.time.format.DateTimeFormatter>()
private data class DateTimeCacheKey(val locale: java.util.Locale, val zone: java.time.ZoneId, val currentYear: Int, val epochMinute: Long)
private val dateTimeCache = android.util.LruCache<DateTimeCacheKey, String>(2048)

internal fun dateTime(at: Long): String {
    val zone = java.time.ZoneId.systemDefault()
    return dateTime(at, currentYearFor(zone))
}

internal fun dateTime(at: Long, currentYear: Int): String {
    val locale = java.util.Locale.getDefault()
    val zone = java.time.ZoneId.systemDefault()
    val epochMinute = Math.floorDiv(at, 60_000L)
    val cacheKey = DateTimeCacheKey(locale, zone, currentYear, epochMinute)
    dateTimeCache.get(cacheKey)?.let { return it }
    val formatter = localizedTimeFormatters.computeIfAbsent(locale to zone) { (loc, z) ->
        java.time.format.DateTimeFormatter.ofLocalizedTime(java.time.format.FormatStyle.SHORT).withLocale(loc).withZone(z)
    }
    val time = formatter.format(java.time.Instant.ofEpochMilli(at))
    return "${shortDate(at, currentYear)} · ${time.replace(' ', '\u00a0')}".also { dateTimeCache.put(cacheKey, it) }
}
