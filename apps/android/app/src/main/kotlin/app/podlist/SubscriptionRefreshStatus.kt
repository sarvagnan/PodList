package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import app.podlist.data.PublisherRefreshFailed
import app.podlist.data.Row
import app.podlist.data.SubscriptionNotFound
import app.podlist.data.SyncCompatibilityFailure

@Composable
internal fun SubscriptionRefreshStatus(subscription: Row, session: Session, onRefresh: () -> Unit = {}) {
    val recordedFailure = session.source.server == null && ((subscription["refresh_failures"] as? Number)?.toInt() ?: 0) > 0
    val subId = subscription["id"] as String
    val stateHolder = session.feedRefresh.state.collectAsStateWithLifecycle()
    val result by remember(stateHolder, subId) {
        derivedStateOf {
            (stateHolder.value as? FeedRefreshState.Finished)?.takeIf { it.target == FeedRefreshTarget.Podcast(subId) }
        }
    }
    val failure = result?.takeUnless { it.succeeded }
    if (failure == null && (!recordedFailure || result?.succeeded == true)) return
    val state = stateHolder.value
    val target = FeedRefreshTarget.Podcast(subId)
    val model = LocalAppModel.current
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp)) {
        if (failure != null) FeedRefreshErrors(failure)
        else InlineError(stringResource(R.string.refresh_failed))
        (subscription["refreshed_at"] as? Number)?.toLong()?.let { Text(stringResource(R.string.refreshed_at, dateTime(it)), style = MaterialTheme.typography.bodySmall) }
        ContentTextButton(enabled = state !is FeedRefreshState.Refreshing && failure?.refreshError !is SubscriptionNotFound,
            onClick = { onRefresh(); model.refreshFeeds(session, target) }) {
            Text(stringResource(if ((state as? FeedRefreshState.Refreshing)?.target == target) R.string.refreshing_podcast else R.string.retry_refresh))
        }
    }
}

@Composable
internal fun FeedRefreshErrors(result: FeedRefreshState.Finished) {
    val summary = result.summary
    if (summary != null && summary.failed > 0) {
        InlineError(pluralStringResource(R.plurals.refresh_feeds_partial, summary.checked, summary.failed, summary.checked))
    }
    result.refreshError?.let { error ->
        val resource = when {
            error is SubscriptionNotFound -> R.string.refresh_subscription_missing
            error is PublisherRefreshFailed -> R.string.refresh_publisher_failed
            result.target == FeedRefreshTarget.All -> R.string.refresh_feeds_failed
            else -> R.string.refresh_failed
        }
        InlineError(stringResource(resource))
    }
    result.syncError?.let { error ->
        val resource = when (error) {
            is SyncCompatibilityFailure -> if (error._tag == "UpdateRequired") R.string.sync_update_required else R.string.sync_server_update_required
            else -> R.string.refresh_feeds_sync_failed
        }
        InlineError(stringResource(resource))
    }
}

@Composable
internal fun UndoAction() {
    val model = LocalAppModel.current
    val undo by model.latestUndo.collectAsStateWithLifecycle()
    val redo by model.latestRedo.collectAsStateWithLifecycle()
    val undoDescription by model.undoDescription.collectAsStateWithLifecycle()
    val redoDescription by model.redoDescription.collectAsStateWithLifecycle()
    val snackbar = LocalSheetFeedback.current?.visibleSnackbar?.currentSnackbarData?.visuals?.actionLabel
    HistoryButton(
        undo.takeUnless { snackbar == stringResource(R.string.undo) }, undoDescription,
        redo.takeUnless { snackbar == stringResource(R.string.m4_redo) }, redoDescription,
    )
}

@Composable
internal fun HistoryButton(undo: (() -> Unit)?, undoDescription: AppMessage?, redo: (() -> Unit)?, redoDescription: AppMessage?) {
    // Keep one toolbar slot. The snackbar owns its action until it disappears.
    if (undo == null && redo == null) {
        Spacer(Modifier.size(48.dp).clearAndSetSemantics {})
        return
    }
    val undoLabel = when (undoDescription?.resource) {
        null -> stringResource(R.string.undo)
        R.string.setting_changed_to -> undoDescription.previousSettingValue?.let {
            stringResource(R.string.undo_setting_to, undoDescription.formatArgs.first(), it)
        } ?: stringResource(R.string.undo_specific, appMessageText(undoDescription))
        R.string.playlist_created -> stringResource(R.string.undo_create_playlist, *undoDescription.formatArgs.toTypedArray())
        else -> stringResource(R.string.undo_specific, appMessageText(undoDescription))
    }
    val redoLabel = when (redoDescription?.resource) {
        null -> stringResource(R.string.m4_redo)
        R.string.setting_changed_to -> stringResource(R.string.redo_setting_to, *redoDescription.formatArgs.toTypedArray())
        R.string.playlist_created -> stringResource(R.string.redo_create_playlist, *redoDescription.formatArgs.toTypedArray())
        else -> stringResource(R.string.redo_specific, appMessageText(redoDescription))
    }
    when {
        undo != null && redo != null -> Box {
            var expanded by remember { mutableStateOf(false) }
            ActionIcon(R.drawable.ic_edit_history, stringResource(R.string.edit_history)) { expanded = true }
            PodListDropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
                DropdownMenuItem(text = { Text(undoLabel) }, onClick = { expanded = false; undo() })
                DropdownMenuItem(text = { Text(redoLabel) }, onClick = { expanded = false; redo() })
            }
        }
        undo != null -> ActionIcon(R.drawable.ic_undo, undoLabel, action = undo)
        redo != null -> ActionIcon(R.drawable.ic_redo, redoLabel, action = redo)
    }
}

@Composable
internal fun appMessageText(message: AppMessage): String = message.quantity?.let {
    androidx.compose.ui.res.pluralStringResource(message.resource, it, *message.formatArgs.toTypedArray())
} ?: stringResource(message.resource, *message.formatArgs.toTypedArray())
