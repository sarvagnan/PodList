@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player

/**
 * Gets an Episode ready in a second player while another Device still plays it, so that the move leaves
 * hardly a gap. It makes no sound. What it fetches stays in the stream cache, where the real player finds it.
 */
internal class PlaybackPreparation(private val newPlayer: () -> Player) {
    private var player: Player? = null
    var id: ULong? = null
        private set

    fun begin(id: ULong) { drop(); this.id = id }

    /** [done] hears once which source works, or null if none does, unless [id] is dropped before. */
    fun load(id: ULong, sources: List<MediaItem>, position: Double, done: (MediaItem?) -> Unit) {
        if (this.id != id) return
        val left = ArrayDeque(sources)
        val player = newPlayer().also { this.player = it }
        fun next() {
            val source = left.removeFirstOrNull() ?: return done(null)
            player.setMediaItem(source, (position.coerceAtLeast(0.0) * 1000).toLong())
            player.prepare()
        }
        player.volume = 0f
        player.playWhenReady = false
        player.addListener(object : Player.Listener {
            private var answered = false
            override fun onPlaybackStateChanged(state: Int) {
                if (answered || state != Player.STATE_READY && state != Player.STATE_ENDED) return
                answered = true
                done(player.currentMediaItem)
            }
            override fun onPlayerError(error: PlaybackException) {
                if (answered) return
                android.util.Log.w("PodList", "Couldn't prepare the Episode (${error.errorCodeName})", error)
                if (left.isEmpty()) answered = true
                next()
            }
        })
        next()
    }

    fun drop(id: ULong? = this.id) {
        if (id != this.id) return
        this.id = null
        player?.release()
        player = null
    }
}
