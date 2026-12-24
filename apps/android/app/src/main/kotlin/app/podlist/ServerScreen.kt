package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.TextFieldValue
import kotlinx.coroutines.launch

@Composable
internal fun ServerScreen(model: AppModel, current: String?, connected: (() -> Unit)? = null, offer: @Composable () -> Unit = {}) {
    val draft by model.serverAddressDraft.collectAsStateWithLifecycle()
    val selection by model.serverAddressSelection.collectAsStateWithLifecycle()
    val input = draft ?: current.orEmpty()
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    val pairing = remember { TextFieldState() }
    val browser = androidx.compose.ui.platform.LocalUriHandler.current
    fun checkAddress() {
        focus.clearFocus()
        model.connect(input, pairing.text.toString()) { connected?.invoke() }
        pairing.clearText()
    }
    val snackbar = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val discarded = stringResource(R.string.draft_discarded)
    val undoLabel = stringResource(R.string.undo)
    val checking by model.connecting.collectAsStateWithLifecycle()
    val error by model.connectionError.collectAsStateWithLifecycle()
    DisposableEffect(model) { onDispose { model.flushDrafts(); model.forgetLocalNetworkStep() } }
    Column(Modifier.fillMaxSize().imePadding().verticalScroll(rememberScrollState())) {
        offer()
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            Text(stringResource(R.string.connect_help), style = MaterialTheme.typography.bodyLarge)
            ScanPairingCode(enabled = !checking) { origin, link ->
                pairing.clearText()
                model.setServerDraft(origin, "0,0")
                model.connect(origin, link) { connected?.invoke() }
            }
            var fieldValue by remember { mutableStateOf(TextFieldValue(input, draftSelection(selection, input.length))) }
            if (fieldValue.text != input) fieldValue = TextFieldValue(input, draftSelection(selection, input.length))
            OutlinedTextField(value = fieldValue, onValueChange = {
                    if (it.text.contains("#")) {
                        val link = it.text.trim()
                        pairing.setTextAndPlaceCursorAtEnd(link)
                        val origin = link.substringBefore("#").removeSuffix("/devices")
                        fieldValue = TextFieldValue(origin)
                        model.setServerDraft(origin, "0,0")
                    } else {
                        fieldValue = it
                        model.setServerDraft(it.text, "${it.selection.start},${it.selection.end}")
                    }
                    model.connectionError.value = null
                },
                label = { Text(stringResource(R.string.server_address)) },
                singleLine = true, enabled = !checking, isError = error != null,
                supportingText = { val problem = error; if (problem == null) Text(stringResource(R.string.server_example)) else InlineError(stringResource(when (problem) {
                    ConnectionError.Address -> if (BuildConfig.DEBUG) R.string.address_error_debug else R.string.address_error
                    ConnectionError.Pair -> R.string.pairing_error
                    ConnectionError.Offline -> R.string.offline_error
                    ConnectionError.LocalNetwork -> R.string.local_network_error
                    ConnectionError.Tls -> R.string.tls_error
                    ConnectionError.Server -> R.string.server_error
                    ConnectionError.Response -> R.string.response_error
                })) },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Go), keyboardActions = KeyboardActions(onGo = { if (!checking && input.isNotBlank()) checkAddress() }), modifier = Modifier.fillMaxWidth().focusedInput())
            if (error == ConnectionError.LocalNetwork) ContentTextButton(onClick = { model.askForLocalNetwork(settings = true) }) {
                Text(stringResource(R.string.local_network_allow))
            }
            OutlinedSecureTextField(state = pairing, label = { Text(stringResource(R.string.pairing_code)) },
                enabled = !checking, textObfuscationMode = TextObfuscationMode.Hidden,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
                onKeyboardAction = { if (!checking && input.isNotBlank()) checkAddress() },
                modifier = Modifier.fillMaxWidth().focusedInput())
            if (current != null) PodListTextButton(onClick = { model.devices(browser::openUri) }) { Text(stringResource(R.string.devices_panel)) }
            if (snackbar.currentSnackbarData != null) FeedbackSnackbarHost(snackbar)
            CommitActions(gap = 24.dp) {
                if (draft != null && draft != current.orEmpty()) PodListTextButton(onClick = { scope.launch {
                    val undo = model.discardServerDraft()
                    if (undo != null && snackbar.showSnackbar(discarded, undoLabel, duration = SnackbarDuration.Long) == SnackbarResult.ActionPerformed) undo()
                } }, enabled = !checking, modifier = Modifier.heightIn(min = 48.dp)) {
                    Text(stringResource(R.string.discard_draft))
                }
                CommitButton(onClick = ::checkAddress, enabled = !checking && input.isNotBlank()) {
                    Text(stringResource(if (checking) R.string.checking else R.string.connect))
                }
            }
            if (checking) LinearProgressIndicator(Modifier.fillMaxWidth().progressLabel(R.string.connect_to_server))
            Text(stringResource(R.string.server_scope), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            if (current != null && LocalSheetFeedback.current?.showingSyncNotice != true) {
                val status by model.status.collectAsStateWithLifecycle()
                val failure by model.syncFailureResource.collectAsStateWithLifecycle()
                syncNoticeResource(status, failure)?.let { message ->
                    Column {
                        Text(stringResource(message), style = MaterialTheme.typography.bodyMedium)
                        ContentTextButton(onClick = model::fixSync, enabled = !checking) { Text(stringResource(syncActionResource(message, R.string.retry_sync))) }
                    }
                }
            }
        }
    }
}
