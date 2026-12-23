@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import kotlin.math.abs
import uniffi.podlist_core_ffi.CoreFailureReason
import uniffi.podlist_core_ffi.CoreTransportEvent
import uniffi.podlist_core_ffi.CoreTransportTime

/** The shared contract's transport on Media3. All calls and callbacks are on the player's thread.
 *
 * A player call takes effect for its caller at once, so whatever a callback reads belongs to the
 * newest command given. Trying another source, waiting for one and Media3's own retries stay in
 * here. The contract hears of a failure only when no source is left. */
internal class Media3Transport(
    private val audio: Player,
    private val clock: () -> Long,
    /** Called each time a source is opened, also for another one of the same Entry. */
    private val open: (source: String, position: Double) -> MediaItem,
    /** Playing audio is about to be paused by a command. */
    private val pausing: () -> Unit,
    /** The system stopped playback: headphones were unplugged or another app took the audio. */
    private val interrupted: () -> Unit,
    private val heard: (Heard) -> Unit,
) : PlaybackTransport {
    private var taken = 0uL
    private var sources = emptyList<String>()
    private var candidate = 0
    /** The player holds [source] and hasn't failed on it. */
    private var opened = false
    private var wasPlaying = false
    private var waitingSince = 0L
    /** Where the next [play] starts instead, to repeat a little after a long pause. */
    var resumeAt: Double? = null

    val source get() = sources.getOrNull(candidate)
    val streaming get() = source?.startsWith("file:") == false
    val position get() = audio.currentPosition.coerceAtLeast(0) / 1000.0
    val duration get() = audio.duration.takeIf { it != C.TIME_UNSET && it > 0 }?.div(1000.0)
    /** Play was asked for and no audio is coming out yet. A paused seek loads quietly. */
    val waiting get() = audio.playWhenReady &&
        (audio.playbackState == Player.STATE_BUFFERING || audio.playbackState == Player.STATE_IDLE)

    init {
        audio.addListener(object : Player.Listener {
            override fun onEvents(player: Player, events: Player.Events) {
                if (events.contains(Player.EVENT_PLAYBACK_STATE_CHANGED)) {
                    if (audio.playbackState == Player.STATE_BUFFERING) waitingSince = clock()
                    else if (audio.playbackState != Player.STATE_IDLE) waitingSince = 0
                }
                if (events.containsAny(Player.EVENT_PLAYBACK_STATE_CHANGED, Player.EVENT_IS_PLAYING_CHANGED,
                        Player.EVENT_PLAY_WHEN_READY_CHANGED, Player.EVENT_POSITION_DISCONTINUITY)) changed()
            }
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
                if (!playWhenReady && (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_FOCUS_LOSS ||
                        reason == Player.PLAY_WHEN_READY_CHANGE_REASON_AUDIO_BECOMING_NOISY)) interrupted()
            }
            override fun onPlayerError(error: PlaybackException) {
                android.util.Log.w("PodList", "Playback error on candidate $candidate (${error.errorCodeName})", error)
                failed(failureReason(error.errorCode))
            }
        })
    }

    /** The sources of the Entry about to be loaded, best first. Until then the open one plays on. */
    fun prepare(sources: List<String>) {
        this.sources = sources
        candidate = 0
        opened = false
    }

    /** Open the prepared sources of the same Entry where it is now. */
    fun reopen() {
        val before = beforeStop()
        openSource(position, audio.playbackParameters.speed.toDouble(), audio.playWhenReady)
        say(before + CoreTransportEvent.Buffering)
    }

    override fun load(command: ULong, position: Double, speed: Double, play: Boolean) {
        taken = command
        if (!opened) {
            candidate = 0
            if (sources.isEmpty()) {
                audio.stop()
                audio.clearMediaItems()
                return fail(CoreFailureReason.MEDIA, position)
            }
            return openSource(position, speed, play)
        }
        if (abs(this.position - position) >= 0.05) audio.seekTo(millis(position))
        applySpeed(speed)
        if (play) start() else audio.pause()
        // The player may have nothing new to say, and the contract waits to hear of this load.
        sample()?.let(heard)
    }

    override fun play(command: ULong) {
        taken = command
        resumeAt?.let { audio.seekTo(millis(it)) }
        start()
    }

    override fun pause(command: ULong) {
        taken = command
        if (audio.isPlaying) pausing()
        halt()
    }

    override fun seek(command: ULong, position: Double) {
        taken = command
        audio.seekTo(millis(position))
        if (waiting) waitingSince = clock()
        wasPlaying = audio.isPlaying
    }

    override fun setSpeed(command: ULong, speed: Double) {
        taken = command
        applySpeed(speed)
    }

    override fun stop(command: ULong) {
        taken = command
        prepare(emptyList())
        waitingSince = 0
        audio.stop()
        audio.clearMediaItems()
        wasPlaying = false
    }

    override fun halt() {
        audio.pause()
        waitingSince = 0
        wasPlaying = false
    }

    override fun sample(): Heard? = when (audio.playbackState) {
        Player.STATE_READY -> ready()
        Player.STATE_BUFFERING -> CoreTransportEvent.Buffering
        else -> null
    }?.let { Heard(taken, clock(), listOf(it)) }

    /** [end] is where the audio counts as over when its outro is skipped. */
    fun tick(end: Double?) {
        if (!audio.playWhenReady) return
        // Ended normally comes from the player. Checking the state too means a missed one can't stall.
        if (audio.playbackState == Player.STATE_ENDED || end != null && opened && position >= end) sayEnded()
        else if (audio.playbackState == Player.STATE_BUFFERING && waitingSince > 0 &&
            clock() - waitingSince >= LoadTimeoutMillis) failed(CoreFailureReason.NETWORK)
    }

    private fun changed() {
        when (audio.playbackState) {
            Player.STATE_ENDED -> sayEnded()
            Player.STATE_BUFFERING -> say(beforeStop() + CoreTransportEvent.Buffering)
            Player.STATE_READY -> say(listOf(ready()))
            else -> Unit
        }
        wasPlaying = audio.isPlaying
    }

    /** A phone call silences playback for a while without ending it, so a Sleep timer must still pause it.
     * The Position stands still meanwhile, which counts as no listening. */
    private fun ready() = state(audio.playWhenReady)
    private fun state(playing: Boolean) = CoreTransportEvent.State(CoreTransportTime.Source(position), duration, playing)
    /** A stall or a failure ends the sound here, and what was heard until now counts. */
    private fun beforeStop() = if (wasPlaying) listOf(state(true)) else emptyList()
    private fun sayEnded() = say(
        if (audio.playbackState == Player.STATE_BUFFERING) listOf(CoreTransportEvent.Ended)
        else listOf(state(audio.playWhenReady), CoreTransportEvent.Ended),
    )
    private fun say(events: List<CoreTransportEvent>) = heard(Heard(taken, clock(), events))

    private fun failed(reason: CoreFailureReason) {
        // An error can still be on its way when a stop has already cleared the player.
        if (!opened) return
        val before = beforeStop()
        val at = position
        if (candidate + 1 >= sources.size) return fail(reason, at)
        candidate++
        openSource(at, audio.playbackParameters.speed.toDouble(), audio.playWhenReady)
        say(before + CoreTransportEvent.Buffering)
    }

    private fun fail(reason: CoreFailureReason, position: Double) {
        val event = CoreTransportEvent.Failed(reason, CoreTransportTime.Source(position))
        opened = false
        halt()
        say(listOf(event))
    }

    private fun openSource(position: Double, speed: Double, play: Boolean) {
        val source = checkNotNull(source) { "No audio" }
        audio.setMediaItem(open(source, position), millis(position))
        applySpeed(speed)
        opened = true
        // Paused loads fetch nothing until Play, so restoring the bar at launch stays quiet offline.
        if (play) start() else halt()
        wasPlaying = audio.isPlaying
    }

    private fun start() {
        if (audio.playbackState == Player.STATE_IDLE) audio.prepare()
        audio.play()
        // Ready audio never says that it stopped waiting.
        waitingSince = if (waiting) clock() else 0
        wasPlaying = audio.isPlaying
    }

    private fun applySpeed(speed: Double) {
        if (audio.playbackParameters.speed != speed.toFloat()) audio.setPlaybackSpeed(speed.toFloat())
    }

    private fun millis(seconds: Double) = (seconds.coerceAtLeast(0.0) * 1000).toLong()

    private companion object { const val LoadTimeoutMillis = 20_000L }
}

internal fun failureReason(code: Int): CoreFailureReason = when (code) {
    in 2000..2999, PlaybackException.ERROR_CODE_TIMEOUT, PlaybackException.ERROR_CODE_REMOTE_ERROR -> CoreFailureReason.NETWORK
    in 5000..5999 -> CoreFailureReason.OUTPUT
    else -> CoreFailureReason.MEDIA
}
