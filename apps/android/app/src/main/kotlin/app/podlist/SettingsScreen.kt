package app.podlist

import android.content.ClipData
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.border
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import app.podlist.data.EpisodeSwipeAction
import app.podlist.data.EpisodeSwipeDirection
import app.podlist.domain.*

internal const val SettingsListTag = "settings-list"
internal const val SettingsPageTag = "settings-page"

// Providers sometimes label OPML as plain text or binary. Only a single content URI
// can be read with the temporary grant supplied by the drag event.
internal fun ClipData?.opmlDropUri(): Uri? {
    if (this == null || itemCount != 1) return null
    return getItemAt(0).uri?.takeIf { it.scheme == "content" && !it.authority.isNullOrBlank() }
}

private val opmlTypes = setOf("text/xml", "text/plain", "text/x-opml", "text/opml",
    "application/xml", "application/opml+xml", "application/x-opml", "application/octet-stream")

internal val SettingsPage.title: Int get() = when (this) {
    SettingsPage.Root -> R.string.settings
    SettingsPage.Playback -> R.string.settings_playback
    SettingsPage.Playlists -> R.string.settings_playlists
    SettingsPage.Appearance -> R.string.appearance
    SettingsPage.Server -> R.string.server
    SettingsPage.Automation -> R.string.settings_automation
    SettingsPage.Help -> R.string.m4_help
    SettingsPage.ListeningStats -> R.string.m4_listening_stats
}

/** The groups. [shown] is the one open beside this list on a wide window. */
@Composable
internal fun SettingsScreen(session: Session, shown: SettingsPage?, open: (SettingsPage) -> Unit) {
    val listState = rememberBrowsingListState()
    SettingsFeedbackColumn {
        LazyColumn(Modifier.fillMaxSize().testTag(SettingsListTag), state = listState, contentPadding = PaddingValues(bottom = 24.dp)) {
            items(SettingsPage.groups, key = { it.route }) { page ->
                NameRow(stringResource(page.title), when (page) {
                    SettingsPage.Playback -> stringResource(R.string.settings_playback_hint)
                    SettingsPage.Playlists -> stringResource(R.string.settings_playlists_hint)
                    SettingsPage.Appearance -> stringResource(R.string.settings_appearance_hint)
                    SettingsPage.Server -> session.source.server?.origin ?: stringResource(R.string.server_none)
                    SettingsPage.Automation -> stringResource(R.string.settings_automation_hint)
                    else -> stringResource(R.string.settings_help_hint)
                }, selected = page == shown || page == shown?.parent) { open(page) }
            }
        }
    }
}

@Composable
private fun SettingsPageList(rows: SettingsRows, state: LazyListState = rememberBrowsingListState()) {
    val reveal by LocalAppModel.current.settingReveal.collectAsStateWithLifecycle()
    rows.RevealSetting(state, "settings", reveal)
    SettingsFeedbackColumn {
        LazyColumn(Modifier.fillMaxSize().testTag(SettingsPageTag), state = state, contentPadding = PaddingValues(bottom = 24.dp)) { rows.render(this) }
    }
}

