@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
package app.podlist

import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import kotlinx.serialization.encodeToString
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import app.podlist.domain.*
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import app.podlist.data.countEpisodes
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.time.ZoneId
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.text.TextRange
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.ImeAction

private val NamePadding = 16.dp

internal fun viewNameState(default: String, saved: String?, selection: String?, fresh: Boolean): TextFieldState {
    val text = saved ?: default
    val range = if (fresh && saved == null && selection == null) TextRange(0, text.length)
        else draftSelection(selection, text.length)
    return TextFieldState(text, range)
}

@Composable
internal fun ViewEditor(view: View, data: ScreenData, session: Session, nameFocusHandled: MutableState<Boolean>, done: () -> Unit, deleted: () -> Unit) {
    val model = LocalAppModel.current
    val drafts = LocalFormDrafts.current
    val draftPrefix = "view:${view.id}/"
    // Condition drafts are reconciled on SaveView/Undo; an explicit rename stays open independently.
    val renamePrefix = "view-rename:${view.id}/"
    val restored = remember(view.id) { drafts.get(draftPrefix + "view")?.let { runCatching { ProtocolJson.decodeFromString<View>(it) }.getOrNull() } ?: view }
    val creating = remember(view.id) { data.state.views.none { it.id == view.id } }
    var recorded by remember(view.id) { mutableStateOf(!creating) }
    val initial = remember(view.id) { view }
    var draft by remember(view.id) { mutableStateOf(restored) }
    var saved by remember(view.id) { mutableStateOf(view) }
    var podcastMode by remember(view.id) { mutableStateOf(drafts.get(draftPrefix + "podcast-mode")?.let { raw -> PodcastMode.entries.find { it.name == raw } } ?: restored.filter.podcasts?.mode) }
    val hasInvalidNumber = drafts.hasInvalid(draftPrefix)
    var sheet by rememberSaveable { mutableStateOf<Int?>(null) }
    // Keep the live selection in the text buffer. Repeated hardware keys can
    // arrive before Compose has drawn the preceding caret position.
    val nameKey = draftPrefix + "name"
    val creationName = if (creating) remember(drafts, nameKey) {
        viewNameState(restored.name, drafts.get(nameKey), drafts.get("$nameKey/selection"),
            fresh = !nameFocusHandled.value && drafts.get(draftPrefix + "view") == null)
    } else null
    var rejectedName by remember { mutableStateOf<Pair<String, Names.Problem>?>(null) }
    val nameProblem = if (creating) ViewNames.validate(creationName!!.text.toString(), data.state.views, view.id)
        ?: rejectedName?.takeIf { it.first == creationName.text.toString().trim() }?.second else null
    val hasInvalidName = nameProblem != null
    LaunchedEffect(data.state.views) { rejectedName = null }
    var mentions by rememberDraftText(draftPrefix + "mentions", restored.filter.text.orEmpty())
    val undoRevision by model.undoRevision.collectAsStateWithLifecycle()
    val initialUndo = remember { undoRevision }
    LaunchedEffect(undoRevision) {
        if (undoRevision != initialUndo) {
            val stored = withContext(Dispatchers.IO) { session.db.loadState().views.find { it.id == view.id } }
            if (stored == saved || stored == null && !recorded) return@LaunchedEffect
            recorded = stored != null
            val restored = stored ?: initial.takeIf { creating }
            restored?.let { drafts.clear(draftPrefix); saved = it; draft = it; creationName?.setTextAndPlaceCursorAtEnd(it.name); mentions = it.filter.text.orEmpty(); podcastMode = it.filter.podcasts?.mode }
        }
    }
    var count by remember { mutableStateOf<Int?>(null) }
    var completing by remember { mutableStateOf(false) }
    val revision by model.revision.collectAsStateWithLifecycle()
    LaunchedEffect(draft) {
        snapshotFlow { revision }.collect { count = readList { session.db.countEpisodes(draft, System.currentTimeMillis(), it) } }
    }
    fun update(next: View, typingGroup: String? = null) {
        drafts.put(draftPrefix + "view", ProtocolJson.encodeToString(next))
        draft = next
        if (!creating && ViewEdits.problem(next.filter) == null && next != saved) {
            saved = next; recorded = true; model.edit(Change.SaveView(next), typingGroup)
        }
    }
    if (creationName != null) {
        DisposableEffect(drafts, nameKey) { onDispose { drafts.requestFlush() } }
        LaunchedEffect(creationName) {
            var previous = creationName.text.toString()
            snapshotFlow { creationName.text.toString() to creationName.selection }.collect { (text, range) ->
                drafts.put("$nameKey/selection", "${range.start},${range.end}")
                if (text != previous) {
                    previous = text
                    drafts.put(nameKey, text)
                    rejectedName = null
                    update(draft.copy(name = text.trim()))
                }
            }
        }
    }
    fun rename(name: String, complete: (Boolean) -> Unit) {
        // Rename accepted conditions while keeping any invalid condition draft intact.
        model.saveNamedView(saved.copy(name = name), message = R.string.view_renamed_to, formatArgs = listOf(name), failed = { complete(false) }) { error ->
            rejectedName = error?.let { name to it }
            if (error == null) {
                draft = draft.copy(name = name)
                drafts.put(draftPrefix + "view", ProtocolJson.encodeToString(draft))
                saved = saved.copy(name = name)
            }
            complete(error == null)
        }
    }
    fun finish() {
        if (drafts.get(renamePrefix + "name") != null) {
            model.messages.trySend(AppMessage(R.string.finish_rename_first))
            return
        }
        if (completing || hasInvalidNumber || ViewEdits.problem(draft.filter) != null || hasInvalidName) return
        model.finishTyping()
        val submitted = creationName?.let { draft.copy(name = it.text.toString().trim()) } ?: draft
        val accepted = ViewEdits.accepted(submitted, saved, recorded)
        val completed = { if (creating) drafts.finishNewView(view.id) else drafts.clear(draftPrefix); done() }
        if (accepted == null) completed() else {
            completing = true
            model.afterDraftsSaved(drafts, failed = { completing = false }) {
                model.saveNamedView(accepted.view, message = if (creating) R.string.view_created else R.string.view_changed, failed = { completing = false }) { error ->
                    completing = false
                    rejectedName = error?.let { submitted.name to it }
                    if (error == null) completed()
                }
            }
        }
    }
    DisposableEffect(view.id) { onDispose { model.finishTyping() } }
    val problem = ViewEdits.problem(draft.filter)
    val any = stringResource(R.string.any)
    ViewEditorLayout(creating, name = {
        if (creating) {
            OutlinedTextField(
                state = creationName!!,
                label = { Text(stringResource(R.string.m4_name)) },
                isError = nameProblem != null,
                supportingText = nameProblem?.let { error -> ({
                    InlineError(viewNameProblem(error, creationName.text.toString(), data.state.views.map { it.name }), Modifier)
                }) },
                modifier = Modifier.fillMaxWidth().padding(NamePadding)
                    .onFocusChanged { if (!it.isFocused) model.finishTyping() }
                    .focusedInput(initialFocusHandled = nameFocusHandled),
                lineLimits = TextFieldLineLimits.SingleLine,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                onKeyboardAction = { finish() },
            )
        } else {
            RenameableName(saved.name, renamePrefix + "name",
                problem = { text -> (ViewNames.validate(text, data.state.views, view.id) ?: rejectedName?.takeIf { it.first == text.trim() }?.second)?.let { viewNameProblem(it, text, data.state.views.map { it.name }) } },
                save = ::rename)
        }
    }, conditions = {
        item {
            Section(stringResource(R.string.m4_conditions))
            Text(stringResource(if (creating) R.string.new_view_draft_kept else R.string.draft_kept), Modifier.padding(horizontal = 16.dp).padding(bottom = 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        item { ValueRow(stringResource(R.string.m4_published), when(val p = draft.filter.published) { is PublishedFilter.LastDays -> pluralStringResource(R.plurals.published_days, p.days.toInt(), p.days); is PublishedFilter.Between -> stringResource(R.string.published_between, p.from?.let(::date) ?: any, p.to?.let(::date) ?: any); null -> any }, draft.filter.published != initial.filter.published, compact = true) { sheet = 0 } }
        item { ValueRow(stringResource(R.string.m4_podcasts), draft.filter.podcasts?.let { f -> stringResource(if (f.mode == PodcastMode.Include) R.string.podcasts_include else R.string.podcasts_exclude, f.subscriptionIds.joinToString(", ") { id -> data.subscriptionsById[id]?.get("title") as? String ?: id }) } ?: any, draft.filter.podcasts != initial.filter.podcasts, compact = true) { sheet = 1 } }
        item { ValueRow(stringResource(R.string.m4_mentions), draft.filter.text ?: any, draft.filter.text != initial.filter.text, compact = true) { sheet = 2 } }
        item { ValueRow(stringResource(R.string.played), stringResource(when(draft.filter.played) { PlayedFilter.Played -> R.string.played; PlayedFilter.Unplayed -> R.string.unplayed; PlayedFilter.InProgress -> R.string.in_progress_condition; null -> R.string.any }), draft.filter.played != initial.filter.played, compact = true) { sheet = 3 } }
        item { ValueRow(stringResource(R.string.starred), stringResource(when(draft.filter.starred) { true -> R.string.starred; false -> R.string.m4_not_starred; null -> R.string.any }), draft.filter.starred != initial.filter.starred, compact = true) { sheet = 4 } }
        item { ValueRow(stringResource(R.string.m4_in_playlist), if (draft.filter.notInAnyPlaylist == true) stringResource(R.string.not_in_playlist) else any, draft.filter.notInAnyPlaylist != initial.filter.notInAnyPlaylist, compact = true) { sheet = 5 } }
        item { ValueRow(stringResource(R.string.m4_length), listOfNotNull(draft.filter.minDuration?.let { stringResource(R.string.min_duration, lengthLabel(it)) }, draft.filter.maxDuration?.let { stringResource(R.string.max_duration, lengthLabel(it)) }).joinToString(" · ").ifEmpty { any }, draft.filter.minDuration != initial.filter.minDuration || draft.filter.maxDuration != initial.filter.maxDuration, compact = true) { sheet = 6 } }
        if (problem != null) item { InlineError(stringResource(if (problem == ViewEdits.Problem.LengthRange) R.string.m4_length_range_error else R.string.m4_date_range_error), Modifier.padding(16.dp)) }
        item { Section(stringResource(R.string.m4_then)) }
        item { ValueRow(stringResource(R.string.m4_sort), sortLabel(draft.sort), compact = true) { sheet = 7 } }
        item { ValueRow(stringResource(R.string.m4_show), draft.limit?.let { pluralStringResource(R.plurals.show_limit, it.toInt(), it) } ?: stringResource(R.string.m4_all_matches), compact = true) { sheet = 8 } }
        if (!creating) item { ContentActionButton(destructive = true, onClick = { if (recorded) model.changeWithUndo(listOf(Change.DeleteView(draft.id)), R.string.m4_view_deleted, formatArgs = listOf(saved.name)) { before -> before.views.find { it.id == draft.id }?.let { listOf(Change.SaveView(it)) }.orEmpty() }; drafts.clear(draftPrefix); drafts.clear(renamePrefix); deleted() }, modifier = Modifier.padding(horizontal = 16.dp)) { Text(stringResource(R.string.m4_delete_view), color = MaterialTheme.colorScheme.error) }
            Text(stringResource(R.string.delete_view_help), Modifier.padding(horizontal = 16.dp).padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }) {
        val fullCount = count?.let { pluralStringResource(R.plurals.m4_matching, it, it) } ?: stringResource(R.string.counting)
        ViewEditorFooter(fullCount) {
            if (creating || problem != null || hasInvalidNumber) PodListTextButton(enabled = !completing, modifier = Modifier.heightIn(min = 48.dp), onClick = {
                // Retain every raw field before navigating away; Undo reveals this exact editor.
                if (completing) return@PodListTextButton
                completing = true
                model.viewModelScope.launch {
                    try {
                        model.editLock.withLock {
                            if (model.session.value !== session) return@withLock
                            model.finishTyping()
                            val prefixes = listOf(draftPrefix) + if (creating) listOf("new-view/") else emptyList()
                            val snapshot = drafts.replaceDraft(prefixes, emptyMap(), view.id)
                            val route = if (creating) "new-view:${view.id}" else "view-edit:${view.id}"
                            model.recordHistory(session, AppMessage(R.string.draft_discarded),
                                model.draftStep(drafts, prefixes, snapshot, view.id, restored = { model.requestReveal(Reveal(route)) },
                                    discarded = { model.requestReveal(Reveal(if (creating) "views-root" else "view:${view.id}")) }))
                            done()
                        }
                    } finally { completing = false }
                }
            }) { Text(stringResource(R.string.discard_draft)) }
            CommitButton(enabled = !completing && problem == null && !hasInvalidNumber && !hasInvalidName, onClick = ::finish) { Text(stringResource(if (creating) R.string.create_view else R.string.m4_done)) }
        }
    }
    val f = draft.filter
    val close = { model.finishTyping(); sheet = null }
    val titles = listOf(R.string.m4_published, R.string.m4_podcasts, R.string.m4_mentions, R.string.played, R.string.starred, R.string.m4_in_playlist, R.string.m4_length, R.string.m4_sort, R.string.m4_show)
    CompositionLocalProvider(LocalViewDraftPrefix provides "view:${view.id}") {
        sheet?.let { which -> EditorSheet(stringResource(titles[which]), close) {
            when (which) {
                0 -> {
                    val choices = listOf<PublishedFilter?>(null, PublishedFilter.LastDays(7), PublishedFilter.LastDays(14), PublishedFilter.LastDays(30), PublishedFilter.Between(null, null))
                    ChoiceRows(choices.map { it to when(it) { is PublishedFilter.LastDays -> pluralStringResource(R.plurals.published_days, it.days.toInt(), it.days); is PublishedFilter.Between -> stringResource(R.string.m4_between_dates); null -> any } }, if (f.published is PublishedFilter.Between) PublishedFilter.Between(null, null) else f.published) { update(draft.copy(filter = f.copy(published = it))) }
                    (f.published as? PublishedFilter.Between)?.let { between ->
                        DateBoundary(R.string.m4_from, between.from, false) { update(draft.copy(filter = draft.filter.copy(published = between.copy(from = it)))) }
                        DateBoundary(R.string.m4_to, between.to, true) { update(draft.copy(filter = draft.filter.copy(published = between.copy(to = it)))) }
                    }
                }
                1 -> {
                    ChoiceRows(listOf(null to any, PodcastMode.Include to stringResource(R.string.m4_only_these), PodcastMode.Exclude to stringResource(R.string.m4_except_these)), podcastMode) { mode -> podcastMode = mode; drafts.put(draftPrefix + "podcast-mode", mode?.name.orEmpty()); update(draft.copy(filter = f.copy(podcasts = ViewEdits.podcasts(mode, f.podcasts?.subscriptionIds.orEmpty())))) }
                    val podcasts = f.podcasts
                    val selectedIds = podcasts?.subscriptionIds.orEmpty()
                    if (podcastMode != null) LazyColumn(Modifier.heightIn(max = 280.dp)) { items(data.subscriptions, key = { it["id"] as String }, contentType = { "subscription" }) { sub ->
                        val id = sub["id"] as String
                        CheckRow(sub["title"] as String, id in selectedIds) { checked -> update(draft.copy(filter = f.copy(podcasts = ViewEdits.podcasts(podcastMode, if (checked) selectedIds + id else selectedIds - id)))) }
                    } }
                }
                2 -> {
                    var fieldValue by rememberDraftFieldValue(draftPrefix + "mentions", mentions)
                    OutlinedTextField(fieldValue, { fieldValue = it; mentions = it.text; update(draft.copy(filter = f.copy(text = it.text.takeUnless(String::isBlank))), "view-mentions:${view.id}") }, label = { Text(stringResource(R.string.m4_mentions)) }, modifier = Modifier.fillMaxWidth().focusedInput().onFocusChanged { if (!it.isFocused) model.finishTyping() })
                }
                3 -> ChoiceRows(listOf(null to any, PlayedFilter.Unplayed to stringResource(R.string.unplayed), PlayedFilter.InProgress to stringResource(R.string.in_progress_condition), PlayedFilter.Played to stringResource(R.string.played)), f.played) { update(draft.copy(filter = f.copy(played = it))) }
                4 -> ChoiceRows(listOf(null to any, true to stringResource(R.string.starred), false to stringResource(R.string.m4_not_starred)), f.starred) { update(draft.copy(filter = f.copy(starred = it))) }
                5 -> ChoiceRows(listOf(null to any, true to stringResource(R.string.not_in_playlist)), f.notInAnyPlaylist?.takeIf { it }) { update(draft.copy(filter = f.copy(notInAnyPlaylist = it))) }
                6 -> {
                    NumberField(stringResource(R.string.m4_at_least_minutes), f.minDuration?.div(60), autofocus = true) { update(draft.copy(filter = draft.filter.copy(minDuration = it?.times(60)))) }
                    NumberField(stringResource(R.string.m4_at_most_minutes), f.maxDuration?.div(60)) { update(draft.copy(filter = draft.filter.copy(maxDuration = it?.times(60)))) }
                }
                7 -> ChoiceRows(ViewSort.entries.map { it to sortLabel(it) }, draft.sort) { update(draft.copy(sort = it)) }
                8 -> { ChoiceRows(listOf(null to stringResource(R.string.m4_all_matches), 10L to "10", 20L to "20", 50L to "50", 100L to "100"), draft.limit) { update(draft.copy(limit = it)) } }
            }
            if (problem != null) InlineError(stringResource(if (problem == ViewEdits.Problem.LengthRange) R.string.m4_length_range_error else R.string.m4_date_range_error), modifier = Modifier)
        } }
    }
}

@Composable
internal fun ViewEditorLayout(
    creating: Boolean,
    name: @Composable () -> Unit,
    conditions: LazyListScope.() -> Unit,
    footer: @Composable () -> Unit,
) {
    val list = rememberEditorListState()
    val focus = LocalFocusManager.current
    var editingName by remember { mutableStateOf(false) }
    // A focused lazy item stays mounted off screen. Once the reader scrolls
    // past Name, don't let the IME bring its caret back on the next rotation.
    LaunchedEffect(list, focus) {
        snapshotFlow { editingName && list.firstVisibleItemIndex > 0 && !list.isScrollInProgress }
            .collect { if (it) focus.clearFocus() }
    }
    val density = LocalDensity.current
    val ime = WindowInsets.ime
    // A short scroll on the cover can crop the caret without removing the
    // first row. Only a drag should end editing here, never resize or Tab.
    LaunchedEffect(list, focus, creating, density, ime) {
        if (!creating) return@LaunchedEffect
        val namePadding = with(density) { NamePadding.roundToPx() }
        list.interactionSource.interactions.collect { interaction ->
            if (interaction is DragInteraction.Stop && editingName) {
                snapshotFlow { list.isScrollInProgress }.first { !it }
                if (editingName && ime.getBottom(density) == 0 && list.firstVisibleItemScrollOffset > namePadding) {
                    focus.clearFocus()
                }
            }
        }
    }
    // The old IME inset can temporarily cover the entire pane during rotation.
    // Keep a row measured inside the clipped viewport, or the list will scroll
    // the focused field out of composition trying to fit its caret into 0 dp.
    BoxWithConstraints(Modifier.fillMaxSize().imePadding().clipToBounds().requiredHeightIn(min = 104.dp)) {
        val inline = creating && useInlineDraftActions()
        val scrollActions = !inline && maxHeight < 160.dp
        val nameMinHeight = if (inline) maxHeight else 0.dp
        Column(Modifier.fillMaxSize().padding(end = if (inline) DraftActionsWidth else 0.dp)) {
            LazyColumn(Modifier.weight(1f).paneContent(), state = list,
                contentPadding = PaddingValues(bottom = if (inline) 0.dp else 16.dp)) {
                item {
                    Box(Modifier.heightIn(min = nameMinHeight).onFocusChanged { editingName = it.hasFocus }.focusGroup(),
                        contentAlignment = Alignment.CenterStart) {
                        name()
                    }
                }
                // With enlarged type or a very narrow pane, a pinned footer can consume
                // the entire viewport. Keep both the field and its actions reachable.
                if (scrollActions) item(key = "actions") { footer() }
                conditions()
            }
            if (!inline && !scrollActions) Surface(tonalElevation = 3.dp) { footer() }
        }
        if (inline) {
            Box(Modifier.width(DraftActionsWidth).align(Alignment.CenterEnd).verticalScroll(rememberScrollState())) {
                footer()
            }
        }
    }
}

// Near the end of the form a temporarily taller viewport can clamp the first
// visible row. Keep the reader's anchor across those resizes, until they scroll.
@Composable
private fun rememberEditorListState(): LazyListState {
    val list = rememberBrowsingListState()
    LaunchedEffect(list) {
        var anchor: ScrollAnchor? = null
        var viewport = list.layoutInfo.viewportSize
        snapshotFlow {
            val info = list.layoutInfo
            val position = if (list.isScrollInProgress || info.totalItemsCount == 0) null
                else ScrollAnchor(null, list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
            info.viewportSize to position
        }.collect { (size, current) ->
            val saved = anchor
            if (size == viewport || current == null || saved == null) {
                anchor = current
            } else if (list.canScrollForward && current != saved) {
                list.scrollToItem(saved.index, saved.offset)
            }
            viewport = size
        }
    }
    return list
}

@Composable
internal fun ViewEditorFooter(count: String, actions: @Composable FlowRowScope.() -> Unit) {
    BoxWithConstraints(Modifier.paneContent().padding(horizontal = 16.dp, vertical = 8.dp)) {
        if (maxWidth >= 520.dp && androidx.compose.ui.platform.LocalDensity.current.fontScale <= 1.1f) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(count, Modifier.widthIn(max = 184.dp), style = MaterialTheme.typography.bodyMedium)
                CommitActions(Modifier.weight(1f), gap = 24.dp, content = actions)
            }
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(count, style = MaterialTheme.typography.bodyMedium)
                CommitActions(gap = 24.dp, content = actions)
            }
        }
    }
}

@Composable private fun DateBoundary(label: Int, value: Long?, end: Boolean, changed: (Long?) -> Unit) {
    var picking by rememberSaveable(label) { mutableStateOf(false) }
    ValueRow(stringResource(label), value?.let(::date) ?: stringResource(R.string.any), compact = true) { picking = true }
    if (value != null) ContentTextButton(onClick = { changed(null) }) { Text(stringResource(R.string.any)) }
    if (picking) {
        // Material's picker uses UTC date labels; convert the chosen date to this Device's boundaries.
        val initial = value?.let { java.time.Instant.ofEpochMilli(it).atZone(ZoneId.systemDefault()).toLocalDate().atStartOfDay(java.time.ZoneOffset.UTC).toInstant().toEpochMilli() }
        val picker = rememberDatePickerState(initialSelectedDateMillis = initial, selectableDates = object : SelectableDates {
            override fun isSelectableDate(utcTimeMillis: Long) = utcTimeMillis >= 0
            override fun isSelectableYear(year: Int) = year >= 1970
        })
        DatePickerDialog(onDismissRequest = { picking = false }, dismissButton = { PodListTextButton(onClick = { picking = false }) { Text(stringResource(R.string.cancel)) } }, confirmButton = {
            PodListTextButton(enabled = picker.selectedDateMillis != null, onClick = {
                picker.selectedDateMillis?.let { millis ->
                    val day = java.time.Instant.ofEpochMilli(millis).atZone(java.time.ZoneOffset.UTC).toLocalDate()
                    changed((if (end) day.plusDays(1) else day).atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli() - if (end) 1 else 0)
                }
                picking = false
            }) { Text(stringResource(R.string.m4_done)) }
        }) { DatePicker(picker) }
    }
}

@Composable
internal fun viewNameProblem(problem: Names.Problem, name: String, taken: List<String> = emptyList()): String =
    stringResource(if (problem == Names.Problem.Empty) R.string.m4_view_name_error else R.string.view_name_duplicate, Names.match(name, taken) ?: name.trim())
