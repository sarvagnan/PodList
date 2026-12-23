@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import android.content.Context
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.Util
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.audio.ForwardingAudioSink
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

internal fun podcastSupports(format: AudioProcessor.AudioFormat) =
    format.encoding == C.ENCODING_PCM_16BIT && format.channelCount in 1..2 && format.sampleRate in 8000..192000

/** The volume and speech effects of one stream. */
internal class PcmEffectsStage(private val format: AudioProcessor.AudioFormat) {
    private var handle = if (PcmEffects.available) PcmEffects.create(format.sampleRate, format.channelCount) else 0L

    fun release() {
        if (handle != 0L) PcmEffects.destroy(handle)
        handle = 0
    }

    /** Changes [output] in place. It plays the source from [start] to [end] seconds. */
    fun render(output: ByteBuffer, frames: Int, start: Double, end: Double, settings: ResolvedAudio, gain: DownloadGain?) {
        if (handle == 0L || !output.hasRemaining() ||
            !(settings.normalizeVolume || settings.monoAudio || settings.enhanceSpeech != EnhanceSpeech.Off)) return
        if (settings.normalizeVolume) gain?.let { map ->
            val from = map.at(start)
            val to = map.at(end)
            if (from.isFinite()) PcmEffects.gain(handle, from, if (to.isFinite()) to else from, frames)
        }
        PcmEffects.render(handle, output, frames,
            settings.normalizeVolume, settings.enhanceSpeech.ordinal, settings.monoAudio)
    }
}

/** Puts removed pauses back into the sink's time at the point where they are heard.
 * The sink counts only the audio it plays. That is behind what has been processed by its output
 * buffer, which can hold several speeds, and it keeps one correction for all of them. Its time
 * never repeats though: each stretch between flushes starts at its source time, so the time a
 * pause was removed from stays before the next stretch. Used on the playback thread only. */
internal class HeardPauses {
    /** From [atUs] in the sink's time, [removedUs] of this stretch has been removed. */
    private class Step(val atUs: Long, var removedUs: Long, val first: Boolean)

    private val steps = ArrayDeque<Step>()
    private var originUs = 0L
    private var earlierUs = 0L

    /** The sink's time for the buffer it is given, which starts the next stretch if it flushes. */
    var bufferUs = 0L

    /** All the pauses heard since [clear]. */
    val heardUs get() = earlierUs + (steps.firstOrNull()?.removedUs ?: 0L)

    fun start() {
        originUs = bufferUs
        steps.addLast(Step(originUs, 0, first = true))
    }

    /** Both count from the start of this stretch. */
    fun remove(keptUs: Long, removedUs: Long) {
        val last = steps.lastOrNull()
        if (last != null && last.atUs == originUs + keptUs) last.removedUs = removedUs
        else steps.addLast(Step(originUs + keptUs, removedUs, first = false))
    }

    /** The source time heard at [sinkUs]. Playout only moves forward, so earlier steps are dropped. */
    fun sourceUs(sinkUs: Long): Long {
        while (steps.size > 1 && sinkUs >= steps[1].atUs) {
            val done = steps.removeFirst()
            if (steps.first().first) earlierUs += done.removedUs
        }
        return sinkUs + (steps.firstOrNull()?.removedUs ?: 0L)
    }

    fun clear() {
        steps.clear()
        earlierUs = 0
    }
}

internal class PodcastProcessor : BaseAudioProcessor() {
    @Volatile var options = AudioSettings.Empty.resolve("", false)
    private var effects: PcmEffectsStage? = null
    @Volatile var gain: DownloadGain? = null
    private var sourceSeconds = 0.0
    @Volatile var detectBoundaries = false
    @Volatile var trimmedSeconds = 0.0
        private set
    @Volatile private var trimmer: PauseTrimmer? = null
    /** The input has ended and the trimmer still holds audio. */
    private var draining = false
    /** Set while the shared renderer does this processor's work, which then stays inactive. */
    @Volatile var renderer: SharedRenderer? = null
    val boundaries get() = renderer?.boundaries ?: trimmer?.boundaries.orEmpty()
    fun beginEntry() { trimmedSeconds = 0.0 }
    fun trimmed(seconds: Double) { trimmedSeconds += seconds }
    val skipped get() = renderer?.skipped ?: trimmer?.skipped ?: 0L
    val pauses = HeardPauses()