@Composable
internal fun PlaybackSettingsPage(data: ScreenData, session: Session) {
    val model = LocalAppModel.current
    var choosePlacement by rememberSaveable { mutableStateOf(false) }
    val playPlacement by model.playPlacement.collectAsStateWithLifecycle()
    var choosePlaylistPlay by rememberSaveable { mutableStateOf(false) }
    val playlistPlay by model.playlistPlay.collectAsStateWithLifecycle()
    val stayHere by model.playChoicesStayHere.collectAsStateWithLifecycle()
    @Composable fun help(id: Int) = stringResource(id) + if (stayHere) " " + stringResource(R.string.play_choices_stay_here) else ""
    SettingsPageList(SettingsRows().apply {
        item(key = SettingKey.PlayPlacement) {
            ValueRow(stringResource(R.string.play_placement), stringResource(playPlacementLabel(playPlacement)), help = help(R.string.play_placement_help)) { choosePlacement = true }
        }
        item(key = SettingKey.PlaylistPlay) {
            ValueRow(stringResource(R.string.playlist_play), stringResource(playlistPlayLabel(playlistPlay)), help = help(R.string.playlist_play_help)) { choosePlaylistPlay = true }
        }
        listOf(SettingKey.Speed, SettingKey.SkipIntro, SettingKey.SkipOutro).forEach { key ->
            item(key = key) { PlaybackSettingsEditor(data.state.playbackSettings, key) }
        }
        item(key = SettingKey.ResumeContext) {
            val recovery by model.resumeContext.collectAsStateWithLifecycle()
            SwitchRow(stringResource(R.string.context_resume), recovery, help(R.string.context_resume_help), model::setResumeContext)
        }
        item { Section(stringResource(R.string.settings_sound)) }
        item(key = SettingKey.VolumeBoost) { PlaybackSettingsEditor(data.state.playbackSettings, SettingKey.VolumeBoost) }
        audioSettings(data, session)
        item { Hint(stringResource(R.string.settings_inheritance)) }
    })
    if (choosePlacement) EditorSheet(stringResource(R.string.play_placement), { choosePlacement = false }, immediateChoice = true) {
        ChoiceRows(PlayPlacement.entries.map { it to stringResource(playPlacementLabel(it)) }, playPlacement) {
            choosePlacement = false
            model.setPlayPlacement(it)
        }
    }
    if (choosePlaylistPlay) EditorSheet(stringResource(R.string.playlist_play), { choosePlaylistPlay = false }, immediateChoice = true) {
        ChoiceRows(PlaylistPlay.entries.map { it to stringResource(playlistPlayLabel(it)) }, playlistPlay) {
            choosePlaylistPlay = false
            model.setPlaylistPlay(it)
        }
    }
}

