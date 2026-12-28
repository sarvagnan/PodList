@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.audiofx.LoudnessEnhancer
import android.net.ConnectivityManager
import android.net.Uri
import android.os.SystemClock
import androidx.compose.runtime.Immutable
import androidx.core.net.toUri
import androidx.media3.common.*
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.mp3.Mp3Extractor
import androidx.media3.session.*
import app.podlist.data.*
import app.podlist.domain.*
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.withLock
import uniffi.podlist_core_ffi.CorePlaybackContract
import uniffi.podlist_core_ffi.CorePlaybackInput
import uniffi.podlist_core_ffi.CorePlayingBar
import uniffi.podlist_core_ffi.CorePlayingButton
import uniffi.podlist_core_ffi.CorePlayingEffect
import uniffi.podlist_core_ffi.CorePlayingEvent
import uniffi.podlist_core_ffi.CorePlayingItem
import uniffi.podlist_core_ffi.CorePlayingOther
import uniffi.podlist_core_ffi.CorePlayingSleep
import uniffi.podlist_core_ffi.CorePrefetchDecision
import uniffi.podlist_core_ffi.CoreSleepRequest
import uniffi.podlist_core_ffi.CoreSleepStatus
import uniffi.podlist_core_ffi.CoreResumeReason

// A feed duration lets us draw the slider even when an MP3 response has
// neither a byte length nor a seek table. In that case Media3 would send
// every seek to zero. It can instead index frames as it reads them.
internal fun podcastExtractors() = DefaultExtractorsFactory()
    .setMp3ExtractorFlags(Mp3Extractor.FLAG_ENABLE_INDEX_SEEKING)

@Immutable
internal data class PlaybackProgress(
    val episodeId: String? = null,
    val position: Double = 0.0,
    val duration: Double? = null,
)

@Immutable
internal data class PlaybackUi(
    val playlistId: String, val playlistName: String, val metadata: PlaybackMetadata,
    val position: Double, val duration: Double?, val playing: Boolean, val speed: Float,
    val nextCount: Int, val sleep: SleepTimer?, val error: Boolean = false, val buffering: Boolean = false,
    val activePlaylistName: String = playlistName, val activeNextCount: Int = nextCount,
    val chapterIndex: Int = PlaybackPolicy.chapterIndex(metadata.chapters, position),
    val artwork: String? = PlaybackPolicy.artwork(metadata.chapters, position, metadata.episodeArtwork, metadata.podcastArtwork),
    val entryNumber: Int? = null,
    /** The Device that plays this, when it isn't this one. */
    val device: String? = null,
    /** That Device hasn't said yet that it did what was asked. */
    val waiting: Boolean = false,
) {
    /** Buffering implies Play was asked for, so controls offer Pause while waiting. */
    val active get() = playing || buffering
}
/** What a person does with playback in the app, and what the shared rules answer. */
internal interface PlaybackHost {
    /** [at] is a place someone chose, like a Chapter. Otherwise it goes on where the Episode was left. */
    fun playNow(episode: String, at: Double? = null)
    fun playEntry(playlist: String, episode: String)
    fun playRow(playlist: String, episode: String)
    fun pauseEntry(playlist: String, episode: String)
    fun switchPlaylist(playlist: String)
    fun toggle()
    /** [episode] is what the caller was looking at. Null means whatever is loaded now. */
    fun seek(seconds: Double, episode: String? = null)
    /** Forwards, or backwards when negative. */
    fun skip(seconds: Double)
    fun speed(value: Float)
    val trimmedSeconds: Double get() = 0.0
    fun sleep(timer: SleepTimer?)
    fun restore()
    fun flush()
    fun playlistAction(affected: String?, action: suspend () -> Unit)
    /** Like [playlistAction], once no other Device plays this Playlist any more. */
    fun rewind(playlist: String, action: suspend () -> Unit)
    fun perform(effect: CorePlayingEffect)
    /** Completes when nothing plays and the last Position is stored. */
    fun close(): Job
}

internal fun nowPlayingArtworkUri(context: Context, source: LibrarySource, url: String): Uri {
    val file = artworkCacheFile(context, source, url, LargeArtworkPixels)
    return if (file.isFile) CarArtworkProvider.cachedUri(context, file)
    // Only the app can take a picture out of audio.
    else if (PictureInAudio.at(url) != null) CarArtworkProvider.uri(context, url, LargeArtworkPixels)
    else source.artwork(url, LargeArtworkPixels).toUri()
}

/** Owns the player, the media session and one serial queue. [PlaybackCoordinator] sends what happens
 * to the shared Rust contract and [Media3Transport] carries out its commands. This class chooses
 * which Entry to load, from the stored Playlist.
 */
class PlaybackService : MediaLibraryService(), PlaybackHost {
    private val model get() = (application as PodListApplication).model
    private val writes get() = (application as PodListApplication).playbackWrites
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val events = PlaybackEventQueue()
    private var queueSummary = PlaybackQueueSummary()
    private lateinit var audio: ExoPlayer
    private lateinit var library: MediaLibrarySession
    private var loadedSession: Session? = null
    private var info: PlaybackMetadata? = null
    private var playlistId: String? = null
    private var settings = PlaybackSettings(1.0, 0.0, 0.0, false)
    /** The saved speed that was last applied here, or that counts less than one that came along. */
    private var savedSpeed = 1.0
    /** A speed picked here that may not be saved yet, and when. */
    private var pickedSpeed: Pair<Double, Long>? = null
    private var observedPlayed: Played? = null
    private var reportAt = 0L
    /** A queued action failed, for example on a full disk. */
    private var actionFailed = false
    // A refresh may reload the Entry and clear actionFailed before the listener taps Retry.
    private var refusedFinish: ServerLibrary? = null
    private val error get() = actionFailed || coordinator.status?.failure != null
    /** Counts loaded Entries, so work started for an earlier one is recognized. */
    private var generation = 0L
    @Volatile private var finishedEntry: FinishedEntry? = null
    private var loadedOrder: FinishedEntry? = null
    private lateinit var streams: StreamCache
    private var prefetch: Job? = null
    private var prefetchKey: String? = null
    private var prefetchChecked = false
    private val processor = PodcastProcessor()
    private var analysis: Job? = null
    override val trimmedSeconds get() = processor.trimmedSeconds
    private val contextResume = ResumeContext()
    private val clockStart = System.currentTimeMillis() - SystemClock.elapsedRealtime()
    /** Milliseconds since the epoch when the service started, then never adjusted. */
    private fun clock() = clockStart + SystemClock.elapsedRealtime()
    private val contract = CorePlaybackContract()
    private lateinit var transport: Media3Transport
    private lateinit var coordinator: PlaybackCoordinator
    private var enhancer: LoudnessEnhancer? = null

    private val devices get() = model.playing
    private lateinit var focus: PlaybackFocus
    private lateinit var outputs: PlaybackOutputs
    private lateinit var preparation: PlaybackPreparation
    /** The source that worked while getting ready, by Episode. */
    private var ready: Pair<String, String>? = null
    private lateinit var player: Player
    private val otherPlayer = OtherDevicePlayer(itemsSet = ::itemsSet) {
        if (it == CorePlayingButton.Play && (chosen != null || chosenPlays())) enqueue { pressPlay(canAsk = false) }
        else press(it, canAsk = false)
    }
    /** A call or another app silenced this, and it may go on afterwards. */
    private var interrupted = false
    private var picked: Pick? = null
    /** A car or an assistant set this and will ask to play it next. */
    private var chosen: Chosen? = null
    /** That was pressed without waiting for the request to play, which can still follow. */
    private var chosenPressedAt = NotPressed
    /** Someone moved to this place while it was paused, so it counts more than where another Device was. */
    private var exactPlace = false
    /** The Episode that a seek on its way was meant for. */
    private var seekFor: String? = null
    private var pressedPlayAt = NotPressed
    /** A seek landed after Play was pressed, so the answer to that press has an older place. */
    private var seekAfterPress = false
    /** [CorePlayingEffect.Start] came, but no sound yet. */
    private var awaitingSound = false
    private var told: Told? = null
    /** Rewinds that wait for the rules' word, with their Playlists. */
    private val rewinds = mutableListOf<Pair<String, suspend () -> Unit>>()
    private var other: OtherPlayback? = null

