@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package app.podlist

import androidx.media3.common.PlaybackParameters
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.Util
import java.nio.ByteBuffer
import kotlin.math.roundToInt
import kotlin.math.roundToLong

/** packages/audio/jni/render_jni.c. Direct native-order PCM16, addressed by byte offset. */
internal object RenderStream {
    val available get() = PcmEffects.available
    external fun create(rate: Int, channels: Int): Long
    external fun destroy(handle: Long)
    external fun reset(handle: Long, position: Double)
    external fun speed(handle: Long, speed: Double)
    external fun trim(handle: Long, strength: Int)
    external fun effects(handle: Long, normalize: Boolean, speech: Int, mono: Boolean, boost: Boolean)
    external fun write(handle: Long, buffer: ByteBuffer, offset: Int, frames: Int): Int
    external fun finish(handle: Long)
    external fun read(handle: Long, buffer: ByteBuffer, offset: Int, frames: Int, source: DoubleArray): Int
    external fun waiting(handle: Long): Int
    external fun position(handle: Long): Double
    external fun ended(handle: Long): Boolean
}

/** Follows the frames handed to the sink since a flush back to source time, without the pauses
 * removed from it. Those go to [pauses]. */
internal class PlayedPieces(private val rate: Int, private val origin: Double, private val pauses: HeardPauses? = null) {
    /** [removed] counts the pause frames removed before this piece. */
    private class Piece(val from: Long, val frames: Int, val start: Double, val end: Double, val removed: Long)

    private val window = rate / 100
    private val pieces = ArrayDeque<Piece>()
    private var written = 0L
    private var end = origin
    private var heardUs = 0L
    var removed = 0L
        private set

    /** Returns the pause frames removed just before this piece. */
    fun add(frames: Int, start: Double, end: Double): Int {
        // Pauses go in whole detector windows. Pieces meet on whole output frames, so
        // a gap in source time can be a few frames out at a changed speed.
        val gap = ((start - this.end) * rate / window).roundToInt().coerceAtLeast(0) * window
        removed += gap
        pieces.addLast(Piece(written, frames, start, end, removed))
        if (gap > 0) pauses?.remove(keptUs(start, removed), Util.sampleCountToDurationUs(removed, rate))
        written += frames
        this.end = end
        return gap
    }

    private fun keptUs(seconds: Double, removed: Long) =
        ((seconds - origin) * 1e6).roundToLong() - Util.sampleCountToDurationUs(removed, rate)

    /** Playout only moves forward, so pieces that have been heard are dropped. */
    fun keptUs(frame: Double): Long {
        while (pieces.size > 1 && frame >= pieces[1].from) pieces.removeFirst()
        val piece = pieces.firstOrNull() ?: return heardUs
        val part = ((frame - piece.from) / piece.frames).coerceIn(0.0, 1.0)
        return keptUs(piece.start + (piece.end - piece.start) * part, piece.removed).also { heardUs = it }
    }
}

/** Trim Silence and speed in the shared Rust renderer, in place of [PodcastProcessor] and Sonic.
 * Volume and speech effects follow it, because only [PcmEffects] takes a download's measured gain.
 * See docs/performance/android-shared-renderer.md. */
internal class SharedRenderer(private val podcast: PodcastProcessor) : BaseAudioProcessor() {
    private var configured = AudioProcessor.AudioFormat.NOT_SET
    private var format = AudioProcessor.AudioFormat.NOT_SET
    private var handle = 0L
    private var speed = 1f
    private var chosen = false
    private var pieces = PlayedPieces(8000, 0.0)
    private var origin = 0.0
    private var taken = 0L
    private var effects: PcmEffectsStage? = null
    @Volatile private var observer: PauseTrimmer? = null
    private var unused = AudioProcessor.EMPTY_BUFFER
    private var scratch = AudioProcessor.EMPTY_BUFFER
    private val source = DoubleArray(2)

    /** Pause starts for Resume with Context, as [PodcastProcessor] finds them. */
    val boundaries get() = observer?.boundaries.orEmpty()
    val skipped get() = pieces.removed