@Composable
internal fun PlaylistSettingsPage(data: ScreenData, session: Session) {
    val model = LocalAppModel.current
    var retention by rememberSaveable { mutableStateOf(false) }
    var feedCheck by rememberSaveable { mutableStateOf(false) }
    val actions = remember(session) { model.opml(session) }
    val opml by actions.state.collectAsStateWithLifecycle()
    val busy = opml.busy
    val error = opml.error
    val summary = opml.summary
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) actions.read(uri) }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/x-opml")) { uri -> if (uri != null) actions.export(uri) }
    val listState = rememberBrowsingListState()
    val rows = SettingsRows().apply {
        item(key = SettingKey.TrashRetention) { ValueRow(stringResource(R.string.m4_keep_deleted), (data.state.trashDays ?: 30).let { pluralStringResource(R.plurals.m4_days, it.toInt(), it) }) { retention = true } }
        item(key = SettingKey.FeedRefresh) { ValueRow(stringResource(R.string.check_feeds), stringResource(feedCheckLabel(FeedPolling.minutesOf(data.state))), help = stringResource(R.string.check_feeds_help)) { feedCheck = true } }
        item { Section(stringResource(R.string.settings_opml)) }
        item(key = "import") { ValueRow(stringResource(R.string.m4_import_opml), stringResource(R.string.m4_import_help), enabled = !busy) { picker.launch((opmlTypes + "text/*").toTypedArray()) } }
        item { ValueRow(stringResource(R.string.m4_export_opml), stringResource(R.string.m4_export_help), enabled = !busy) { export.launch("podlist-subscriptions.opml") } }
        item { Hint(stringResource(R.string.opml_lifecycle)) }
        opml.selection?.let { selection -> item {
            Column(Modifier.padding(16.dp)) {
                Text(pluralStringResource(R.plurals.opml_preview, selection.urls.size, selection.name, selection.urls.size, selection.existing))
                ContentTextButton(onClick = actions::confirm, enabled = !busy && selection.urls.isNotEmpty()) { Text(stringResource(R.string.opml_confirm)) }
                ContentTextButton(onClick = actions::cancelSelection, enabled = !busy) { Text(stringResource(R.string.cancel)) }
            }
        } }
        if (busy) item {
            Column(Modifier.padding(16.dp)) {
                Text(opml.name)
                val progress = opml.progress
                if (progress == null) LinearProgressIndicator(Modifier.fillMaxWidth().progressLabel(R.string.opml_progress))
                else {
                    LinearProgressIndicator(progress = { if (progress.total == 0) 1f else progress.processed.toFloat() / progress.total }, modifier = Modifier.fillMaxWidth().progressLabel(R.string.m4_import_opml))
                    Text(pluralStringResource(R.plurals.import_progress, progress.total, progress.processed, progress.total))
                    ContentTextButton(onClick = actions::stop, enabled = !opml.stopping) { Text(stringResource(if (opml.stopping) R.string.import_stopping else R.string.import_stop)) }
                }
            }
        }
        if (!busy && opml.progress?.remaining?.isNotEmpty() == true) item {
            Column(Modifier.padding(horizontal = 16.dp)) { Text(stringResource(R.string.import_stopped)); ContentTextButton(onClick = actions::resume) { Text(stringResource(R.string.import_resume)) } }
        }
        if (error != null) item { Column(Modifier.padding(16.dp)) { InlineError(appMessageText(error), modifier = Modifier); ContentTextButton(onClick = actions::retry, enabled = !busy) { Text(stringResource(R.string.retry_action)) } } }
        items("result", opml.progress?.results.orEmpty(), { it.feedUrl }) { result ->
            Text(stringResource(R.string.opml_result, result.feedUrl, result.error?.let { stringResource(R.string.opml_failed, stringResource(lookupErrorResource(it))) }
                ?: stringResource(if (result.added) R.string.opml_added else R.string.opml_existing)), Modifier.padding(horizontal = 16.dp))
        }
        summary?.let { result ->
            item { Box(Modifier.padding(16.dp)) {
                Text(stringResource(R.string.m4_import_summary, pluralStringResource(R.plurals.import_added, result.added, result.added), pluralStringResource(R.plurals.import_existing, result.alreadySubscribed, result.alreadySubscribed), pluralStringResource(R.plurals.import_failed, result.failed.size, result.failed.size)))
            } }
            items("failure", result.failed, { it.feedUrl }) { failure ->
                InlineError(stringResource(R.string.m4_import_failure, failure.feedUrl, stringResource(lookupErrorResource(failure.error))), Modifier.padding(horizontal = 16.dp))
            }
            if (result.failed.isNotEmpty()) item {
                ContentTextButton(enabled = !busy, onClick = actions::retryFailed, modifier = Modifier.padding(horizontal = 16.dp)) { Text(stringResource(R.string.m4_retry_failed)) }
            }
        }
    }
    LaunchedEffect(opml.selection, error) {
        if (opml.selection != null || error != null) rows.indexOf("import")?.let { listState.animateScrollToItem(it) }
    }
    SettingsPageList(rows, listState)
    if (feedCheck) EditorSheet(stringResource(R.string.check_feeds), { feedCheck = false }, immediateChoice = true) {
        ChoiceRows(FeedPolling.ChoicesMinutes.map { it to stringResource(feedCheckLabel(it)) }, FeedPolling.minutesOf(data.state)) {
            feedCheck = false
            if (it != FeedPolling.minutesOf(data.state)) model.setFeedRefreshInterval(it)
        }
    }
    if (retention) EditorSheet(stringResource(R.string.m4_keep_deleted), { retention = false }, immediateChoice = true) {
        ChoiceRows(listOf(7L, 14L, 30L, 60L, 90L).map { it to pluralStringResource(R.plurals.m4_days, it.toInt(), it) }, data.state.trashDays ?: 30) {
            retention = false
            if (it != (data.state.trashDays ?: 30L)) model.edit(Change.SetTrashDays(it))
        }
    }
}

