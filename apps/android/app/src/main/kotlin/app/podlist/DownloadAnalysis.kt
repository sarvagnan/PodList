package app.podlist

import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.os.SystemClock
import android.system.Os
import java.io.File
import java.nio.ByteBuffer
import java.security.MessageDigest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

internal class DownloadGain(private val values: FloatArray) {
    fun at(seconds: Double): Float {
        val index = seconds * 10
        if (!(index >= 0 && index < values.size)) return Float.NaN
        val i = index.toInt()
        val next = values[minOf(i + 1, values.lastIndex)]
        return values[i] + (next - values[i]) * (index - i).toFloat()
    }
}

// IO only. One decoder across sessions. A cache hit never queues behind a decode.
internal object DownloadAnalysis {
    private val decoder = Mutex()
    private fun stamp(file: File): ByteArray {
        val info = Os.stat(file.path)
        return ByteBuffer.allocate(36).putInt(2).putLong(info.st_ino).putLong(info.st_size)
            .putLong(info.st_mtim.tv_sec).putLong(info.st_mtim.tv_nsec).array()
    }

    private fun load(cache: File, stamp: ByteArray): DownloadGain? {
        val size = cache.length() - stamp.size - 32
        if (size !in 4L..3_456_000L || size % 4 != 0L) return null
        val bytes = cache.readBytes()
        val data = ByteBuffer.wrap(bytes)
        if (!ByteArray(stamp.size).also { data.get(it) }.contentEquals(stamp)) return null
        val hash = MessageDigest.getInstance("SHA-256").apply { update(bytes, 0, bytes.size - 32) }
        if (!hash.digest().contentEquals(bytes.copyOfRange(bytes.size - 32, bytes.size))) return null
        val gains = FloatArray(size.toInt() / 4)
        data.asFloatBuffer().get(gains)
        return if (gains.all { it in 0f..4f }) DownloadGain(gains) else null
    }

    suspend fun prepare(file: File): DownloadGain? {
        if (!PcmEffects.available) return null
        return try {
            val id = stamp(file)
            val cache = File(file.path + ".gain")
            load(cache, id)?.let { return it.takeIf { stamp(file).contentEquals(id) } }
            decoder.withLock {
                if (!stamp(file).contentEquals(id)) return null
                load(cache, id)?.let { return it }
                val values = decode(file) ?: return null
                val data = ByteBuffer.allocate(id.size + values.size * 4 + 32).put(id)
                data.asFloatBuffer().put(values)
                val hash = MessageDigest.getInstance("SHA-256")
                hash.update(data.array(), 0, data.capacity() - 32)
                data.position(data.capacity() - 32)
                data.put(hash.digest())
                val temp = File.createTempFile("gain-", ".tmp", file.parentFile)
                try {
                    temp.writeBytes(data.array())
                    currentCoroutineContext().ensureActive()
                    if (!stamp(file).contentEquals(id)) return null
                    temp.renameTo(cache)
                    DownloadGain(values)
                } finally { temp.delete() }
            }
        } catch (cancel: CancellationException) { throw cancel }
        catch (_: Exception) { null } // Optional optimization. Never fail playback or the download.
    }

    private suspend fun decode(file: File): FloatArray? {
        val source = MediaExtractor()
        var scan = 0L
        var codec: MediaCodec? = null
        try {
            file.inputStream().use { source.setDataSource(it.fd) }
            val track = (0 until source.trackCount).firstOrNull {
                source.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true
            } ?: return null
            source.selectTrack(track)
            val format = source.getTrackFormat(track)
            val mime = format.getString(MediaFormat.KEY_MIME) ?: return null
            codec = MediaCodec.createDecoderByType(mime)
            codec.configure(format, null, null, 0)
            codec.start()
            val info = MediaCodec.BufferInfo()
            var ended = false
            var lastOutput = SystemClock.elapsedRealtime()
            while (SystemClock.elapsedRealtime() - lastOutput < 15000) {
                currentCoroutineContext().ensureActive()
                if (!file.exists()) return null
                if (!ended) {
                    val index = codec.dequeueInputBuffer(5000)
                    if (index >= 0) {
                        val size = source.readSampleData(codec.getInputBuffer(index) ?: return null, 0)
                        ended = size < 0
                        if (ended) codec.queueInputBuffer(index, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                        else {
                            codec.queueInputBuffer(index, 0, size, source.sampleTime, 0)
                            source.advance()
                        }
                    }
                }
                val index = codec.dequeueOutputBuffer(info, if (ended) 5000 else 0)
                if (index == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED && scan != 0L) return null
                if (index < 0) continue
                lastOutput = SystemClock.elapsedRealtime()
                if (info.size > 0 && info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG == 0) {
                    if (scan == 0L) {
                        val out = codec.outputFormat
                        if (out.getInteger(MediaFormat.KEY_PCM_ENCODING, AudioFormat.ENCODING_PCM_16BIT) != AudioFormat.ENCODING_PCM_16BIT) return null
                        scan = PcmEffects.scanCreate(out.getInteger(MediaFormat.KEY_SAMPLE_RATE), out.getInteger(MediaFormat.KEY_CHANNEL_COUNT))
                        if (scan == 0L) return null
                    }
                    if (!PcmEffects.scanPush(scan, codec.getOutputBuffer(index) ?: return null, info.offset, info.size)) return null
                }
                codec.releaseOutputBuffer(index, false)
                if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) return PcmEffects.scanFinish(scan)
            }
            return null
        } finally {
            PcmEffects.scanDestroy(scan)
            codec?.release()
            source.release()
        }
    }
}
