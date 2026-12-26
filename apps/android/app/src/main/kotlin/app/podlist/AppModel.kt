package app.podlist

import android.app.Application
import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import app.podlist.data.*
import app.podlist.domain.*
import android.content.ComponentName
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import androidx.core.content.ContextCompat
import java.io.IOException
import java.io.File
import java.security.MessageDigest
import java.util.UUID
import javax.net.ssl.SSLException
import kotlinx.coroutines.*
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.update
import kotlinx.serialization.SerializationException
import uniffi.podlist_core_ffi.CorePlayingEffect
import uniffi.podlist_core_ffi.CorePlayingMessage

@Immutable
data class AppMessage(
    val resource: Int,
    val actionResource: Int = R.string.undo,
    val formatArgs: List<Any> = emptyList(),
    val quantity: Int? = null,
    val undo: (() -> Unit)? = null,
    val feedbackSheet: String? = null,
    // A single preference edit keeps its prior display value alongside the new one in formatArgs.
    val previousSettingValue: String? = null
)

internal data class EntryMove(val change: Change.MoveEntry, val undo: Change.MoveEntry)

// Resolve both anchors against the same Playlist snapshot inside the transaction.
internal fun Playlist.entryMove(episode: String, destination: Int): EntryMove? {
    val source = entries.indexOfFirst { it.episodeId == episode }
    if (source < 0 || source == destination || destination !in entries.indices) return null
    val anchor = if (source < destination) destination else destination - 1
    return EntryMove(
        Change.MoveEntry(id, episode, entries.getOrNull(anchor)?.episodeId),
        Change.MoveEntry(id, episode, entries.getOrNull(source - 1)?.episodeId)
    )
}

enum class ConnectionError { Pair, Address, Offline, LocalNetwork, Tls, Server, Response }
enum class SyncStatus { Loading, Ready, Offline, Error, UpdateRequired }
@Stable
data class Session(val source: LibrarySource, val db: LocalDatabase, val deviceId: String) {
    internal val feedRefresh = FeedRefresh()
}
@Immutable
data class BringOverUi(val origin: String, val counts: BringOverCounts, val job: BringOverJob? = null, val running: Boolean = false, val error: Boolean = false)

/** Process-local lifecycle adapter; all protocol decisions and durable data live in :data. */
@Stable
class AppModel(application: Application) : AndroidViewModel(application) {
    internal val playback = MutableStateFlow<PlaybackUi?>(null)
    internal val playbackProgress = MutableStateFlow(PlaybackProgress())
    internal var playbackHost: PlaybackHost? = null
    /** What another Device plays or played last, while the player says so. [playback] is the same while
     * the buttons here work it, and this Device's own otherwise. */
    internal val elsewhere = MutableStateFlow<PlaybackUi?>(null)
    internal val elsewhereProgress = MutableStateFlow(PlaybackProgress())
    internal val playing = PlayingDevices(perform = ::performPlaying, syncWanted = ::syncNow)
    /** Starting the player can take a moment, and by then another Library may be open. */
    private fun performPlaying(effect: CorePlayingEffect) {
        val from = session.value
        withPlayback { if (session.value === from && !playing.leaving) it.perform(effect) }
    }
    private var onScreen = false
    internal fun onScreen(visible: Boolean) {
        onScreen = visible
        playing.onScreen(visible)
    }
    /** Once and briefly. Playback can move away while only the notification shows it, so not just in the app. */
    internal fun tellPlaying(message: CorePlayingMessage) {
        val (resource, name) = when (message) {
            is CorePlayingMessage.Moved -> R.string.playing_moved to message.name
            CorePlayingMessage.CannotPlayHere -> R.string.playing_cannot_here to null
            is CorePlayingMessage.CannotPlayThere -> R.string.playing_cannot_there to message.name
            is CorePlayingMessage.NeedsClick -> R.string.playing_needs_click to message.name
            is CorePlayingMessage.Changed -> R.string.playing_changed to message.name
            is CorePlayingMessage.NoAnswer -> R.string.playing_no_answer to message.name
        }
        val args = listOfNotNull(name)
        if (onScreen) messages.trySend(AppMessage(resource, formatArgs = args, feedbackSheet = feedbackSheet))
        else android.widget.Toast.makeText(getApplication(), getApplication<Application>().getString(resource, *args.toTypedArray()),
            android.widget.Toast.LENGTH_LONG).show()
    }
    /** Null while Kotlin has the Library to itself, and in a build without the shared library's sync. */
    private suspend fun playingLink(session: Session): PlayingDevices.Linked? {
        val library = session.db.portable?.takeIf { BuildConfig.RUST_LIBRARY } ?: return null
        return withContext(Dispatchers.IO) {
            try { PlayingDevices.Linked(library, session.deviceId) } catch (error: PortableLibraryFailure) {
                android.util.Log.w("PodList", "Other Devices stay unknown", error)
                null
            }
        }
    }

    internal fun currentPlaybackPosition(fallback: Double): Double {
        val current = playback.value
        val progress = playbackProgress.value
        return if (current != null && progress.episodeId == current.metadata.episodeId) progress.position else fallback
    }

    internal fun clearPlayback() {
        playback.value = null
        playbackProgress.value = PlaybackProgress()
    }