    override fun onCreate() {
        super.onCreate()
        val http = AuthorizedHttpDataSourceFactory { (loadedSession ?: model.session.value)?.source?.server?.origin }
        streams = StreamCache(this, http)
        scope.launch(Dispatchers.IO) { runCatching { streams.deleteEarlier() } }
        audio = ExoPlayer.Builder(this, PodcastRenderers(this, processor))
            .setMediaSourceFactory(DefaultMediaSourceFactory(DefaultDataSource.Factory(this, streams), podcastExtractors()))
            // Back 15 stays in memory. Longer seeks reuse the stream cache.
            .setLoadControl(DefaultLoadControl.Builder().setBackBuffer(60_000, true).build())
            // Without audio focus, which would go on by itself after a call. See [PlaybackFocus].
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_SPEECH).build(), false)
            .setHandleAudioBecomingNoisy(true).setWakeMode(C.WAKE_MODE_LOCAL)
            .setSeekBackIncrementMs(15_000).setSeekForwardIncrementMs(30_000).build()
        audio.setPriorityTaskManager(streams.playbackPriorities)
        transport = Media3Transport(audio, ::clock, ::openSource,
            pausing = { if (model.resumeContext.value) contextResume.pause(SystemClock.elapsedRealtime(), position()) },
            interrupted = { enqueue { pauseAudio() } },
            heard = { enqueue { coordinator.hear(it); prefetchUpcoming(); publish() } })
        coordinator = PlaybackCoordinator(contract, transport, ::clock, ::store, next = ::moveOn)
        focus = PlaybackFocus(this, lost = ::silenced, back = { enqueue {
            if (!interrupted) return@enqueue
            interrupted = false
            tell()
            devices.send(CorePlayingEvent.WantsToResume(CoreResumeReason.INTERRUPTION))
        } })
        outputs = PlaybackOutputs(this, ::outputLost)
        preparation = PlaybackPreparation {
            ExoPlayer.Builder(this).setMediaSourceFactory(DefaultMediaSourceFactory(DefaultDataSource.Factory(this, streams), podcastExtractors()))
                .setAudioAttributes(audio.audioAttributes, false).build().also { it.setPriorityTaskManager(streams.playbackPriorities) }
        }
        // Headphones, the notification, a car and every other controller come through here. They can't
        // show a question, and they never touch the real player themselves.
        player = object : ForwardingPlayer(audio) {
            override fun play() { enqueue { pressPlay(canAsk = false) } }
            override fun pause() { press(CorePlayingButton.Pause, canAsk = false) }
            override fun setPlayWhenReady(playWhenReady: Boolean) { if (playWhenReady) play() else pause() }
            override fun stop() { pause() }
            override fun seekTo(positionMs: Long) { sessionSeek(positionMs / 1000.0) }
            override fun seekTo(mediaItemIndex: Int, positionMs: Long) { sessionSeek(positionMs / 1000.0) }
            // Media3 asks for this before it plays what was chosen, which has its own place.
            override fun seekToDefaultPosition() { if (chosen == null) sessionSeek(0.0) }
            override fun seekToDefaultPosition(mediaItemIndex: Int) { seekToDefaultPosition() }
            override fun seekBack() { press(CorePlayingButton.Skip(-15.0), canAsk = false) }
            override fun seekForward() { press(CorePlayingButton.Skip(30.0), canAsk = false) }
            override fun seekToPrevious() = seekBack()
            override fun seekToNext() = seekForward()
            override fun setPlaybackSpeed(speed: Float) { press(CorePlayingButton.SetSpeed(shortSpeed(speed)), canAsk = false) }
            override fun setPlaybackParameters(playbackParameters: PlaybackParameters) { setPlaybackSpeed(playbackParameters.speed) }
            override fun prepare() = Unit
            override fun setMediaItem(mediaItem: MediaItem) = itemsSet()
            override fun setMediaItem(mediaItem: MediaItem, startPositionMs: Long) = itemsSet()
            override fun setMediaItem(mediaItem: MediaItem, resetPosition: Boolean) = itemsSet()
            override fun setMediaItems(mediaItems: List<MediaItem>) = itemsSet()
            override fun setMediaItems(mediaItems: List<MediaItem>, resetPosition: Boolean) = itemsSet()
            override fun setMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long) = itemsSet()
            override fun addMediaItem(mediaItem: MediaItem) = Unit
            override fun addMediaItem(index: Int, mediaItem: MediaItem) = Unit
            override fun addMediaItems(mediaItems: List<MediaItem>) = Unit
            override fun addMediaItems(index: Int, mediaItems: List<MediaItem>) = Unit
            override fun replaceMediaItem(index: Int, mediaItem: MediaItem) = Unit
            override fun replaceMediaItems(fromIndex: Int, toIndex: Int, mediaItems: List<MediaItem>) = Unit
            override fun removeMediaItem(index: Int) = Unit
            override fun removeMediaItems(fromIndex: Int, toIndex: Int) = Unit
            override fun clearMediaItems() = Unit
            override fun getAvailableCommands(): Player.Commands = super.getAvailableCommands().buildUpon()
                .remove(Player.COMMAND_SEEK_TO_NEXT).remove(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
                .remove(Player.COMMAND_SEEK_TO_PREVIOUS).remove(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
                .add(Player.COMMAND_SEEK_BACK).add(Player.COMMAND_SEEK_FORWARD).build()
        }
        val activity = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        library = MediaLibrarySession.Builder(this, player, Browser())
            .setSessionActivity(activity)
            .setMediaButtonPreferences(listOf(
                CommandButton.Builder(CommandButton.ICON_SKIP_BACK_15).setPlayerCommand(Player.COMMAND_SEEK_BACK).setDisplayName(getString(R.string.back_15)).build(),
                CommandButton.Builder(CommandButton.ICON_SKIP_FORWARD_30).setPlayerCommand(Player.COMMAND_SEEK_FORWARD).setDisplayName(getString(R.string.forward_30)).build()
            )).build()
        audio.addListener(object : Player.Listener {
            override fun onTimelineChanged(timeline: Timeline, reason: Int) {
                if (reason != Player.TIMELINE_CHANGE_REASON_SOURCE_UPDATE || audio.isCurrentMediaItemDynamic) return
                // Capture the measurement and its identity together. A queued source change
                // must never write this duration against the following Episode.
                val millis = audio.duration.takeIf { it > 0 } ?: return
                val metadata = info ?: return
                val session = loadedSession ?: return
                writes.submit { session.db.rememberDuration(metadata, millis / 1000.0) }
            }
            override fun onIsPlayingChanged(isPlaying: Boolean) { if (isPlaying) enqueue { resolveChapters() } }
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { if (!playWhenReady) events.refresh() }
            override fun onAudioSessionIdChanged(audioSessionId: Int) { boost() }
        })
        model.playbackHost = this
        scope.launch {
            while (isActive) {
                val action = events.next(refresh = ::refresh, tick = ::tick)
                try { action() } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    if (failure is UnsupportedServerChange) {
                        refusedFinish = loadedSession?.source as? ServerLibrary
                        refusedFinish?.askHealthAgain()
                        model.messages.trySend(AppMessage(R.string.playback_server_update, feedbackSheet = model.feedbackSheet))
                    }
                    android.util.Log.w("PodList", "Playback action failed", failure)
                    actionFailed = true
                    transport.halt()
                    publish()
                }
            }
        }
        scope.launch { model.revision.collect { events.refresh() } }
        scope.launch { showOther() }
        scope.launch {
            model.resumeContext.collect { enabled ->
                processor.detectBoundaries = enabled
                if (!enabled) contextResume.clear()
            }
        }
        // Car lists refresh off the playback queue, so transport commands never wait behind them.
        scope.launch { model.revision.collectLatest { refreshBrowsers() } }
        scope.launch {
            while (isActive) {
                delay(500)
                if (audio.playWhenReady || coordinator.status?.sleep is CoreSleepStatus.Until) events.tick()
            }
        }
    }

    private suspend fun refresh() {
        refreshMetadata()
        follow()
        prefetchChecked = false
        refreshQueueSummary()
        publish()
    }

    private fun tick() {
        if (!audio.playWhenReady && coordinator.status?.sleep !is CoreSleepStatus.Until) return
        transport.tick(knownDuration()?.minus(settings.skipOutro)?.takeIf { settings.skipOutro > 0 })
        val timed = coordinator.status?.sleep is CoreSleepStatus.Until
        if (coordinator.tick()) prefetchUpcoming()
        // The Sleep timer ran out during a call, so nothing goes on after it.
        if (timed && coordinator.status?.sleep == null) interrupted = false
        publishTick()
    }

    private fun enqueue(action: suspend () -> Unit) = events.command(action)
    /** After a failure the player no longer follows seeks, and the next Play loads where the listener is. */
    private fun position() = coordinator.status?.takeIf { it.failure != null }?.position ?: transport.position
    private fun knownDuration(): Double? = transport.duration ?: info?.duration
    private suspend fun edit(change: Change) {
        edits(listOf(change))
    }
    private suspend fun edits(changes: List<Change>) {
        val session = loadedSession ?: model.session.value ?: return
        val at = System.currentTimeMillis()
        writes.submit { session.db.recordAll(changes, at) }.await()
    }
    /** Reports from the contract, in order. Those of steady playback leave the sync for later. */
    private fun store(changes: List<Change>, prompt: Boolean): Deferred<Unit>? {
        val session = loadedSession ?: return null
        if (changes.isEmpty()) return writes.submit { model.flushDeferredSync() }
        changes.filterIsInstance<Change.ReportPosition>().lastOrNull()?.let { reportAt = it.listenedAt }
        val at = System.currentTimeMillis()
        val deferSync = !prompt && changes.all { it is Change.ReportPosition || it is Change.RecordListening }
        return writes.submit {
            session.db.recordPlayback(changes, at, triggerSync = !deferSync)?.let { finishedEntry = it }
            if (deferSync) model.requestDeferredSync()
        }
    }
    /** The Entry ended and Played is stored, so the Cursor says what is next. Playback keeps its audio
     * focus, wake lock and foreground service on the way there. */
    private suspend fun moveOn(play: Boolean) {
        complete()
        follow(force = true, play = play)
    }
    private suspend fun follow(force: Boolean = false, play: Boolean = false) {
        if (!force && coordinator.holdLoaded(audio.playWhenReady)) return
        // The stored Position decides where a reload of the same Entry starts.
        if (force) coordinator.flush()
        val session = model.session.value ?: return
        val (state, target) = withContext(Dispatchers.IO) {
            val state = session.db.loadState()
            state to PlaybackPolicy.target(state)
        }
        if (target == null) {
            contextResume.clear()
            coordinator.stop()
            info = null; actionFailed = false; cancelPrefetch(); clearPlayback()
            return
        }
        val playlist = target.playlist
        val entry = target.entry
        if (!force && info?.episodeId == entry.episodeId && playlistId == playlist.id && !coordinator.finished) {
            if (!audio.playWhenReady && entry.positionAt > reportAt && kotlin.math.abs(position() - entry.position) >= 1) {
                contextResume.clear()
                exactPlace = false
                coordinator.moved(entry.position)
                reportAt = entry.positionAt
                publish()
            }
            return
        }
        load(session, state, playlist.id, entry.episodeId, null, play)
    }
    private suspend fun sources(session: Session, metadata: PlaybackMetadata) = PlaybackPolicy.sources(
        model.downloads(session).storedUri(metadata.episodeId), metadata.audioUrl, session.source.audioFallback(metadata.episodeId))
    /** [start] says where and how fast. Otherwise its Entry and the settings do. */
    private suspend fun load(session: Session, state: State, playlist: String, episode: String, start: CorePlayingItem?, play: Boolean) {
        val metadata = withContext(Dispatchers.IO) { session.db.playbackMetadata(episode) }
        val found = ready?.takeIf { it.first == episode }?.second
        val sources = sources(session, metadata).sortedByDescending { it == found }
        ready = null
        coordinator.flush()
        // From here to the load nothing suspends, so the player and [info] change together.
        generation++
        loadedSession = session
        playlistId = playlist
        info = metadata
        exactPlace = false
        contextResume.clear()
        cancelPrefetch()
        finishedEntry = null
        loadedOrder = PlaybackPolicy.finishing(state, playlist, episode)
        processor.beginEntry()
        updateSettings(state, metadata)
        savedSpeed = settings.speed
        reportAt = System.currentTimeMillis()
        actionFailed = false
        observedPlayed = state.episodeStates[episode]?.played
        transport.prepare(sources)
        coordinator.load(LoadedEntry(playlist, episode, metadata.subscriptionId, metadata.playedThreshold),
            start?.position ?: startPosition(state, playlist, metadata), start?.speed ?: settings.speed, metadata.duration, play)
        // Stored Chapters show now; looking for others waits until it plays.
        chapterLookups.load(episode)
        refreshQueueSummary()
        publish()
    }
    private fun startPosition(state: State, playlist: String, metadata: PlaybackMetadata): Double {
        val entry = state.playlists.find { it.id == playlist }?.entries?.find { it.episodeId == metadata.episodeId }
        val skipIntro = PlaybackPolicy.settings(state.playbackSettings, metadata.override).skipIntro
        return PlaybackPolicy.startPosition(entry?.position ?: 0.0, metadata.duration, skipIntro)
    }
    private fun item(source: String, position: Double): MediaItem {
        val metadata = info!!
        return MediaItem.Builder().setMediaId(CarBrowse.id(CarBrowse.Node.Entry(playlistId!!, metadata.episodeId)))
            .setUri(source).setCustomCacheKey(streams.key(loadedSession!!.source.key, source, metadata.audioUpdatedAt))
            .setMediaMetadata(systemMetadata(loadedSession!!, metadata, position)).build()
    }
    private fun systemMetadata(session: Session, metadata: PlaybackMetadata, position: Double): MediaMetadata {
        val artwork = PlaybackPolicy.artwork(metadata.chapters, position, metadata.episodeArtwork, metadata.podcastArtwork)
        return MediaMetadata.Builder()
            .setTitle(metadata.title ?: getString(R.string.metadata_pending)).setArtist(metadata.podcast ?: getString(R.string.app_name))
            .setAlbumTitle(metadata.podcast).setArtworkUri(artwork?.let { nowPlayingArtworkUri(this, session.source, it) })
            .setIsBrowsable(false).setIsPlayable(true).setMediaType(MediaMetadata.MEDIA_TYPE_PODCAST_EPISODE).build()
    }
    /** What Media3 should hold for the loaded Entry when a controller asks it to resume. */
    private fun resumption(): MediaSession.MediaItemsWithStartPosition {
        val source = transport.source?.takeIf { info != null }
        return MediaSession.MediaItemsWithStartPosition(listOfNotNull(source?.let { item(it, position()) }), 0, (position() * 1000).toLong())
    }
    private fun openSource(source: String, position: Double): MediaItem {
        analysis?.cancel()
        processor.gain = null
        val local = source.toUri()
        if (local.scheme == "file") local.path?.let { path ->
            analysis = scope.launch {
                val map = withContext(Dispatchers.IO) { DownloadAnalysis.prepare(java.io.File(path)) }
                ensureActive()
                processor.gain = map
            }
        }
        boost()
        return item(source, position)
    }
    private suspend fun complete() {
        val session = loadedSession ?: return
        val playlist = playlistId ?: return
        val episode = info?.episodeId ?: return
        writes.submit { session.db.completeEntry(playlist, episode, finishedEntry, System.currentTimeMillis()) }.await()
    }
    /** Fetch the start of the Entry the queue would play now, once the loaded one has audio to spare.
     * Only bytes move: nothing here touches the Playlist, Positions or listening reports. */
    private fun prefetchUpcoming() {
        val metadata = info ?: return
        val session = loadedSession ?: return
        val playlist = playlistId ?: return
        val metered = getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered
        when (coordinator.prefetch(audio.bufferedPosition / 1000.0, settings.skipOutro, metered)) {
            CorePrefetchDecision.CANCEL -> { cancelPrefetch(); return }
            CorePrefetchDecision.WAIT -> return
            CorePrefetchDecision.FETCH -> if (prefetchChecked) return
        }
        prefetchChecked = true
        val token = generation
        scope.launch {
            val next = withContext(Dispatchers.IO) {
                PlaybackPolicy.upcoming(session.db.loadState(), playlist, metadata.episodeId, finishedEntry)
                    ?.let { it to session.db.playbackMetadata(it.entry.episodeId) }
            }
            val url = next?.let { (target, upcoming) ->
                PlaybackPolicy.sources(model.downloads(session).storedUri(target.entry.episodeId), upcoming.audioUrl,
                    session.source.audioFallback(target.entry.episodeId)).firstOrNull()
            }
            if (generation != token) return@launch
            val key = url?.let { streams.key(session.source.key, it, next.second.audioUpdatedAt) }
            if (key == prefetchKey) return@launch
            cancelPrefetch()
            if (key == null) return@launch
            prefetchKey = key
            val upcoming = next.second
            val start = PlaybackPolicy.startPosition(next.first.entry.position, upcoming.duration, settings.skipIntro)
            prefetch = scope.launch {
                try { runInterruptible(Dispatchers.IO) { streams.prefetch(url, key, start, upcoming.duration) } }
                catch (error: CancellationException) { throw error }
                // Playback fetches the Entry itself when its turn comes.
                catch (error: Exception) { android.util.Log.i("PodList", "Upcoming audio was not prefetched", error) }
            }
        }
    }
    private fun cancelPrefetch() {
        prefetchKey = null
        prefetchChecked = false
        streams.cancelPrefetch()
        prefetch?.cancel()
        prefetch = null
    }
    // Presses go to the shared rules, and only their answer starts sound here.

    private fun wanted() = info != null && audio.playWhenReady && coordinator.status?.ended != true && !error
    private fun press(button: CorePlayingButton, canAsk: Boolean = true, exact: Boolean = false) =
        devices.send(CorePlayingEvent.Press(button, canAsk, exact))
    private fun sessionSeek(seconds: Double) {
        seekFor = info?.episodeId
        press(CorePlayingButton.Seek(seconds), canAsk = false)
    }
    /** Media3 took over what was chosen. It asks to play next, but not when something plays already. */
    private fun itemsSet() {
        if (chosen == null || !(devices.controlled?.playing ?: wanted())) return
        enqueue {
            pressPlay(canAsk = false)
            chosenPressedAt = SystemClock.elapsedRealtime()
        }
    }
    private fun chosenPlays() = SystemClock.elapsedRealtime() - chosenPressedAt < 500
    private suspend fun pressPlay(canAsk: Boolean) {
        val set = chosen?.takeIf { SystemClock.elapsedRealtime() - it.at < ChosenMillis }
        chosen = null
        if (set != null) return pick(set.item, set.how, canAsk)
        if (!canAsk && chosenPlays()) { chosenPressedAt = NotPressed; return }
        if (devices.controlled == null) {
            if (info == null) {
                val session = model.session.value ?: return
                val state = withContext(Dispatchers.IO) { session.db.loadState() }
                val playlist = state.playlists.find { it.id == state.activePlaylistId } ?: return
                val first = playlist.entries.firstOrNull()
                if (playlist.cursor == null && first != null)
                    return pick(itemFor(session, first.episodeId, playlist.id), How.Entry, canAsk)
                follow(force = true)
            } else if (!coordinator.stuck) follow(force = actionFailed)
            // The rules go on with what they were last told.
            tell()
            seekAfterPress = false
        }
        pressedPlayAt = SystemClock.elapsedRealtime()
        press(CorePlayingButton.Play, canAsk, exactPlace)
    }
    private fun pick(item: CorePlayingItem, how: How, canAsk: Boolean = true, exact: Boolean = false) {
        picked = Pick(item.episodeId, item.playlistId, how)
        pressedPlayAt = SystemClock.elapsedRealtime()
        press(CorePlayingButton.PlayEntry(item), canAsk, exact || exactPlace && isLoaded(item))
    }
    /** With the place, speed and Sleep timer it would have here. Without a Playlist it is for the active one. */
    private suspend fun itemFor(session: Session, episode: String, playlist: String?, at: Double? = null): CorePlayingItem {
        val (state, metadata) = withContext(Dispatchers.IO) { session.db.loadState() to session.db.playbackMetadata(episode) }
        val holder = playlist ?: state.activePlaylistId
        val here = current()?.takeIf { it.episodeId == episode && it.playlistId == holder && coordinator.status?.ended == false }
        if (here != null) return if (at == null) here else here.copy(position = at)
        return CorePlayingItem(episode, holder, at ?: startPosition(state, holder, metadata), metadata.duration,
            PlaybackPolicy.settings(state.playbackSettings, metadata.override).speed, currentSleep())
    }
    private fun currentSleep(): CorePlayingSleep? = when (val sleep = coordinator.status?.sleep) {
        null -> null
        is CoreSleepStatus.Until -> CorePlayingSleep.After(((sleep.at - clock()) / 1000.0).coerceAtLeast(0.0))
        is CoreSleepStatus.ChapterEnd -> CorePlayingSleep.ChapterEnd
        CoreSleepStatus.EpisodeEnd -> CorePlayingSleep.EpisodeEnd
    }
    /** In another Playlist the same Episode has a place of its own. */
    private fun isLoaded(item: CorePlayingItem) = item.episodeId == info?.episodeId && item.playlistId == playlistId
    private fun current(): CorePlayingItem? = info?.let {
        CorePlayingItem(it.episodeId, playlistId, position(), knownDuration(), shortSpeed(audio.playbackParameters.speed), currentSleep())
    }
    /** Tells the rules, and so the other Devices, what the player here does when that changed. */
    private fun tell() {
        val item = current()
        val playing = wanted()
        val now = SystemClock.elapsedRealtime()
        if (awaitingSound && (audio.isPlaying || error)) {
            awaitingSound = false
            if (error) devices.send(CorePlayingEvent.StartFailed(false))
        }
        if (!playing && !interrupted) focus.give()
        if (told?.stillTrue(item, playing, now) == true) return
        told = Told(item, playing, now)
        devices.send(CorePlayingEvent.Player(item, playing))
    }

    override fun perform(effect: CorePlayingEffect) {
        when (effect) {
            is CorePlayingEffect.Prepare -> prepare(effect.id, effect.item)
            is CorePlayingEffect.Abandon -> preparation.drop(effect.id)
            is CorePlayingEffect.Start -> model.session.value.let { from ->
                enqueue { if (model.session.value === from) startSound(effect.item, effect.picked) }
            }
            CorePlayingEffect.PauseAndReport -> enqueue { yieldSound() }
            is CorePlayingEffect.Do -> enqueue { carryOut(effect.button) }
            is CorePlayingEffect.Rewind -> takeRewind(effect.playlistId)?.let(::enqueue)
            // A message says that the other Device didn't answer.
            is CorePlayingEffect.RewindDropped -> takeRewind(effect.playlistId)
            is CorePlayingEffect.Tell -> model.tellPlaying(effect.message)
        }
    }
    /** The only way to sound. */
    private suspend fun startSound(answer: CorePlayingItem, isPick: Boolean) {
        try { carryOutStart(answer, isPick) } catch (failure: Exception) {
            if (failure is CancellationException) throw failure
            // For example on a full disk. The rules wait for sound that won't come.
            awaitingSound = false
            devices.send(CorePlayingEvent.StartFailed(false))
            throw failure
        }
    }
    private suspend fun carryOutStart(answer: CorePlayingItem, isPick: Boolean) {
        val session = model.session.value ?: return
        val item = if (seekAfterPress && !isPick && isLoaded(answer)) answer.copy(position = position()) else answer
        seekAfterPress = false
        val pick = picked?.takeIf { isPick && it.episode == item.episodeId && it.playlist == item.playlistId }
        picked = null; chosen = null; interrupted = false; pressedPlayAt = NotPressed
        preparation.drop()
        val allowed = focus.take()
        awaitingSound = allowed
        // Going on with what is loaded replaces nothing, so that doesn't wait for the disk.
        if (isPick) coordinator.flush()
        loadedSession = session
        val playlist = if (isPick) recordPick(session, pick, item) else item.playlistId ?: playlistId
            ?: withContext(Dispatchers.IO) { session.db.loadState().activePlaylistId }
        val server = session.source as? ServerLibrary
        if (server != null && server === refusedFinish) {
            withContext(Dispatchers.IO) { server.refreshIfUnsupported(Change.FinishEntry(item.episodeId, playlist)) }
            refusedFinish = null
        }
        val loaded = info?.episodeId == item.episodeId
        if (loaded && playlistId == playlist && coordinator.status?.ended == false && !error && !coordinator.stuck) {
            if (kotlin.math.abs(position() - item.position) >= SamePlace) {
                contextResume.clear()
                coordinator.send(CorePlaybackInput.Seek(item.position))
            }
            if (shortSpeed(audio.playbackParameters.speed) != item.speed) coordinator.send(CorePlaybackInput.SetSpeed(item.speed))
            if (allowed && !wanted()) resume()
            if (!sameSleep(currentSleep(), item.sleep, 0.0)) setSleep(item.sleep)
        } else if (loaded && !isPick && coordinator.stuck) {
            // It is over, and moving on failed, for example on a full disk or an old server.
            coordinator.retryFinish()
            actionFailed = false
            if (info != null && allowed) resume()
        } else {
            if (!isPick) coordinator.flush()
            val state = withContext(Dispatchers.IO) { session.db.loadState() }
            load(session, state, playlist, item.episodeId, item, allowed)
            if (!sameSleep(currentSleep(), item.sleep, 0.0)) setSleep(item.sleep)
        }
        exactPlace = false
        publish()
        if (!allowed) devices.send(CorePlayingEvent.StartFailed(false))
    }
    /** What Play records for something that was picked. Returns the Playlist it plays from. */
    private suspend fun recordPick(session: Session, pick: Pick?, item: CorePlayingItem): String {
        val state = withContext(Dispatchers.IO) { session.db.loadState() }
        val playlist = state.playlists.find { it.id == item.playlistId }
        // Picked on another Device: from its Playlist when it is in there.
        val how = pick?.how ?: if (playlist?.entries?.any { it.episodeId == item.episodeId } == true) How.Row else How.Now
        if (how == How.Now || playlist == null) return placeNow(session, item.episodeId)
        when (how) {
            How.Row -> placeRow(session, playlist.id, item.episodeId)
            How.Switch -> edits(listOfNotNull(Change.SetActivePlaylist(playlist.id),
                Change.SetCursor(playlist.id, item.episodeId).takeIf { playlist.cursor != item.episodeId }))
            else -> edits(listOf(Change.SetActivePlaylist(playlist.id), Change.SetCursor(playlist.id, item.episodeId)))
        }
        return playlist.id
    }
    /** Playback moved to another Device, which waits for this exact place. */
    private suspend fun yieldSound() {
        val sleep = currentSleep()
        if (info != null) {
            pauseAudio()
            if (sleep != null) coordinator.sleep(null)
            coordinator.flush()
        }
        val item = current()?.copy(sleep = sleep) ?: told?.item
        if (item != null) devices.send(CorePlayingEvent.Yielded(item))
        told = null
        publish()
        model.syncNow()
    }
    /** What a button does here, pressed on this Device or on one that controls it. */
    private suspend fun carryOut(button: CorePlayingButton) {
        when (button) {
            CorePlayingButton.Pause -> { pressedPlayAt = NotPressed; pauseAudio() }
            is CorePlayingButton.Seek -> {
                val meant = seekFor
                seekFor = null
                // A tap near the end can arrive after the queue advanced. Its Position belongs to the
                // finished Episode and would drop the next one into the middle.
                if (meant == null || meant == info?.episodeId) seekHere(button.position)
            }
            is CorePlayingButton.Skip -> seekHere(position() + button.seconds)
            CorePlayingButton.Next -> seekHere(position() + 30)
            CorePlayingButton.Previous -> seekHere(position() - 15)
            is CorePlayingButton.SetSpeed -> info?.let { model.saveSpeed(it, button.speed) }
            is CorePlayingButton.SetSleep -> setSleep(button.sleep)
            CorePlayingButton.Play, is CorePlayingButton.PlayEntry -> Unit
        }
    }
    private suspend fun seekHere(seconds: Double) {
        if (info == null) return
        val target = seconds.coerceIn(0.0, knownDuration() ?: Double.MAX_VALUE)
        // A paused, unprepared item has no seek map yet. It can still accept
        // a start position. Only reject a confirmed non-seekable source.
        if (target > 0 && audio.playbackState == Player.STATE_READY && !audio.isCurrentMediaItemSeekable) {
            model.messages.trySend(AppMessage(R.string.seek_unavailable, feedbackSheet = model.feedbackSheet))
            return
        }
        contextResume.clear()
        coordinator.send(CorePlaybackInput.Seek(target))
        if (!wanted()) {
            exactPlace = true
            seekAfterPress = SystemClock.elapsedRealtime() - pressedPlayAt < 500
        }
        publish()
    }
    /** Gets an Episode ready to go on here while the other Device still plays it. */
    private fun prepare(id: ULong, item: CorePlayingItem) {
        preparation.begin(id)
        ready = null
        scope.launch {
            val sources = try {
                val session = checkNotNull(model.session.value) { "No Library" }
                suspend fun read() = withContext(Dispatchers.IO) { session.db.playbackMetadata(item.episodeId) }
                var metadata = read()
                if (metadata.title == null && metadata.audioUrl == null) {
                    // It is new, and its Episode hasn't arrived here yet.
                    val sync = scope.async(Dispatchers.IO) { runCatching { session.source.refresh() } }
                    withTimeoutOrNull(SyncFirstMillis) { sync.await() }
                    metadata = read()
                }
                sources(session, metadata).map { source ->
                    MediaItem.Builder().setMediaId(source).setUri(source)
                        .setCustomCacheKey(streams.key(session.source.key, source, metadata.audioUpdatedAt)).build()
                }
            } catch (error: CancellationException) { throw error }
            catch (error: Exception) {
                android.util.Log.w("PodList", "Couldn't find the Episode to prepare", error)
                emptyList()
            }
            preparation.load(id, sources, item.position) { source ->
                ready = source?.let { item.episodeId to it.mediaId }
                if (source == null) preparation.drop(id)
                devices.send(if (source != null) CorePlayingEvent.Prepared(id) else CorePlayingEvent.PrepareFailed(id))
            }
        }
    }
    /** The headphones are gone. The player pauses itself for that, but only while it plays. After a call
     * it may be about to go on, and playback may be on its way here: that would come out of the speaker. */
    private fun outputLost() {
        if (audio.playWhenReady) return
        interrupted = false
        devices.send(CorePlayingEvent.OutputLost)
        enqueue { publish() }
    }
    private fun silenced(forGood: Boolean) {
        val playing = wanted()
        // At once, because the queue can be busy. What it does meanwhile must not give the focus back.
        if (playing) {
            interrupted = !forGood
            audio.pause()
        }
        enqueue {
            if (!playing) {
                if (forGood) interrupted = false
                if (!wanted()) return@enqueue
                interrupted = !forGood
            }
            coordinator.send(CorePlaybackInput.Pause)
            contextResume.clear()
            publish()
        }
    }
    /** Stay in the foreground during a call, or Android wouldn't let playback go on after a long one. */
    override fun onUpdateNotificationAsync(session: MediaSession, startInForegroundRequired: Boolean): ListenableFuture<Void> =
        super.onUpdateNotificationAsync(session, startInForegroundRequired || interrupted)
    private suspend fun resume() {
        if (model.resumeContext.value && !audio.playWhenReady) {
            val pos = position()
            val chapter = info?.chapters?.lastOrNull { it.start <= pos }?.start ?: 0.0
            // Not a seek for the contract, so peers don't see one. Normal played samples
            // will report the next Position.
            transport.resumeAt = contextResume.consume(SystemClock.elapsedRealtime(), pos, maxOf(chapter, settings.skipIntro), processor.boundaries)
        }
        try { coordinator.send(CorePlaybackInput.Play) } finally { transport.resumeAt = null }
        publish()
    }
    private suspend fun pauseAudio() {
        interrupted = false
        coordinator.send(CorePlaybackInput.Pause)
        publish()
    }
    /** Adds or moves the Episode where this Device's Play setting says, as one step to Undo.
     * Returns the Active Playlist. */
    private suspend fun placeNow(session: Session, episode: String): String = model.editLock.withLock {
        lateinit var before: Playlist
        lateinit var after: Playlist
        writes.submit {
            session.db.transaction {
                fun active() = loadState().let { state -> state.playlists.first { it.id == state.activePlaylistId } }
                before = active()
                recordAll(PlayRules.changes(before, episode, model.playPlacement.value), System.currentTimeMillis())
                after = active()
            }
        }.await()
        // Starting the current Episode again changes nothing that Undo could restore.
        fun Playlist.order() = cursor to entries.map { it.episodeId }
        if (before.order() != after.order()) recordStart(session, episode, after, EpisodeActions.undoAdd(before, listOf(episode)))
        after.id
    }
    private suspend fun recordStart(session: Session, episode: String, playlist: Playlist, undo: List<Change>) {
        val title = withContext(Dispatchers.IO) {
            session.db.query("SELECT title FROM episode WHERE id = ?", listOf(episode)).firstOrNull()?.get("title") as? String
        } ?: getString(R.string.episode)
        model.recordHistory(session, AppMessage(R.string.episode_started_in, formatArgs = listOf(title, playlist.name)),
            model.changesStep(session, undo, playlist.id), notify = false)
    }
    /** Starts an Entry from its Playlist's own list and moves it where this Device's setting says.
     * A move is one step to Undo, with the Playlist that was active before. */
    private suspend fun placeRow(session: Session, playlist: String, episode: String) {
        val play = model.playlistPlay.value
        val activate = Change.SetActivePlaylist(playlist)
        if (play == PlaylistPlay.Keep) return edits(listOf(activate, Change.SetCursor(playlist, episode)))
        model.editLock.withLock {
            lateinit var state: State
            var changes = emptyList<Change>()
            writes.submit {
                session.db.transaction {
                    state = loadState()
                    changes = state.playlists.find { it.id == playlist }?.let { PlayRules.rowChanges(it, episode, play) }.orEmpty()
                    recordAll(listOf(activate) + changes, System.currentTimeMillis())
                }
            }.await()
            if (changes.none { it is Change.MoveEntry }) return@withLock
            val before = state.playlists.first { it.id == playlist }
            val undo = EpisodeActions.undoAdd(before, listOf(episode)) +
                listOfNotNull(state.activePlaylistId.takeIf { it != playlist }?.let(Change::SetActivePlaylist))
            recordStart(session, episode, before, undo)
        }
    }
    override fun playNow(episode: String, at: Double?) = pickLater(episode, null, How.Now, at)
    override fun playEntry(playlist: String, episode: String) = pickLater(episode, playlist, How.Entry)
    override fun playRow(playlist: String, episode: String) = pickLater(episode, playlist, How.Row)
    private fun pickLater(episode: String, playlist: String?, how: How, at: Double? = null) = enqueue {
        val session = model.session.value ?: return@enqueue
        pick(itemFor(session, episode, playlist, at), how, exact = at != null)
    }
    override fun pauseEntry(playlist: String, episode: String) = enqueue {
        // A row action can reach the player after auto-advance or an external pause.
        val there = devices.controlled
        val playing = if (there != null) there.playing && there.device.item.episodeId == episode &&
                (other?.playlistId ?: playlist) == playlist
            else playlistId == playlist && info?.episodeId == episode && wanted()
        if (playing) press(CorePlayingButton.Pause)
    }
    override fun switchPlaylist(playlist: String) = enqueue {
        val session = model.session.value ?: return@enqueue
        val next = withContext(Dispatchers.IO) { session.db.loadState().playlists.find { it.id == playlist } } ?: return@enqueue
        val entry = next.entries.find { it.episodeId == next.cursor } ?: next.entries.firstOrNull()
        if (entry != null) return@enqueue pick(itemFor(session, entry.episodeId, playlist), How.Switch)
        // Nothing to play, so nobody has to be asked.
        coordinator.flush()
        loadedSession = session
        edit(Change.SetActivePlaylist(playlist))
        follow(force = true)
    }
    override fun toggle() = enqueue {
        val there = devices.controlled
        // A second tap can come before the answer to the first.
        val starting = SystemClock.elapsedRealtime() - pressedPlayAt < 500 && devices.view.value.question == null
        when {
            there != null -> press(if (there.playing) CorePlayingButton.Pause else CorePlayingButton.Play)
            wanted() || starting || devices.view.value.moving -> press(CorePlayingButton.Pause)
            else -> pressPlay(canAsk = true)
        }
    }
    override fun seek(seconds: Double, episode: String?) = enqueue {
        val there = devices.controlled
        val shown = if (there != null) there.device.item.episodeId else info?.episodeId
        if (shown == null || episode != null && episode != shown) return@enqueue
        if (there != null) expectOther(seconds) else seekFor = shown
        press(CorePlayingButton.Seek(seconds))
    }
    override fun skip(seconds: Double) = enqueue {
        if (devices.controlled != null) other?.let { expectOther(it.position() + seconds) }
        press(CorePlayingButton.Skip(seconds))
    }
    override fun speed(value: Float) = enqueue {
        if (!value.isFinite() || value !in 0.25f..4f) return@enqueue
        if (devices.controlled != null) return@enqueue press(CorePlayingButton.SetSpeed(shortSpeed(value)))
        pickedSpeed = shortSpeed(value) to SystemClock.elapsedRealtime()
        if (value == audio.playbackParameters.speed) return@enqueue
        coordinator.send(CorePlaybackInput.SetSpeed(value.toDouble()))
        publish()
    }
    override fun sleep(timer: SleepTimer?) = press(CorePlayingButton.SetSleep(when (timer) {
        null -> null
        is SleepTimer.Until -> CorePlayingSleep.After((timer.elapsedRealtimeMillis - SystemClock.elapsedRealtime()) / 1000.0)
        is SleepTimer.ChapterEnd -> CorePlayingSleep.ChapterEnd
        SleepTimer.EpisodeEnd -> CorePlayingSleep.EpisodeEnd
    }))
    private suspend fun setSleep(sleep: CorePlayingSleep?) {
        val chapters = info?.chapters.orEmpty().map { it.start }
        coordinator.sleep(when (sleep) {
            null -> null
            is CorePlayingSleep.After -> CoreSleepRequest.After(sleep.remainingSeconds)
            CorePlayingSleep.ChapterEnd -> if (chapters.isEmpty()) CoreSleepRequest.EpisodeEnd else CoreSleepRequest.ChapterEnd(chapters)
            CorePlayingSleep.EpisodeEnd -> CoreSleepRequest.EpisodeEnd
        })
        prefetchUpcoming()
        publish()
    }
    private val sleepTimer: SleepTimer? get() = when (val sleep = coordinator.status?.sleep) {
        null -> null
        is CoreSleepStatus.Until -> SleepTimer.Until(sleep.at - clockStart)
        is CoreSleepStatus.ChapterEnd -> SleepTimer.ChapterEnd(sleep.position)
        CoreSleepStatus.EpisodeEnd -> SleepTimer.EpisodeEnd
    }
    override fun restore() = enqueue { if (info == null) follow() }
    override fun flush() = enqueue { coordinator.flush() }
    override fun rewind(playlist: String, action: suspend () -> Unit) {
        rewinds += playlist to { reloadAround(playlist, action) }
        devices.send(CorePlayingEvent.WantsToRewind(playlist))
    }
    /** The oldest one of this Playlist. */
    private fun takeRewind(playlist: String) =
        rewinds.indexOfFirst { it.first == playlist }.takeIf { it >= 0 }?.let { rewinds.removeAt(it).second }
    override fun playlistAction(affected: String?, action: suspend () -> Unit) = enqueue { reloadAround(affected, action) }
    private suspend fun reloadAround(affected: String?, action: suspend () -> Unit) {
        val reload = affected == null || affected == playlistId
        // Serialize the final sample before Rewind/Delete; no late report can overwrite the result.
        if (reload) { pauseAudio(); coordinator.flush() }
        action()
        if (reload) { follow(force = true); publish() }
    }
    override fun close(): Job {
        val closed = CompletableDeferred<Unit>()
        enqueue {
            try {
                pauseAudio(); coordinator.flush()
                coordinator.stop()
                info = null; loadedSession = null; actionFailed = false
                picked = null; chosen = null; rewinds.clear()
                preparation.drop()
                cancelPrefetch()
                clearPlayback()
                // The next Library starts with nothing from this one, even though its keys differ.
                scope.launch(Dispatchers.IO) { runCatching { streams.clear() } }
            } finally { closed.complete(Unit) }
        }
        return closed
    }
    private fun updateSettings(state: State, metadata: PlaybackMetadata) {
        settings = PlaybackPolicy.settings(state.playbackSettings, metadata.override)
        val next = (state.audioSettings ?: AudioSettings.Empty)
            .resolve(metadata.subscriptionId.orEmpty(), settings.volumeBoost)
        val changed = processor.options.volumeBoost != next.volumeBoost
        processor.options = next
        if (changed) boost()
    }
    private fun boost() {
        enhancer?.release(); enhancer = null
        if (processor.options.volumeBoost && audio.audioSessionId != C.AUDIO_SESSION_ID_UNSET) {
            enhancer = runCatching { LoudnessEnhancer(audio.audioSessionId).apply { setTargetGain(600); enabled = true } }.getOrNull()
        }
    }
    /** A speed that came along when playback moved here stays until the saved one changes. */
    private suspend fun followSpeed() {
        val saved = settings.speed
        if (saved == savedSpeed) return
        val mine = pickedSpeed?.takeIf { SystemClock.elapsedRealtime() - it.second < 2_000 }?.first
        // Of several picked in a row, this is an earlier one.
        if (mine != null && mine != saved) return
        pickedSpeed = null
        savedSpeed = saved
        if (shortSpeed(audio.playbackParameters.speed) != saved) coordinator.send(CorePlaybackInput.SetSpeed(saved))
    }
    private suspend fun refreshMetadata() {
        val metadata = info ?: return
        val session = loadedSession ?: return
        val (fresh, state) = withContext(Dispatchers.IO) {
            session.db.playbackMetadata(metadata.episodeId) to session.db.loadState()
        }
        val played = state.episodeStates[metadata.episodeId]?.played
        if (played != null && played != observedPlayed && !coordinator.finished) {
            finishedEntry = PlaybackPolicy.remoteFinish(state, loadedOrder)
            coordinator.playedElsewhere()
        }
        if (played == null && observedPlayed != null && coordinator.finished && coordinator.status?.ended == false) {
            coordinator.unplayedElsewhere()
        }
        observedPlayed = played
        updateSettings(state, fresh)
        if (fresh.subscriptionId == null) return
        // Until now nobody knew which podcast's speed counts.
        if (metadata.subscriptionId == null) savedSpeed = settings.speed else followSpeed()
        coordinator.catalogued(fresh.subscriptionId, fresh.playedThreshold, fresh.duration)
        info = fresh
        val replaced = fresh.audioUrl != null && (fresh.audioUrl != metadata.audioUrl || fresh.audioUpdatedAt != metadata.audioUpdatedAt)
        // A finished download takes over from the stream at once, so losing the connection can't stop it.
        val landed = !replaced && transport.streaming && coordinator.status?.ended != true &&
            model.downloads(session).storedUri(fresh.episodeId) != null
        if (replaced || landed) {
            if (replaced) {
                coordinator.flush()
                chapterLookups.load(fresh.episodeId)
            }
            transport.prepare(sources(session, fresh))
            // The same Episode goes on where it is. After a failure the next Play loads this instead.
            if (coordinator.status?.failure == null) transport.reopen()
        }
    }
    private val chapterLookups = ChapterLookups()
    /** At a play start: the loaded Episode's Chapters, and its cover if the feed has none. It asks nobody
     * about an Episode with a saved answer. */
    private fun resolveChapters() {
        val session = loadedSession ?: return
        val metadata = info ?: return
        val episode = metadata.episodeId
        val request = chapterLookups.claim(episode) ?: return
        scope.launch {
            val stored = model.downloads(session).storedFile(episode)
            val found = withContext(Dispatchers.IO) { runCatching { session.source.chapters(episode, stored) } }
            if (found.isFailure) request.failed()
        }
    }
    private suspend fun refreshQueueSummary() {
        val session = loadedSession ?: return
        val playlist = playlistId ?: return
        val episode = info?.episodeId ?: return
        queueSummary = withContext(Dispatchers.IO) { session.db.playbackQueueSummary(playlist, episode) }
    }

    private fun waiting() = transport.waiting && !error

    private fun publishTick() {
        val metadata = info ?: return
        tell()
        if (devices.controlled != null) return
        val pos = position()
        val dur = knownDuration()
        val chapterIndex = PlaybackPolicy.chapterIndex(metadata.chapters, pos)
        val artwork = PlaybackPolicy.artwork(metadata.chapters, pos, metadata.episodeArtwork, metadata.podcastArtwork)
        val prevArtwork = model.playback.value?.artwork
        val stateChanged = model.updatePlaybackTick(
            episodeId = metadata.episodeId,
            position = pos,
            duration = dur,
            chapterIndex = chapterIndex,
            artwork = artwork,
            playing = audio.isPlaying,
            speed = audio.playbackParameters.speed,
            buffering = waiting(),
            error = error,
            sleep = sleepTimer,
        )
        if (stateChanged && artwork != prevArtwork) {
            syncSystemMediaMetadata()
        }
    }

    private fun syncSystemMediaMetadata() {
        val metadata = info ?: return
        if (audio.mediaItemCount == 0) return
        val systemMetadata = systemMetadata(loadedSession!!, metadata, position())
        if (audio.currentMediaItem?.mediaMetadata != systemMetadata) {
            audio.replaceMediaItem(0, audio.getMediaItemAt(0).buildUpon().setMediaMetadata(systemMetadata).build())
        }
    }

    private fun publish() {
        val metadata = info ?: return
        tell()
        syncSystemMediaMetadata()
        // The buttons are about the other Device now, and so is what they show.
        if (devices.controlled != null) return
        val unavailable = getString(R.string.unavailable)
        val pos = position()
        val dur = knownDuration()
        val chapterIndex = PlaybackPolicy.chapterIndex(metadata.chapters, pos)
        val artwork = PlaybackPolicy.artwork(metadata.chapters, pos, metadata.episodeArtwork, metadata.podcastArtwork)
        model.playbackProgress.value = PlaybackProgress(metadata.episodeId, pos, dur)
        val next = PlaybackUi(
            playlistId!!, queueSummary.playlistName ?: unavailable, metadata,
            pos, dur, audio.isPlaying, audio.playbackParameters.speed, queueSummary.nextCount,
            sleepTimer, error, waiting(), queueSummary.activePlaylistName ?: unavailable,
            queueSummary.activeNextCount, chapterIndex, artwork, queueSummary.entryNumber
        )
        // The Position changes all the time and has its own flow.
        if (model.playback.value?.copy(position = next.position) != next) model.playback.value = next
    }

    private fun clearPlayback() {
        tell()
        if (devices.controlled == null) model.clearPlayback()
    }

    /** Keeps what the player shows about another Device, and hands the buttons over while they work it. */
    private suspend fun showOther() = combine(devices.view, model.revision, model.session) { view, _, session ->
        view.bar to session
    }.collectLatest { (bar, session) ->
        val on = bar as? CorePlayingBar.PlayingOn
        val device = on?.device ?: (bar as? CorePlayingBar.Lost)?.device
        val next = if (device == null || session == null) null else readOther(session, device, on)
        // From here it counts at the speed of now, or stands still.
        next?.expected = other?.takeIf { on?.waiting == true && it.expected != null && it.metadata.episodeId == next.metadata.episodeId }?.let {
            if (it.playing == next.playing) it.expected else it.position() to SystemClock.elapsedRealtime()
        }
        other = next
        if (next == null) {
            model.elsewhere.value = null
            work(null)
            return@collectLatest
        }
        val work = next.takeIf { on?.controlling == true }
        publishOther(next)
        work(work)
        while (next.playing) {
            delay(500)
            publishOther(next)
        }
    }
    private suspend fun readOther(session: Session, device: CorePlayingOther, on: CorePlayingBar.PlayingOn?): OtherPlayback = withContext(Dispatchers.IO) {
        val item = device.item
        val playlist = item.playlistId ?: session.db.loadState().activePlaylistId
        val metadata = session.db.playbackMetadata(item.episodeId)
        OtherPlayback(session, device, on?.playing == true, on?.waiting == true, playlist, metadata,
            session.db.playbackQueueSummary(playlist, item.episodeId))
    }
    /** Shows a place that was just asked for until that Device says where it is. */
    private fun expectOther(seconds: Double) {
        val other = other ?: return
        other.expected = seconds.coerceIn(0.0, other.duration ?: Double.MAX_VALUE) to SystemClock.elapsedRealtime()
        publishOther(other)
    }
    private fun publishOther(other: OtherPlayback) {
        val position = other.position()
        val progress = PlaybackProgress(other.metadata.episodeId, position, other.duration)
        val unavailable = getString(R.string.unavailable)
        val next = PlaybackUi(other.playlistId, other.queue.playlistName ?: unavailable, other.metadata, position, other.duration,
            other.playing, other.device.item.speed.toFloat(), other.queue.nextCount, other.sleep,
            activePlaylistName = other.queue.activePlaylistName ?: unavailable, activeNextCount = other.queue.activeNextCount,
            entryNumber = other.queue.entryNumber, device = other.device.name, waiting = other.waiting)
        model.elsewhereProgress.value = progress
        if (model.elsewhere.value?.copy(position = position) != next) model.elsewhere.value = next
        if (devices.controlled == null) return
        model.playbackProgress.value = progress
        if (model.playback.value?.copy(position = position) != next) model.playback.value = next
        val metadata = systemMetadata(other.session, other.metadata, position).buildUpon()
            .setArtist(getString(R.string.playing_on, other.device.name)).build()
        otherPlayer.show(OtherDevicePlayer.Shown(other.metadata.episodeId, metadata, position, other.duration, next.speed, other.playing))
    }
    private fun work(there: OtherPlayback?) {
        val now = if (there == null) player else otherPlayer
        if (library.player === now) return
        library.player = now
        if (there != null) return
        otherPlayer.show(null)
        if (info == null) model.clearPlayback() else publish()
    }

    private val carLabels get() = CarBrowse.Labels(getString(R.string.app_name), getString(R.string.playlists), getString(R.string.views), getString(R.string.metadata_pending))
    private fun carSource(session: Session) = DatabaseCarSource(session.db)
    /** What each subscribed parent last showed (main thread). A change re-reads only these, one bounded page each. */
    private val carShown = mutableMapOf<String, List<CarBrowse.Item>?>()
    /** Artwork URIs already granted, as "package uri", so each is granted once. */
    private val carGrants = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()
    /** The last car search, reused by the result pages that follow it. */
    private var carSearch: Pair<String, List<CarEpisode>>? = null

    /** Tells browsers about a parent only when what it shows changed, so position reports never
     * reload a car's list. [subscribed] is a parent just subscribed to; otherwise every known one. */
    private suspend fun refreshBrowsers(subscribed: String? = null) {
        val session = model.session.value ?: return
        if (subscribed == null) carShown.keys.retainAll { library.getSubscribedControllers(it).isNotEmpty() }
        val parents = subscribed?.let(::listOf) ?: carShown.keys.toList()
        if (parents.isEmpty()) return
        val source = carSource(session)
        val shown = withContext(Dispatchers.IO) { parents.associateWith { parent -> CarBrowse.parse(parent)?.let { CarBrowse.children(it, source, carLabels) } } }
        shown.forEach { (parent, items) ->
            if (parent in carShown && carShown[parent] == items) return@forEach
            carShown[parent] = items
            library.notifyChildrenChanged(parent, items?.size ?: 0, null)
        }
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession = library
    override fun onTaskRemoved(rootIntent: Intent?) { if (!audio.playWhenReady && !interrupted) stopSelf() }
    override fun onDestroy() {
        // Capture accounting on the player thread. The application drains the final batch
        // after any already accepted reports, even when this service's scope is cancelled.
        devices.send(CorePlayingEvent.Player(current(), false))
        coordinator.stop()
        preparation.drop()
        focus.give()
        outputs.close()
        cancelPrefetch()
        scope.cancel()
        model.playbackHost = null
        model.elsewhere.value = null
        model.clearPlayback()
        enhancer?.release(); library.release(); audio.release(); contract.close()
        kotlin.concurrent.thread(name = "stream-cache-release") { runCatching { streams.release() } }
        super.onDestroy()
    }

    /** Android Auto: root -> Playlists | Views -> Episodes, plus search. The tree itself is [CarBrowse]. */
    internal inner class Browser : MediaLibrarySession.Callback {
        // Check every connection, including controllers connecting directly via a session
        // token. A caller-supplied package name alone cannot authorize library access.
        override fun onConnectAsync(
            session: MediaSession, controller: MediaSession.ControllerInfo
        ): ListenableFuture<MediaSession.ConnectionResult> =
            if (controller.isTrusted) super.onConnectAsync(session, controller)
            else Futures.immediateFuture(MediaSession.ConnectionResult.reject())

        private fun <T> result(serialized: Boolean = false, block: suspend () -> T): ListenableFuture<T> {
            val future = SettableFuture.create<T>()
            val run: suspend () -> Unit = {
                try { future.set(block()) } catch (e: Exception) { future.setException(e) }
            }
            if (serialized) enqueue(run) else scope.launch { run() }
            return future
        }
        override fun onMediaButtonEvent(session: MediaSession, controller: MediaSession.ControllerInfo, intent: Intent): Boolean {
            val key = intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, android.view.KeyEvent::class.java) ?: return false
            if (key.action != android.view.KeyEvent.ACTION_DOWN || key.repeatCount != 0) return false
            return when (key.keyCode) {
                android.view.KeyEvent.KEYCODE_MEDIA_NEXT -> { press(CorePlayingButton.Skip(30.0), canAsk = false); true }
                android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS -> { press(CorePlayingButton.Skip(-15.0), canAsk = false); true }
                else -> false
            }
        }
        override fun onSubscribe(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, params: LibraryParams?): ListenableFuture<LibraryResult<Void>> {
            if (CarBrowse.parse(parentId) == null) return Futures.immediateFuture(LibraryResult.ofError(SessionError.ERROR_BAD_VALUE))
            scope.launch { model.starting.first { !it }; refreshBrowsers(subscribed = parentId) }
            return Futures.immediateFuture(LibraryResult.ofVoid(params))
        }
        override fun onGetLibraryRoot(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> =
            Futures.immediateFuture(LibraryResult.ofItem(mediaItem(CarBrowse.Item(CarBrowse.Node.Root, getString(R.string.app_name)), browser), params))
        override fun onGetChildren(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = result {
            model.starting.first { !it }
            if (page < 0 || pageSize <= 0) return@result LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            val parent = CarBrowse.parse(parentId) ?: return@result LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            val local = model.session.value ?: return@result LibraryResult.ofItemList(emptyList(), params)
            val labels = carLabels
            val children = withContext(Dispatchers.IO) { CarBrowse.children(parent, carSource(local), labels, page, pageSize)?.map { mediaItem(it, browser) } }
                ?: return@result LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            LibraryResult.ofItemList(children, params)
        }
        override fun onGetItem(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, mediaId: String): ListenableFuture<LibraryResult<MediaItem>> = result {
            model.starting.first { !it }
            val local = model.session.value ?: return@result LibraryResult.ofError(SessionError.ERROR_SESSION_DISCONNECTED)
            val node = CarBrowse.parse(mediaId) ?: return@result LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            val labels = carLabels
            val item = withContext(Dispatchers.IO) { CarBrowse.item(node, carSource(local), labels)?.let { mediaItem(it, browser) } }
            item?.let { LibraryResult.ofItem(it, null) } ?: LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
        }
        override fun onSearch(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, params: LibraryParams?): ListenableFuture<LibraryResult<Void>> = result {
            model.starting.first { !it }
            val local = model.session.value ?: return@result LibraryResult.ofError(SessionError.ERROR_SESSION_DISCONNECTED)
            val found = withContext(Dispatchers.IO) { carSource(local).search(query) }
            carSearch = query to found
            library.notifySearchResultChanged(browser, query, found.size, params)
            LibraryResult.ofVoid(params)
        }
        override fun onGetSearchResult(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, page: Int, pageSize: Int, params: LibraryParams?): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = result {
            model.starting.first { !it }
            if (page < 0 || pageSize <= 0) return@result LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
            val local = model.session.value ?: return@result LibraryResult.ofItemList(emptyList(), params)
            val found = carSearch?.takeIf { it.first == query }?.second
                ?: withContext(Dispatchers.IO) { carSource(local).search(query) }.also { carSearch = query to it }
            val (offset, limit) = CarLibrary.window(page, pageSize)
            val items = CarBrowse.searchResults(found.drop(offset).take(limit), carLabels)
            LibraryResult.ofItemList(withContext(Dispatchers.IO) { items.map { mediaItem(it, browser) } }, params)
        }
        override fun onPlaybackResumption(session: MediaSession, controller: MediaSession.ControllerInfo, isForPlayback: Boolean): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = result(serialized = true) {
            model.starting.first { !it }
            if (!wanted()) follow(force = true)
            resumption()
        }
        override fun onSetMediaItems(session: MediaSession, controller: MediaSession.ControllerInfo, mediaItems: MutableList<MediaItem>, startIndex: Int, startPositionMs: Long): ListenableFuture<MediaSession.MediaItemsWithStartPosition> = result(serialized = true) {
            // After process death the Library opens first; until then there is no Session to edit.
            model.starting.first { !it }
            val requested = mediaItems.getOrNull(startIndex.coerceAtLeast(0))
            // A voice request ("play ...") arrives as a search query instead of a browsed id.
            val source = model.session.value?.let(::carSource)
            val play = CarBrowse.play(requested?.mediaId.orEmpty(), requested?.requestMetadata?.searchQuery) { query ->
                source?.let { withContext(Dispatchers.IO) { it.search(query) } }.orEmpty()
            }
            when (play) {
                is CarBrowse.Play.Start -> {
                    // Only remembered here. Media3 asks to play next, and that is the press.
                    val local = checkNotNull(model.session.value) { "No Library" }
                    val car = carSource(local)
                    val (how, item) = when (val node = play.node) {
                        is CarBrowse.Node.Entry -> {
                            require(withContext(Dispatchers.IO) { car.entry(node.playlist, node.episode) } != null)
                            How.Row to itemFor(local, node.episode, node.playlist)
                        }
                        is CarBrowse.Node.Episode -> {
                            withContext(Dispatchers.IO) {
                                require(car.episode(node.episode) != null)
                                checkNotNull(car.activePlaylist())
                            }
                            How.Now to itemFor(local, node.episode, null)
                        }
                        else -> throw NoSuchElementException("Not something to play")
                    }
                    chosen = Chosen(item, how, SystemClock.elapsedRealtime())
                    if (info == null) follow()
                    return@result MediaSession.MediaItemsWithStartPosition(listOf(checkNotNull(requested)), 0, (item.position * 1000).toLong())
                }
                CarBrowse.Play.Resume -> { chosen = null; follow() }
                // Fail the request: the current Entry keeps playing, or stays paused.
                CarBrowse.Play.NoMatch -> throw NoSuchElementException("No Episode matches the request")
            }
            resumption()
        }
    }

    /** Off the main thread: browse Artwork goes to the car as a content:// URI at 256 px, granted once. */
    private fun mediaItem(item: CarBrowse.Item, browser: MediaSession.ControllerInfo): MediaItem {
        val artwork = item.artwork?.let { CarArtworkProvider.uri(this, it) }?.also { uri ->
            if (carGrants.add("${browser.packageName} $uri")) CarArtworkProvider.grant(this, browser.packageName, uri)
        }
        val type = when (item.node) {
            CarBrowse.Node.Root -> MediaMetadata.MEDIA_TYPE_FOLDER_MIXED
            CarBrowse.Node.Playlists, CarBrowse.Node.Views -> MediaMetadata.MEDIA_TYPE_FOLDER_PLAYLISTS
            is CarBrowse.Node.Playlist, is CarBrowse.Node.SavedView -> MediaMetadata.MEDIA_TYPE_PLAYLIST
            is CarBrowse.Node.Entry, is CarBrowse.Node.Episode -> MediaMetadata.MEDIA_TYPE_PODCAST_EPISODE
        }
        return MediaItem.Builder().setMediaId(item.mediaId).setMediaMetadata(MediaMetadata.Builder().setTitle(item.title).setArtist(item.subtitle)
            .setArtworkUri(artwork).setIsBrowsable(!item.playable).setIsPlayable(item.playable).setMediaType(type).build()).build()
    }
}

/** Long enough ago, also just after Android started. */
private const val NotPressed = -10_000L
private const val ChosenMillis = 10_000L
private const val SyncFirstMillis = 10_000L
/** Closer than this is where it was paused. */
private const val SamePlace = 0.5

/** How something was picked, which decides what Play records for it. */
private enum class How { Now, Row, Entry, Switch }
private class Pick(val episode: String, val playlist: String?, val how: How)
private class Chosen(val item: CorePlayingItem, val how: How, val at: Long)

/** Media3 has speeds as Float, where 1.2 isn't the 1.2 that was saved. */
private fun shortSpeed(speed: Float) = Math.round(speed * 1000.0) / 1000.0

/** [later] seconds have passed for [before]. */
private fun sameSleep(before: CorePlayingSleep?, now: CorePlayingSleep?, later: Double) =
    if (before is CorePlayingSleep.After && now is CorePlayingSleep.After)
        kotlin.math.abs(before.remainingSeconds - later - now.remainingSeconds) <= 2
    else before == now

/** The last [CorePlayingEvent.Player]. */
private class Told(val item: CorePlayingItem?, val playing: Boolean, val at: Long) {
    fun stillTrue(now: CorePlayingItem?, plays: Boolean, time: Long): Boolean {
        if (plays != playing || plays && time - at >= 10_000) return false
        if (item == null || now == null) return item == now
        val later = if (plays) (time - at) / 1000.0 else 0.0
        val place = item.position + later * item.speed
        return item.copy(position = now.position, duration = now.duration, sleep = now.sleep) == now &&
            kotlin.math.abs((item.duration ?: 0.0) - (now.duration ?: 0.0)) <= 1 &&
            sameSleep(item.sleep, now.sleep, later) && kotlin.math.abs(place - now.position) <= if (plays) 2.0 else 0.05
    }
}

/** What another Device plays, with what this Library knows about it. */
private class OtherPlayback(val session: Session, val device: CorePlayingOther, val playing: Boolean, val waiting: Boolean,
    val playlistId: String, val metadata: PlaybackMetadata, val queue: PlaybackQueueSummary) {
    private val item = device.item
    val duration = item.duration ?: metadata.duration
    /** Where a button here should have brought it, and when that was pressed. */
    var expected: Pair<Double, Long>? = null
    private fun ago() = (System.currentTimeMillis() - device.asOf).coerceAtLeast(0) / 1000.0

    fun position(): Double {
        val (from, seconds) = expected?.let { (place, at) -> place to (SystemClock.elapsedRealtime() - at) / 1000.0 } ?: (item.position to ago())
        return (if (playing) from + seconds * item.speed else from).coerceIn(0.0, duration?.takeIf { it > 0 } ?: Double.MAX_VALUE)
    }
    val sleep: SleepTimer? = when (val timer = item.sleep) {
        null -> null
        is CorePlayingSleep.After -> SleepTimer.Until(SystemClock.elapsedRealtime() +
            ((timer.remainingSeconds - if (playing) ago() else 0.0) * 1000).toLong())
        CorePlayingSleep.ChapterEnd -> PlaybackPolicy.chapterSleep(metadata.chapters, position())
        CorePlayingSleep.EpisodeEnd -> SleepTimer.EpisodeEnd
    }
}
