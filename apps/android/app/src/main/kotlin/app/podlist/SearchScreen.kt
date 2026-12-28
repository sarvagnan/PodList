package app.podlist

import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import uniffi.podlist_core_ffi.coreMatchingPodcasts
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.*
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.unit.dp
import app.podlist.data.LocalDatabase
import app.podlist.data.Row
import app.podlist.data.searchPaged
import app.podlist.data.withPlaybackDurations
import app.podlist.domain.*
import kotlinx.coroutines.delay
import java.util.UUID
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.platform.LocalSoftwareKeyboardController

/** A changed query immediately drops its old actions. Refreshes for the same
 * query retain their results while the database evaluates a new revision.
 * [evaluate] can pass on its first rows, which show only until there is something better. */
@Composable
internal fun <T> rememberSearchRows(query: String?, revision: Long, submitted: Int,
    evaluate: suspend (early: (T) -> Unit) -> T): T? {
    var rows by remember(query) { mutableStateOf<T?>(null) }
    var previousQuery by remember { mutableStateOf(query) }
    var previousSubmit by remember { mutableIntStateOf(submitted) }
    val latest by rememberUpdatedState(revision)
    LaunchedEffect(query, submitted) {
        val debounce = query != null && query != previousQuery && submitted == previousSubmit
        previousQuery = query
        previousSubmit = submitted
        if (debounce) delay(150)
        // Playback and sync change the revision all the time. Finish a long search, then catch up.
        snapshotFlow { latest }.collect { rows = evaluate { if (rows == null) rows = it } }
    }
    return rows
}

@Composable
private fun PendingSearch() {
    // Most lookups finish in the debounce window plus a few frames.
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { delay(350); slow = true }
    Box(Modifier.fillMaxSize()) { if (slow) Loading() }
}