    /**
     * Emits a high-frequency playback tick to [playbackProgress] while keeping [playback]
     * reference-equal whenever non-ticking UI state (episode, play/pause, speed, sleep,
     * chapterIndex, artwork, queue counts) is unchanged.
     */
    internal fun updatePlaybackTick(
        episodeId: String,
        position: Double,
        duration: Double?,
        chapterIndex: Int,
        artwork: String?,
        playing: Boolean,
        speed: Float,
        buffering: Boolean,
        error: Boolean,
        sleep: SleepTimer?,
    ): Boolean {
        val current = playback.value ?: return false
        if (current.metadata.episodeId != episodeId) return false
        playbackProgress.value = PlaybackProgress(episodeId, position, duration)
        if (current.duration == duration &&
            current.playing == playing &&
            current.speed == speed &&
            current.buffering == buffering &&
            current.error == error &&
            current.sleep == sleep &&
            current.chapterIndex == chapterIndex &&
            current.artwork == artwork
        ) {
            return false
        }
        playback.value = current.copy(
            position = position,
            duration = duration,
            playing = playing,
            speed = speed,
            buffering = buffering,
            error = error,
            sleep = sleep,
            chapterIndex = chapterIndex,
            artwork = artwork,
        )
        return true
    }
    private var mediaController: com.google.common.util.concurrent.ListenableFuture<MediaController>? = null
    val gettingStartedRequest = MutableStateFlow<OneShotEvent<Unit>?>(null)
    internal val incomingFeed = MutableStateFlow<String?>(null)
    internal val incoming = MutableStateFlow<OneShotEvent<IncomingContent>?>(null)
    internal val downloadNotificationRequest = MutableStateFlow<OneShotEvent<Unit>?>(null)
    internal fun requestDownloadNotifications() {
        val app = getApplication<Application>()
        if (preferences.getBoolean("downloadNotificationsAsked", false)) return
        if (ContextCompat.checkSelfPermission(app, android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED) return
        preferences.edit().putBoolean("downloadNotificationsAsked", true).apply()
        downloadNotificationRequest.value = OneShotEvent(Unit)
    }
    val shortcut = MutableStateFlow<String?>(null)
    val messages = Channel<AppMessage>(Channel.BUFFERED)
    // Captured at a sheet action's dispatch, never when its asynchronous result arrives.
    internal var feedbackSheet: String? = null
    private val opml = mutableMapOf<String, OpmlActions>()
    internal fun opml(session: Session): OpmlActions = opml.getOrPut(session.source.key) { OpmlActions(this, session, getApplication<Application>().contentResolver) }
    private val downloads = mutableMapOf<String, AndroidDownloads>()

    fun downloads(session: Session): AndroidDownloads = downloads.getOrPut(session.source.key) { AndroidDownloads(getApplication(), this, session) }
    private fun withPlayback(action: (PlaybackHost) -> Unit) {
        playbackHost?.let { action(it); return }
        val application = getApplication<Application>()
        if (mediaController?.isDone == true) {
            MediaController.releaseFuture(mediaController!!)
            mediaController = null
        }
        val future = mediaController ?: MediaController.Builder(application, SessionToken(application, ComponentName(application, PlaybackService::class.java))).buildAsync().also { mediaController = it }
        future.addListener({
            if (mediaController !== future) return@addListener
            runCatching { future.get(); playbackHost?.let(action) }.onFailure { messages.trySend(AppMessage(R.string.playback_error, R.string.retry_playback, undo = { withPlayback(action) })) }
        }, ContextCompat.getMainExecutor(application))
    }
    internal fun playbackEdit(playlist: String? = null, action: suspend () -> Unit) = withPlayback { it.playlistAction(playlist, action) }
    internal fun rewindPlayback(playlist: String, action: suspend () -> Unit) = withPlayback { it.rewind(playlist, action) }
    fun playNow(episode: String, at: Double? = null) = withPlayback { it.playNow(episode, at) }
    fun pauseEntry(playlist: String, episode: String) = withPlayback { it.pauseEntry(playlist, episode) }
    /** Plays an Entry where it is in its Playlist. */
    fun playEntry(playlist: String, episode: String) = withPlayback { it.playEntry(playlist, episode) }
    /** Plays from a row in the Playlist's own list, which follows "Playing from a Playlist". */
    fun playRow(playlist: String, episode: String) = withPlayback { it.playRow(playlist, episode) }
    fun switchPlaylist(playlist: String) = withPlayback { it.switchPlaylist(playlist) }
    fun restorePlayback() = withPlayback { it.restore() }
    fun togglePlayback() = withPlayback { it.toggle() }
    /** Seconds only mean something in the Episode they were read from, which by default is the one shown. */
    fun seek(seconds: Double, episode: String? = playback.value?.metadata?.episodeId) = withPlayback { it.seek(seconds, episode) }
    /** From where it is by then, which can be further than what is shown. */
    fun skip(seconds: Double) = withPlayback { it.skip(seconds) }
    fun speed(value: Float) = withPlayback { it.speed(value) }
    /** A speed picked anywhere but in the speed sheet, which has both choices: for this podcast if it has
     * its own, since the other wouldn't change what plays, and for all podcasts otherwise. */
    internal fun saveSpeed(playing: PlaybackMetadata, value: Double) {
        val podcast = playing.subscriptionId?.takeIf { playing.override.speed != null }
        if (podcast != null) setPodcastSpeed(podcast, value, value) else setGlobalSpeed(value, currentPodcastHasOverride = false)
    }
    fun setGlobalSpeed(value: Double, currentPodcastHasOverride: Boolean) {
        if (session.value == null) return
        val clamped = value.coerceIn(0.5, 3.0)
        if (!currentPodcastHasOverride) speed(clamped.toFloat())
        submitEdit(R.string.playback_settings_changed, null) { at ->
            reversibleSpeedEdit(null, clamped, at)
        }
    }
    fun setPodcastSpeed(subscriptionId: String, value: Double?, globalFallback: Double) {
        if (session.value == null) return
        val clamped = value?.coerceIn(0.5, 3.0)
        speed((clamped ?: globalFallback).toFloat())
        submitEdit(R.string.playback_settings_changed, null) { at ->
            reversibleSpeedEdit(subscriptionId, clamped, at)
        }
    }
    fun sleep(timer: SleepTimer?) = withPlayback { it.sleep(timer) }
    fun flushPlayback() {
        playbackHost?.flush()
        flushDeferredSync()
    }
    internal val restorePlaylistDraft = MutableStateFlow<OneShotEvent<List<String>>?>(null)
    internal val reveal = MutableStateFlow<OneShotEvent<Reveal>?>(null)
    internal val settingReveal = MutableStateFlow<SettingReveal?>(null)
    internal val entryReveal = MutableStateFlow<Reveal?>(null)
    internal fun requestReveal(target: Reveal) { reveal.value = OneShotEvent(target) }
    private val formDraftStates = mutableMapOf<String, FormDraftState>()
    private val restoredDrafts = mutableMapOf<String, DraftCheckpoint>()

    internal fun restoreDraftCheckpoints(checkpoints: Map<String, DraftCheckpoint>) {
        restoredDrafts.putAll(checkpoints.filterKeys { it !in formDraftStates })
    }

    internal fun draftCheckpoints(): Map<String, DraftCheckpoint> =
        restoredDrafts + formDraftStates.mapNotNull { (origin, drafts) ->
            drafts.checkpoint()?.let { origin to it }
        }.toMap()
    private val formDraftLock = Mutex()
    internal suspend fun formDrafts(session: Session): FormDraftState = formDraftLock.withLock {
        val origin = session.source.key
        formDraftStates.getOrPut(origin) {
            val store = FormDraftStore(session.db)
            val recovery = restoredDrafts[origin]
            val (values, version) = withContext(Dispatchers.IO) {
                recovery?.let(store::restoreCheckpoint)
                store.load() to store.draftRevision()
            }
            restoredDrafts.remove(origin)
            FormDraftState(store, values, version)
        }
    }
    internal fun loadedFormDrafts(session: Session): FormDraftState? = formDraftStates[session.source.key]

    internal fun afterDraftsSaved(drafts: FormDraftState, failed: () -> Unit, action: () -> Unit) {
        viewModelScope.launch {
            try { drafts.flush() } catch (error: IllegalStateException) {
                android.util.Log.e("PodList", "Could not save form drafts", error)
                failed()
                return@launch
            }
            action()
        }
    }
    internal val undoRevision = MutableStateFlow(0L)
    internal val undoDescription = MutableStateFlow<AppMessage?>(null)
    internal val redoDescription = MutableStateFlow<AppMessage?>(null)
    internal val latestUndo = MutableStateFlow<(() -> Unit)?>(null)
    internal val undoViewId = MutableStateFlow<String?>(null)
    internal val latestRedo = MutableStateFlow<(() -> Unit)?>(null)
    internal data class SubscriptionTransition(val target: Boolean, val pending: Boolean = true)
    internal val subscriptionFailures = MutableStateFlow<Map<String, AppMessage>>(emptyMap())
    internal val subscriptionTransitions = MutableStateFlow<Map<String, SubscriptionTransition>>(emptyMap())
    internal val history = EditHistory<ReversibleEdit>()
    internal var typingJob: Job? = null
    internal var typingMessage: AppMessage? = null
    internal var activeTypingGroup: String? = null
    internal val editLock = Mutex()
    fun edit(change: Change, typingGroup: String? = null, message: Int = editMessage(change), formatArgs: List<Any> = emptyList(), finished: (() -> Unit)? = null) {
        val unsupported = when (change) {
            is Change.SetFeedRefreshInterval -> R.string.feed_check_server_update
            is Change.SetAudioSettings -> R.string.audio_server_update
            else -> null
        }
        submitEdit(message, unsupported, typingGroup, formatArgs, finished) { at ->
            change to reversibleEdit(listOf(change), at)
        }
    }

    internal fun editAudio(id: String?, update: (AudioChoices) -> AudioChoices) {
        submitEdit(R.string.playback_settings_changed, R.string.audio_server_update) { at ->
            reversibleAudioEdit(id, at, update)
        }
    }

    private fun submitEdit(
        message: Int, unsupported: Int?, typingGroup: String? = null, formatArgs: List<Any> = emptyList(),
        finished: (() -> Unit)? = null, applyEdit: LocalDatabase.(Long) -> Pair<Change, List<Change>>
    ) {
        val current = session.value ?: return
        val sheet = feedbackSheet
        viewModelScope.launch { editLock.withLock {
            if (session.value !== current) return@withLock
            val (change, inverse) = try {
                withContext(Dispatchers.IO) { current.db.applyEdit(System.currentTimeMillis()) }
            } catch (error: UnsupportedServerChange) {
                if (unsupported == null) throw error
                if (session.value === current) messages.trySend(AppMessage(unsupported, feedbackSheet = sheet))
                return@withLock
            }
            val namedArgs = if (formatArgs.isNotEmpty()) formatArgs else withContext(Dispatchers.IO) { when (change) {
                is Change.SaveView -> listOf(change.view.name)
                is Change.SetStar -> listOf(current.db.query("SELECT title FROM episode WHERE id = ?", listOf(change.episodeId)).firstOrNull()?.get("title") ?: getApplication<Application>().getString(R.string.episode))
                is Change.MarkPlayed -> listOf(current.db.query("SELECT title FROM episode WHERE id = ?", listOf(change.episodeId)).firstOrNull()?.get("title") ?: getApplication<Application>().getString(R.string.episode))
                is Change.MarkUnplayed -> listOf(current.db.query("SELECT title FROM episode WHERE id = ?", listOf(change.episodeId)).firstOrNull()?.get("title") ?: getApplication<Application>().getString(R.string.episode))
                else -> emptyList()
            } }
            if (inverse.isNotEmpty()) {
                val description = if (message == R.string.playback_settings_changed && formatArgs.isEmpty()) {
                    val podcast = (change as? Change.SetAudioSettings)?.subscriptionId?.let { id ->
                        withContext(Dispatchers.IO) {
                            current.db.query("SELECT title FROM subscription WHERE id = ?", listOf(id)).firstOrNull()?.get("title") as? String
                        }
                    }
                    getApplication<Application>().playbackEditMessage(change, inverse.singleOrNull(), podcast)
                } else null
                val feedback = description ?: AppMessage(message, formatArgs = namedArgs)
                recordHistory(current, feedback.copy(feedbackSheet = sheet),
                    ReversibleEdit((change as? Change.SaveView)?.view?.id) { changesStep(current, inverse).apply() }, typingGroup,
                    notify = change.showEditConfirmation(inverse.singleOrNull()))
            }
            finished?.invoke()
        } }
    }
    /** A list that shows the move itself passes [onMoved]. Otherwise the Playlist opens at the Entry. */
    fun moveEntry(playlistId: String, episode: String, destination: Int, failed: () -> Unit = {}, onMoved: (() -> Unit)? = null) {
        val current = session.value ?: return
        val sheet = feedbackSheet
        viewModelScope.launch { editLock.withLock {
            if (session.value !== current) return@withLock
            val result = try {
                withContext(Dispatchers.IO) {
                    current.db.transaction {
                        val playlist = loadState().playlists.find { it.id == playlistId } ?: return@transaction null
                        val move = playlist.entryMove(episode, destination) ?: return@transaction null
                        val title = query("SELECT title FROM episode WHERE id = ?", listOf(episode))
                            .firstOrNull()?.get("title") ?: getApplication<Application>().getString(R.string.episode)
                        record(move.change, System.currentTimeMillis())
                        move.undo to listOf(title, playlist.name)
                    }
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                android.util.Log.e("PodList", "Could not move Entry", error)
                if (session.value === current) messages.trySend(AppMessage(R.string.entry_move_failed, feedbackSheet = sheet))
                failed()
                return@withLock
            }
            if (session.value !== current) return@withLock
            if (result == null) {
                messages.trySend(AppMessage(R.string.entry_move_stale, feedbackSheet = sheet))
                failed()
                return@withLock
            }
            val (inverse, names) = result
            recordHistory(current, AppMessage(R.string.entry_moved, formatArgs = names, feedbackSheet = sheet),
                changesStep(current, listOf(inverse)), notify = false)
            if (onMoved != null) onMoved() else requestReveal(Reveal("playlist:$playlistId", episode))
        } }
    }

    private val preferences = application.getSharedPreferences("connection", 0)
    internal val resumeContext = MutableStateFlow(false)
    internal fun setResumeContext(enabled: Boolean) {
        editDevicePreference(SettingKey.ResumeContext, enabled, { resumeContext.value },
            { if (it) R.string.m4_on else R.string.m4_off }) { savePlayChoice(PlayChoices(resumeContext = it)) }
    }
    private val deviceSettings by lazy { DeviceSettingsStore(File(application.filesDir, "device-settings.properties")) }
    private var serverDraftWriter: DraftWriteBuffer? = null
    private var savedServerDraft: DraftCheckpoint? = null
    private var serverDraftVersion = 0L

    private fun serverWriter(revision: String?) = DraftWriteBuffer(onFailure = {
        android.util.Log.e("PodList", "Could not save server draft", it)
    }, baseline = revision, write = { batch, token -> deviceSettings.writeServerCheckpoint(batch, token) })

    fun flushDrafts() { serverDraftWriter?.requestFlush(); formDraftStates.values.forEach { it.requestFlush() } }
    internal fun serverDraftCheckpoint() = serverDraftWriter?.checkpoint() ?: savedServerDraft

    internal fun restoreServerDraft(checkpoint: DraftCheckpoint) {
        savedServerDraft = checkpoint
        if (serverDraftWriter != null) viewModelScope.launch { recoverServerDraft() }
    }

    private suspend fun recoverServerDraft() {
        val writer = serverDraftWriter ?: return
        val checkpoint = savedServerDraft ?: return
        savedServerDraft = null
        if (serverDraftVersion != 0L) return
        val draft = writer.afterFlush {
            deviceSettings.restoreServerCheckpoint(checkpoint)
            writer.updateRecoveryBaseline(deviceSettings.serverDraftRevision())
            deviceSettings.serverDraft()
        }
        if (serverDraftVersion == 0L) showServerDraft(draft)
    }

    private val _serverAddressDraft = MutableStateFlow<String?>(null)
    val serverAddressDraft = _serverAddressDraft.asStateFlow()
    internal val serverAddressSelection = MutableStateFlow<String?>(null)

    internal fun setServerDraft(address: String, selection: String) {
        val writer = serverDraftWriter ?: return
        serverDraftVersion++
        writer.putAll(mapOf("serverAddressDraft" to address, "serverAddressSelection" to selection))
        showServerDraft(ServerDraft(address, selection))
    }

    private fun showServerDraft(draft: ServerDraft) {
        serverAddressSelection.value = draft.selection
        _serverAddressDraft.value = draft.address
    }

    private suspend fun replaceServerDraft(next: ServerDraft): ServerDraft {
        val version = ++serverDraftVersion
        val before = checkNotNull(serverDraftWriter).afterFlush { deviceSettings.replaceServerDraft(next) }
        if (serverDraftVersion == version) showServerDraft(next)
        connectionError.value = null
        return before
    }

    private fun serverDraftStep(snapshot: ServerDraft): ReversibleEdit = ReversibleEdit {
        val before = replaceServerDraft(snapshot)
        requestReveal(Reveal("server"))
        serverDraftStep(before)
    }

    /** Before first connection there is no Library history; the form owns that snackbar's Undo. */
    internal suspend fun discardServerDraft(): (suspend () -> Unit)? = editLock.withLock {
        val before = replaceServerDraft(ServerDraft(null, null))
        val current = session.value
        if (current == null) return@withLock { replaceServerDraft(before) }
        recordHistory(current, AppMessage(R.string.draft_discarded), serverDraftStep(before))
        null
    }

    private val _appearance = MutableStateFlow(Appearance.System)
    val appearance = _appearance.asStateFlow()

    private fun showAppearance(value: Appearance) {
        _appearance.value = value
        getApplication<Application>().applyLaunchAppearance(value)
    }

    private suspend fun applyAppearance(value: Appearance) {
        withContext(Dispatchers.IO) { deviceSettings.appearance = value }
        showAppearance(value)
    }

    private fun appearanceStep(value: Appearance): ReversibleEdit = ReversibleEdit {
        val before = _appearance.value
        applyAppearance(value)
        settingReveal.value = SettingReveal(SettingKey.Appearance)
        appearanceStep(before).also {
            val context = getApplication<Application>()
            it.feedback = AppMessage(R.string.setting_back_to, formatArgs = listOf(context.getString(R.string.settings_theme), context.getString(appearanceLabel(value))))
        }
    }

    fun setAppearance(value: Appearance) {
        val current = session.value
        viewModelScope.launch { editLock.withLock {
            val before = _appearance.value
            if (before == value) return@withLock
            applyAppearance(value)
            if (current != null) recordHistory(current, AppMessage(R.string.appearance_changed), appearanceStep(before), notify = false)
        } }
    }

    private val _trueBlack = MutableStateFlow(false)
    val trueBlack = _trueBlack.asStateFlow()

    internal fun setTrueBlack(enabled: Boolean) {
        editDevicePreference(SettingKey.TrueBlack, enabled, { trueBlack.value }, { if (it) R.string.m4_on else R.string.m4_off }) { value ->
            withContext(Dispatchers.IO) { deviceSettings.trueBlack = value }
            _trueBlack.value = value
        }
    }

    private val _playPlacement = MutableStateFlow(PlayPlacement.Default)
    internal val playPlacement = _playPlacement.asStateFlow()

    internal fun setPlayPlacement(value: PlayPlacement) {
        editDevicePreference(SettingKey.PlayPlacement, value, { playPlacement.value }, ::playPlacementLabel) { savePlayChoice(PlayChoices(playPlacement = it)) }
    }

    private val _playlistPlay = MutableStateFlow(PlaylistPlay.Default)
    internal val playlistPlay = _playlistPlay.asStateFlow()

    internal fun setPlaylistPlay(value: PlaylistPlay) {
        editDevicePreference(SettingKey.PlaylistPlay, value, { playlistPlay.value }, ::playlistPlayLabel) { savePlayChoice(PlayChoices(playlistPlay = it)) }
    }

    /** What someone chose on this Device before Devices shared these choices, or with a server that is
     * too old for that. See "Play choices" in docs/protocol/client-duties.md. */
    private var ownChoices = PlayChoices()
    /** Those made while nobody knew whether the server is still too old. They are newer than what the
     * other Devices chose, so they count for all once it isn't. */
    private var newChoices = PlayChoices()
    private var sharedChoices: PlayChoices? = null
    /** The server can't share these choices yet, so Settings says that they stay on this Device. */
    internal val playChoicesStayHere = MutableStateFlow(false)

    private fun showPlayChoices() {
        val now = PlayChoices.settle(sharedChoices, ownChoices).now.with(newChoices)
        _playPlacement.value = now.playPlacement ?: PlayPlacement.Default
        _playlistPlay.value = now.playlistPlay ?: PlaylistPlay.Default
        resumeContext.value = now.resumeContext ?: false
    }
    private suspend fun readPlayChoices(current: Session?) {
        val (shared, stay) = withContext(Dispatchers.IO) {
            current?.db?.loadState()?.playChoices to (current?.db?.accepts(Change.SetPlayChoices(PlayChoices(), ifUnset = true)) == false)
        }
        if (session.value !== current) return
        sharedChoices = shared
        playChoicesStayHere.value = stay
        showPlayChoices()
    }
    private suspend fun keepOwnChoices(own: PlayChoices, new: PlayChoices) {
        withContext(Dispatchers.IO) { deviceSettings.keepPlayChoices(own, new) }
        ownChoices = own
        newChoices = new
    }
    private suspend fun savePlayChoice(choice: PlayChoices) {
        val current = session.value ?: return
        val shared = withContext(Dispatchers.IO) {
            try { current.db.record(Change.SetPlayChoices(choice, ifUnset = false), System.currentTimeMillis()); true }
            catch (_: UnsupportedServerChange) { false }
        }
        // A newer choice for everyone leaves nothing of this Device's own to carry over.
        if (shared) keepOwnChoices(ownChoices.without(choice), newChoices.without(choice))
        else {
            keepOwnChoices(ownChoices.with(choice), newChoices.with(choice))
            // It may have been updated since it was last asked.
            (current.source as? ServerLibrary)?.askHealthAgain()
            requestSync()
        }
        readPlayChoices(current)
    }
    /** After a complete sync: brings this Device's own choices to the others, once, and says what had to give way. */
    private suspend fun carryPlayChoices(current: Session) = editLock.withLock {
        if (session.value !== current || ownChoices == PlayChoices()) return@withLock
        if (newChoices != PlayChoices()) {
            val new = Change.SetPlayChoices(newChoices, ifUnset = false)
            val shared = withContext(Dispatchers.IO) {
                current.db.accepts(new).also { if (it) current.db.record(new, System.currentTimeMillis()) }
            }
            if (shared) keepOwnChoices(ownChoices.without(newChoices), PlayChoices())
            // It has said since then that it is still too old. From now on another Device's choice can be newer.
            else if ((current.source as? ServerLibrary)?.needsHealthRefresh != true) keepOwnChoices(ownChoices, PlayChoices())
        }
        val own = ownChoices
        val settled = withContext(Dispatchers.IO) {
            val db = current.db
            if (!db.accepts(Change.SetPlayChoices(own, ifUnset = true)) || db.outbox().any { it.change is Change.SetPlayChoices }) return@withContext null
            fun settle() = PlayChoices.settle(db.loadState().playChoices, own)
            val carry = settle().carry
            if (carry != null) db.record(Change.SetPlayChoices(carry, ifUnset = true), System.currentTimeMillis())
            // Another Device can still be first, so the server decides about this one before it is forgotten.
            if (carry != null && current.source.server != null) null else settle()
        }
        if (session.value !== current) return@withLock
        if (settled != null) {
            keepOwnChoices(PlayChoices(), PlayChoices())
            replacedMessage(settled.replaced)?.let(messages::trySend)
        }
        readPlayChoices(current)
    }
    private fun replacedMessage(replaced: List<PlayChoices.Replaced>): AppMessage? {
        val app = getApplication<Application>()
        val one = replaced.singleOrNull() ?: return if (replaced.isEmpty()) null else AppMessage(R.string.play_choices_replaced)
        val now = when (one) {
            is PlayChoices.Replaced.Placement -> playPlacementMessage(one.to)
            is PlayChoices.Replaced.FromPlaylist -> playlistPlayMessage(one.to)
            is PlayChoices.Replaced.ResumeContext -> if (one.to) R.string.context_resume_on_set else R.string.context_resume_off_set
        }
        return AppMessage(R.string.play_choice_replaced, formatArgs = listOf(app.getString(now)))
    }

    private val _directoryLayouts = MutableStateFlow(DirectoryPage.entries.associateWith { DirectoryLayout.Default })
    internal val directoryLayouts = _directoryLayouts.asStateFlow()

    private suspend fun applyDirectoryLayout(page: DirectoryPage, layout: DirectoryLayout) {
        withContext(Dispatchers.IO) { deviceSettings.setDirectoryLayout(page, layout) }
        _directoryLayouts.update { it + (page to layout) }
    }

    private fun directoryLayoutStep(page: DirectoryPage, layout: DirectoryLayout): ReversibleEdit = ReversibleEdit {
        val before = directoryLayouts.value.getValue(page)
        applyDirectoryLayout(page, layout)
        settingReveal.value = SettingReveal(page.settingKey)
        directoryLayoutStep(page, before)
    }

    internal fun setDirectoryLayout(page: DirectoryPage, layout: DirectoryLayout) {
        val current = session.value ?: return
        viewModelScope.launch { editLock.withLock {
            val before = directoryLayouts.value.getValue(page)
            if (session.value !== current || before == layout) return@withLock
            try { applyDirectoryLayout(page, layout) } catch (_: IOException) {
                messages.trySend(AppMessage(R.string.episode_swipe_save_failed))
                return@withLock
            }
            recordHistory(current, AppMessage(page.changedLabel), directoryLayoutStep(page, before))
        } }
    }

    private val _episodeSwipes = MutableStateFlow(EpisodeSwipeSettings())
    internal val episodeSwipes = _episodeSwipes.asStateFlow()

    internal fun setEpisodeSwipe(direction: EpisodeSwipeDirection, action: EpisodeSwipeAction) {
        editDevicePreference(direction.settingKey, action, { episodeSwipes.value[direction] }, ::swipeChoiceLabel) { value ->
            _episodeSwipes.value = withContext(Dispatchers.IO) {
                deviceSettings.setEpisodeSwipe(direction, value)
                deviceSettings.episodeSwipes
            }
        }
    }

    private fun <T> editDevicePreference(key: SettingKey, value: T, read: () -> T, label: (T) -> Int, save: suspend (T) -> Unit) {
        val current = session.value ?: return
        // These controls apply immediately. Deliver feedback to Settings after the picker closes.
        viewModelScope.launch { editLock.withLock {
            if (session.value !== current) return@withLock
            val (message, inverse) = try {
                getApplication<Application>().changeDeviceSetting(key, read(), value, label,
                    { settingReveal.value = it }, save) ?: return@withLock
            } catch (_: IOException) {
                messages.trySend(AppMessage(R.string.episode_swipe_save_failed))
                return@withLock
            }
            recordHistory(current, message, inverse)
        } }
    }

    private val _session = MutableStateFlow<Session?>(null)
    val session = _session.asStateFlow()
    val starting = MutableStateFlow(true)
    internal val initialEpisodes = MutableStateFlow(0)
    val status = MutableStateFlow(SyncStatus.Loading)
    internal val syncFailureResource = MutableStateFlow(R.string.sync_server_error)
    @Volatile private var compatibilityFailure: SyncCompatibilityFailure? = null
    private fun syncFailed(error: Exception) {
        if (error is SyncCompatibilityFailure) compatibilityFailure = error
        syncFailureResource.value = when {
            error is LocalNetworkBlocked -> R.string.sync_local_network
            error is SyncCompatibilityFailure -> if (error._tag == "UpdateRequired") R.string.sync_update_required else R.string.sync_server_update_required
            error is HttpFailure && error.status in listOf(401, 403) -> R.string.sync_signed_out
            error is HttpFailure -> R.string.sync_server_error
            error is SSLException -> R.string.sync_tls_error
            error is IOException -> R.string.offline
            else -> R.string.sync_response_error
        }
        status.value = if (error is SyncCompatibilityFailure) SyncStatus.UpdateRequired else if (classify(error) == ConnectionError.Offline) SyncStatus.Offline else SyncStatus.Error
    }
    val revision = MutableStateFlow(0L)
    val connecting = MutableStateFlow(false)
    val connectionError = MutableStateFlow<ConnectionError?>(null)
    private val _bringOver = MutableStateFlow<BringOverUi?>(null)
    val bringOver = _bringOver.asStateFlow()
    val bringOverVisible = MutableStateFlow(false)
    private val triggers = SyncTriggers()
    private var worker: Job? = null
    private val sessions = mutableMapOf<String, Session>()
    private val sessionLock = Mutex()
    private val connectivity = application.getSystemService(ConnectivityManager::class.java)
    private val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) { resumeSync() }
        override fun onLost(network: Network) {
            if (_session.value?.source?.server != null && connectivity.activeNetwork == null && status.value != SyncStatus.UpdateRequired) status.value = SyncStatus.Offline
        }
    }

