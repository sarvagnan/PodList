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
import androidx.media3.datasource.DefaultHttpDataSource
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
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.withLock
import uniffi.podlist_core_ffi.CorePlaybackContract
import uniffi.podlist_core_ffi.CorePlaybackInput
import uniffi.podlist_core_ffi.CorePrefetchDecision
import uniffi.podlist_core_ffi.CoreSleepRequest
import uniffi.podlist_core_ffi.CoreSleepStatus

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
) {
    /** Buffering implies Play was asked for, so controls offer Pause while waiting. */
    val active get() = playing || buffering
}
internal interface PlaybackHost {
    fun playNow(episode: String)
    fun playEntry(playlist: String, episode: String)
    fun playRow(playlist: String, episode: String)
    fun pauseEntry(playlist: String, episode: String)
    fun switchPlaylist(playlist: String)
    fun toggle()
    /** [episode] is what the caller was looking at. Null means whatever is loaded now. */
    fun seek(seconds: Double, episode: String? = null)
    fun speed(value: Float)
    val trimmedSeconds: Double get() = 0.0
    fun sleep(timer: SleepTimer?)
    fun restore()
    fun flush()
    fun playlistAction(affected: String?, action: suspend () -> Unit)
    fun close()
}

internal fun nowPlayingArtworkUri(context: Context, source: LibrarySource, url: String): Uri {
    val file = artworkCacheFile(context, source, url, LargeArtworkPixels)
    return if (file.isFile) CarArtworkProvider.cachedUri(context, file)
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
    private var observedPlayed: Played? = null
    private var reportAt = 0L
    /** A queued action failed, for example on a full disk. */
    private var actionFailed = false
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

    override fun onCreate() {
        super.onCreate()
        val http = AuthorizedHttpDataSourceFactory(
            originProvider = { (loadedSession ?: model.session.value)?.source?.server?.origin },
            connectTimeoutMs = 10_000,
            readTimeoutMs = 20_000,
        )
        streams = StreamCache(this, http)
        scope.launch(Dispatchers.IO) { runCatching { streams.deleteEarlier() } }
        audio = ExoPlayer.Builder(this, PodcastRenderers(this, processor))
            .setMediaSourceFactory(DefaultMediaSourceFactory(DefaultDataSource.Factory(this, streams), podcastExtractors()))
            // Back 15 stays in memory. Longer seeks reuse the stream cache.
            .setLoadControl(DefaultLoadControl.Builder().setBackBuffer(60_000, true).build())
            .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_SPEECH).build(), true)
            .setHandleAudioBecomingNoisy(true).setWakeMode(C.WAKE_MODE_LOCAL)
            .setSeekBackIncrementMs(15_000).setSeekForwardIncrementMs(30_000).build()
        audio.setPriorityTaskManager(streams.playbackPriorities)
        transport = Media3Transport(audio, ::clock, ::openSource,
            pausing = { if (model.resumeContext.value) contextResume.pause(SystemClock.elapsedRealtime(), position()) },
            interrupted = { enqueue { coordinator.send(CorePlaybackInput.Pause); publish() } },
            heard = { enqueue { coordinator.hear(it); prefetchUpcoming(); publish() } })
        coordinator = PlaybackCoordinator(contract, transport, ::clock, ::store, next = ::moveOn)
        val player = object : ForwardingPlayer(audio) {
            override fun play() { enqueue { start() } }
            override fun pause() { enqueue { pauseAudio() } }
            override fun setPlayWhenReady(playWhenReady: Boolean) { if (playWhenReady) play() else pause() }
            override fun stop() { pause() }
            override fun seekTo(positionMs: Long) { seek(positionMs / 1000.0, info?.episodeId) }
            override fun seekTo(mediaItemIndex: Int, positionMs: Long) { seek(positionMs / 1000.0, info?.episodeId) }
            override fun seekToDefaultPosition() { seek(0.0, info?.episodeId) }
            override fun seekToDefaultPosition(mediaItemIndex: Int) { seekToDefaultPosition() }
            override fun seekBack() { seek(position() - 15, info?.episodeId) }
            override fun seekForward() { seek(position() + 30, info?.episodeId) }
            override fun seekToPrevious() = seekBack()
            override fun seekToNext() = seekForward()
            override fun setPlaybackSpeed(speed: Float) { speed(speed) }
            override fun setPlaybackParameters(playbackParameters: PlaybackParameters) { speed(playbackParameters.speed) }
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
                    android.util.Log.w("PodList", "Playback action failed", failure)
                    actionFailed = true
                    transport.halt()
                    publish()
                }
            }
        }
        scope.launch { model.revision.collect { events.refresh() } }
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
        if (coordinator.tick()) prefetchUpcoming()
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
        if (!force && PlaybackPolicy.holdLoaded(audio.playWhenReady, coordinator.finished, coordinator.status?.ended == true)) return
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
            info = null; actionFailed = false; cancelPrefetch(); model.clearPlayback()
            return
        }
        val playlist = target.playlist
        val entry = target.entry
        if (!force && info?.episodeId == entry.episodeId && playlistId == playlist.id && !coordinator.finished) {
            if (!audio.playWhenReady && entry.positionAt > reportAt && kotlin.math.abs(position() - entry.position) >= 1) {
                contextResume.clear()
                coordinator.moved(entry.position)
                reportAt = entry.positionAt
            }
            return
        }
        val metadata = withContext(Dispatchers.IO) { session.db.playbackMetadata(entry.episodeId) }
        val sources = PlaybackPolicy.sources(model.downloads(session).storedUri(entry.episodeId), metadata.audioUrl, session.source.audioFallback(entry.episodeId))
        coordinator.flush()
        // From here to the load nothing suspends, so the player and [info] change together.
        generation++
        loadedSession = session
        playlistId = playlist.id
        info = metadata
        contextResume.clear()
        cancelPrefetch()
        finishedEntry = null
        loadedOrder = PlaybackPolicy.finishing(state, playlist.id, entry.episodeId)
        processor.beginEntry()
        updateSettings(state, metadata)
        reportAt = System.currentTimeMillis()
        actionFailed = false
        observedPlayed = state.episodeStates[entry.episodeId]?.played
        transport.prepare(sources)
        coordinator.load(LoadedEntry(playlist.id, entry.episodeId, metadata.subscriptionId, metadata.playedThreshold),
            PlaybackPolicy.startPosition(entry.position, metadata.duration, settings.skipIntro), settings.speed, metadata.duration, play)
        // Stored Chapters show now; looking for others waits until it plays.
        chapterLookups.load(entry.episodeId)
        refreshQueueSummary()
        publish()
    }
    private fun item(source: String, position: Double): MediaItem {
        val metadata = info!!
        return MediaItem.Builder().setMediaId(CarBrowse.id(CarBrowse.Node.Entry(playlistId!!, metadata.episodeId)))
            .setUri(source).setCustomCacheKey(streams.key(loadedSession!!.source.key, source, metadata.audioUpdatedAt))
            .setMediaMetadata(systemMetadata(metadata, position)).build()
    }
    private fun systemMetadata(metadata: PlaybackMetadata, position: Double): MediaMetadata {
        val artwork = PlaybackPolicy.artwork(metadata.chapters, position, metadata.episodeArtwork, metadata.podcastArtwork)
        return MediaMetadata.Builder()
            .setTitle(metadata.title ?: getString(R.string.metadata_pending)).setArtist(metadata.podcast ?: getString(R.string.app_name))
            .setAlbumTitle(metadata.podcast).setArtworkUri(artwork?.let { nowPlayingArtworkUri(this, loadedSession!!.source, it) })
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
    private suspend fun start() {
        if (coordinator.stuck) {
            coordinator.retryFinish()
            actionFailed = false
        } else if (info == null) {
            val session = model.session.value ?: return
            val state = withContext(Dispatchers.IO) { session.db.loadState() }
            val playlist = state.playlists.find { it.id == state.activePlaylistId } ?: return
            if (playlist.cursor == null && playlist.entries.isNotEmpty()) {
                loadedSession = session
                edit(Change.SetCursor(playlist.id, playlist.entries.first().episodeId))
            }
            follow(force = true)
        } else follow(force = actionFailed)
        if (info != null) resume()
    }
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
    override fun playNow(episode: String) = enqueue {
        coordinator.flush()
        loadedSession = model.session.value
        val playlist = placeNow(loadedSession!!, episode)
        if (info?.episodeId == episode && playlistId == playlist &&
            coordinator.status?.ended == false && !error) resume()
        else follow(force = true, play = true)
    }
    override fun playEntry(playlist: String, episode: String) = enqueue {
        coordinator.flush()
        loadedSession = model.session.value
        edits(listOf(Change.SetActivePlaylist(playlist), Change.SetCursor(playlist, episode)))
        follow(force = true, play = true)
    }
    override fun playRow(playlist: String, episode: String) = enqueue {
        coordinator.flush()
        loadedSession = model.session.value
        placeRow(loadedSession!!, playlist, episode)
        follow(force = true, play = true)
    }
    override fun pauseEntry(playlist: String, episode: String) = enqueue {
        // A row action can reach the player after auto-advance or an external pause.
        if (playlistId == playlist && info?.episodeId == episode && audio.playWhenReady) pauseAudio()
    }
    override fun switchPlaylist(playlist: String) = enqueue {
        coordinator.flush()
        loadedSession = model.session.value
        edit(Change.SetActivePlaylist(playlist))
        val p = withContext(Dispatchers.IO) { loadedSession!!.db.loadState().playlists.find { it.id == playlist } }
        if (p?.cursor == null && !p?.entries.isNullOrEmpty()) edit(Change.SetCursor(playlist, p.entries.first().episodeId))
        follow(force = true, play = true)
    }
    override fun toggle() = enqueue { if (audio.playWhenReady) pauseAudio() else start() }
    override fun seek(seconds: Double, episode: String?) = enqueue {
        // A tap near the end can arrive after the queue advanced. Its Position belongs to the
        // finished Episode and would drop the next one into the middle.
        if (info == null || (episode != null && episode != info?.episodeId)) return@enqueue
        val target = seconds.coerceIn(0.0, knownDuration() ?: Double.MAX_VALUE)
        // A paused, unprepared item has no seek map yet. It can still accept
        // a start position. Only reject a confirmed non-seekable source.
        if (target > 0 && audio.playbackState == Player.STATE_READY && !audio.isCurrentMediaItemSeekable) {
            model.messages.trySend(AppMessage(R.string.seek_unavailable, feedbackSheet = model.feedbackSheet))
            return@enqueue
        }
        contextResume.clear()
        coordinator.send(CorePlaybackInput.Seek(target))
        publish()
    }
    override fun speed(value: Float) = enqueue {
        if (!value.isFinite() || value !in 0.25f..4f || value == audio.playbackParameters.speed) return@enqueue
        coordinator.send(CorePlaybackInput.SetSpeed(value.toDouble()))
        publish()
    }
    override fun sleep(timer: SleepTimer?) = enqueue {
        coordinator.sleep(when (timer) {
            null -> null
            is SleepTimer.Until -> CoreSleepRequest.After((timer.elapsedRealtimeMillis - SystemClock.elapsedRealtime()) / 1000.0)
            is SleepTimer.ChapterEnd -> CoreSleepRequest.ChapterEnd(info?.chapters.orEmpty().map { it.start }.ifEmpty { listOf(timer.position) })
            SleepTimer.EpisodeEnd -> CoreSleepRequest.EpisodeEnd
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
    override fun playlistAction(affected: String?, action: suspend () -> Unit) = enqueue {
        val reload = affected == null || affected == playlistId
        // Serialize the final sample before Rewind/Delete; no late report can overwrite the result.
        if (reload) { pauseAudio(); coordinator.flush() }
        action()
        if (reload) { follow(force = true); publish() }
    }
    override fun close() = enqueue {
        pauseAudio(); coordinator.flush()
        coordinator.stop()
        info = null; loadedSession = null; actionFailed = false
        cancelPrefetch()
        model.clearPlayback()
        // The next Library starts with nothing from this one, even though its keys differ.
        scope.launch(Dispatchers.IO) { runCatching { streams.clear() } }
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
            transport.prepare(PlaybackPolicy.sources(model.downloads(session).storedUri(fresh.episodeId), fresh.audioUrl, session.source.audioFallback(fresh.episodeId)))
            // The same Episode goes on where it is. After a failure the next Play loads this instead.
            if (coordinator.status?.failure == null) transport.reopen()
        }
    }
    private val chapterLookups = ChapterLookups()
    /** At a play start: the loaded Episode's Chapters, unless it has some or a lookup answered. */
    private fun resolveChapters() {
        val session = loadedSession ?: return
        val metadata = info ?: return
        val episode = metadata.episodeId
        if (metadata.chapters.isNotEmpty()) return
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
        val systemMetadata = systemMetadata(metadata, position())
        if (audio.currentMediaItem?.mediaMetadata != systemMetadata) {
            audio.replaceMediaItem(0, audio.getMediaItemAt(0).buildUpon().setMediaMetadata(systemMetadata).build())
        }
    }

    private fun publish() {
        val metadata = info ?: return
        syncSystemMediaMetadata()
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
        val current = model.playback.value
        if (current == null ||
            current.playlistId != next.playlistId ||
            current.playlistName != next.playlistName ||
            current.metadata != next.metadata ||
            current.duration != next.duration ||
            current.playing != next.playing ||
            current.speed != next.speed ||
            current.nextCount != next.nextCount ||
            current.entryNumber != next.entryNumber ||
            current.sleep != next.sleep ||
            current.error != next.error ||
            current.buffering != next.buffering ||
            current.activePlaylistName != next.activePlaylistName ||
            current.activeNextCount != next.activeNextCount ||
            current.chapterIndex != next.chapterIndex ||
            current.artwork != next.artwork
        ) {
            model.playback.value = next
        }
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
    override fun onTaskRemoved(rootIntent: Intent?) { if (!audio.playWhenReady) stopSelf() }
    override fun onDestroy() {
        // Capture accounting on the player thread. The application drains the final batch
        // after any already accepted reports, even when this service's scope is cancelled.
        coordinator.stop()
        cancelPrefetch()
        scope.cancel()
        model.playbackHost = null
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
                android.view.KeyEvent.KEYCODE_MEDIA_NEXT -> { seek(position() + 30, info?.episodeId); true }
                android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS -> { seek(position() - 15, info?.episodeId); true }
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
            follow(force = true)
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
                    // Perform the Operations before letting Media3 start the resolved source.
                    coordinator.flush()
                    loadedSession = checkNotNull(model.session.value) { "No Library" }
                    val car = carSource(loadedSession!!)
                    when (val node = play.node) {
                        is CarBrowse.Node.Entry -> {
                            require(withContext(Dispatchers.IO) { car.entry(node.playlist, node.episode) } != null)
                            placeRow(loadedSession!!, node.playlist, node.episode)
                        }
                        is CarBrowse.Node.Episode -> {
                            withContext(Dispatchers.IO) {
                                require(car.episode(node.episode) != null)
                                checkNotNull(car.activePlaylist())
                            }
                            placeNow(loadedSession!!, node.episode)
                        }
                        else -> Unit
                    }
                    follow(force = true)
                }
                CarBrowse.Play.Resume -> follow()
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
