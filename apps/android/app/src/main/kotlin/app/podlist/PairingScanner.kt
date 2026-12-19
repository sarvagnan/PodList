package app.podlist

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.CameraState
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.lifecycle.Observer
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BinaryBitmap
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.nio.ByteBuffer
import java.util.concurrent.Executors

/** CameraX's Y plane has one byte per pixel but rows can include padding. QR decoding
 * handles rotation. Only the luminance plane is read, and no frames are saved. */
internal class PairingDecoder {
    private val reader = QRCodeReader()
    private var pixels = ByteArray(0)

    fun decode(y: ByteBuffer, width: Int, height: Int, stride: Int): String? {
        if (pixels.size != width * height) pixels = ByteArray(width * height)
        val start = y.position()
        for (row in 0 until height) {
            y.position(start + row * stride)
            y.get(pixels, row * width, width)
        }
        val source = PlanarYUVLuminanceSource(pixels, width, height, 0, 0, width, height, false)
        return try {
            reader.decode(BinaryBitmap(HybridBinarizer(source))).text
        } catch (_: ReaderException) {
            null // Normal while aiming the camera.
        } finally { reader.reset() }
    }
}

@Composable
internal fun ScanPairingCode(
    enabled: Boolean,
    camera: @Composable (Modifier, (String?) -> Unit) -> Unit = { modifier, callback -> PairingCamera(modifier, callback) },
    onConfirm: (String, String) -> Unit
) {
    val context = LocalContext.current
    val focus = LocalFocusManager.current
    var scanning by remember { mutableStateOf(false) }
    var problem by remember { mutableIntStateOf(0) }
    var result by remember { mutableStateOf<String?>(null) }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        if (granted) scanning = true else problem = R.string.scan_permission
    }
    PodListFilledTonalButton(onClick = {
        focus.clearFocus()
        problem = 0
        if (context.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) scanning = true
        else permission.launch(Manifest.permission.CAMERA)
    }, enabled = enabled, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)) {
        Text(stringResource(R.string.scan_pairing))
    }
    if (problem != 0) InlineError(stringResource(problem))
    if (scanning) {
        Dialog(onDismissRequest = { scanning = false }) {
            Surface(shape = MaterialTheme.shapes.extraLarge) {
                Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Text(stringResource(R.string.scan_aim), style = MaterialTheme.typography.titleMedium)
                    camera(Modifier.fillMaxWidth().weight(1f, fill = false).aspectRatio(1f)) { raw ->
                        scanning = false
                        when {
                            raw == null -> problem = R.string.scan_camera_error
                            PairingLink.parse(raw) == null -> problem = R.string.scan_invalid
                            else -> result = raw
                        }
                    }
                    PodListTextButton(onClick = { scanning = false }) { Text(stringResource(R.string.cancel)) }
                }
            }
        }
    }
    result?.let { raw ->
        val link = PairingLink.parse(raw) ?: return@let
        ConfirmPairing(link.origin, onDismiss = { result = null }, onConfirm = {
            result = null
            onConfirm(link.origin, raw)
        })
    }
}

@Composable
internal fun ConfirmPairing(origin: String, onDismiss: () -> Unit, onConfirm: () -> Unit) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.scan_confirm)) },
        text = { Column(Modifier.verticalScroll(rememberScrollState())) {
            Text(origin, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(12.dp))
            Text(stringResource(R.string.scan_verify))
        } },
        confirmButton = { PodListTextButton(onClick = onConfirm) { Text(stringResource(R.string.scan_connect)) } },
        dismissButton = { PodListTextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) } }
    )
}

@Composable
private fun PairingCamera(modifier: Modifier, onResult: (String?) -> Unit) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val callback by rememberUpdatedState(onResult)
    val view = remember(context) {
        PreviewView(context).apply { implementationMode = PreviewView.ImplementationMode.COMPATIBLE }
    }
    AndroidView(factory = { view }, modifier = modifier)
    DisposableEffect(owner, view) {
        val main = context.mainExecutor
        val executor = Executors.newSingleThreadExecutor()
        val decoder = PairingDecoder()
        val preview = Preview.Builder().build().also { it.setSurfaceProvider(view.surfaceProvider) }
        val analysis = ImageAnalysis.Builder()
            .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
        var provider: ProcessCameraProvider? = null
        var camera: androidx.camera.core.Camera? = null
        var active = true
        fun finish(value: String?) {
            if (!active) return
            active = false
            callback(value)
        }
        val observer = Observer<CameraState> { if (it.error != null) finish(null) }
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (!active) return@addListener
            try {
                val cameras = future.get()
                provider = cameras
                val selector = if (cameras.hasCamera(CameraSelector.DEFAULT_BACK_CAMERA))
                    CameraSelector.DEFAULT_BACK_CAMERA else CameraSelector.DEFAULT_FRONT_CAMERA
                analysis.setAnalyzer(executor) { image ->
                    try {
                        val y = image.planes[0]
                        val raw = decoder.decode(y.buffer, image.width, image.height, y.rowStride)
                        if (raw != null) main.execute { finish(raw) }
                    } finally { image.close() }
                }
                camera = cameras.bindToLifecycle(owner, selector, preview, analysis)
                camera.cameraInfo.cameraState.observe(owner, observer)
            } catch (_: Exception) { finish(null) }
        }, main)
        onDispose {
            active = false
            camera?.cameraInfo?.cameraState?.removeObserver(observer)
            analysis.clearAnalyzer()
            provider?.unbind(preview, analysis)
            executor.shutdown()
        }
    }
}