    init {
        connectivity.registerDefaultNetworkCallback(callback)
        viewModelScope.launch {
            try {
                val (appearance, draft, revision) = withContext(Dispatchers.IO) {
                    Triple(deviceSettings.appearance, deviceSettings.serverDraft(), deviceSettings.serverDraftRevision())
                }
                serverDraftWriter = serverWriter(revision)
                showServerDraft(draft)
                recoverServerDraft()
                _trueBlack.value = withContext(Dispatchers.IO) { deviceSettings.trueBlack }
                _directoryLayouts.value = withContext(Dispatchers.IO) { DirectoryPage.entries.associateWith(deviceSettings::directoryLayout) }
                showAppearance(appearance)
                _episodeSwipes.value = withContext(Dispatchers.IO) { deviceSettings.episodeSwipes }
                val (saved, standalone) = withContext(Dispatchers.IO) {
                    // This choice once had its own place.
                    if (preferences.contains("resumeContext")) {
                        val resume = preferences.getBoolean("resumeContext", false)
                        deviceSettings.playChoices = deviceSettings.playChoices.copy(resumeContext = resume)
                        preferences.edit().remove("resumeContext").commit()
                    }
                    ownChoices = deviceSettings.playChoices
                    newChoices = deviceSettings.newPlayChoices
                    preferences.getString("server", null) to preferences.getBoolean("standalone", false)
                }
                showPlayChoices()
                viewModelScope.launch {
                    session.collectLatest { current ->
                        if (current == null) readPlayChoices(null)
                        else this@AppModel.revision.collectLatest { readPlayChoices(current) }
                    }
                }
                if (saved != null) activate(readAddress(saved))
                else if (standalone) activate(null)
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                connectionError.value = classify(error)
            } finally { starting.value = false }
        }
    }

