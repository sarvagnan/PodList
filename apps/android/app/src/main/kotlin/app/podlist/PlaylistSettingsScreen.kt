package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import app.podlist.domain.*
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.ImeAction
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.delay

@Composable
internal fun PlaylistSettingsScreen(playlist: Playlist, data: ScreenData, done: () -> Unit) {
    val model = LocalAppModel.current
    val drafts = LocalFormDrafts.current
    val prefix = "playlist:${playlist.id}/"
    val listState = rememberBrowsingListState()
    val reveal by model.settingReveal.collectAsStateWithLifecycle()
    var revealed by rememberSaveable { mutableLongStateOf(0L) }
    LaunchedEffect(reveal) {
        val target = reveal
        if (target != null && target.token != revealed && target.route == "playlist-settings:${playlist.id}") {
            listState.animateScrollToItem(1)
            revealed = target.token
        }
    }
    LazyColumn(modifier = Modifier.imePadding(), state = listState, contentPadding = PaddingValues(vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        if (!playlist.isDefault) item(key = "name") { PlaylistName(playlist, data) }
        else item { Hint(stringResource(R.string.default_playlist_limits)) }
        item { SwitchRow(stringResource(R.string.clear_on_played), playlist.clearOnPlayed, stringResource(if (playlist.clearOnPlayed) R.string.clear_on_played_on_help else R.string.clear_on_played_off_help)) { checked ->
            model.changeWithUndo(listOf(Change.SetClearOnPlayed(playlist.id, checked)), R.string.clear_on_played_changed, notify = false) { before -> listOf(Change.SetClearOnPlayed(playlist.id, before.playlists.first { it.id == playlist.id }.clearOnPlayed)) }
        } }
        if (!playlist.isDefault) item {
            // No confirmation: the Playlist goes to Trash and the snackbar offers Undo.
            ContentActionButton(destructive = true, modifier = Modifier.padding(horizontal = 16.dp).heightIn(min = 48.dp), onClick = {
                drafts.clear(prefix)
                model.changeWithUndo(listOf(Change.DeletePlaylist(playlist.id)), R.string.m4_playlist_deleted, playbackPlaylist = playlist.id, formatArgs = listOf(playlist.name)) { before -> listOfNotNull(Change.RestorePlaylist(playlist.id), Change.SetActivePlaylist(playlist.id).takeIf { before.activePlaylistId == playlist.id }) }
                done()
            }) { Text(stringResource(R.string.m4_delete_playlist), color = MaterialTheme.colorScheme.error) }
            Text((data.state.trashDays ?: 30).let { pluralStringResource(R.plurals.m4_trash_help, it.toInt(), it) }, Modifier.padding(horizontal = 16.dp).padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun PlaylistName(playlist: Playlist, data: ScreenData) {
    val model = LocalAppModel.current
    var rejected by remember { mutableStateOf<Pair<String, Names.Problem>?>(null) }
    RenameableName(playlist.name, "playlist:${playlist.id}/rename",
        problem = { text -> (PlaylistNames.validate(text, data.state.playlists, playlist.id) ?: rejected?.takeIf { it.first == text.trim() }?.second)?.let { playlistProblem(it, text, data.state.playlists.map { it.name }) } },
        save = { name, close ->
            model.renamePlaylist(playlist.id, name) { error, accepted -> rejected = error?.let { name to it }; close(accepted) }
        })
}

@Composable
internal fun NewPlaylistScreen(model: AppModel, data: ScreenData, nameFocusHandled: MutableState<Boolean>, created: (String) -> Unit) {
    val drafts = LocalFormDrafts.current
    var name by rememberDraftText("new-playlist/name")
    var rejected by remember { mutableStateOf<Names.Problem?>(null) }
    var interacted by rememberDraftText("new-playlist/interacted", if (name.isNotEmpty()) "true" else "false")
    val problem = PlaylistNames.validate(name, data.state.playlists) ?: rejected
    val shownProblem = problem.takeIf { interacted == "true" || rejected != null }
    var busy by remember { mutableStateOf(false) }
    fun submit() {
        interacted = "true"
        if (busy || problem != null) return
        val submitted = drafts.snapshot("new-playlist/")
        val submittedName = name
        busy = true
        model.afterDraftsSaved(drafts, failed = { busy = false }) {
            model.createPlaylist(submittedName) { id, error ->
                busy = false; rejected = error
                if (id != null) { drafts.clearIfUnchanged("new-playlist/", submitted); created(id) }
            }
        }
    }
    PlaylistDraftLayout(field = {
        var fieldValue by rememberDraftFieldValue("new-playlist/name", name)
        OutlinedTextField(fieldValue, { if (!busy) { fieldValue = it; name = it.text; interacted = "true"; rejected = null } }, label = { Text(stringResource(R.string.m4_name)) }, singleLine = true, readOnly = busy, isError = shownProblem != null, supportingText = {
            PlaylistNameFeedback(shownProblem?.let { playlistProblem(it, name, data.state.playlists.map { it.name }) })
        }, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { submit() }), modifier = Modifier.fillMaxWidth().focusedInput(initialFocusHandled = nameFocusHandled))
    }) {
        if (name.isNotEmpty()) PodListTextButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !busy, onClick = { model.discardDraft(drafts, "new-playlist/", restored = { model.requestReveal(Reveal("new-playlist")) }, discarded = { model.requestReveal(Reveal("playlists-root")) }) }) { Text(stringResource(R.string.discard_draft)) }
        CommitButton(enabled = !busy && problem == null, onClick = ::submit) { Text(stringResource(R.string.m4_create_playlist)) }
    }
}

// Reserve the height of one validation line without adding an empty accessibility node.
@Composable
internal fun PlaylistNameFeedback(message: String?) {
    if (message != null) InlineError(message)
    else Text("", Modifier.padding(vertical = 4.dp).clearAndSetSemantics {}, style = MaterialTheme.typography.bodySmall)
}

// Measure after the keyboard and system bars. Keep the same scroll state when the IME animates.
@Composable
internal fun PlaylistDraftLayout(field: @Composable () -> Unit, actions: @Composable FlowRowScope.() -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize().imePadding()) {
        val inline = useInlineDraftActions()
        // Keep the field in the same composition as the IME animates so it retains input focus.
        val verticalPadding = if (maxHeight < 160.dp) 4.dp else 16.dp
        val actionsWidth = if (inline) DraftActionsWidth else maxWidth
        val fieldWidth = if (inline) maxWidth - actionsWidth else maxWidth
        FlowRow(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).heightIn(min = maxHeight),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            Box(Modifier.width(fieldWidth).align(Alignment.CenterVertically).paneContent()
                .padding(horizontal = 16.dp, vertical = verticalPadding)) { field() }
            Surface(Modifier.width(actionsWidth).align(Alignment.CenterVertically),
                tonalElevation = if (inline) 0.dp else 3.dp) {
                CommitActions(Modifier.paneContent().padding(start = if (inline) 0.dp else 16.dp, end = 16.dp,
                    top = 8.dp, bottom = 8.dp), gap = 24.dp, content = actions)
            }
        }
    }
}

// A duplicate names the existing Playlist as it is spelled, not as typed.
@Composable internal fun playlistProblem(problem: Names.Problem, name: String, taken: List<String> = emptyList()): String = stringResource(if (problem == Names.Problem.Empty) R.string.m4_playlist_empty else R.string.m4_playlist_duplicate, Names.match(name, taken) ?: name.trim())

internal fun nextTrashExpiryAt(state: app.podlist.domain.State, at: Long): Long? {
    val retentionMillis = (state.trashDays ?: 30L) * 86_400_000L
    var earliest: Long? = null
    for (item in PlaylistRules.availableTrash(state, at)) {
        val expiry = item.deletedAt + retentionMillis + 1L
        if (expiry > at && (earliest == null || expiry < earliest)) {
            earliest = expiry
        }
    }
    return earliest
}

@Composable
internal fun rememberAvailableTrash(state: app.podlist.domain.State, clock: () -> Long = System::currentTimeMillis): List<TrashedPlaylist> {
    var now by remember(state) { mutableLongStateOf(clock()) }
    val trash = remember(state, now) { PlaylistRules.availableTrash(state, now) }
    val nextExpiry = remember(state, now) { nextTrashExpiryAt(state, now) }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    DisposableEffect(lifecycle, state) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                val current = clock()
                if (nextTrashExpiryAt(state, now)?.let { current >= it } == true) {
                    now = current
                }
            }
        }
        lifecycle.addObserver(observer)
        onDispose { lifecycle.removeObserver(observer) }
    }
    LaunchedEffect(state, nextExpiry) {
        val deadline = nextExpiry ?: return@LaunchedEffect
        while (true) {
            val current = clock()
            val remaining = deadline - current
            if (remaining <= 0L) {
                now = current
                break
            }
            delay(remaining.coerceAtMost(3_600_000L))
        }
    }
    return trash
}

