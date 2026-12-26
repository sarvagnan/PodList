package app.podlist

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import app.podlist.data.PortableLibrary
import kotlin.concurrent.thread
import kotlinx.coroutines.flow.MutableStateFlow
import uniffi.podlist_core_ffi.CorePlayingBar
import uniffi.podlist_core_ffi.CorePlayingButton
import uniffi.podlist_core_ffi.CorePlayingChoice
import uniffi.podlist_core_ffi.CorePlayingEffect
import uniffi.podlist_core_ffi.CorePlayingEvent
import uniffi.podlist_core_ffi.CorePlayingHost
import uniffi.podlist_core_ffi.CorePlayingInterface
import uniffi.podlist_core_ffi.CorePlayingItem
import uniffi.podlist_core_ffi.CorePlayingSleep
import uniffi.podlist_core_ffi.CorePlayingView

/**
 * One Device plays at a time. The rules are the shared library's: the app says what happened with
 * [send], and carries out what comes back through [perform]. Nothing else starts sound. See "What an
 * app has to do" in docs/design/playing-across-devices.md.
 *
 * Use it on the main thread. The library answers on its own, so its calls are handed over in order.
 */
internal class PlayingDevices(
    private val perform: (CorePlayingEffect) -> Unit,
    private val syncWanted: () -> Unit,
) {
    val view = MutableStateFlow(Hidden)
    private var link: Link = Alone(::carryOut)
    /** The Library closes, or is closed and no other is open yet. Then nothing may play from it any more. */
    var leaving = false
        private set
    private var visible = false
    private var player: CorePlayingEvent.Player? = null

    /** The Playlists of the Rewinds that wait for the rules' word. Each one gets it once, also when they end first. */
    private val rewinding = mutableListOf<String>()
    private var asked: Asked? = null

    /** The other Device while the buttons here work it. It plays or not as was pressed last. */
    val controlled get() = (view.value.bar as? CorePlayingBar.PlayingOn)?.takeIf { it.controlling }

    fun send(event: CorePlayingEvent) {
        if (event is CorePlayingEvent.Player) player = event
        if (event is CorePlayingEvent.WantsToRewind) rewinding += event.playlistId
        val pressed = event is CorePlayingEvent.Press && expect(event.button)
        link.send(event)
        if (pressed) put(said)
        if (event is CorePlayingEvent.Player) arrived()
    }

    /** While playback moves here, the rules already count this Device. Until its player has the Episode it
     * keeps showing what moves, or it would flash what was in it before. */
    internal fun show(next: CorePlayingView) {
        main.removeCallbacks(late)
        latest = next
        val before = view.value
        val leaving = before.bar.takeIf { next.bar is CorePlayingBar.Nothing || next.bar is CorePlayingBar.RecentlyPlayed }
        val kept = when (leaving) {
            is CorePlayingBar.PlayingOn -> leaving.copy(controlling = false, waiting = false)
            is CorePlayingBar.Lost -> leaving
            else -> null
        }
        if (kept == null || !next.moving && !before.moving) { put(next); return }
        put(next.copy(bar = kept, moving = true))
        if (!next.moving) main.postDelayed(late, 400)
    }
    private var latest = Hidden
    private val late = Runnable { put(latest) }
    private fun arrived() {
        if (latest.moving) return
        main.removeCallbacks(late)
        put(latest)
    }

    /** What the library said last, before [asAsked]. */
    private var said = Hidden
    private fun put(next: CorePlayingView) {
        said = next
        view.value = asAsked(next)
    }
    /** Play or Pause was pressed for the other Device, which hasn't said yet that it did it. Until then
     * everything shows what was asked, so that a second press means the opposite. */
    private class Asked(val plays: Boolean, val item: CorePlayingItem, val asOf: Long) {
        val at = SystemClock.elapsedRealtime()
        /** The library knows of the press. */
        var known = false
    }
    private fun expect(button: CorePlayingButton): Boolean {
        if (button is CorePlayingButton.PlayEntry) asked = null
        if (button != CorePlayingButton.Play && button != CorePlayingButton.Pause) return false
        val there = controlled ?: return false
        val now = System.currentTimeMillis()
        val since = if (there.playing) (now - there.device.asOf).coerceAtLeast(0) / 1000.0 else 0.0
        val item = there.device.item
        val sleep = item.sleep.let { if (it is CorePlayingSleep.After) CorePlayingSleep.After((it.remainingSeconds - since).coerceAtLeast(0.0)) else it }
        val place = item.position + since * item.speed
        asked = Asked(button == CorePlayingButton.Play, item.copy(position = item.duration?.let(place::coerceAtMost) ?: place, sleep = sleep), now)
        main.removeCallbacks(unknown)
        main.postDelayed(unknown, PressKnownMillis)
        return true
    }
    /** The press changed nothing there, so no view follows it. */
    private val unknown = Runnable { put(said) }
    private fun asAsked(next: CorePlayingView): CorePlayingView {
        val asked = asked ?: return next
        val bar = (next.bar as? CorePlayingBar.PlayingOn)?.takeIf {
            it.controlling && it.device.item.episodeId == asked.item.episodeId && it.device.item.playlistId == asked.item.playlistId
        }
        if (bar?.waiting == true) asked.known = true
        // The first view after the press may be from before it.
        if (bar == null || !bar.waiting && (asked.known || SystemClock.elapsedRealtime() - asked.at >= PressKnownMillis)) {
            this.asked = null
            return next
        }
        val item = bar.device.item.copy(position = asked.item.position, sleep = asked.item.sleep)
        return next.copy(bar = bar.copy(playing = asked.plays, device = bar.device.copy(item = item, asOf = asked.asOf)))
    }

    private fun carryOut(effect: CorePlayingEffect) {
        if (leaving) return
        when (effect) {
            is CorePlayingEffect.Rewind -> rewinding.remove(effect.playlistId)
            is CorePlayingEffect.RewindDropped -> rewinding.remove(effect.playlistId)
            else -> Unit
        }
        perform(effect)
    }
    fun choose(choice: CorePlayingChoice) = send(CorePlayingEvent.Choose(choice))

    fun onScreen(visible: Boolean) {
        this.visible = visible
        send(CorePlayingEvent.OnScreen(visible))
    }

    /** Null while Kotlin has the Library to itself. Then every press just plays here. The new
     * link learns what is loaded. Creating it can take a moment, so the caller does that elsewhere. */
    fun open(next: Link?) {
        leaving = false
        replace(next)
    }
    private fun replace(next: Link?) {
        link.end()
        // The rules that they waited for are gone, and the Library may be another one.
        val dropped = rewinding.toList()
        rewinding.clear()
        dropped.forEach { perform(CorePlayingEffect.RewindDropped(it)) }
        link = next ?: Alone(::carryOut)
        main.removeCallbacks(late)
        latest = next?.start(this) ?: Hidden
        put(latest)
        send(CorePlayingEvent.OnScreen(visible))
        player?.let(::send)
    }

    /** The Library is about to close. The other Devices still hear that this one stops, but whatever
     * they or the rules answer comes too late to play something here. */
    fun leave() { leaving = true }

    /** The other Devices hear nothing more from here. Say first that nothing plays. */
    fun close() {
        leave()
        player = null
        replace(null)
    }

    interface Link {
        /** Answers with what to show first. */
        fun start(devices: PlayingDevices): CorePlayingView = Hidden
        fun send(event: CorePlayingEvent)
        fun end()
    }

    /** The shared library's client, with its live connection. */
    class Linked(connect: (CorePlayingHost) -> CorePlayingInterface) : Link, CorePlayingHost {
        constructor(library: PortableLibrary, deviceId: String) : this({ library.playing(deviceId, it) })
        private var devices: PlayingDevices? = null
        private val client = connect(this)

        override fun start(devices: PlayingDevices): CorePlayingView {
            this.devices = devices
            return client.view()
        }
        override fun send(event: CorePlayingEvent) = client.send(event)
        override fun end() {
            devices = null
            // It says goodbye to the server first, which can take a second.
            thread(name = "playing-end") {
                client.stop()
                (client as? AutoCloseable)?.close()
            }
        }

        override fun perform(effect: CorePlayingEffect) = onMain { it.carryOut(effect) }
        override fun show(view: CorePlayingView) = onMain { it.show(view) }
        override fun syncWanted() = onMain { it.syncWanted.invoke() }

        private fun onMain(action: (PlayingDevices) -> Unit) { main.post { devices?.let(action) } }
    }

    /** What the rules say for a Device that knows no other, without the library. */
    class Alone(private val perform: (CorePlayingEffect) -> Unit) : Link {
        private var item: CorePlayingItem? = null
        private var playing = false

        override fun send(event: CorePlayingEvent) {
            when (event) {
                is CorePlayingEvent.Player -> { item = event.item; playing = event.playing }
                is CorePlayingEvent.Press -> when (val button = event.button) {
                    is CorePlayingButton.PlayEntry -> start(button.item, picked = true)
                    CorePlayingButton.Play -> item?.takeUnless { playing }?.let { start(it, picked = false) }
                    else -> perform(CorePlayingEffect.Do(button))
                }
                is CorePlayingEvent.WantsToResume -> item?.takeUnless { playing }?.let { start(it, picked = false) }
                is CorePlayingEvent.WantsToRewind -> perform(CorePlayingEffect.Rewind(event.playlistId))
                else -> Unit
            }
        }
        private fun start(item: CorePlayingItem, picked: Boolean) = perform(CorePlayingEffect.Start(item, picked))
        override fun end() = Unit
    }

    companion object {
        /** Nothing to show about other Devices. */
        val Hidden = CorePlayingView(false, CorePlayingBar.Nothing, null, false, null)
        private const val PressKnownMillis = 500L
        /** Not held back until the next frame is drawn, because Play goes through it. */
        private val main = Handler.createAsync(Looper.getMainLooper())
    }
}
