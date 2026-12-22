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
import java.util.TimeZone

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

/** The platform adapter owns audio and serializes events. ListeningSession and PlaybackPolicy
 * own the protocol decisions, exercised on the JVM against shared contract vectors.
 */
class PlaybackService : MediaLibraryService(), PlaybackHost {
    private val model get() = (application as PodListApplication).model
    private val writes get() = (application as PodListApplication).playbackWrites
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val events = PlaybackEventQueue()
    private var queueSummary = PlaybackQueueSummary()
    private var lastAccountingWrite: CompletableDeferred<Unit>? = null
    private lateinit var audio: ExoPlayer
    private lateinit var library: MediaLibrarySession
    private var loadedSession: Session? = null
    private var accounting: ListeningSession? = null
    private var info: PlaybackMetadata? = null
    private var playlistId: String? = null
    private var settings = PlaybackSettings(1.0, 0.0, 0.0, false)
    private var timer: SleepTimer? = null
    private var ended = false
    private var observedPlayed: Played? = null
    private var candidates = emptyList<String>()
    private var candidate = 0
    private var loadingAt = 0L
    private var reportAt = 0L
    private var error = false
    private var generation = 0L
    private var internalChange = false
    /** The Episode whose audio the player holds. [info] changes first while the next one loads. */
    private var loadedEpisode: String? = null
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
        val player = object : ForwardingPlayer(audio) {
            override fun play() { enqueue { start() } }
            override fun pause() { enqueue { pauseAudio() } }
            override fun setPlayWhenReady(playWhenReady: Boolean) { if (playWhenReady) play() else pause() }
            override fun stop() { pause() }
            override fun seekTo(positionMs: Long) { seek(positionMs / 1000.0, loadedEpisode) }
            override fun seekTo(mediaItemIndex: Int, positionMs: Long) { seek(positionMs / 1000.0, loadedEpisode) }
            override fun seekBack() { seek(position() - 15, loadedEpisode) }
            override fun seekForward() { seek(position() + 30, loadedEpisode) }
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
                if (internalChange || reason != Player.TIMELINE_CHANGE_REASON_SOURCE_UPDATE || audio.isCurrentMediaItemDynamic) return
                // Capture the measurement and its identity together. A queued source change
                // must never write this duration against the following Episode.
                val millis = audio.duration.takeIf { it > 0 } ?: return
                val metadata = info ?: return
                val session = loadedSession ?: return
                writes.submit { session.db.rememberDuration(metadata, millis / 1000.0) }
            }
            override fun onIsPlayingChanged(isPlaying: Boolean) {
                if (internalChange) return
                val stoppedPosition = position()
                enqueueAudio {
                    if (!isPlaying) {
                        recordEvent(ListeningSession.Event.Position(stoppedPosition, knownDuration()))
                        recordEvent(ListeningSession.Event.Flush)
                    }
                    recordEvent(if (isPlaying) ListeningSession.Event.Play else if (audio.playWhenReady) ListeningSession.Event.Discontinuity else ListeningSession.Event.Pause)
                    if (isPlaying) resolveChapters()
                    publish()
                }
            }
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                if (!internalChange && !playWhenReady) enqueueAudio { recordEvent(ListeningSession.Event.Pause); publish(); events.refresh() }
            }
            override fun onPlaybackStateChanged(playbackState: Int) {
                if (internalChange) return
                enqueueAudio {
                    when (playbackState) {
                        Player.STATE_ENDED -> boundary(true)
                        Player.STATE_BUFFERING -> { recordEvent(ListeningSession.Event.Discontinuity); loadingAt = SystemClock.elapsedRealtime() }
                        Player.STATE_IDLE, Player.STATE_READY -> loadingAt = 0
                    }
                    publish()
                }
            }
            override fun onPositionDiscontinuity(oldPosition: Player.PositionInfo, newPosition: Player.PositionInfo, reason: Int) {
                if (internalChange) return
                enqueueAudio {
                    if (reason == Player.DISCONTINUITY_REASON_SEEK) {
                        contextResume.clear()
                        recordEvent(ListeningSession.Event.Position(oldPosition.positionMs / 1000.0, knownDuration()))
                        recordEvent(ListeningSession.Event.Seek(newPosition.positionMs / 1000.0))
                    }
                    recordEvent(ListeningSession.Event.Discontinuity)
                    publish()
                }
            }
            override fun onPlaybackParametersChanged(playbackParameters: PlaybackParameters) {
                if (!internalChange) enqueueAudio { recordEvent(ListeningSession.Event.Speed(playbackParameters.speed.toDouble())); publish() }
            }
            override fun onAudioSessionIdChanged(audioSessionId: Int) { boost() }
            override fun onPlayerError(error: PlaybackException) {
                android.util.Log.w("PodList", "Playback error on candidate $candidate (${error.errorCodeName})", error)
                enqueueAudio { fallback() }
            }
        })
        model.playbackHost = this
        scope.launch {
            while (isActive) {
                val action = events.next(refresh = ::refresh, tick = ::tick)
                try { action() } catch (failure: Exception) {
                    if (failure is CancellationException) throw failure
                    android.util.Log.w("PodList", "Playback action failed", failure)
                    error = true
                    audio.pause()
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
                if (audio.playWhenReady || timer is SleepTimer.Until) events.tick()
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
        if (!audio.playWhenReady && timer !is SleepTimer.Until) return
        if (audio.isPlaying) recordEvent(ListeningSession.Event.Position(position(), knownDuration()), periodic = true)
        val now = SystemClock.elapsedRealtime()
        // Ended is normally handled by its callback. Checking the state too means a missed one can't stall.
        val audioEnded = audio.playWhenReady && audio.playbackState == Player.STATE_ENDED
        val atBoundary = info != null && !ended && !error &&
            PlaybackPolicy.boundary(position(), knownDuration(), settings.skipOutro, audioEnded, timer, now) != PlaybackBoundary.Continue
        val timedOut = audio.playWhenReady && audio.playbackState == Player.STATE_BUFFERING &&
            loadingAt > 0 && now - loadingAt >= 20_000
        if (atBoundary || timedOut) {
            val token = generation
            // Only an actual sleep/end/timeout is serialized with playback changes.
            // A queued transport command still wins selection over this transition.
            events.transition {
                if (generation != token) return@transition
                if (atBoundary) boundary(audioEnded)
                if (generation == token && timedOut && audio.playWhenReady &&
                    audio.playbackState == Player.STATE_BUFFERING && loadingAt > 0 &&
                    SystemClock.elapsedRealtime() - loadingAt >= 20_000) fallback()
            }
        }
        prefetchUpcoming()
        publishTick()
    }

    private fun enqueue(action: suspend () -> Unit) = events.command(action)
    private fun enqueueAudio(action: suspend () -> Unit) {
        val token = generation
        enqueue { if (generation == token) action() }
    }
    private fun position() = audio.currentPosition.coerceAtLeast(0) / 1000.0
    private fun knownDuration(): Double? = audio.duration.takeIf { it != C.TIME_UNSET && it > 0 }?.div(1000.0) ?: info?.duration
    private suspend fun edit(change: Change) {
        edits(listOf(change))
    }
    private suspend fun edits(changes: List<Change>) {
        val session = loadedSession ?: model.session.value ?: return
        val at = System.currentTimeMillis()
        writes.submit { session.db.recordAll(changes, at) }.await()
    }
    private suspend fun event(event: ListeningSession.Event) {
        recordEvent(event)
        val write = lastAccountingWrite ?: return
        try { write.await() } finally {
            if (lastAccountingWrite === write) lastAccountingWrite = null
        }
    }

    private fun isImmediateSyncEvent(event: ListeningSession.Event): Boolean = when (event) {
        ListeningSession.Event.Pause,
        is ListeningSession.Event.Seek,
        is ListeningSession.Event.Speed,
        ListeningSession.Event.Failure,
        ListeningSession.Event.ExternalPlayed,
        ListeningSession.Event.ExternalUnplayed,
        ListeningSession.Event.Ended,
        ListeningSession.Event.Flush -> true
        ListeningSession.Event.Play,
        is ListeningSession.Event.Position,
        is ListeningSession.Event.Metadata,
        is ListeningSession.Event.RemotePosition,
        ListeningSession.Event.Discontinuity -> false
    }

    private fun recordEvent(event: ListeningSession.Event, periodic: Boolean = false) {
        val at = System.currentTimeMillis()
        val offset = -TimeZone.getDefault().getOffset(at) / 60_000
        val changes = accounting?.accept(event, at, offset, periodic).orEmpty()
        changes.filterIsInstance<Change.ReportPosition>().lastOrNull()?.let { reportAt = it.listenedAt }
        val session = loadedSession ?: return
        if (changes.isNotEmpty()) {
            val deferSync = periodic && changes.all { it is Change.ReportPosition || it is Change.RecordListening }
            lastAccountingWrite = writes.submit {
                session.db.recordPlayback(changes, at, triggerSync = !deferSync)?.let { finishedEntry = it }
                if (deferSync) model.requestDeferredSync()
            }
        } else if (!periodic && isImmediateSyncEvent(event)) {
            lastAccountingWrite = writes.submit { model.flushDeferredSync() }
        }
    }
    private suspend fun follow(force: Boolean = false, play: Boolean = false) {
        if (!force && PlaybackPolicy.holdLoaded(audio.playWhenReady, accounting?.finished == true, ended)) return
        val session = model.session.value ?: return
        val (state, target) = withContext(Dispatchers.IO) {
            val state = session.db.loadState()
            state to PlaybackPolicy.target(state)
        }
        if (target == null) {
            contextResume.clear()
            if (info != null) event(ListeningSession.Event.Flush)
            internalChange = true
            audio.stop(); audio.clearMediaItems()
            internalChange = false
            info = null; accounting = null; loadedEpisode = null; cancelPrefetch(); model.clearPlayback()
            return
        }
        val playlist = target.playlist
        val entry = target.entry
        if (!force && info?.episodeId == entry.episodeId && playlistId == playlist.id && accounting?.finished == false) {
            if (!audio.playWhenReady && entry.positionAt > reportAt && kotlin.math.abs(position() - entry.position) >= 1) {
                event(ListeningSession.Event.Discontinuity)
                contextResume.clear()
                internalChange = true; audio.seekTo((entry.position * 1000).toLong()); internalChange = false
                event(ListeningSession.Event.RemotePosition(entry.position, entry.positionAt))
                reportAt = entry.positionAt
            }
            return
        }
        event(ListeningSession.Event.Flush)
        loadedSession = session
        playlistId = playlist.id
        contextResume.clear()
        cancelPrefetch()
        finishedEntry = null
        loadedOrder = PlaybackPolicy.finishing(state, playlist.id, entry.episodeId)
        processor.beginEntry()
        info = withContext(Dispatchers.IO) { session.db.playbackMetadata(entry.episodeId) }
        updateSettings(state, info!!)
        val start = PlaybackPolicy.startPosition(entry.position, info!!.duration, settings.skipIntro)
        accounting = ListeningSession(playlist.id, entry.episodeId, info!!.subscriptionId, entry.position, settings.speed, info!!.duration, info!!.playedThreshold, initialAt = System.currentTimeMillis())
        reportAt = System.currentTimeMillis()
        ended = false; error = false
        observedPlayed = state.episodeStates[entry.episodeId]?.played
        timer = timer.takeIf { it is SleepTimer.Until }
        val stored = model.downloads(session).storedUri(entry.episodeId)
        candidates = PlaybackPolicy.sources(stored, info!!.audioUrl, session.source.audioFallback(entry.episodeId))
        candidate = 0
        loadSource(start, settings.speed.toFloat(), play)
        if (start != entry.position) event(ListeningSession.Event.Seek(start))
        // Stored Chapters show now; looking for others waits until it plays.
        chapterLookups.load(entry.episodeId)
        refreshQueueSummary()
        publish()
    }
    private fun item(): MediaItem {
        val metadata = info!!
        val artwork = PlaybackPolicy.artwork(metadata.chapters, position(), metadata.episodeArtwork, metadata.podcastArtwork)
        val source = candidates.getOrElse(candidate) { candidates.last() }
        return MediaItem.Builder().setMediaId(CarBrowse.id(CarBrowse.Node.Entry(playlistId!!, metadata.episodeId)))
            .setUri(source).setCustomCacheKey(streams.key(loadedSession!!.source.key, source, metadata.audioUpdatedAt)).setMediaMetadata(MediaMetadata.Builder()
                .setTitle(metadata.title ?: getString(R.string.metadata_pending)).setArtist(metadata.podcast ?: getString(R.string.app_name))
                .setAlbumTitle(metadata.podcast).setArtworkUri(artwork?.let { nowPlayingArtworkUri(this, loadedSession!!.source, it) })
                .setIsBrowsable(false).setIsPlayable(true).setMediaType(MediaMetadata.MEDIA_TYPE_PODCAST_EPISODE).build()).build()
    }
    private fun loadSource(position: Double, speed: Float, play: Boolean) {
        generation++
        analysis?.cancel()
        processor.gain = null
        val local = candidates[candidate].toUri()
        if (local.scheme == "file") local.path?.let { path ->
            analysis = scope.launch {
                val map = withContext(Dispatchers.IO) { DownloadAnalysis.prepare(java.io.File(path)) }
                ensureActive()
                processor.gain = map
            }
        }
        loadedEpisode = info!!.episodeId
        internalChange = true
        audio.setMediaItem(item(), (position.coerceAtLeast(0.0) * 1000).toLong())
        audio.setPlaybackSpeed(speed)
        // Paused loads fetch nothing until Play, so restoring the bar at launch stays quiet offline.
        if (play) audio.prepare()
        audio.playWhenReady = play
        internalChange = false
        loadingAt = if (play && audio.playbackState != Player.STATE_READY) SystemClock.elapsedRealtime() else 0
        boost()
    }
    private suspend fun fallback() {
        if (info == null) return
        val at = position(); val rate = audio.playbackParameters.speed; val wanted = audio.playWhenReady
        event(ListeningSession.Event.Failure)
        candidate++
        if (candidate < candidates.size) {
            event(ListeningSession.Event.Discontinuity)
            loadSource(at, rate, wanted)
        } else {
            error = true; loadingAt = 0
            audio.pause()
        }
        publish()
    }
    private suspend fun boundary(audioEnded: Boolean) {
        // The callback waits behind queued commands. A seek that ran first has already left the end.
        if (audioEnded && audio.playbackState != Player.STATE_ENDED) return
        if (info == null || ended || (!audio.playWhenReady && !audioEnded && timer !is SleepTimer.Until)) return
        val decision = PlaybackPolicy.boundary(position(), knownDuration(), settings.skipOutro, audioEnded, timer, SystemClock.elapsedRealtime())
        if (decision == PlaybackBoundary.Continue) return
        val episodeEnd = audioEnded || (settings.skipOutro > 0 && knownDuration()?.let { position() >= it - settings.skipOutro } == true)
        if (episodeEnd) {
            // STATE_ENDED can arrive before the final onIsPlayingChanged callback.
            recordEvent(ListeningSession.Event.Position(position(), knownDuration()))
            event(ListeningSession.Event.Ended)
            complete()
            ended = true
        }
        if (decision == PlaybackBoundary.Sleep) {
            timer = null
            pauseAudio()
            if (episodeEnd) follow(force = true, play = false)
        } else {
            // Keep playWhenReady, audio focus, wake lock and foreground service active
            // while transitioning straight into the next episode in the background.
            loadingAt = 0
            // Dragging a paused player to the end must not start the next Entry.
            follow(force = true, play = audio.playWhenReady)
        }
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
        val now = SystemClock.elapsedRealtime()
        if (!PlaybackPolicy.shouldPrefetch(position(), knownDuration(), audio.bufferedPosition / 1000.0,
                audio.playbackParameters.speed.toDouble(), settings.skipOutro, timer, now) ||
            !audio.playWhenReady || audio.playbackState != Player.STATE_READY) {
            // Waiting audio needs the connection. A new Sleep timer also ends the need for this.
            if (audio.playbackState == Player.STATE_BUFFERING || timer != null) cancelPrefetch()
            return
        }
        if (prefetchChecked && prefetch?.isActive != true) return
        if (getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered) { cancelPrefetch(); return }
        if (prefetchChecked) return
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
        if (error) { follow(force = true, play = true); return }
        if (info == null || ended) {
            val session = model.session.value ?: return
            val state = withContext(Dispatchers.IO) { session.db.loadState() }
            val playlist = state.playlists.find { it.id == state.activePlaylistId } ?: return
            if (playlist.cursor == null && playlist.entries.isNotEmpty()) {
                loadedSession = session
                edit(Change.SetCursor(playlist.id, playlist.entries.first().episodeId))
            }
            follow(force = true)
        } else follow()
        if (info != null) {
            resume()
            publish()
        }
    }
    private fun resume() {
        if (model.resumeContext.value && !audio.playWhenReady) {
            val pos = position()
            val chapter = info?.chapters?.lastOrNull { it.start <= pos }?.start ?: 0.0
            contextResume.consume(SystemClock.elapsedRealtime(), pos, maxOf(chapter, settings.skipIntro), processor.boundaries)?.let {
                recordEvent(ListeningSession.Event.Discontinuity)
                internalChange = true
                try { audio.seekTo((it * 1000).toLong()) } finally { internalChange = false }
                // Do not publish a synthetic seek to peers. Normal played samples
                // will report the next Position.
            }
        }
        if (audio.playbackState == Player.STATE_IDLE) audio.prepare()
        audio.play()
        // STATE_READY only clears the timer on a change, so a resume of ready audio must not arm it.
        if (audio.playbackState != Player.STATE_READY) loadingAt = SystemClock.elapsedRealtime()
    }
    private fun pauseAudio() {
        if (audio.isPlaying && model.resumeContext.value) contextResume.pause(SystemClock.elapsedRealtime(), position())
        if (audio.isPlaying) recordEvent(ListeningSession.Event.Position(position(), knownDuration()))
        recordEvent(ListeningSession.Event.Pause)
        audio.pause()
        loadingAt = 0
        publish()
    }
    override fun playNow(episode: String) = enqueue {
        event(ListeningSession.Event.Flush)
        loadedSession = model.session.value
        val state = withContext(Dispatchers.IO) { loadedSession!!.db.loadState() }
        edit(Change.AddEntry(state.activePlaylistId, episode, Placement.Now))
        if (info?.episodeId == episode && playlistId == state.activePlaylistId && !ended && !error) { resume(); publish() }
        else follow(force = true, play = true)
    }
    override fun playEntry(playlist: String, episode: String) = enqueue {
        event(ListeningSession.Event.Flush)
        loadedSession = model.session.value
        edits(listOf(Change.SetActivePlaylist(playlist), Change.SetCursor(playlist, episode)))
        follow(force = true, play = true)
    }
    override fun pauseEntry(playlist: String, episode: String) = enqueue {
        // A row action can reach the player after auto-advance or an external pause.
        if (playlistId == playlist && info?.episodeId == episode && audio.playWhenReady) pauseAudio()
    }
    override fun switchPlaylist(playlist: String) = enqueue {
        event(ListeningSession.Event.Flush)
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
        if (audio.isPlaying) recordEvent(ListeningSession.Event.Position(position(), knownDuration()))
        recordEvent(ListeningSession.Event.Seek(target))
        internalChange = true
        try { audio.seekTo((target * 1000).toLong()) } finally { internalChange = false }
        // The synchronous buffering callback is suppressed by internalChange.
        if (waiting()) loadingAt = SystemClock.elapsedRealtime()
        recordEvent(ListeningSession.Event.Discontinuity)
        publish()
    }
    override fun speed(value: Float) = enqueue {
        if (!value.isFinite() || value !in 0.25f..4f || value == audio.playbackParameters.speed) return@enqueue
        if (audio.isPlaying) recordEvent(ListeningSession.Event.Position(position(), knownDuration()))
        recordEvent(ListeningSession.Event.Speed(value.toDouble()))
        internalChange = true
        try { audio.setPlaybackSpeed(value) } finally { internalChange = false }
        publish()
    }
    override fun sleep(timer: SleepTimer?) = enqueue { this.timer = timer; publish() }
    override fun restore() = enqueue { if (info == null) follow() }
    override fun flush() = enqueue {
        if (audio.isPlaying) recordEvent(ListeningSession.Event.Position(position(), knownDuration()))
        recordEvent(ListeningSession.Event.Flush)
    }
    override fun playlistAction(affected: String?, action: suspend () -> Unit) = enqueue {
        val reload = affected == null || affected == playlistId
        // Serialize the final sample before Rewind/Delete; no late report can overwrite the result.
        if (reload) { pauseAudio(); event(ListeningSession.Event.Flush) }
        action()
        if (reload) { follow(force = true); publish() }
    }
    override fun close() = enqueue {
        pauseAudio(); event(ListeningSession.Event.Flush)
        internalChange = true; audio.stop(); audio.clearMediaItems(); internalChange = false
        info = null; accounting = null; timer = null; loadedSession = null; loadedEpisode = null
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
        if (played != null && played != observedPlayed && accounting?.finished != true) {
            finishedEntry = PlaybackPolicy.remoteFinish(state, loadedOrder)
            event(ListeningSession.Event.ExternalPlayed)
        }
        if (played == null && observedPlayed != null && accounting?.finished == true && !ended) {
            event(ListeningSession.Event.ExternalUnplayed)
        }
        observedPlayed = played
        updateSettings(state, fresh)
        if (fresh.subscriptionId == null) return
        if (metadata.subscriptionId != fresh.subscriptionId || metadata.playedThreshold != fresh.playedThreshold) event(ListeningSession.Event.Metadata(fresh.subscriptionId, fresh.playedThreshold))
        info = fresh
        if (fresh.audioUrl != null && (fresh.audioUrl != metadata.audioUrl || fresh.audioUpdatedAt != metadata.audioUpdatedAt)) {
            if (audio.isPlaying) event(ListeningSession.Event.Position(position(), knownDuration()))
            event(ListeningSession.Event.Flush)
            event(ListeningSession.Event.Discontinuity)
            val local = model.downloads(session).storedUri(fresh.episodeId)
            candidates = PlaybackPolicy.sources(local, fresh.audioUrl, session.source.audioFallback(fresh.episodeId))
            candidate = 0
            loadSource(position(), audio.playbackParameters.speed, audio.playWhenReady)
        }
    }
    private val chapterLookups = ChapterLookups()
    /** At a play start: the loaded Episode's Chapters, unless it has some or a lookup answered. */
    private fun resolveChapters() {
        val session = loadedSession ?: return
        val metadata = info ?: return
        val episode = metadata.episodeId
        if (metadata.chapters.isNotEmpty() || !chapterLookups.claim(episode)) return
        scope.launch {
            val stored = model.downloads(session).storedFile(episode)
            val found = withContext(Dispatchers.IO) { runCatching { session.source.chapters(episode, stored) } }
            if (found.isFailure) chapterLookups.failed(episode)
        }
    }
    private suspend fun refreshQueueSummary() {
        val session = loadedSession ?: return
        val playlist = playlistId ?: return
        val episode = info?.episodeId ?: return
        queueSummary = withContext(Dispatchers.IO) { session.db.playbackQueueSummary(playlist, episode) }
    }

    /** Play was asked for and no audio is coming out yet. A paused seek loads quietly. */
    private fun waiting() = audio.playWhenReady && !error &&
        (audio.playbackState == Player.STATE_BUFFERING || audio.playbackState == Player.STATE_IDLE)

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
            sleep = timer,
        )
        if (stateChanged && artwork != prevArtwork) {
            syncSystemMediaMetadata()
        }
    }

    private fun syncSystemMediaMetadata() {
        val systemMetadata = item().mediaMetadata
        if (audio.mediaItemCount > 0 && audio.currentMediaItem?.mediaMetadata != systemMetadata) {
            internalChange = true
            audio.replaceMediaItem(0, audio.getMediaItemAt(0).buildUpon().setMediaMetadata(systemMetadata).build())
            internalChange = false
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
            timer, error, waiting(), queueSummary.activePlaylistName ?: unavailable,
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
        recordEvent(ListeningSession.Event.Flush)
        cancelPrefetch()
        scope.cancel()
        model.playbackHost = null
        model.clearPlayback()
        enhancer?.release(); library.release(); audio.release()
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
                android.view.KeyEvent.KEYCODE_MEDIA_NEXT -> { seek(position() + 30, loadedEpisode); true }
                android.view.KeyEvent.KEYCODE_MEDIA_PREVIOUS -> { seek(position() - 15, loadedEpisode); true }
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
            MediaSession.MediaItemsWithStartPosition(if (info == null) emptyList() else listOf(item()), 0, (position() * 1000).toLong())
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
                    event(ListeningSession.Event.Flush)
                    loadedSession = checkNotNull(model.session.value) { "No Library" }
                    val car = carSource(loadedSession!!)
                    when (val node = play.node) {
                        is CarBrowse.Node.Entry -> {
                            require(withContext(Dispatchers.IO) { car.entry(node.playlist, node.episode) } != null)
                            edits(listOf(Change.SetActivePlaylist(node.playlist), Change.SetCursor(node.playlist, node.episode)))
                        }
                        is CarBrowse.Node.Episode -> {
                            val active = withContext(Dispatchers.IO) {
                                require(car.episode(node.episode) != null)
                                checkNotNull(car.activePlaylist())
                            }
                            edit(Change.AddEntry(active, node.episode, Placement.Now))
                        }
                        else -> Unit
                    }
                    follow(force = true)
                }
                CarBrowse.Play.Resume -> follow()
                // Fail the request: the current Entry keeps playing, or stays paused.
                CarBrowse.Play.NoMatch -> throw NoSuchElementException("No Episode matches the request")
            }
            MediaSession.MediaItemsWithStartPosition(if (info == null) emptyList() else listOf(item()), 0, (position() * 1000).toLong())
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