    fun offerUnsubscribe(current: Session, feed: String) = offerSubscriptionEdit(current, feed, subscribe = false)

    fun offerResubscribe(current: Session, feed: String) = offerSubscriptionEdit(current, feed, subscribe = true)

    private fun offerSubscriptionEdit(current: Session, feed: String, subscribe: Boolean) {
        viewModelScope.launch { editLock.withLock {
            if (session.value !== current) return@withLock
            val title = withContext(Dispatchers.IO) {
                current.db.query("SELECT title FROM subscription WHERE feed_url = ?", listOf(feed))
                    .firstOrNull()?.get("title") as? String ?: feed
            }
            val message = if (subscribe) R.string.unsubscribed_message else R.string.subscribed_message
            recordHistory(current, AppMessage(message, formatArgs = listOf(title)), subscriptionStep(current, listOf(feed), subscribe))
        } }
    }

    fun startOnPhone() {
        viewModelScope.launch {
            withContext(Dispatchers.IO) { check(preferences.edit().remove("server").putBoolean("standalone", true).commit()) }
            activate(null)
        }
    }

    internal fun refreshFeeds(current: Session, target: FeedRefreshTarget) {
        if (_session.value !== current) return
        viewModelScope.launch {
            val result = current.feedRefresh.run(target, refresh = {
                withContext(Dispatchers.IO) {
                    when (target) {
                        FeedRefreshTarget.All -> current.source.refreshAllFeeds()
                        is FeedRefreshTarget.Podcast -> current.source.refreshSubscription(target.id)
                    }
                }
            }, sync = {
                if (current.source.server != null && _session.value === current) {
                    withContext(Dispatchers.IO) { current.source.refresh() }
                }
            }) ?: return@launch
            if (_session.value !== current) return@launch
            revision.update { it + 1 }
            if (current.source.server != null && result.refreshError == null) {
                if (result.syncError == null) status.value = SyncStatus.Ready
                else if (result.syncError is SyncCompatibilityFailure) syncFailed(result.syncError)
            }
            if (result.succeeded) {
                // Feeds that weren't due were left alone: say when they were last checked.
                val summary = result.summary
                val notice = FeedRefreshNotice.of(summary?.checked ?: 0, summary?.skipped.orEmpty().map { it.checkedAt }, System.currentTimeMillis())
                messages.trySend(if (notice == FeedRefreshNotice.Refreshed) AppMessage(if (target == FeedRefreshTarget.All) R.string.feeds_refreshed else R.string.podcast_refreshed)
                    else AppMessage(R.string.feed_refresh_result, formatArgs = listOf(feedRefreshNoticeText(getApplication<Application>().resources, notice))))
            }
        }
    }