    override fun onConfigure(format: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat =
        (if (podcastSupports(format)) format else AudioProcessor.AudioFormat.NOT_SET).also { configured = it }

    override fun isActive() = chosen && super.isActive()

    /** Whether it can play the configured format like this. Takes effect at the next flush. */
    fun choose(parameters: PlaybackParameters): Boolean {
        chosen = RenderStream.available && configured != AudioProcessor.AudioFormat.NOT_SET &&
            parameters.pitch == 1f && parameters.speed in 0.5f..3f && open()
        speed = parameters.speed
        return chosen
    }

    private fun open(): Boolean {
        if (handle != 0L && format == configured) return true
        close()
        format = configured
        handle = RenderStream.create(format.sampleRate, format.channelCount)
        return handle != 0L
    }

    private fun close() {
        if (handle != 0L) RenderStream.destroy(handle)
        handle = 0
        effects?.release()
        effects = null
    }

    override fun onFlush(metadata: AudioProcessor.StreamMetadata) {
        observer = null
        if (!isActive) {
            close()
            return
        }
        check(open())
        origin = metadata.positionOffsetUs / 1e6
        taken = 0
        pieces = PlayedPieces(format.sampleRate, origin, podcast.pauses)
        RenderStream.reset(handle, origin)
        RenderStream.speed(handle, speed.toDouble())
        effects?.release()
        effects = PcmEffectsStage(format)
    }

    override fun onReset() {
        close()
        chosen = false
        configured = AudioProcessor.AudioFormat.NOT_SET
        observer = null
    }

    override fun queueInput(input: ByteBuffer) {
        val settings = podcast.options
        RenderStream.trim(handle, settings.trimSilence.ordinal)
        // The renderer leaves input for the next call while its output waits.
        if (input.hasRemaining()) write(input)
        val waiting = RenderStream.waiting(handle)
        if (waiting == 0) return
        val output = replaceOutputBuffer(waiting * format.bytesPerFrame)
        var frames = 0
        var start = 0.0
        while (frames < waiting) {
            val made = RenderStream.read(handle, output, frames * format.bytesPerFrame, waiting - frames, source)
            check(made > 0)
            if (frames == 0) start = source[0]
            podcast.trimmed(pieces.add(made, source[0], source[1]).toDouble() / format.sampleRate)
            frames += made
        }
        output.limit(frames * format.bytesPerFrame)
        effects?.render(output, frames, start, source[1], settings, podcast.gain)
    }

    private fun write(input: ByteBuffer) {
        val offered = input.remaining() / format.bytesPerFrame
        var frames = RenderStream.write(handle, input, input.position(), offered)
        if (frames < 0) {
            // JNI refuses heap and misaligned buffers.
            val size = offered * format.bytesPerFrame
            if (scratch.capacity() < size) scratch = ByteBuffer.allocateDirect(size)
            scratch.clear()
            scratch.put(input.duplicate().limit(input.position() + size) as ByteBuffer)
            frames = RenderStream.write(handle, scratch, 0, offered)
            check(frames >= 0)
        }
        val end = input.position() + frames * format.bytesPerFrame
        observe(input.duplicate().limit(end) as ByteBuffer)
        input.position(end)
        taken += frames
    }

    /** The renderer does not report pause starts, so the Android detector reads the same input. */
    private fun observe(input: ByteBuffer) {
        if (!podcast.detectBoundaries) {
            observer = null
            return
        }
        val trimmer = observer ?: PauseTrimmer(format.sampleRate, format.channelCount,
            origin + taken.toDouble() / format.sampleRate).also { observer = it }
        val size = input.remaining() + trimmer.capacity
        if (unused.capacity() < size) unused = ByteBuffer.allocate(size)
        unused.clear()
        trimmer.process(input, unused, podcast.options.trimSilence, detect = true)
    }

    override fun onQueueEndOfStream() {
        RenderStream.finish(handle)
    }

    override fun isEnded() = super.isEnded() && RenderStream.ended(handle)

    /** Source time for [playoutUs] since the flush, without the pauses removed from it. */
    fun mediaDuration(playoutUs: Long) = pieces.keptUs(playoutUs * format.sampleRate / 1e6)
}

/** Media3's own chain, with [SharedRenderer] ahead of it for the formats and speeds it supports.
 * [PodcastProcessor] and Sonic are inactive whenever it is active, and take over when it is not. */
internal class SharedRendererChain(private val podcast: PodcastProcessor, private val renderer: SharedRenderer = SharedRenderer(podcast)) :
    PodcastChain(podcast.pauses, renderer, podcast) {
    override fun applyPlaybackParameters(playbackParameters: PlaybackParameters): PlaybackParameters {
        val shared = renderer.choose(playbackParameters)
        podcast.renderer = renderer.takeIf { shared }
        super.applyPlaybackParameters(if (shared) PlaybackParameters.DEFAULT else playbackParameters)
        return playbackParameters
    }

    override fun getMediaDuration(playoutDuration: Long) =
        if (renderer.isActive) renderer.mediaDuration(playoutDuration) else super.getMediaDuration(playoutDuration)
}
