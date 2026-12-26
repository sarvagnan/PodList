@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.os.Looper
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.DeviceInfo
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackParameters
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import kotlin.math.abs
import uniffi.podlist_core_ffi.CorePlayingButton

/**
 * Stands in for the real player in the media session while the buttons here work another Device. It
 * plays nothing. The notification, headphones and a car then show and control what plays there, and
 * [DeviceInfo.PLAYBACK_TYPE_REMOTE] tells Android that the sound comes from elsewhere.
 */
internal class OtherDevicePlayer(
    /** Something else was picked to play, in a car for example. The service knows what. */
    private val itemsSet: () -> Unit,
    private val press: (CorePlayingButton) -> Unit,
) : SimpleBasePlayer(Looper.getMainLooper()) {
    data class Shown(val id: String, val metadata: MediaMetadata, val position: Double, val duration: Double?,
        val speed: Float, val playing: Boolean)

    private var shown: Shown? = null
    private var shownAt = 0L

    fun show(next: Shown?) {
        val before = shown
        // It counts on by itself, so most calls change nothing for a controller.
        if (next == before || before != null && next?.copy(position = before.position) == before &&
            abs(position(before) - next.position) < 1) return
        shown = next
        shownAt = SystemClock.elapsedRealtime()
        invalidateState()
    }

    private fun position(of: Shown) =
        of.position + if (of.playing) (SystemClock.elapsedRealtime() - shownAt) / 1000.0 * of.speed else 0.0

    override fun getState(): State {
        val shown = shown ?: return State.Builder().setAvailableCommands(Player.Commands.EMPTY).build()
        val item = MediaItemData.Builder(shown.id)
            .setMediaItem(MediaItem.Builder().setMediaId(shown.id).setMediaMetadata(shown.metadata).build())
            .setMediaMetadata(shown.metadata)
            .setDurationUs(shown.duration?.let { (it * 1_000_000).toLong() } ?: C.TIME_UNSET)
            .setIsSeekable(true).build()
        val millis = (position(shown) * 1000).toLong()
        return State.Builder().setAvailableCommands(Buttons).setPlaylist(listOf(item)).setCurrentMediaItemIndex(0)
            .setPlaybackState(Player.STATE_READY)
            .setPlayWhenReady(shown.playing, Player.PLAY_WHEN_READY_CHANGE_REASON_REMOTE)
            .setPlaybackParameters(PlaybackParameters(shown.speed))
            .setContentPositionMs(if (shown.playing) PositionSupplier.getExtrapolating(millis, shown.speed)
                else PositionSupplier.getConstant(millis))
            .setSeekBackIncrementMs(15_000).setSeekForwardIncrementMs(30_000)
            .setDeviceInfo(Elsewhere).build()
    }

    private fun done(button: CorePlayingButton): ListenableFuture<*> {
        press(button)
        // What it shows changes when the other Device says that it did this.
        return Futures.immediateVoidFuture()
    }
    override fun handleSetPlayWhenReady(playWhenReady: Boolean) =
        done(if (playWhenReady) CorePlayingButton.Play else CorePlayingButton.Pause)
    override fun handleStop() = done(CorePlayingButton.Pause)
    override fun handlePrepare(): ListenableFuture<*> = Futures.immediateVoidFuture()
    override fun handleSetMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long): ListenableFuture<*> {
        itemsSet()
        return Futures.immediateVoidFuture()
    }
    override fun handleSetPlaybackParameters(playbackParameters: PlaybackParameters) =
        done(CorePlayingButton.SetSpeed(playbackParameters.speed.toDouble()))
    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int) = done(when (seekCommand) {
        Player.COMMAND_SEEK_BACK -> CorePlayingButton.Skip(-15.0)
        Player.COMMAND_SEEK_FORWARD -> CorePlayingButton.Skip(30.0)
        else -> CorePlayingButton.Seek(if (positionMs == C.TIME_UNSET) 0.0 else positionMs / 1000.0)
    })
    override fun handleRelease(): ListenableFuture<*> = Futures.immediateVoidFuture()

    private companion object {
        val Elsewhere: DeviceInfo = DeviceInfo.Builder(DeviceInfo.PLAYBACK_TYPE_REMOTE).build()
        val Buttons: Player.Commands = Player.Commands.Builder().addAll(
            Player.COMMAND_PLAY_PAUSE, Player.COMMAND_PREPARE, Player.COMMAND_STOP, Player.COMMAND_SEEK_BACK, Player.COMMAND_SEEK_FORWARD,
            Player.COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, Player.COMMAND_SEEK_TO_DEFAULT_POSITION, Player.COMMAND_SET_SPEED_AND_PITCH,
            // A car can still pick something else to play.
            Player.COMMAND_SET_MEDIA_ITEM, Player.COMMAND_CHANGE_MEDIA_ITEMS,
            Player.COMMAND_GET_CURRENT_MEDIA_ITEM, Player.COMMAND_GET_TIMELINE, Player.COMMAND_GET_METADATA, Player.COMMAND_RELEASE,
        ).build()
    }
}