    // The database checks compatibility in the edit transaction, even during a reconnect.
    internal fun setFeedRefreshInterval(minutes: Long) = edit(Change.SetFeedRefreshInterval(minutes))
    @Volatile private var lastSyncCompletedAt = 0L
    @Volatile private var deferredPlaybackSync = false
    fun resumeSync() {
        if (session.value?.source?.server != null &&
            (status.value == SyncStatus.Error || status.value == SyncStatus.Offline)) {
            triggers.retry()
        } else requestSync()
    }
    /** Something changed on the server. A sync that runs already is followed by another. */
    internal fun syncNow() {
        if (session.value?.source?.server == null) return
        deferredPlaybackSync = false
        triggers.retry()
    }
    fun requestSync() {
        deferredPlaybackSync = false
        triggers.request()
    }
    internal fun requestDeferredSync() {
        deferredPlaybackSync = true
        if (android.os.SystemClock.elapsedRealtime() - lastSyncCompletedAt >= 60_000L) requestSync()
    }
    internal fun flushDeferredSync() {
        if (deferredPlaybackSync) requestSync()
    }
    /** The button beside a sync failure: ask for what is missing, or try again. */
    internal fun fixSync() {
        if (syncNeedsLocalNetwork() && localNetwork.restricted()) askForLocalNetwork(settings = true) else retrySync()
    }
    fun retrySync() {
        val current = session.value ?: return
        val server = current.source as? ServerLibrary ?: return
        status.value = SyncStatus.Loading
        viewModelScope.launch {
            withContext(Dispatchers.IO) { server.retrySync() }
            if (session.value !== current) return@launch
            compatibilityFailure = null
            deferredPlaybackSync = false
            triggers.retry()
        }
    }

