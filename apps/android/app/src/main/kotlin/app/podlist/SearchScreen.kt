package app.podlist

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
import app.podlist.data.Row
import app.podlist.domain.*
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.util.UUID
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.platform.LocalSoftwareKeyboardController

@Composable
internal fun SearchScreen(data: ScreenData, session: Session, open: (String) -> Unit) {
    val keyboard = LocalSoftwareKeyboardController.current
    val model = LocalAppModel.current
    val selection = LocalEpisodeSelection.current
    val browsing = LocalBrowsingState.current
    var text by rememberSaveable { mutableStateOf(browsing?.context?.searchText.orEmpty()) }
    val currentText by rememberUpdatedState(text)
    var rows by remember { mutableStateOf<List<Row>?>(null) }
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
    var lastEvaluatedQuery by remember { mutableStateOf<String?>(normalizedQuery) }
    var lastSubmitted by remember { mutableIntStateOf(submitted) }
    LaunchedEffect(normalizedQuery, revision, submitted) {
        val queryChanged = normalizedQuery != lastEvaluatedQuery
        val submitTriggered = submitted != lastSubmitted
        lastEvaluatedQuery = normalizedQuery
        lastSubmitted = submitted
        if (queryChanged && !submitTriggered && normalizedQuery != null) {
            delay(150)
        }
        rows = withContext(Dispatchers.IO) { session.db.evaluate(search, System.currentTimeMillis()) }
    }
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
        var fieldValue by rememberFieldValue(text)
        OutlinedTextField(fieldValue, { if (!saving) { fieldValue = it; text = it.text }; selection?.ids = emptySet() }, label = { Text(stringResource(R.string.m4_search_library)) }, singleLine = true, readOnly = saving, trailingIcon = { if (text.isNotEmpty() && !saving) ActionIcon(R.drawable.ic_close, stringResource(R.string.clear_search)) { text = ""; selection?.ids = emptySet() } }, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search), keyboardActions = KeyboardActions(onSearch = { submitted++; keyboard?.hide() }), modifier = Modifier.fillMaxWidth().padding(16.dp).then(FocusedInputModifier(once = true)))
        if (naming && text.isNotBlank()) Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            var nameValue by rememberFieldValue(name)
            OutlinedTextField(nameValue, { if (!saving) { nameValue = it; name = it.text; rejected = null } },
                label = { Text(stringResource(R.string.m4_name)) }, singleLine = true, readOnly = saving,
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done), keyboardActions = KeyboardActions(onDone = { saveView() }),
                modifier = Modifier.fillMaxWidth().then(FocusedInputModifier()), isError = problem != null,
                supportingText = problem?.let { error -> ({ InlineError(viewNameProblem(error, name, data.state.views.map { it.name }), Modifier) }) })
            CommitActions {
                TextButton(modifier = Modifier.heightIn(min = 48.dp), enabled = !saving, onClick = { drafts.clear("search-view/"); naming = false }) { Text(stringResource(R.string.cancel)) }
                CommitButton(enabled = text.isNotBlank() && problem == null && !saving, onClick = ::saveView) { Text(stringResource(R.string.create_view)) }
            }
        } else if (text.isNotBlank()) ContentTextButton(modifier = Modifier.padding(horizontal = 16.dp), enabled = rows != null, onClick = { drafts.put("search-view/open", "true"); naming = true; if (name.isEmpty()) name = text }) { Text(stringResource(R.string.m4_save_as_view)) }
        rows?.let { Text(pluralStringResource(R.plurals.episode_count, it.size, it.size), Modifier.padding(start = 16.dp, end = 16.dp, top = 8.dp, bottom = ListHeaderGap), style = MaterialTheme.typography.titleSmall) }
        if (rows == null) Loading()
        else if (data.activeSubscriptions.isEmpty() && rows!!.isEmpty()) EmptyState(R.string.no_subscriptions, R.string.add_podcasts) { open("add-podcasts") }
        else if (rows!!.isEmpty()) EmptyState(R.string.no_search_matches, R.string.clear_search, actionEnabled = !saving) { text = "" }
        else EpisodeList(rows!!, data, session, open, R.string.no_search_matches)
    }
}
