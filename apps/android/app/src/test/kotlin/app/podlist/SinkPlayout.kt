@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import android.media.AudioDeviceInfo
import androidx.media3.common.C
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackParameters
import androidx.media3.exoplayer.audio.AudioOutput
import androidx.media3.exoplayer.audio.AudioOutputProvider
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.TimeUnit
import org.junit.Assert.*
import org.junit.runners.model.FrameworkMethod
import org.robolectric.RobolectricTestRunner
import org.robolectric.internal.bytecode.InstrumentationConfiguration
import org.robolectric.shadows.ShadowLooper

/** A JVM loads a native library for one class loader only. Share the JNI classes with the plain tests. */
class NativeAudioRunner(type: Class<*>) : RobolectricTestRunner(type) {
    override fun createClassLoaderConfig(method: FrameworkMethod): InstrumentationConfiguration =
        InstrumentationConfiguration.Builder(super.createClassLoaderConfig(method))
            .doNotAcquireClass(PcmEffects::class.java.name).doNotAcquireClass(RenderStream::class.java.name).build()
}

/** Plays PCM through Media3's own [DefaultAudioSink] into memory, one simulated millisecond at a time. */
internal class SinkPlayout(context: Context, private val pcm: ShortArray, shared: Boolean,
    val processor: PodcastProcessor = PodcastProcessor(), private val channels: Int = 2, val rate: Int = 48_000) {
    /** What the sink said while output frame [frame] was heard. */
    class Report(val frame: Int, val seconds: Double)

    private val step = rate / 1000
    /** ExoPlayer's own renderer time, which is not the time in the Episode. */
    private val offsetUs = 1_000_000_000_000L
    private val chain = audioChain(processor, shared)
    private val outputs = mutableListOf<Output>()
    private val sink = PodcastSink(DefaultAudioSink.Builder(context).setAudioOutputProvider(Provider()), chain)
    private var next = 0
    var ended = false
        private set
    val reports = mutableListOf<Report>()
    /** Media3 tells the media session to refresh its position on each of these. */
    var silencesReported = 0
        private set
    val output get() = outputs.last()
    val heard get() = if (outputs.isEmpty()) 0 else output.heard
    /** Source frames offered so far. The sink finishes a block before it changes speed. */
    val offered get() = next
    val speed get() = sink.playbackParameters.speed
    /** Whether Sonic changes the speed at the moment. */
    val sonic get() = chain.audioProcessors.last().isActive
    val renderer get() = chain.audioProcessors.first().isActive && chain is SharedRendererChain

    init {
        assertEquals(shared, chain is SharedRendererChain)
        sink.setListener(object : AudioSink.Listener {
            override fun onPositionDiscontinuity() = fail("Unexpected discontinuity")
            override fun onAudioSinkError(audioSinkError: Exception) = throw audioSinkError
            override fun onSilenceSkipped() { silencesReported++ }
            override fun onUnderrun(bufferSize: Int, bufferSizeMs: Long, elapsedSinceLastFeedMs: Long) = Unit
            override fun onSkipSilenceEnabledChanged(skipSilenceEnabled: Boolean) = assertFalse(skipSilenceEnabled)
        })
        sink.configure(AudioSink.AudioSinkConfig.Builder(Format.Builder().setSampleMimeType(MimeTypes.AUDIO_RAW)
            .setPcmEncoding(C.ENCODING_PCM_16BIT).setChannelCount(channels).setSampleRate(rate).build()).build())
        sink.setOutputStreamOffsetUs(offsetUs)
        sink.play()
    }

    private fun position() = (sink.getCurrentPositionUs(ended) - offsetUs) / 1e6

    fun speed(value: Float) = sink.setPlaybackParameters(PlaybackParameters(value))

    fun seek(seconds: Double) {
        sink.flush()
        // ExoPlayer keeps asking before the first audio arrives.
        assertEquals(AudioSink.CURRENT_POSITION_NOT_SET, sink.getCurrentPositionUs(false))
        next = (seconds * rate).toInt()
        pending = null
        reports.clear()
        ended = false
    }

    private var pending: ByteBuffer? = null
    private var pendingAt = 0L

    /** Feeds and plays until [until] output frames of this stream have been heard, or it ends. */
    fun play(until: Int = Int.MAX_VALUE, block: Int = 1024) {
        while (!ended && (outputs.isEmpty() || output.released || output.heard < until)) {
            var full = false
            while (!full && (pending != null || next * channels < pcm.size)) {
                val buffer = pending ?: run {
                    val frames = minOf(block, pcm.size / channels - next)
                    pendingAt = offsetUs + next * 1_000_000L / rate
                    ByteBuffer.allocateDirect(frames * 2 * channels).order(ByteOrder.LITTLE_ENDIAN).also {
                        it.asShortBuffer().put(pcm, next * channels, frames * channels)
                        next += frames
                    }
                }
                full = !sink.handleBuffer(buffer, pendingAt, 1)
                pending = buffer.takeIf { full }
            }
            if (pending == null && next * channels >= pcm.size) sink.playToEndOfStream()
            reports += Report(output.heard, position())
            output.heard = minOf(output.heard + step, output.written)
            ShadowLooper.idleMainLooper(1, TimeUnit.MILLISECONDS)
            ended = sink.isEnded
        }
        if (ended) reports += Report(output.heard, position())
    }

    /** The reported source time when [frame] is heard. */
    fun reported(frame: Int) = reports.last { it.frame <= frame }.let { it.seconds + (frame - it.frame).toDouble() / rate * speed }

    fun release() {
        sink.reset()
        sink.release()
    }

    inner class Output(private val config: AudioOutputProvider.OutputConfig) : AudioOutput {
        private val bytes = ByteArrayOutputStream()
        private val capacity = rate / 4
        var heard = 0
        var released = false
            private set
        val written get() = bytes.size() / 2 / channels
        val samples get() = ShortArray(bytes.size() / 2).also {
            ByteBuffer.wrap(bytes.toByteArray()).order(ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(it)
        }

        override fun write(buffer: ByteBuffer, encodedAccessUnitCount: Int, presentationTimeUs: Long): Boolean {
            val room = (capacity - (written - heard)) * 2 * channels
            val part = ByteArray(minOf(room, buffer.remaining()))
            buffer.get(part)
            bytes.write(part)
            return !buffer.hasRemaining()
        }
        override fun getPositionUs() = heard * 1_000_000L / rate
        override fun getSampleRate() = config.sampleRate
        override fun getBufferSizeInFrames() = capacity.toLong()
        override fun getPlaybackParameters(): PlaybackParameters = PlaybackParameters.DEFAULT
        override fun setPlaybackParameters(playbackParameters: PlaybackParameters) = fail("AudioTrack must stay at 1x")
        override fun release() { released = true }
        override fun getAudioSessionId() = 1
        override fun isOffloadedPlayback() = false
        override fun isStalled() = false
        override fun play() = Unit
        override fun pause() = Unit
        override fun flush() = Unit
        override fun stop() = Unit
        override fun setVolume(volume: Float) = Unit
        override fun addListener(listener: AudioOutput.Listener) = Unit
        override fun removeListener(listener: AudioOutput.Listener) = Unit
        override fun setOffloadDelayPadding(delayInFrames: Int, paddingInFrames: Int) = Unit
        override fun setOffloadEndOfStream() = Unit
        override fun attachAuxEffect(effectId: Int) = Unit
        override fun setAuxEffectSendLevel(level: Float) = Unit
        override fun setPreferredDevice(preferredDevice: AudioDeviceInfo?) = Unit
    }

    private inner class Provider : AudioOutputProvider {
        override fun getFormatSupport(formatConfig: AudioOutputProvider.FormatConfig) =
            AudioOutputProvider.FormatSupport.Builder().setFormatSupportLevel(AudioOutputProvider.FORMAT_SUPPORTED_DIRECTLY).build()
        override fun getOutputConfig(formatConfig: AudioOutputProvider.FormatConfig): AudioOutputProvider.OutputConfig {
            assertFalse("The sink must not ask AudioTrack to change speed", formatConfig.enablePlaybackParameters)
            return AudioOutputProvider.OutputConfig.Builder().setEncoding(formatConfig.format.pcmEncoding)
                .setSampleRate(formatConfig.format.sampleRate).setChannelMask(12).setBufferSize(rate).build()
        }
        override fun getAudioOutput(config: AudioOutputProvider.OutputConfig) = Output(config).also { outputs += it }
        override fun addListener(listener: AudioOutputProvider.Listener) = Unit
        override fun removeListener(listener: AudioOutputProvider.Listener) = Unit
        override fun release() = Unit
    }
}