    fun devices(open: (String) -> Unit) {
        val address = session.value?.source?.server ?: return
        viewModelScope.launch {
            try {
                open(reaching(address) { getApplication<PodListApplication>().pairing.panel(address) })
            } catch (error: Exception) {
                if (error is CancellationException) throw error
                connectionError.value = classify(error)
                if (error is LocalNetworkBlocked) needLocalNetwork { devices(open) }
            }
        }
    }

    // Tests replace these.
    internal var readAddress: (String) -> ServerAddress = { ServerAddress.parse(it, BuildConfig.DEBUG) }
    internal var pair: (ServerAddress, String) -> Unit = { address, code -> getApplication<PodListApplication>().pairing.pair(address, code) }
    internal var localNetwork = LocalNetwork(application)
    /** Asks through the system dialog. True also lets it open Settings if Android won't ask again. */
    internal val localNetworkRequest = MutableStateFlow<OneShotEvent<Boolean>?>(null)
    /** What someone was doing when the local network turned out to be blocked. */
    private var afterLocalNetwork: (() -> Unit)? = null

    internal fun askForLocalNetwork(settings: Boolean) { localNetworkRequest.value = OneShotEvent(settings) }

    private fun needLocalNetwork(next: () -> Unit) {
        afterLocalNetwork = next
        askForLocalNetwork(settings = false)
    }

    /** Dismissing the first dialog looks the same to Android as refusing for good. Only a refusal in between tells. */
    internal fun localNetworkRefusedForGood(asksAgain: Boolean): Boolean {
        if (asksAgain) preferences.edit().putBoolean("localNetworkRefused", true).apply()
        return !asksAgain && preferences.getBoolean("localNetworkRefused", false)
    }

