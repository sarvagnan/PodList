// JNI for podlist_render.h. The Kotlin side, in the app's own library loader:
//
//   package app.podlist
//   internal object RenderStream {
//       external fun create(rate: Int, channels: Int): Long          // 0 if unsupported
//       external fun destroy(handle: Long)
//       external fun reset(handle: Long, position: Double)
//       external fun speed(handle: Long, speed: Double)
//       external fun trim(handle: Long, strength: Int)
//       external fun effects(handle: Long, normalize: Boolean, speech: Int, mono: Boolean, boost: Boolean)
//       external fun write(handle: Long, buffer: ByteBuffer, offset: Int, frames: Int): Int
//       external fun finish(handle: Long)
//       external fun read(handle: Long, buffer: ByteBuffer, offset: Int, frames: Int, source: DoubleArray): Int
//       external fun waiting(handle: Long): Int
//       external fun position(handle: Long): Double
//       external fun ended(handle: Long): Boolean
//   }
//
// Buffers are direct and hold native-order PCM16. Offsets are in bytes from the
// start of the buffer. Neither call moves the buffer's position. -1 means the
// buffer, range or source array was refused.
#include <jni.h>
#include <stdint.h>
#include "podlist_render.h"

#define STREAM ((PLStream *)(intptr_t)handle)
#define RENDER(type, name) JNIEXPORT type JNICALL Java_app_podlist_RenderStream_##name

RENDER(jlong, create)(JNIEnv *env, jobject self, jint rate, jint channels) {
    return (jlong)(intptr_t)pl_stream_create(rate, channels);
}

RENDER(void, destroy)(JNIEnv *env, jobject self, jlong handle) {
    pl_stream_destroy(STREAM);
}

RENDER(void, reset)(JNIEnv *env, jobject self, jlong handle, jdouble position) {
    pl_stream_reset(STREAM, position);
}

RENDER(void, speed)(JNIEnv *env, jobject self, jlong handle, jdouble speed) {
    pl_stream_speed(STREAM, speed);
}

RENDER(void, trim)(JNIEnv *env, jobject self, jlong handle, jint strength) {
    pl_stream_trim(STREAM, strength);
}

RENDER(void, effects)(JNIEnv *env, jobject self, jlong handle, jboolean normalize,
        jint speech, jboolean mono, jboolean boost) {
    pl_stream_effects(STREAM, normalize, speech, mono, boost);
}

// The frames' address, or null if they are not all inside a direct, aligned buffer.
static int16_t *pcm(JNIEnv *env, jlong handle, jobject buffer, jint offset, jint frames) {
    if (!handle || !buffer || offset < 0 || frames < 0) return NULL;
    jlong size = (jlong)frames * pl_stream_channels(STREAM) * (jlong)sizeof(int16_t);
    if (offset + size > (*env)->GetDirectBufferCapacity(env, buffer)) return NULL;
    uint8_t *base = (*env)->GetDirectBufferAddress(env, buffer);
    if (!base || (uintptr_t)(base + offset) % _Alignof(int16_t)) return NULL;
    return (int16_t *)(base + offset);
}

RENDER(jint, write)(JNIEnv *env, jobject self, jlong handle, jobject buffer,
        jint offset, jint frames) {
    int16_t *samples = pcm(env, handle, buffer, offset, frames);
    return samples ? pl_stream_write_i16(STREAM, samples, frames) : -1;
}

RENDER(void, finish)(JNIEnv *env, jobject self, jlong handle) {
    pl_stream_finish(STREAM);
}

RENDER(jint, read)(JNIEnv *env, jobject self, jlong handle, jobject buffer,
        jint offset, jint frames, jdoubleArray source) {
    int16_t *samples = pcm(env, handle, buffer, offset, frames);
    if (!samples || !source || (*env)->GetArrayLength(env, source) < 2) return -1;
    double times[2];
    jint made = pl_stream_read_i16(STREAM, samples, frames, times);
    if (made > 0) (*env)->SetDoubleArrayRegion(env, source, 0, 2, times);
    return made;
}

RENDER(jint, waiting)(JNIEnv *env, jobject self, jlong handle) {
    return pl_stream_waiting(STREAM);
}

RENDER(jdouble, position)(JNIEnv *env, jobject self, jlong handle) {
    return pl_stream_position(STREAM);
}

RENDER(jboolean, ended)(JNIEnv *env, jobject self, jlong handle) {
    return pl_stream_ended(STREAM) != 0;
}
