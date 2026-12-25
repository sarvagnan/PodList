package app.podlist

import android.os.Bundle
import app.podlist.data.DraftCheckpoint
import android.content.Intent
import android.view.KeyEvent
import android.view.KeyboardShortcutGroup
import android.view.KeyboardShortcutInfo
import android.view.Menu
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.SystemBarStyle
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import androidx.compose.ui.graphics.lerp
import android.app.UiModeManager
import androidx.core.graphics.drawable.toDrawable
import androidx.core.content.ContextCompat
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb

internal data class AppShortcut(val label: Int, val keyCode: Int, val keys: String, val shift: Boolean = false) {
    val modifiers get() = KeyEvent.META_CTRL_ON or if (shift) KeyEvent.META_SHIFT_ON else 0
}

internal val appShortcuts = listOf(
    AppShortcut(R.string.m4_search_library, KeyEvent.KEYCODE_F, "Ctrl+F"),
    AppShortcut(R.string.toggle_playback, KeyEvent.KEYCODE_P, "Ctrl+P"),
    AppShortcut(R.string.select_all, KeyEvent.KEYCODE_A, "Ctrl+A"),
    AppShortcut(R.string.undo, KeyEvent.KEYCODE_Z, "Ctrl+Z"),
    AppShortcut(R.string.m4_redo, KeyEvent.KEYCODE_Z, "Ctrl+Shift+Z", shift = true),
)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val model = (application as PodListApplication).model
        savedInstanceState?.getBundle(DraftStateKey)?.let { saved ->
            if (saved.getString("process") != DraftProcess) {
                saved.getBundle("server")?.let(::readDraftCheckpoint)?.let(model::restoreServerDraft)
                saved.getBundle("drafts")?.let { drafts ->
                    model.restoreDraftCheckpoints(drafts.keySet().mapNotNull { key ->
                        drafts.getBundle(key)?.let(::readDraftCheckpoint)?.let { key to it }
                    }.toMap())
                }
            }
        }
        if (savedInstanceState == null) handleIncoming(intent)
        setContent {
            val appearance by model.appearance.collectAsStateWithLifecycle()
            val trueBlack by model.trueBlack.collectAsStateWithLifecycle()
            val dark = appearance.isDark(isSystemInDarkTheme())
            SideEffect {
                // uiMode is handled in place. Refresh the native window too; the persisted
                // application night mode still supplies the matching splash on the next launch.
                window.setBackgroundDrawable(
                    (if (!dark) LightColors else if (trueBlack) BlackColors else DarkColors).background.toArgb().toDrawable())
                // Remembered by the system for the next cold start. Its light variant is unchanged.
                if (!model.starting.value && splashBlack != trueBlack) {
                    splashBlack = trueBlack
                    splashScreen.setSplashScreenTheme(if (trueBlack) R.style.Theme_PodList_Black else android.content.res.Resources.ID_NULL)
                }
                val style = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT) { dark }
                enableEdgeToEdge(statusBarStyle = style, navigationBarStyle = style)
            }
            PodListTheme(appearance, trueBlack) { PodListShell(model) }
        }
    }

    private var splashBlack: Boolean? = null

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncoming(intent)
    }

    private fun handleIncoming(intent: Intent) {
        val model = (application as PodListApplication).model
        incomingContent(intent)?.let { model.incoming.value = app.podlist.domain.OneShotEvent(it) }
        intent.action?.removePrefix("app.podlist.OPEN_")?.takeIf { it in listOf("VIEWS", "PLAYLISTS", "LIBRARY") }?.let {
            (application as PodListApplication).model.shortcut.value = it
        }
    }

    // At the Activity, not a focusable root composable, which would make the whole screen one
    // screen reader item. This only sees keys nothing handled, so fields keep their own text undo.
    internal var activeSelection: EpisodeSelection? = null

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (keyCode == KeyEvent.KEYCODE_A && event.hasModifiers(KeyEvent.META_CTRL_ON)) {
            activeSelection?.takeIf { it.ids.isNotEmpty() && it.order.isNotEmpty() }?.let {
                it.ids = it.order.toSet()
                return true
            }
        }
        val model = (application as PodListApplication).model
        // Leave Space to the focused control. Ignore auto-repeat for toggles.
        if (event.hasModifiers(KeyEvent.META_CTRL_ON) && model.session.value != null) {
            when {
                keyCode == KeyEvent.KEYCODE_F && activeSelection?.ids.isNullOrEmpty() -> {
                    if (event.repeatCount == 0) model.requestReveal(Reveal("search"))
                    return true
                }
                keyCode == KeyEvent.KEYCODE_P && model.playback.value != null -> {
                    if (event.repeatCount == 0) model.togglePlayback()
                    return true
                }
            }
        }
        if (keyCode != KeyEvent.KEYCODE_Z || !event.isCtrlPressed) return super.onKeyDown(keyCode, event)
        if (event.isShiftPressed) model.redoEdit() else model.undoEdit()
        return true
    }

    // Settings and Android’s Meta+/ panel share the same commands.
    override fun onProvideKeyboardShortcuts(data: MutableList<KeyboardShortcutGroup>, menu: Menu?, deviceId: Int) {
        data += KeyboardShortcutGroup(getString(R.string.app_name), appShortcuts.map {
            KeyboardShortcutInfo(getString(it.label), it.keyCode, it.modifiers)
        })
        super.onProvideKeyboardShortcuts(data, menu, deviceId)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        val model = (application as PodListApplication).model
        val drafts = Bundle()
        model.draftCheckpoints().forEach { (origin, checkpoint) -> drafts.putBundle(origin, checkpoint.toBundle()) }
        outState.putBundle(DraftStateKey, Bundle().apply {
            putString("process", DraftProcess)
            putBundle("drafts", drafts)
            model.serverDraftCheckpoint()?.let { putBundle("server", it.toBundle()) }
        })
        super.onSaveInstanceState(outState)
    }

    override fun onStop() {
        (application as PodListApplication).model.flushDrafts()
        (application as PodListApplication).model.flushPlayback()
        // A rotation doesn't leave the screen.
        if (!isChangingConfigurations) (application as PodListApplication).model.onScreen(false)
        super.onStop()
    }

    override fun onStart() {
        super.onStart()
        (application as PodListApplication).model.onScreen(true)
        (application as PodListApplication).model.resumeSync()
        (application as PodListApplication).model.localNetworkMayBeAllowed()
    }
}

