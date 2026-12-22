@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.audio.DefaultAudioSink
import app.podlist.domain.*
import java.nio.ByteBuffer

internal object PcmEffects {
    val available = runCatching { System.loadLibrary("podlist_audio") }.isSuccess
    external fun window(state: DoubleArray, rms: Double, peak: Double, strength: Int): Int
    external fun resume(elapsed: Double, paused: Double, position: Double, floor: Double, boundaries: DoubleArray): Double
    external fun create(rate: Int, channels: Int): Long
    external fun destroy(handle: Long)
    external fun gain(handle: Long, from: Float, to: Float, frames: Int)
    external fun scanCreate(rate: Int, channels: Int): Long
    external fun scanDestroy(handle: Long)
    external fun scanPush(handle: Long, buffer: ByteBuffer, offset: Int, length: Int): Boolean
    external fun scanFinish(handle: Long): FloatArray?
    external fun render(handle: Long, output: ByteBuffer, frames: Int, normalize: Boolean, speech: Int, mono: Boolean)
}

internal class PodcastProcessor : BaseAudioProcessor() {
    @Volatile var options = AudioSettings.Empty.resolve("", false)
    private var handle = 0L
    @Volatile var gain: DownloadGain? = null
    private var sourceSeconds = 0.0
    @Volatile var detectBoundaries = false
    @Volatile var trimmedSeconds = 0.0
        private set
    @Volatile private var trimmer: PauseTrimmer? = null
    val boundaries get() = trimmer?.boundaries.orEmpty()
    fun beginEntry() { trimmedSeconds = 0.0 }
    val skipped get() = trimmer?.skipped ?: 0L

    override fun onConfigure(format: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat =
        if (format.encoding == C.ENCODING_PCM_16BIT && format.channelCount in 1..2 &&
            format.sampleRate in 8000..192000) format else AudioProcessor.AudioFormat.NOT_SET

    override fun onFlush(metadata: AudioProcessor.StreamMetadata) {
        release()
        if (!isActive) return
        val format = inputAudioFormat
        sourceSeconds = metadata.positionOffsetUs / 1e6
        trimmer = PauseTrimmer(format.sampleRate, format.channelCount, sourceSeconds)
        if (PcmEffects.available) handle = PcmEffects.create(format.sampleRate, format.channelCount)
    }

    private fun release() {
        if (handle != 0L) PcmEffects.destroy(handle)
        handle = 0
        trimmer = null
    }

    override fun onReset() = release()

    override fun queueInput(input: ByteBuffer) {
        // Media3 polls with empty input while changing speed. Leave any PCM
        // emitted by queueEndOfStream intact until the sink reads it.
        if (!input.hasRemaining()) return
        val trim = checkNotNull(trimmer)
        val settings = options
        val output = replaceOutputBuffer(input.remaining() + trim.capacity)
        val before = trim.skipped
        trim.process(input, output, settings.trimSilence, detectBoundaries)
        if (trim.skipped != before) {
            val removed = (trim.skipped - before).toDouble() / trim.rate
            trimmedSeconds += removed
            sourceSeconds += removed
        }
        finish(output, settings)
    }

    override fun onQueueEndOfStream() {
        val trim = trimmer ?: return
        // Media3 checks outputBuffer === EMPTY_BUFFER, not remaining() == 0.
        // Publishing a new empty buffer can leave the speed processor waiting
        // for an upstream end signal after all the audio has already played.
        if (!trim.hasPendingAudio) return
        val output = replaceOutputBuffer(trim.capacity)
        trim.drain(output)
        finish(output, options)
    }

    private fun finish(output: ByteBuffer, settings: ResolvedAudio) {
        output.flip()
        val frames = output.remaining() / inputAudioFormat.bytesPerFrame
        val start = sourceSeconds
        sourceSeconds += frames.toDouble() / inputAudioFormat.sampleRate
        if (handle != 0L && output.hasRemaining() &&
            (settings.normalizeVolume || settings.monoAudio || settings.enhanceSpeech != EnhanceSpeech.Off)) {
            if (settings.normalizeVolume) gain?.let { map ->
                val from = map.at(start)
                val to = map.at(sourceSeconds)
                if (from.isFinite()) PcmEffects.gain(handle, from, if (to.isFinite()) to else from, frames)
            }
            PcmEffects.render(handle, output, frames,
                settings.normalizeVolume, settings.enhanceSpeech.ordinal, settings.monoAudio)
        }
    }
}

// Media3 applies its speed correction first, then adds the skipped source frames.
// The built-in silence skipper stays off so each removed frame is counted once.
internal class PodcastRenderers(context: Context, private val processor: PodcastProcessor) :
    DefaultRenderersFactory(context) {
    override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioOutputPlaybackParams: Boolean) =
        DefaultAudioSink.Builder(context).setAudioProcessorChain(
            object : DefaultAudioSink.DefaultAudioProcessorChain(processor) {
                override fun getSkippedOutputFrameCount() = processor.skipped
                override fun applySkipSilenceEnabled(skipSilenceEnabled: Boolean) = false
            }
        ).build()
}
