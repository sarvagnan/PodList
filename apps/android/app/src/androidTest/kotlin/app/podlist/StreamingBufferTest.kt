@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.test.platform.app.InstrumentationRegistry
import app.podlist.domain.*
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLong
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeNotNull
import org.junit.Test

// Muted loopback probe. Only count consumed PCM before the first seek.
class StreamingBufferTest {
    @Test fun streamedMp3() {
        val base = InstrumentationRegistry.getArguments().getString("probeUrl")
        assumeNotNull(base)
        require(base!!.startsWith("http://10.0.2.2:"))
        val inst = InstrumentationRegistry.getInstrumentation()
        val ctx = inst.targetContext
        if (InstrumentationRegistry.getArguments().getString("checkDownload") == "true") {
            val file = java.io.File.createTempFile("completed", ".audio", ctx.cacheDir)
            try {
                java.net.URL(base + "1.mp3").openStream().use { input ->
                    file.outputStream().use { input.copyTo(it) }
                }
                val gain = kotlinx.coroutines.runBlocking { checkNotNull(DownloadAnalysis.prepare(file)) }
                assertTrue(gain.at(23.8).isFinite() && gain.at(24.5).isNaN())
            } finally { file.delete(); java.io.File(file.path + ".gain").delete() }
        }
        for (index in 1..4) {
            val processor = PodcastProcessor().apply {
                options = ResolvedAudio(TrimSilence.Off, true, EnhanceSpeech.Off, false, false)
            }
            val frames = AtomicLong()
            val observed = object : AudioProcessor by processor {
                // Kotlin interface delegation omits Java default methods.
                override fun flush(streamMetadata: AudioProcessor.StreamMetadata) = processor.flush(streamMetadata)
                override fun queueInput(inputBuffer: ByteBuffer) {
                    val at = inputBuffer.position()
                    processor.queueInput(inputBuffer)
                    frames.addAndGet((inputBuffer.position() - at) / 4L)
                }
                override fun configure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat {
                    require(inputAudioFormat.encoding == C.ENCODING_PCM_16BIT &&
                        inputAudioFormat.channelCount == 2 && inputAudioFormat.sampleRate == 48000)
                    return processor.configure(inputAudioFormat)
                }
            }
            val factory = object : DefaultRenderersFactory(ctx) {
                override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioOutputPlaybackParams: Boolean) =
                    DefaultAudioSink.Builder(context).setAudioProcessors(arrayOf(observed)).build()
            }
            lateinit var player: ExoPlayer
            inst.runOnMainSync {
                player = ExoPlayer.Builder(ctx, factory).build()
                player.volume = 0f
            }
            fun until(target: Long, start: Long): Long {
                while (SystemClock.elapsedRealtime() - start < 12000) {
                    var hit = false
                    var failure: Throwable? = null
                    inst.runOnMainSync {
                        failure = player.playerError
                        hit = player.currentPosition in target+50..target+500
                    }
                    failure?.let { throw it }
                    if (hit) return SystemClock.elapsedRealtime() - start
                    Thread.sleep(5)
                }
                error("No playback at $target")
            }
            try {
                val start = SystemClock.elapsedRealtime()
                inst.runOnMainSync {
                    player.setMediaItem(MediaItem.fromUri("$base$index.mp3"))
                    player.prepare()
                    player.play()
                }
                val startup = until(0, start)
                var lead = Long.MIN_VALUE
                var pos = 0L
                while (pos < 1500 && SystemClock.elapsedRealtime() - start < 15000) {
                    inst.runOnMainSync {
                        pos = player.currentPosition
                        if (pos >= 300) lead = maxOf(lead, frames.get() / 48 - pos)
                    }
                    Thread.sleep(10)
                }
                assertTrue(pos >= 1500 && frames.get() > 0)
                val log = StringBuilder("clip=$index startup=$startup lead=$lead")
                for (target in listOf(3000L, 20000L)) {
                    val began = SystemClock.elapsedRealtime()
                    inst.runOnMainSync {
                        log.append(" before$target=${player.bufferedPosition}")
                        player.seekTo(target)
                    }
                    log.append(" seek$target=${until(target, began)}")
                }
                inst.sendStatus(2, android.os.Bundle().apply { putString("probe", log.toString()) })
            } finally {
                inst.runOnMainSync { player.release() }
            }
        }
    }
}