private const val DraftStateKey = "app.podlist.pendingDrafts"
private val DraftProcess = java.util.UUID.randomUUID().toString()

private fun DraftCheckpoint.toBundle() = Bundle().apply {
    putString("baseline", baseline)
    putString("revision", revision)
    putBundle("values", Bundle().apply { values.forEach { (key, text) -> putString(key, text) } })
}

private fun readDraftCheckpoint(bundle: Bundle): DraftCheckpoint? {
    val revision = bundle.getString("revision") ?: return null
    val values = bundle.getBundle("values") ?: return null
    return DraftCheckpoint(bundle.getString("baseline"), revision,
        values.keySet().mapNotNull { key -> values.getString(key)?.let { key to it } }.toMap())
}

// The subscribed state follows the selected app appearance too, rather than resource night mode.
@Immutable
internal data class SubscribedColors(val background: Color, val foreground: Color)
internal val LocalSubscribedColors = staticCompositionLocalOf { SubscribedColors(Color(0xff176b39), Color.White) }

// Tonal roles derived from the PodList blue seed. System fonts and independently toned dark roles.
private val LightColors = lightColorScheme(
    primary = Color(0xff2b50c8), onPrimary = Color.White,
    primaryContainer = Color(0xffdde1ff), onPrimaryContainer = Color(0xff001551),
    secondary = Color(0xff5a5d72), onSecondary = Color.White,
    secondaryContainer = Color(0xffdfe1f9), onSecondaryContainer = Color(0xff171b2c),
    tertiary = Color(0xff76546f), onTertiary = Color.White,
    tertiaryContainer = Color(0xffffd7f3), onTertiaryContainer = Color(0xff2d1229),
    background = Color(0xfffaf8ff), onBackground = Color(0xff1b1b21),
    surface = Color(0xfffaf8ff), onSurface = Color(0xff1b1b21),
    surfaceVariant = Color(0xffe3e1ec), onSurfaceVariant = Color(0xff46464f),
    surfaceDim = Color(0xffdbd9e2), surfaceBright = Color(0xfffaf8ff),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color(0xfff4f3fc),
    surfaceContainer = Color(0xffefedf7), surfaceContainerHigh = Color(0xffe9e7f1),
    surfaceContainerHighest = Color(0xffe3e1eb), surfaceTint = Color(0xff2b50c8),
    outlineVariant = Color(0xffc7c5d0), outline = Color(0xff777680),
    error = Color(0xffba1a1a), onError = Color.White,
    errorContainer = Color(0xffffdad6), onErrorContainer = Color(0xff410002),
    inverseSurface = Color(0xff303038), inverseOnSurface = Color(0xfff2f0fa), inversePrimary = Color(0xffb8c4ff),
    scrim = Color.Black
)
private val DarkColors = darkColorScheme(
    primary = Color(0xffb8c4ff), onPrimary = Color(0xff002781),
    primaryContainer = Color(0xff0b379f), onPrimaryContainer = Color(0xffdde1ff),
    secondary = Color(0xffc3c5dd), onSecondary = Color(0xff2c3042),
    secondaryContainer = Color(0xff434659), onSecondaryContainer = Color(0xffdfe1f9),
    tertiary = Color(0xffe4bad8), onTertiary = Color(0xff44263f),
    tertiaryContainer = Color(0xff5d3c56), onTertiaryContainer = Color(0xffffd7f3),
    background = Color(0xff121318), onBackground = Color(0xffe4e1e9),
    surface = Color(0xff121318), onSurface = Color(0xffe4e1e9),
    surfaceVariant = Color(0xff46464f), onSurfaceVariant = Color(0xffc7c5d0),
    surfaceDim = Color(0xff121318), surfaceBright = Color(0xff383940),
    surfaceContainerLowest = Color(0xff0d0e13), surfaceContainerLow = Color(0xff1a1b23),
    surfaceContainer = Color(0xff1e1f27), surfaceContainerHigh = Color(0xff282a32),
    surfaceContainerHighest = Color(0xff33343d), surfaceTint = Color(0xffb8c4ff),
    outlineVariant = Color(0xff46464f), outline = Color(0xff918f9a),
    error = Color(0xffffb4ab), onError = Color(0xff690005),
    errorContainer = Color(0xff93000a), onErrorContainer = Color(0xffffdad6),
    inverseSurface = Color(0xffe4e1e9), inverseOnSurface = Color(0xff303038), inversePrimary = Color(0xff2b50c8),
    scrim = Color.Black
)

