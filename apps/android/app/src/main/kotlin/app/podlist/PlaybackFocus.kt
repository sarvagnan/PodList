package app.podlist

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.os.Handler
import android.os.Looper

/**
 * Who may be heard on this Device. Media3 could do this, but it goes on by itself when a call ends, and
 * by then playback may have moved to another Device. So this only says that sound could go on.
 */
internal class PlaybackFocus(
    context: Context,
    /** Another app took the sound for a while, like a call, or for good. */
    private val lost: (forGood: Boolean) -> Unit,
    /** That is over. */
    private val back: () -> Unit,
) {
    private val manager = context.getSystemService(AudioManager::class.java)
    private var held = false
    private val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
        // Speech under another sound can't be followed, so pause for that too.
        .setWillPauseWhenDucked(true)
        .setOnAudioFocusChangeListener({ change ->
            when (change) {
                AudioManager.AUDIOFOCUS_GAIN -> back()
                AudioManager.AUDIOFOCUS_LOSS -> { held = false; lost(true) }
                AudioManager.AUDIOFOCUS_LOSS_TRANSIENT, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> lost(false)
            }
        }, Handler(Looper.getMainLooper()))
        .build()

    /** False during a call, for example. Then nothing may play. */
    fun take(): Boolean {
        // Asked again after an interruption that isn't over: only the system knows whether it is.
        held = manager.requestAudioFocus(request) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        return held
    }

    fun give() {
        if (!held) return
        held = false
        manager.abandonAudioFocusRequest(request)
    }
}

/**
 * Headphones that are pulled out or switched off. Android's own word for it, "becoming noisy", comes only
 * while something plays, and this is about the time when nothing does.
 */
internal class PlaybackOutputs(context: Context, private val lost: () -> Unit) {
    private val manager = context.getSystemService(AudioManager::class.java)
    private val callback = object : AudioDeviceCallback() {
        override fun onAudioDevicesRemoved(removed: Array<out AudioDeviceInfo>) {
            if (removed.any { it.isSink && it.type in Personal }) lost()
        }
    }

    init { manager.registerAudioDeviceCallback(callback, Handler(Looper.getMainLooper())) }
    fun close() = manager.unregisterAudioDeviceCallback(callback)

    private companion object {
        /** Without the names that the same headphones have only for a call. */
        val Personal = setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_WIRED_HEADPHONES, AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_HEARING_AID,
            AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_BLE_SPEAKER)
    }
}
