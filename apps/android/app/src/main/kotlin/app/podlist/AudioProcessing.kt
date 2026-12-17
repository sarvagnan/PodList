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
    val available = runCatching {
        val host = System.getProperty("podlist.audio.test")
        if (host == null) System.loadLibrary("podlist_audio")
        else System.load(java.io.File(host, System.mapLibraryName("podlist_audio")).absolutePath)
    }.isSuccess
    external fun window(state: DoubleArray, rms: Double, peak: Double, strength: Int): Int
    external fun resume(elapsed: Double, paused: Double, position: Double, floor: Double, boundaries: DoubleArray): Double
    external fun create(rate: Int, channels: Int): Long
    external fun destroy(handle: Long)
    external fun render(handle: Long, output: ByteBuffer, frames: Int, normalize: Boolean, speech: Int, mono: Boolean)
}

internal class PodcastProcessor : BaseAudioProcessor() {
    @Volatile var options = AudioSettings.Empty.resolve("", false)
    private var handle = 0L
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
        trimmer = PauseTrimmer(format.sampleRate, format.channelCount, metadata.positionOffsetUs / 1e6)
        if (PcmEffects.available) handle = PcmEffects.create(format.sampleRate, format.channelCount)
    }

    private fun release() {
        if (handle != 0L) PcmEffects.destroy(handle)
        handle = 0
        trimmer = null
    }

    override fun onReset() = release()

    override fun queueInput(input: ByteBuffer) {
        val trim = checkNotNull(trimmer)
        val settings = options
        val output = replaceOutputBuffer(input.remaining() + trim.capacity)
        val before = trim.skipped
        trim.process(input, output, settings.trimSilence, detectBoundaries)
        if (trim.skipped != before) trimmedSeconds += (trim.skipped - before).toDouble() / trim.rate
        finish(output, settings)
    }

    override fun onQueueEndOfStream() {
        val trim = trimmer ?: return
        val output = replaceOutputBuffer(trim.capacity)
        trim.drain(output)
        finish(output, options)
    }

    private fun finish(output: ByteBuffer, settings: ResolvedAudio) {
        output.flip()
        if (handle != 0L && output.hasRemaining() &&
            (settings.normalizeVolume || settings.monoAudio || settings.enhanceSpeech != EnhanceSpeech.Off)) {
            PcmEffects.render(handle, output, output.remaining() / inputAudioFormat.bytesPerFrame,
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