    internal fun forgetLocalNetworkStep() { afterLocalNetwork = null }

    /** Someone may have allowed it in the dialog or in Settings. Goes on where it stopped. */
    internal fun localNetworkMayBeAllowed() {
        if (localNetwork.restricted()) return
        val next = afterLocalNetwork
        afterLocalNetwork = null
        if (connectionError.value == ConnectionError.LocalNetwork) {
            connectionError.value = null
            next?.invoke()
        }
        if (syncNeedsLocalNetwork()) retrySync()
    }

    private fun syncNeedsLocalNetwork() = status.value == SyncStatus.Error && syncFailureResource.value == R.string.sync_local_network

    /** Blocked connections only time out, so [first] asks Android before trying. */
    private suspend fun <T> reaching(server: ServerAddress, first: Boolean = true, action: suspend () -> T): T = withContext(Dispatchers.IO) {
        if (first && localNetwork.blocks(server)) throw LocalNetworkBlocked()
        try { action() } catch (error: Exception) { throw explain(server, error) }
    }

    private fun explain(server: ServerAddress, error: Exception): Exception =
        if (classify(error) == ConnectionError.Offline && localNetwork.blocks(server, failed = true)) LocalNetworkBlocked() else error

    fun connect(input: String, code: String = "", connected: () -> Unit) {
        viewModelScope.launch {
            if (connectChecked(input, code)) connected()
            else if (connectionError.value == ConnectionError.LocalNetwork) needLocalNetwork { connect(input, code, connected) }
        }
    }

    private suspend fun connectChecked(input: String, code: String): Boolean {
        if (connecting.value) return false
        connecting.value = true
        connectionError.value = null
        return try {
            val address = readAddress(input)
            reaching(address) {
                if (code.isNotBlank()) pair(address, code)
                checkHealth(flowRunTransport(address))
            }
            val fromStandalone = _session.value?.source?.server == null && _session.value != null
            val current = _session.value
            if (current?.source?.server?.origin != address.origin) activate(address)
            else if (code.isNotBlank()) playingLink(current)?.let { link ->
                // The connection to the other Devices keeps the token it started with.
                if (_session.value === current) playing.open(link) else link.end()
            }
            withContext(Dispatchers.IO) { check(preferences.edit().putString("server", address.origin).commit()) }
            if (fromStandalone && _bringOver.value != null && _bringOver.value?.job?.complete != true) bringOverVisible.value = true
            checkNotNull(serverDraftWriter).afterFlush { deviceSettings.writeServerDraft(ServerDraft(null, null)) }
            serverDraftVersion++
            showServerDraft(ServerDraft(null, null))
            requestSync()
            true
        } catch (error: Exception) {
            if (error is CancellationException) throw error
            connectionError.value = classify(error)
            false
        } finally { connecting.value = false }
    }

    /** Kotlin does everything itself for a Library that Rust can't have, or not yet. */
    private fun attachRust(db: LocalDatabase, address: ServerAddress?) {
        if (BuildConfig.RUST_LIBRARY) RustTrust.prepare(getApplication())
        try { PortableLibrary.attach(db, address, keep = BuildConfig.RUST_LIBRARY) }
        catch (error: PortableHandoffRefused) { android.util.Log.w("PodList", "The Library stays as it is", error) }
        catch (error: PortableLibraryFailure) { android.util.Log.w("PodList", "Rust couldn't open the Library", error) }
    }

    internal suspend fun sessionFor(address: ServerAddress?): Session = sessionLock.withLock {
        val key = address?.origin ?: "standalone"
        sessions[key]?.let { return@withLock it }
        val db = withContext(Dispatchers.IO) {
            val digest = MessageDigest.getInstance("SHA-256").digest(key.toByteArray()).joinToString("") { "%02x".format(it) }
            val installationId = preferences.getString("deviceId", null) ?: UUID.randomUUID().toString()
            val registeredAt = preferences.getLong("registeredAt", System.currentTimeMillis())
            check(preferences.edit().putString("deviceId", installationId).putLong("registeredAt", registeredAt).commit())
            LocalDatabase(getApplication<Application>().getDatabasePath("library-$digest.sqlite").also { it.parentFile?.mkdirs() }.path, standalone = address == null).also {
                it.ensureState()
                if (address == null) it.initializeStandalone()
                it.setMeta("deviceId", installationId)
                it.setMeta("registeredAt", registeredAt.toString())
                it.onListFailure = { error -> android.util.Log.w("PodList", "Rust couldn't read a list", error) }
                attachRust(it, address)
            }
        }
        val source = if (address == null) DeviceLibrary(db) else ServerLibrary(db, address, http = flowRunTransport(address),
            initialPage = { count -> if (_session.value?.db === db) initialEpisodes.value = count }) { error ->
            if (_session.value?.db === db) syncFailed(explain(address, error))
        }
        Session(source, db, withContext(Dispatchers.IO) { db.installation().id }).also { sessions[key] = it }
    }

    fun showBringOver() { if (_bringOver.value != null) bringOverVisible.value = true }
    fun dismissBringOver() { bringOverVisible.value = false }

    internal fun audioFiles(session: Session) = AudioFiles(File(getApplication<Application>().filesDir, "audio/${digest(session.source.key)}"))

    private suspend fun transfer(next: Session): BringOver {
        val source = sessionFor(null)
        return withContext(Dispatchers.IO) {
            BringOver(source.db, next.db, flowRunTransport(requireNotNull(next.source.server), subscriptionReadTimeoutMillis = 30_000),
                audioFiles(source), audioFiles(next)) { job ->
                _bringOver.update { current -> if (current?.origin == next.source.key) current.copy(job = job, counts = job.snapshot.counts, error = false) else current }
            }
        }
    }

    fun beginBringOver() {
        val current = _session.value ?: return
        val offer = _bringOver.value ?: return
        if (offer.running || current.source.key != offer.origin) return
        _bringOver.value = offer.copy(running = true, error = false)
        viewModelScope.launch {
            try {
                val transfer = transfer(current)
                withContext(Dispatchers.IO) { transfer.begin() }
                requestSync()
            } catch (error: CancellationException) { throw error }
            catch (_: Exception) { _bringOver.update { it?.copy(running = false, error = true) } }
        }
    }

    fun retryBringOver() { fixSync() }

    private suspend fun loadBringOver(next: Session) {
        bringOverVisible.value = false
        if (next.source.server == null || !preferences.getBoolean("standalone", false)) { _bringOver.value = null; return }
        val source = sessionFor(null)
        _bringOver.value = withContext(Dispatchers.IO) {
            val job = next.db.bringOverJob()
            val counts = job?.snapshot?.counts ?: source.db.bringOverSnapshot().counts
            if (counts.worthMoving) BringOverUi(next.source.key, counts, job, error = next.db.getMeta("bringOverError") == "true") else null
        }
        // An accepted transfer resumes automatically; declining an offer does not start one.
        if (_bringOver.value?.job?.let { !it.complete } == true) bringOverVisible.value = true
    }