    override fun onConfigure(format: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat =
        if (podcastSupports(format)) format else AudioProcessor.AudioFormat.NOT_SET

    override fun isActive() = renderer == null && super.isActive()

    override fun onFlush(metadata: AudioProcessor.StreamMetadata) {
        release()
        // Also without this processor, or the last count would go on.
        pauses.start()
        if (!isActive) return
        val format = inputAudioFormat
        sourceSeconds = metadata.positionOffsetUs / 1e6
        val rate = format.sampleRate
        trimmer = PauseTrimmer(rate, format.channelCount, sourceSeconds) { kept, skipped ->
            pauses.remove(Util.sampleCountToDurationUs(kept, rate), Util.sampleCountToDurationUs(skipped, rate))
        }
        effects = PcmEffectsStage(format)
    }

    private fun release() {
        effects?.release()
        effects = null
        trimmer = null
        draining = false
    }

    override fun onReset() = release()

    override fun queueInput(input: ByteBuffer) {
        // Media3 polls with empty input while changing speed.
        if (!input.hasRemaining()) return
        val trim = checkNotNull(trimmer)
        val settings = options
        val output = replaceOutputBuffer(input.remaining() + trim.capacity)
        val before = trim.skipped
        trim.process(input, output, settings.trimSilence, detectBoundaries)
        if (trim.skipped != before) {
            val removed = (trim.skipped - before).toDouble() / trim.rate
            trimmed(removed)
            sourceSeconds += removed
        }
        finish(output, settings)
    }

    // The sink can still be reading the last output, which shares its buffer with
    // the next one. Media3 asks for more only when that has been read.
    override fun onQueueEndOfStream() {
        draining = trimmer?.hasPendingAudio == true
    }

    override fun getOutput(): ByteBuffer {
        if (draining && !hasPendingOutput()) {
            draining = false
            val trim = checkNotNull(trimmer)
            val output = replaceOutputBuffer(trim.capacity)
            trim.drain(output)
            finish(output, options)
        }
        return super.getOutput()
    }

    override fun isEnded() = super.isEnded() && !draining

    private fun finish(output: ByteBuffer, settings: ResolvedAudio) {
        output.flip()
        val frames = output.remaining() / inputAudioFormat.bytesPerFrame
        val start = sourceSeconds
        sourceSeconds += frames.toDouble() / inputAudioFormat.sampleRate
        effects?.render(output, frames, start, sourceSeconds, settings, gain)
    }
}

/** Leaves removed pauses out of the media duration and of Media3's skipped frames, for
 * [PodcastSink] to add from [pauses]. The sink adds one skipped-frame count to whichever speed is
 * being heard, and stops asking for the media duration once another speed is queued. */
internal abstract class PodcastChain(val pauses: HeardPauses, vararg processors: AudioProcessor) :
    DefaultAudioSink.DefaultAudioProcessorChain(*processors) {
    final override fun getSkippedOutputFrameCount() = 0L
    // The built-in silence skipper stays off so each removed frame is counted once.
    final override fun applySkipSilenceEnabled(skipSilenceEnabled: Boolean) = false
}

internal class SonicChain(processor: PodcastProcessor) : PodcastChain(processor.pauses, processor)

/** Media3's sink with a [PodcastChain]. It adds removed pauses to the position as they are heard
 * and tells the media session, which the sink itself would only do for its own skipped frames. */
internal class PodcastSink(builder: DefaultAudioSink.Builder, chain: PodcastChain) :
    ForwardingAudioSink(builder.setAudioProcessorChain(chain).build()) {
    private val pauses = chain.pauses
    private var listener: AudioSink.Listener? = null
    private var seenUs = 0L
    private var unreportedUs = 0L
    private var changedAt = 0L

    override fun setListener(listener: AudioSink.Listener) {
        this.listener = listener
        super.setListener(listener)
    }

    override fun handleBuffer(buffer: ByteBuffer, presentationTimeUs: Long, encodedAccessUnitCount: Int): Boolean {
        // The sink's own start for a new stretch. The time it gives processors is in the Episode.
        pauses.bufferUs = maxOf(0, presentationTimeUs)
        return super.handleBuffer(buffer, presentationTimeUs, encodedAccessUnitCount)
    }

    override fun getCurrentPositionUs(sourceEnded: Boolean): Long {
        val position = super.getCurrentPositionUs(sourceEnded)
        if (position == AudioSink.CURRENT_POSITION_NOT_SET) {
            forget()
            return position
        }
        val source = pauses.sourceUs(position)
        val skipped = pauses.heardUs
        val now = SystemClock.elapsedRealtime()
        if (skipped > seenUs) {
            unreportedUs += skipped - seenUs
            seenUs = skipped
            changedAt = now
        } else if (unreportedUs >= 300_000 && now - changedAt >= 100) {
            // DefaultAudioSink's own limits.
            unreportedUs = 0
            listener?.onSilenceSkipped()
        }
        return source
    }

    override fun flush() {
        super.flush()
        forget()
    }

    private fun forget() {
        pauses.clear()
        seenUs = 0
        unreportedUs = 0
    }
}

/** Sonic, unless a build asks for the shared renderer with -PpodlistSharedRenderer=true. */
internal fun audioChain(processor: PodcastProcessor, shared: Boolean = BuildConfig.SHARED_RENDERER) =
    if (shared && RenderStream.available) SharedRendererChain(processor) else SonicChain(processor)

internal class PodcastRenderers(context: Context, private val processor: PodcastProcessor) :
    DefaultRenderersFactory(context) {
    override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioOutputPlaybackParams: Boolean) =
        PodcastSink(DefaultAudioSink.Builder(context), audioChain(processor))
}