@Composable
internal fun AppearanceSettingsPage(data: ScreenData) {
    val model = LocalAppModel.current
    var showAppearance by rememberSaveable { mutableStateOf(false) }
    var layoutPage by rememberSaveable { mutableStateOf<app.podlist.data.DirectoryPage?>(null) }
    var swipeDirection by rememberSaveable { mutableStateOf<EpisodeSwipeDirection?>(null) }
    val appearance by model.appearance.collectAsStateWithLifecycle()
    val episodeSwipes by model.episodeSwipes.collectAsStateWithLifecycle()
    SettingsPageList(SettingsRows().apply {
        item(key = SettingKey.Appearance) { SettingsRow(stringResource(R.string.settings_theme), stringResource(appearanceLabel(appearance))) { showAppearance = true } }
        item(key = SettingKey.TrueBlack) {
            val trueBlack by model.trueBlack.collectAsStateWithLifecycle()
            SwitchRow(stringResource(R.string.true_black), trueBlack, stringResource(R.string.true_black_help), model::setTrueBlack)
        }
        app.podlist.data.DirectoryPage.entries.forEach { page ->
            item(key = page.settingKey) {
                val layouts by model.directoryLayouts.collectAsStateWithLifecycle()
                SettingsRow(stringResource(page.layoutLabel), directoryLayoutSummary(layouts.getValue(page))) { layoutPage = page }
            }
        }
        item { Section(stringResource(R.string.settings_swipes)) }
        EpisodeSwipeDirection.entries.forEach { direction ->
            item(key = direction.settingKey) {
                SettingsRow(stringResource(swipeDirectionLabel(direction)), stringResource(swipeChoiceLabel(episodeSwipes[direction]))) {
                    swipeDirection = direction
                }
            }
        }
    })
    if (showAppearance) EditorSheet(stringResource(R.string.settings_theme), { showAppearance = false }, immediateChoice = true) {
        ChoiceRows(app.podlist.data.Appearance.entries.map { it to stringResource(appearanceLabel(it)) }, appearance) {
            showAppearance = false
            if (it != appearance) model.setAppearance(it)
        }
    }
    layoutPage?.let { page -> DirectoryLayoutSheet(page, data) { layoutPage = null } }
    swipeDirection?.let { direction ->
        EditorSheet(stringResource(swipeDirectionLabel(direction)), { swipeDirection = null }, immediateChoice = true) {
            ChoiceRows(EpisodeSwipeAction.entries.map { it to stringResource(swipeChoiceLabel(it)) }, episodeSwipes[direction]) {
                swipeDirection = null
                model.setEpisodeSwipe(direction, it)
            }
        }
    }
}

/** Android has only these. Each line must stay true to the manifest and [PlaybackService]. */
@Composable
internal fun AutomationSettingsPage() {
    SettingsPageList(SettingsRows().apply {
        item { Section(stringResource(R.string.automation_shortcuts)); Hint(stringResource(R.string.automation_shortcuts_help)) }
        item { Section(stringResource(R.string.automation_media)); Hint(stringResource(R.string.automation_media_help)) }
        item { Hint(stringResource(R.string.automation_nothing_to_switch)) }
    })
}

@Composable
internal fun HelpSettingsPage(open: (SettingsPage) -> Unit) {
    val model = LocalAppModel.current
    var showShortcuts by rememberSaveable { mutableStateOf(false) }
    SettingsPageList(SettingsRows().apply {
        item { SettingsRow(stringResource(R.string.m4_getting_started), stringResource(R.string.m4_getting_started_hint)) { model.showGettingStarted() } }
        item { SettingsRow(stringResource(R.string.m4_listening_stats), stringResource(R.string.m4_stats_hint)) { open(SettingsPage.ListeningStats) } }
        item { SettingsRow(stringResource(R.string.keyboard_shortcuts), stringResource(R.string.keyboard_shortcuts_hint)) { showShortcuts = true } }
    })
    if (showShortcuts) EditorSheet(stringResource(R.string.keyboard_shortcuts), { showShortcuts = false }) {
        for (shortcut in appShortcuts) {
            ListItem(
                content = { Text(stringResource(shortcut.label)) },
                supportingContent = { Text(shortcut.keys) },
                colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent),
            )
        }
        Text(stringResource(R.string.keyboard_selection_scope), style = MaterialTheme.typography.bodyMedium)
    }
}

/** Offered under Server until the Standalone Library is brought over. */
@Composable
internal fun BringOverRow(session: Session) {
    val model = LocalAppModel.current
    val bringOver by model.bringOver.collectAsStateWithLifecycle()
    if (bringOver?.origin != session.source.key || bringOver?.job?.complete == true) return
    SettingsRow(stringResource(R.string.bring_over_title), stringResource(if (bringOver?.job == null) R.string.bring_over_available else R.string.bring_over_in_settings)) { model.showBringOver() }
}

