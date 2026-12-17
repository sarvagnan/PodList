@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.os.Bundle
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.test.platform.app.InstrumentationRegistry
import app.podlist.domain.*
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.abs
import kotlin.math.sin
import org.junit.Assert.*
import org.junit.Test

class AudioEffectsDeviceTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext
    private val rate = 48000

    @Test fun nativeMonoAndNormalizerAreLinked() {
        assertTrue(PcmEffects.available)
        val pcm = ByteBuffer.allocateDirect(rate * 4).order(ByteOrder.nativeOrder())
        repeat(rate) { pcm.putShort(0); pcm.putShort(4000) }
        val handle = PcmEffects.create(rate, 2)
        assertTrue(handle != 0L)
        try {
            PcmEffects.render(handle, pcm, rate, true, 1, true)
            val end = pcm.capacity()
            assertTrue(pcm.getShort(end - 2) > 0)
            assertTrue(abs(pcm.getShort(end - 2) - pcm.getShort(end - 4)) <= 1)
        } finally { PcmEffects.destroy(handle) }
    }

    @Test fun downloadedAndStreamedPlaybackKeepTheSourceTimeline() {
        val bytes = recording()
        val file = File.createTempFile("effects", ".wav", context.cacheDir)
        try {
            file.writeBytes(bytes)
            play(file.toURI().toString(), 1f)
            play(file.toURI().toString(), 1.25f, seek = true)
        } finally { file.delete() }
        ServerSocket(0, 1, InetAddress.getByName("127.0.0.1")).use { server ->
            server.soTimeout = 15000
            val serve = thread(isDaemon = true) {
                server.accept().use { socket ->
                    val reader = socket.getInputStream().bufferedReader()
                    while (!reader.readLine().isNullOrBlank()) continue
                    val output = socket.getOutputStream()
                    output.write(("HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\n" +
                        "Content-Length: ${bytes.size}\r\nConnection: close\r\n\r\n").toByteArray())
                    output.write(bytes)
                }
            }
            play("http://127.0.0.1:${server.localPort}/stream.wav", 1.5f)
            serve.join(2000)
            assertFalse(serve.isAlive)
        }
    }

    private fun play(uri: String, speed: Float, seek: Boolean = false) {
        val processor = PodcastProcessor().apply {
            options = ResolvedAudio(TrimSilence.Balanced, true, EnhanceSpeech.Light, true, false)
        }
        val done = CountDownLatch(1)
        lateinit var player: ExoPlayer
        var failed: PlaybackException? = null
        var duration = 0L
        var position = 0L
        var seeked = false
        instrumentation.runOnMainSync {
            player = ExoPlayer.Builder(context, PodcastRenderers(context, processor)).build()
            player.volume = 0f
            player.addListener(object : Player.Listener {
                override fun onPlayerError(error: PlaybackException) { failed = error; done.countDown() }
                override fun onPlaybackStateChanged(state: Int) {
                    if (seek && !seeked && state == Player.STATE_READY) {
                        seeked = true
                        player.pause()
                        player.seekTo(3000)
                        player.setPlaybackSpeed(speed)
                        player.play()
                    }
                    if (state == Player.STATE_ENDED) {
                        position = player.currentPosition
                        duration = player.duration
                        done.countDown()
                    }
                }
            })
            player.setMediaItem(MediaItem.fromUri(uri))
            if (!seek) player.setPlaybackSpeed(speed)
            player.prepare()
            player.play()
        }
        try {
            assertTrue("Playback timed out", done.await(25, TimeUnit.SECONDS))
            failed?.let { throw it }
            assertEquals(4000L, duration)
            assertTrue("Original Position was $position", position in 3950L..4050L)
            val skipped = if (seek) processor.skipped.toDouble() / rate else processor.trimmedSeconds
            instrumentation.sendStatus(0, Bundle().apply {
                putString("stream", "speed=$speed position=$position duration=$duration trimmed=$skipped\n")
            })
            assertEquals(seek, seeked)
            assertEquals(if (seek) 0.0 else .82, skipped, .02)
        } finally { instrumentation.runOnMainSync { player.release() } }
    }

    private fun recording(): ByteArray {
        val size = 4 * rate * 4
        val wav = ByteBuffer.allocate(44 + size).order(ByteOrder.LITTLE_ENDIAN)
        wav.put("RIFF".toByteArray()).putInt(size + 36).put("WAVEfmt ".toByteArray())
        wav.putInt(16).putShort(1).putShort(2).putInt(rate).putInt(4*rate).putShort(4).putShort(16)
        wav.put("data".toByteArray()).putInt(size)
        repeat(4*rate) { i ->
            val sample = if (i in rate until 3*rate) 0 else (4000*sin(i*.1)).toInt()
            wav.putShort(0).putShort(sample.toShort())
        }
        return wav.array()
    }
}