@Composable
internal fun TrashScreen(data: ScreenData, openPlaylists: () -> Unit) {
    val model = LocalAppModel.current
    val trash = rememberAvailableTrash(data.state)
    LazyColumn(state = rememberBrowsingListState("trash")) {
        if (trash.isEmpty()) item(key = "empty", contentType = "empty") {
            EmptyState(R.string.no_trash, R.string.back_to_playlists,
                message = stringResource(R.string.no_trash) + ". " + (data.state.trashDays ?: 30).let { pluralStringResource(R.plurals.empty_trash_help, it.toInt(), it) }, onAction = openPlaylists)
        }
        items(trash, key = { it.playlist.id }, contentType = { "trash-playlist" }) { trash ->
            ListItem(colors = ListItemDefaults.colors(containerColor = androidx.compose.ui.graphics.Color.Transparent), content = { Text(trash.playlist.name, style = MaterialTheme.typography.titleMedium, maxLines = 3, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis) }, supportingContent = { Text(stringResource(R.string.deleted, date(trash.deletedAt))) }, trailingContent = {
                ContentTextButton(onClick = { model.changeWithUndo(listOf(Change.RestorePlaylist(trash.playlist.id)), R.string.m4_playlist_restored, formatArgs = listOf(trash.playlist.name)) { before -> EditUndo.inverse(before, Change.RestorePlaylist(trash.playlist.id), System.currentTimeMillis()) } }) { Text(stringResource(R.string.m4_restore)) }
            })
        }
    }
}