/** A file dropped anywhere in Settings opens its import under Playlists and Podcasts. */
@Composable
internal fun OpmlDropArea(session: Session, dropped: () -> Unit, content: @Composable () -> Unit) {
    val model = LocalAppModel.current
    val actions = remember(session) { model.opml(session) }
    val showPreview by rememberUpdatedState(dropped)
    val activity = LocalActivity.current
    var hovering by remember { mutableStateOf(false) }
    val drop = remember(activity, actions) {
        object : DragAndDropTarget {
            override fun onEntered(event: DragAndDropEvent) { hovering = true }
            override fun onExited(event: DragAndDropEvent) { hovering = false }
            override fun onEnded(event: DragAndDropEvent) { hovering = false }
            override fun onDrop(event: DragAndDropEvent): Boolean {
                val androidEvent = event.toAndroidDragEvent()
                hovering = false
                if (actions.state.value.busy) return false
                val uri = androidEvent.clipData.opmlDropUri()
                if (uri == null) {
                    model.messages.trySend(AppMessage(R.string.opml_drop_one_file))
                    return false
                }
                val grant = activity?.requestDragAndDropPermissions(androidEvent)
                actions.read(uri) { grant?.release() }
                showPreview()
                return true
            }
        }
    }
    Box(Modifier.fillMaxSize().dragAndDropTarget(
        shouldStartDragAndDrop = { event -> !actions.state.value.busy && event.mimeTypes().any { it in opmlTypes } },
        target = drop
    ).then(if (hovering) Modifier.border(2.dp, MaterialTheme.colorScheme.primary) else Modifier)) { content() }
}

internal fun playPlacementLabel(place: PlayPlacement): Int = when (place) {
    PlayPlacement.BeforeCurrent -> R.string.play_placement_before
    PlayPlacement.Top -> R.string.play_placement_top
}

internal fun playPlacementMessage(place: PlayPlacement): Int = when (place) {
    PlayPlacement.BeforeCurrent -> R.string.play_placement_before_set
    PlayPlacement.Top -> R.string.play_placement_top_set
}

internal fun playlistPlayLabel(play: PlaylistPlay): Int = when (play) {
    PlaylistPlay.Keep -> R.string.playlist_play_keep
    PlaylistPlay.BeforeCurrent -> R.string.playlist_play_before
    PlaylistPlay.Top -> R.string.playlist_play_top
}

internal fun playlistPlayMessage(play: PlaylistPlay): Int = when (play) {
    PlaylistPlay.Keep -> R.string.playlist_play_keep_set
    PlaylistPlay.BeforeCurrent -> R.string.playlist_play_before_set
    PlaylistPlay.Top -> R.string.playlist_play_top_set
}

/** What Play is called in a Playlist's own rows. Play from here never moves anything. */
internal fun entryPlayLabel(play: PlaylistPlay): Int = if (play == PlaylistPlay.Keep) R.string.play_from_here else R.string.play_now

private fun swipeDirectionLabel(direction: EpisodeSwipeDirection): Int = when (direction) {
    EpisodeSwipeDirection.Right -> R.string.episode_swipe_right
    EpisodeSwipeDirection.Left -> R.string.episode_swipe_left
}

internal fun swipeChoiceLabel(action: EpisodeSwipeAction): Int = when (action) {
    EpisodeSwipeAction.Play -> R.string.play
    EpisodeSwipeAction.Star -> R.string.star
    EpisodeSwipeAction.MarkPlayed -> R.string.mark_played
    EpisodeSwipeAction.AddToPlaylist -> R.string.add_to_playlist
    EpisodeSwipeAction.Download -> R.string.download
    EpisodeSwipeAction.None -> R.string.episode_swipe_none
}

@Composable
private fun SettingsRow(title: String, subtitle: String, onClick: () -> Unit) {
    ValueRow(title, subtitle, onClick = onClick)
}

internal fun appearanceLabel(appearance: app.podlist.data.Appearance): Int = when (appearance) {
    app.podlist.data.Appearance.System -> R.string.appearance_system
    app.podlist.data.Appearance.Light -> R.string.appearance_light
    app.podlist.data.Appearance.Dark -> R.string.appearance_dark
}
