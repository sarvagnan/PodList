package app.podlist

import android.Manifest
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.net.toUri
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.material3.*
import androidx.compose.ui.res.stringResource

internal sealed interface IncomingContent {
    data class Feed(val address: String) : IncomingContent
    data class Opml(val uri: Uri) : IncomingContent
}

internal fun incomingContent(intent: Intent): IncomingContent? {
    if (intent.action !in listOf(Intent.ACTION_SEND, Intent.ACTION_VIEW)) return null
    val stream = if (intent.action == Intent.ACTION_SEND) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java) else intent.data
    if (stream?.scheme in listOf("content", "file")) return IncomingContent.Opml(stream!!)
    val address = (if (intent.action == Intent.ACTION_SEND) intent.getStringExtra(Intent.EXTRA_TEXT) else intent.dataString)?.trim() ?: return null
    val uri = address.toUri()
    return if (uri.scheme in listOf("http", "https") && !uri.host.isNullOrBlank()) IncomingContent.Feed(address) else null
}

@Composable
internal fun LocalNetworkPermission(model: AppModel) {
    val request by model.localNetworkRequest.collectAsStateWithLifecycle()
    val activity = LocalActivity.current ?: return
    // Android says this from the first refusal until the last one it asks for.
    fun refusedOnce() = activity.shouldShowRequestPermissionRationale(Manifest.permission.ACCESS_LOCAL_NETWORK)
    var settings by rememberSaveable { mutableStateOf(false) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        val final = !granted && model.localNetworkRefusedForGood(asksAgain = refusedOnce())
        if (granted) model.localNetworkMayBeAllowed()
        else if (settings && final) activity.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", activity.packageName, null)))
    }
    LaunchedEffect(request) {
        val fromButton = request?.take() ?: return@LaunchedEffect
        model.localNetworkRequest.compareAndSet(request, null)
        // Someone who refuses in the dialog that opens now doesn't want to see Settings next.
        settings = fromButton && !refusedOnce()
        launcher.launch(Manifest.permission.ACCESS_LOCAL_NETWORK)
    }
}

@Composable
internal fun DownloadNotificationPermission(model: AppModel) {
    val request by model.downloadNotificationRequest.collectAsStateWithLifecycle()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    var explaining by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(request) {
        if (request?.take() != null) {
            model.downloadNotificationRequest.compareAndSet(request, null)
            explaining = true
        }
    }
    if (explaining) AlertDialog(
        onDismissRequest = { explaining = false },
        title = { Text(stringResource(R.string.download_notification_title)) },
        text = { Text(stringResource(R.string.download_notification_reason)) },
        confirmButton = { PodListTextButton(onClick = { explaining = false; launcher.launch(Manifest.permission.POST_NOTIFICATIONS) }) { Text(stringResource(R.string.continue_action)) } },
        dismissButton = { PodListTextButton(onClick = { explaining = false }) { Text(stringResource(R.string.bring_over_not_now)) } }
    )
}