// Pages, navigation and the player sit on black. Raised surfaces keep a small step so that
// sheets, menus and the mini player still have an edge. Text and accent roles stay as in dark.
internal val BlackColors = DarkColors.copy(
    background = Color.Black, surface = Color.Black, surfaceDim = Color.Black,
    surfaceContainerLowest = Color.Black, surfaceContainerLow = Color(0xff0b0c0f), surfaceContainer = Color.Black,
    surfaceContainerHigh = Color(0xff121317), surfaceContainerHighest = Color(0xff202127), surfaceBright = Color(0xff2b2c33)
)

// Small text roles: titleSmall is a 16/24 section label; bodyMedium is 14/21 metadata
// and supporting text; bodySmall is a quiet 12/18 annotation. Button/grid labels use
// labelLarge (14/20 medium); smaller M3 label slots alias it rather than inventing roles.
private val PodListTypography = Typography(
    headlineLarge = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 30.sp, lineHeight = 38.sp),
    headlineMedium = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 26.sp, lineHeight = 34.sp),
    headlineSmall = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 22.sp, lineHeight = 30.sp),
    titleLarge = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 20.sp, lineHeight = 28.sp),
    titleMedium = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 17.sp, lineHeight = 24.sp),
    titleSmall = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.SemiBold, fontSize = 16.sp, lineHeight = 24.sp),
    bodyLarge = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal, fontSize = 16.sp, lineHeight = 24.sp),
    bodyMedium = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal, fontSize = 14.sp, lineHeight = 21.sp),
    bodySmall = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Normal, fontSize = 12.sp, lineHeight = 18.sp),
    labelLarge = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 14.sp, lineHeight = 20.sp),
    labelMedium = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 14.sp, lineHeight = 20.sp),
    labelSmall = TextStyle(fontFamily = FontFamily.Default, fontWeight = FontWeight.Medium, fontSize = 14.sp, lineHeight = 20.sp)
)

@Composable
fun PodListTheme(appearance: app.podlist.data.Appearance = app.podlist.data.Appearance.System, trueBlack: Boolean = false, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(UiModeManager::class.java) }
    var contrast by remember(manager) { mutableFloatStateOf(manager.contrast) }
    DisposableEffect(manager) {
        val listener = UiModeManager.ContrastChangeListener { contrast = it }
        manager.addContrastChangeListener(ContextCompat.getMainExecutor(context), listener)
        onDispose { manager.removeContrastChangeListener(listener) }
    }
    val dark = appearance.isDark(isSystemInDarkTheme())
    val base = if (!dark) LightColors else if (trueBlack) BlackColors else DarkColors
    val amount = contrast.coerceIn(0f, 1f)
    val colors = base.copy(
        inversePrimary = lerp(base.inversePrimary, if (dark) Color(0xff002781) else Color(0xffe0e5ff), amount),
        primary = lerp(base.primary, if (dark) Color(0xffe0e5ff) else Color(0xff002781), amount),
        error = lerp(base.error, if (dark) Color(0xffffdad6) else Color(0xff8c0009), amount),
        onSurfaceVariant = lerp(base.onSurfaceVariant, base.onSurface, amount),
        outline = lerp(base.outline, base.onSurface, amount),
        outlineVariant = lerp(base.outlineVariant, base.onSurfaceVariant, amount)
    )
    val subscribed = if (dark) SubscribedColors(lerp(Color(0xff80db9a), Color(0xffa6f4bd), amount), Color(0xff00391a))
        else SubscribedColors(lerp(Color(0xff176b39), Color(0xff065128), amount), Color.White)
    CompositionLocalProvider(LocalSubscribedColors provides subscribed) {
        MaterialTheme(colorScheme = colors, typography = PodListTypography, content = content)
    }
}