    /** A first import can take minutes. It goes on from its last page when this Library is opened again. */
    private suspend fun stop(work: Job, of: Session?) {
        work.cancel()
        while (!work.isCompleted) {
            // Again, in case it was just about to start.
            of?.db?.portable?.stop()
            withTimeoutOrNull(100) { work.join() }
        }
    }

    internal suspend fun activate(address: ServerAddress?) {
        val previous = _session.value
        val next = sessionFor(address)
        val db = next.db
        // The other Devices hear that this one stopped before its connection ends.
        playing.leave()
        playbackHost?.close()?.let { closing -> withTimeoutOrNull(3_000) { closing.join() } }
        playing.close()
        worker?.let { stop(it, previous) }
        initialEpisodes.value = 0
        previous?.db?.onChanged = null
        previous?.db?.onEdit = null
        if (previous?.source?.server == null && address != null) downloads["standalone"]?.rulesSuspended = true
        db.onChanged = { revision.update { it + 1 } }
        db.onEdit = { if (address != null) requestSync() }
        editLock.withLock {
            typingJob?.cancel(); typingJob = null; typingMessage = null; activeTypingGroup = null
            history.clear(); updateHistoryActions()
            subscriptionTransitions.value = emptyMap(); subscriptionFailures.value = emptyMap()
            while (messages.tryReceive().isSuccess) { /* discard the previous session’s actions */ }
            val link = playingLink(next)
            _session.value = next
            playing.open(link)
        }
        loadBringOver(next)
        opml(next).resumeSaved()
        compatibilityFailure = null
        status.value = if (address == null) SyncStatus.Ready else SyncStatus.Loading
        downloads(next)
        if (address == null) scheduleFeedRefresh(getApplication())
        worker = viewModelScope.launch {
            // The session owns this work. Switching Libraries cancels it between
            // commits, and opening the same Library resumes from its saved row.
            var searchUpgradeJob: Job? = null
            fun launchSearchUpgradeIfNeeded() {
                if (searchUpgradeJob?.isActive == true) return
                searchUpgradeJob = launch(Dispatchers.IO) {
                    val storage = getApplication<Application>().filesDir
                    try {
                        // Leave room for playback, queued edits and sync. Search still
                        // works without the index if this volume is almost full.
                        // Optional indexing must not reclaim cache space from other
                        // apps. Count only bytes already free on this volume.
                        @android.annotation.SuppressLint("UsableSpace")
                        fun canContinue() = isActive && storage.usableSpace > 128L * 1024 * 1024
                        if (canContinue()) db.pendingSearchUpgrade()?.use { upgrade ->
                            if (upgrade.prepareIndexes(::canContinue)) {
                                while (canContinue() && upgrade.indexNextBatch()) delay(16)
                            }
                        }
                        // A Library that Kotlin was still indexing or bringing over may be ready for
                        // Rust now. This waits for a sync in progress, so not without a reason.
                        if (BuildConfig.RUST_LIBRARY && db.portable == null && canContinue()) {
                            attachRust(db, address)
                            if (db.portable != null) withContext(Dispatchers.Main) {
                                val link = playingLink(next)
                                if (_session.value === next) playing.open(link) else link?.end()
                            }
                        }
                        db.portable?.index(::canContinue)
                    } catch (error: app.podlist.data.PodListSqliteException) {
                        android.util.Log.w("PodList", "Search indexing paused until the next Library open", error)
                    } catch (error: PortableLibraryFailure) {
                        android.util.Log.w("PodList", "Search indexing paused until the next sync", error)
                    }
                }
            }
            launchSearchUpgradeIfNeeded()
            val backoff = SyncBackoff()
            // Startup is immediate. Thereafter timeout starts after each completed pass.
            while (isActive) {
                var retryDelay: Long? = null
                try {
                    compatibilityFailure?.let { throw it }
                    initialEpisodes.value = 0
                    // A successful state pull can advance revision before the catalogue
                    // fails. An automatic retry is still the first Library sync.
                    if (address != null && (revision.value == 0L || withContext(Dispatchers.IO) {
                            !next.db.hasCompletedLibrarySync() || next.db.getMeta("userCursor") == null
                        })) status.value = SyncStatus.Loading
                    deferredPlaybackSync = false
                    // Don't make a server that works answer twice every minute.
                    val first = status.value != SyncStatus.Ready
                    val pendingBringOver = address != null && withContext(Dispatchers.IO) { next.db.bringOverPending() }
                    if (pendingBringOver) {
                        _bringOver.update { it?.copy(running = true, error = false) }
                        val transfer = transfer(next)
                        reaching(address, first) { transfer.resume(); next.db.setMeta("bringOverError", "false") }
                    } else if (address != null) reaching(address, first) { next.source.refresh() }
                    else withContext(Dispatchers.IO) { next.source.refresh() }
                    lastSyncCompletedAt = android.os.SystemClock.elapsedRealtime()
                    withContext(Dispatchers.IO) { next.db.initializeGettingStarted() }
                    carryPlayChoices(next)
                    launchSearchUpgradeIfNeeded()
                    status.value = SyncStatus.Ready
                    backoff.reset()
                } catch (error: Exception) {
                    if (error is CancellationException) throw error
                    if (address == null) status.value = SyncStatus.Ready else {
                        syncFailed(error)
                        retryDelay = backoff.failed()
                        // Rust leaves what an interrupted import saved unindexed.
                        if (db.portable != null) launchSearchUpgradeIfNeeded()
                    }
                    if (_bringOver.value?.job?.let { !it.complete } == true) {
                        withContext(Dispatchers.IO) { next.db.setMeta("bringOverError", "true") }
                        _bringOver.update { it?.copy(error = true) }
                    }
                } finally {
                    _bringOver.update { it?.copy(running = false) }
                }
                revision.update { it + 1 }
                triggers.awaitNext(
                    retryDelay ?: if (address == null) DeviceLibrary.PollMillis else 60_000L,
                    backingOff = retryDelay != null
                )
            }
        }
    }

    override fun onCleared() {
        val controller = mediaController
        mediaController = null
        if (controller != null) MediaController.releaseFuture(controller)
        playing.close()
        serverDraftWriter?.close()
        connectivity.unregisterNetworkCallback(callback)
        // Wait for model/download children and queued drafts before closing their databases.
        val databases = sessions.values.associate { it.db to loadedFormDrafts(it) }
        databases.keys.forEach { it.portable?.stop() }
        checkNotNull(viewModelScope.coroutineContext[Job]).invokeOnCompletion {
            databases.forEach { (db, drafts) ->
                if (drafts == null) db.close() else drafts.close(db::close)
            }
        }
    }
}

private fun classify(error: Exception): ConnectionError = when (error) {
    is LocalNetworkBlocked -> ConnectionError.LocalNetwork
    is SSLException -> ConnectionError.Tls
    is HttpFailure -> if (error.status in setOf(401,403,409)) ConnectionError.Pair else ConnectionError.Server
    is SerializationException, is SyncResponseFailure -> ConnectionError.Response
    is IllegalArgumentException -> ConnectionError.Address
    is IOException -> ConnectionError.Offline
    else -> ConnectionError.Response
}
