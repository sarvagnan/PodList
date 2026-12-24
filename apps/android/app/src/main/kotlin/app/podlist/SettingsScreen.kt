package app.podlist

import android.content.ClipData
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.draganddrop.dragAndDropTarget
import androidx.compose.foundation.border
import androidx.compose.ui.draganddrop.DragAndDropEvent
import androidx.compose.ui.draganddrop.DragAndDropTarget
import androidx.compose.ui.draganddrop.mimeTypes
import androidx.compose.ui.draganddrop.toAndroidDragEvent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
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

// Providers sometimes label OPML as plain text or binary. Only a single content URI
// can be read with the temporary grant supplied by the drag event.
internal fun ClipData?.opmlDropUri(): Uri? {
    if (this == null || itemCount != 1) return null
    return getItemAt(0).uri?.takeIf { it.scheme == "content" && !it.authority.isNullOrBlank() }
}

private val opmlTypes = setOf("text/xml", "text/plain", "text/x-opml", "text/opml",
    "application/xml", "application/opml+xml", "application/x-opml", "application/octet-stream")

@Composable
internal fun SettingsScreen(data: ScreenData, session: Session, open: (SettingsPage) -> Unit) {
    val model = LocalAppModel.current
    var showShortcuts by rememberSaveable { mutableStateOf(false) }
    var showAppearance by rememberSaveable { mutableStateOf(false) }
    var layoutPage by rememberSaveable { mutableStateOf<app.podlist.data.DirectoryPage?>(null) }
    var swipeDirection by rememberSaveable { mutableStateOf<EpisodeSwipeDirection?>(null) }
    var choosePlacement by rememberSaveable { mutableStateOf(false) }
    val playPlacement by model.playPlacement.collectAsStateWithLifecycle()
    var retention by rememberSaveable { mutableStateOf(false) }
    var feedCheck by rememberSaveable { mutableStateOf(false) }
    val actions = remember(session) { model.opml(session) }
    val opml by actions.state.collectAsStateWithLifecycle()
    val busy = opml.busy
    val error = opml.error
    val summary = opml.summary
    val bringOver by model.bringOver.collectAsStateWithLifecycle()
    val appearance by model.appearance.collectAsStateWithLifecycle()
    val episodeSwipes by model.episodeSwipes.collectAsStateWithLifecycle()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> if (uri != null) actions.read(uri) }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/x-opml")) { uri -> if (uri != null) actions.export(uri) }
    val listState = rememberBrowsingListState()
    val reveal by model.settingReveal.collectAsStateWithLifecycle()
    val playbackKeys = listOf(SettingKey.Speed, SettingKey.SkipIntro, SettingKey.SkipOutro, SettingKey.VolumeBoost)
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
                return true
            }
        }
    }
    val rows = SettingsRows().apply {
        item { Section(stringResource(R.string.playback_settings)) }
        item { Hint(stringResource(R.string.settings_inheritance)) }
        item(key = SettingKey.PlayPlacement) {
            ValueRow(stringResource(R.string.play_placement), stringResource(playPlacementLabel(playPlacement)), help = stringResource(R.string.play_placement_help)) { choosePlacement = true }
        }
        playbackKeys.forEach { key -> item(key = key) { PlaybackSettingsEditor(data.state.playbackSettings, key) } }
        audioSettings(data, session)
        item(key = SettingKey.ResumeContext) {
            val recovery by model.resumeContext.collectAsStateWithLifecycle()
            SwitchRow(stringResource(R.string.context_resume), recovery, stringResource(R.string.context_resume_help), model::setResumeContext)
        }
        item { Section(stringResource(R.string.m4_your_listening)); SettingsRow(stringResource(R.string.m4_listening_stats), stringResource(R.string.m4_stats_hint)) { open(SettingsPage.ListeningStats) } }
        item { Section(stringResource(R.string.m4_your_podcasts)) }
        item(key = SettingKey.FeedRefresh) { ValueRow(stringResource(R.string.check_feeds), stringResource(feedCheckLabel(FeedPolling.minutesOf(data.state))), help = stringResource(R.string.check_feeds_help)) { feedCheck = true } }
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
        item(key = SettingKey.TrashRetention) { Section(stringResource(R.string.playlists)); ValueRow(stringResource(R.string.m4_keep_deleted), (data.state.trashDays ?: 30).let { pluralStringResource(R.plurals.m4_days, it.toInt(), it) }) { retention = true } }
        item { Section(stringResource(R.string.this_device)); SettingsRow(stringResource(R.string.server), session.source.server?.origin ?: stringResource(R.string.server_none)) { open(SettingsPage.Server) } }
        item(key = SettingKey.Appearance) { SettingsRow(stringResource(R.string.appearance), stringResource(appearanceLabel(appearance))) { showAppearance = true } }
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
        EpisodeSwipeDirection.entries.forEach { direction ->
            item(key = direction.settingKey) {
                SettingsRow(stringResource(swipeDirectionLabel(direction)), stringResource(swipeChoiceLabel(episodeSwipes[direction]))) {
                    swipeDirection = direction
                }
            }
        }
        if (bringOver?.origin == session.source.key && bringOver?.job?.complete != true) item {
            SettingsRow(stringResource(R.string.bring_over_title), stringResource(if (bringOver?.job == null) R.string.bring_over_available else R.string.bring_over_in_settings)) { model.showBringOver() }
        }
        item { Section(stringResource(R.string.m4_help)); SettingsRow(stringResource(R.string.m4_getting_started), stringResource(R.string.m4_getting_started_hint)) { model.showGettingStarted() } }
        item { SettingsRow(stringResource(R.string.keyboard_shortcuts), stringResource(R.string.keyboard_shortcuts_hint)) { showShortcuts = true } }
    }
    rows.RevealSetting(listState, "settings", reveal)
    LaunchedEffect(opml.selection, error) {
        if (opml.selection != null || error != null) rows.indexOf("import")?.let { listState.animateScrollToItem(it) }
    }
    SettingsFeedbackColumn {
        LazyColumn(modifier = Modifier.fillMaxSize().dragAndDropTarget(
            shouldStartDragAndDrop = { event -> !busy && event.mimeTypes().any { it in opmlTypes } },
            target = drop
        ).then(if (hovering) Modifier.border(2.dp, MaterialTheme.colorScheme.primary) else Modifier).testTag(SettingsListTag), state = listState, contentPadding = PaddingValues(bottom = 24.dp)) { rows.render(this) }
    }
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
    if (showAppearance) EditorSheet(stringResource(R.string.appearance), { showAppearance = false }, immediateChoice = true) {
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
    if (feedCheck) EditorSheet(stringResource(R.string.check_feeds), { feedCheck = false }, immediateChoice = true) {
        ChoiceRows(FeedPolling.ChoicesMinutes.map { it to stringResource(feedCheckLabel(it)) }, FeedPolling.minutesOf(data.state)) {
            feedCheck = false
            if (it != FeedPolling.minutesOf(data.state)) model.setFeedRefreshInterval(it)
        }
    }
    if (choosePlacement) EditorSheet(stringResource(R.string.play_placement), { choosePlacement = false }, immediateChoice = true) {
        ChoiceRows(PlayPlacement.entries.map { it to stringResource(playPlacementLabel(it)) }, playPlacement) {
            choosePlacement = false
            model.setPlayPlacement(it)
        }
    }
    if (retention) EditorSheet(stringResource(R.string.m4_keep_deleted), { retention = false }, immediateChoice = true) {
        ChoiceRows(listOf(7L, 14L, 30L, 60L, 90L).map { it to pluralStringResource(R.plurals.m4_days, it.toInt(), it) }, data.state.trashDays ?: 30) {
            retention = false
            if (it != (data.state.trashDays ?: 30L)) model.edit(Change.SetTrashDays(it))
        }
    }
}

internal fun playPlacementLabel(place: PlayPlacement): Int = when (place) {
    PlayPlacement.BeforeCurrent -> R.string.play_placement_before
    PlayPlacement.Top -> R.string.play_placement_top
}

internal fun playPlacementMessage(place: PlayPlacement): Int = when (place) {
    PlayPlacement.BeforeCurrent -> R.string.play_placement_before_set
    PlayPlacement.Top -> R.string.play_placement_top_set
}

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
