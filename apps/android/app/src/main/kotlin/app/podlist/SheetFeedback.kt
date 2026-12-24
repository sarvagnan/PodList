@file:OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
package app.podlist

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.flow.first
import java.util.UUID

internal fun syncNoticeResource(status: SyncStatus, failure: Int): Int? = when (status) {
    SyncStatus.Offline -> R.string.offline
    SyncStatus.Error, SyncStatus.UpdateRequired -> failure
    SyncStatus.Loading, SyncStatus.Ready -> null
}

internal fun syncActionResource(notice: Int?, retry: Int): Int =
    if (notice == R.string.sync_local_network) R.string.local_network_allow else retry

private class SyncNotice(override val message: String, override val actionLabel: String) : SnackbarVisuals {
    override val duration = SnackbarDuration.Long
    override val withDismissAction = false
}

// One window owns connectivity feedback. A status change cancels a queued
// or visible notice without resizing a pane or dismissing a different message.
@Composable
internal fun SyncFeedback(feedback: SheetFeedback, resource: Int?, retry: () -> Unit) {
    val text = resource?.let { stringResource(it) }
    val action = stringResource(syncActionResource(resource, R.string.retry))
    val currentRetry by rememberUpdatedState(retry)
    LaunchedEffect(feedback, text, action) {
        if (text == null) return@LaunchedEffect
        snapshotFlow { feedback.openSheets }.first { it == 0 }
        val result = feedback.snackbar.showSnackbar(SyncNotice(text, action))
        if (result == SnackbarResult.ActionPerformed) currentRetry()
    }
}

@Stable
internal class SheetFeedback(val snackbar: SnackbarHostState, private val sheetChanged: (String?) -> Unit = {}) {
    val sheets = mutableStateListOf<SheetSnackbar>()
    // During a pane transition both outgoing and incoming settings may be composed.
    val settingsHosts = mutableStateListOf<Any>()
    val windowOwnsFeedback get() = openSheets == 0 && settingsHosts.isEmpty()
    val openSheets get() = sheets.size
    val showingSyncNotice get() = snackbar.currentSnackbarData?.visuals is SyncNotice
    val visibleSnackbar get() = sheets.lastOrNull()?.snackbar ?: snackbar

    fun open(sheet: SheetSnackbar) {
        // An earlier screen's Undo must never migrate into a newly opened modal.
        visibleSnackbar.currentSnackbarData?.dismiss()
        sheets += sheet
        sheetChanged(sheet.id)
    }

    fun close(sheet: SheetSnackbar) {
        sheet.snackbar.currentSnackbarData?.dismiss()
        sheets -= sheet
        sheetChanged(sheets.lastOrNull()?.id)
    }

    suspend fun show(message: AppMessage, text: String, actionLabel: String?): SnackbarResult {
        val local = sheets.lastOrNull { it.id == message.feedbackSheet }
        // Global/background results, including results from an already closed sheet, wait for
        // the modal stack to close. New sheet actions have their own host and cannot be blocked
        // by an earlier global result (the caller collects latest messages).
        if (local == null) snapshotFlow { openSheets }.first { it == 0 }
        // Time-sensitive Undo and action messages take precedence over sync status.
        if (local == null) snackbar.currentSnackbarData?.takeIf { it.visuals is SyncNotice }?.dismiss()
        return (local?.snackbar ?: snackbar).showSnackbar(text, actionLabel = actionLabel, duration = SnackbarDuration.Long)
    }
}

internal class SheetSnackbar(val id: String = UUID.randomUUID().toString(), val snackbar: SnackbarHostState = SnackbarHostState())
internal val LocalSheetSnackbar = staticCompositionLocalOf<SheetSnackbar?> { null }

internal val LocalSheetFeedback = staticCompositionLocalOf<SheetFeedback?> { null }

// The Add sheet lives above both panes, while Sleep lives inside the player.
// Track the actual content bounds so rail width, RTL and book hinges are respected.
internal data class SheetPane(val left: Dp, val width: Dp) {
    fun offsetIn(window: Dp): Dp = left + (width - window) / 2
}

internal val LocalSheetPane = staticCompositionLocalOf<MutableState<SheetPane?>?> { null }

@Composable
internal fun Modifier.sheetPane(): Modifier {
    val pane = LocalSheetPane.current ?: return this
    val density = LocalDensity.current
    DisposableEffect(pane) { onDispose { pane.value = null } }
    return onGloballyPositioned { coordinates ->
        with(density) {
            pane.value = SheetPane(coordinates.positionInWindow().x.toDp(), coordinates.size.width.toDp())
        }
    }
}

@Composable
internal fun FeedbackSheet(
    modifier: Modifier = Modifier,
    onDismissRequest: () -> Unit,
    dragHandle: @Composable (() -> Unit)? = { BottomSheetDefaults.DragHandle() },
    content: @Composable ColumnScope.() -> Unit
) {
    val feedback = LocalSheetFeedback.current
    val local = remember { SheetSnackbar() }
    DisposableEffect(feedback, local) {
        feedback?.open(local)
        onDispose { feedback?.close(local) }
    }
    val window = with(LocalDensity.current) { LocalWindowInfo.current.containerSize.width.toDp() }
    val pane = LocalSheetPane.current?.value?.takeIf {
        window >= 600.dp && it.width >= 320.dp && it.left >= 0.dp && it.left + it.width <= window + 1.dp
    }
    // Keep the sheet inside the source pane, including either side of a book hinge.
    val sheetWidth = pane?.let { (it.width - 32.dp).coerceIn(320.dp, 640.dp) } ?: 640.dp
    val sheetState = rememberBottomSheetState(
        initialValue = SheetValue.Hidden,
        enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded)
    )
    ModalBottomSheet(modifier = modifier.absoluteOffset(x = pane?.offsetIn(window) ?: 0.dp),
        sheetMaxWidth = sheetWidth, onDismissRequest = onDismissRequest, sheetState = sheetState, dragHandle = dragHandle) {
        CompositionLocalProvider(LocalSheetSnackbar provides local) {
            content()
        }
    }
}

@Composable
internal fun FeedbackSnackbarHost(snackbar: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(snackbar, modifier.padding(horizontal = 16.dp, vertical = 8.dp)) { data ->
        val label = data.visuals.actionLabel
        Snackbar(modifier = Modifier.testTag("feedback-snackbar"), action = if (label != null) ({
            ContentTextButton(onClick = data::performAction, colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.inversePrimary)) { Text(label) }
        }) else null) { Text(data.visuals.message) }
    }
}

internal fun Modifier.errorAnnouncement(): Modifier = semantics { liveRegion = LiveRegionMode.Polite }