@Composable
internal fun SearchScreen(data: ScreenData, session: Session, open: (String) -> Unit, searchFocus: MutableState<Long?>) {
    val keyboard = LocalSoftwareKeyboardController.current
    val model = LocalAppModel.current
    val selection = LocalEpisodeSelection.current
    val browsing = LocalBrowsingState.current
    var text by rememberSaveable { mutableStateOf(browsing?.context?.searchText.orEmpty()) }
    val currentText by rememberUpdatedState(text)
    val drafts = LocalFormDrafts.current
    var naming by rememberSaveable { mutableStateOf(drafts.get("search-view/open") == "true") }
    var name by rememberDraftText("search-view/name")
    val nameProblem = remember(naming, text, name, data.state.views) {
        if (naming && text.isNotBlank()) ViewNames.validate(name, data.state.views) else null
    }
    var rejected by remember { mutableStateOf<Names.Problem?>(null) }
    LaunchedEffect(data.state.views) { rejected = null }
    val problem = nameProblem ?: rejected
    var saving by remember { mutableStateOf(false) }
    var submitted by remember { mutableIntStateOf(0) }
    LaunchedEffect(text, submitted) {
        if (browsing == null || browsing.context.searchText == text) return@LaunchedEffect
        if (text.isNotEmpty()) delay(150)
        browsing.context = browsing.context.copy(searchText = text)
    }
    DisposableEffect(browsing) {
        onDispose {
            if (browsing != null && browsing.context.searchText != currentText) {
                browsing.context = browsing.context.copy(searchText = currentText)
            }
        }
    }
    val normalizedQuery = remember(text) { text.takeUnless { it.isBlank() } }
    val search = remember(normalizedQuery) { View("search", "", ViewFilter(text = normalizedQuery), ViewSort.PublishedDesc, null) }
    val revision by model.revision.collectAsStateWithLifecycle()
    var searchLimit by remember(normalizedQuery) { mutableIntStateOf(DefaultEpisodePageSize) }
    val paged = rememberSearchRows(normalizedQuery, revision, submitted + searchLimit) { early ->
        readList(early) { read, first ->
            fun LocalDatabase.PagedRows.measured() = copy(rows = session.db.withPlaybackDurations(rows))
            session.db.searchPaged(normalizedQuery, System.currentTimeMillis(), searchLimit, read) { first(it.measured()) }.measured()
        }
    }
    val podcasts = remember(normalizedQuery, data.activeSubscriptions) {
        val subscriptions = data.activeSubscriptions
        if (normalizedQuery == null) emptyList() else
            coreMatchingPodcasts(normalizedQuery, subscriptions.map { it["title"] as String }).map { subscriptions[it] }
    }
    val rows = paged?.rows
    val totalCount = paged?.totalCount ?: 0
    fun saveView() {
        if (problem != null || saving || text.isBlank()) return
        val id = UUID.randomUUID().toString()
        val submittedDraft = drafts.snapshot("search-view/")
        val view = search.copy(id = id, name = name.trim())
        saving = true
        model.afterDraftsSaved(drafts, failed = { saving = false }) {
            model.saveNamedView(view, message = R.string.view_created, failed = { saving = false }) { error ->
                saving = false; rejected = error
                if (error == null && drafts.clearIfUnchanged("search-view/", submittedDraft)) { naming = false; open("view:$id") }
            }
        }
    }
    Column(Modifier.fillMaxSize().imePadding()) {
        LibrarySearchField(text, saving, searchFocus, onSubmit = { submitted++; keyboard?.hide() }) {
            text = it
            selection?.ids = emptySet()
        }
        if (naming && text.isNotBlank()) Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            var nameValue by rememberFieldValue(name)
            OutlinedTextField(nameValue, { if (!saving) { nameValue = it; name = it.text; rejected = null } },
                label = { Text(stringResource(R.string.m4_name)) }, singleLine = true, readOnly = saving,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { saveView() }),
                modifier = Modifier.fillMaxWidth().focusedInput(), isError = problem != null,
                supportingText = problem?.let { error -> ({ InlineError(viewNameProblem(error, name, data.state.views.map { it.name }), Modifier) }) })
            CommitActions {
                PodListTextButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !saving, onClick = { drafts.clear("search-view/"); naming = false }) { Text(stringResource(R.string.cancel)) }
                CommitButton(enabled = text.isNotBlank() && problem == null && !saving, onClick = ::saveView) { Text(stringResource(R.string.create_view)) }
            }
        } else if (text.isNotBlank()) ContentTextButton(modifier = Modifier.padding(horizontal = 16.dp), enabled = rows != null, onClick = { drafts.put("search-view/open", "true"); naming = true; if (name.isEmpty()) name = text }) { Text(stringResource(R.string.m4_save_as_view)) }
        if (podcasts.isNotEmpty() && !naming) {
            LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(podcasts, key = { it["id"] as String }) { podcast ->
                    val id = podcast["id"] as String
                    OutlinedButton(onClick = { keyboard?.hide(); open("subscription:$id") }) {
                        ArtworkImage(session, podcast["artwork_url"] as? String, 32.dp,
                            placeholderTitle = podcast["title"] as String, subscriptionId = id)
                        Spacer(Modifier.width(8.dp))
                        Text(podcast["title"] as String)
                    }
                }
            }
        }
        paged?.let { Text(episodeCountLabel(totalCount, it.partial), Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = ListHeaderGap), style = MaterialTheme.typography.titleSmall) }
        if (rows == null) PendingSearch()
        else if (data.activeSubscriptions.isEmpty() && rows.isEmpty()) EmptyState(R.string.no_subscriptions, R.string.add_podcasts) { open("add-podcasts") }
        else if (rows.isEmpty() && podcasts.isNotEmpty()) return@Column
        else if (rows.isEmpty()) EmptyState(R.string.no_search_matches, R.string.clear_search, actionEnabled = !saving) { text = "" }
        else EpisodeList(
            rows,
            data,
            session,
            open,
            R.string.no_search_matches,
            hasMore = rows.size < totalCount,
            onLoadMore = { searchLimit += DefaultEpisodePageSize },
            partial = paged.partial,
        )
    }
}

@Composable
internal fun LibrarySearchField(text: String, saving: Boolean, searchFocus: MutableState<Long?>,
                                onSubmit: () -> Unit, onChange: (String) -> Unit) {
    var value by rememberFieldValue(text)
    OutlinedTextField(value, {
        if (!saving) {
            value = it
            onChange(it.text)
        }
    }, label = { Text(stringResource(R.string.m4_search_library)) }, singleLine = true, readOnly = saving,
        trailingIcon = {
            if (text.isNotEmpty() && !saving) ActionIcon(R.drawable.ic_close, stringResource(R.string.clear_search)) { onChange("") }
        },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        keyboardActions = KeyboardActions(onSearch = { onSubmit() }),
        modifier = Modifier.fillMaxWidth().padding(16.dp).focusedInput(once = true, focusRequest = searchFocus) {
            // Only an explicit Search action starts a replacement. A tap or passive return keeps the caret.
            value = value.copy(selection = TextRange(0, value.text.length), composition = null)
        })
}
