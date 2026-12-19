#include <jni.h>
#include "PodListAudio.h"

JNIEXPORT jlong JNICALL Java_app_podlist_PcmEffects_create(JNIEnv *env, jobject self, jint rate, jint channels) {
    return (jlong)(intptr_t)pl_create(rate, channels);
}

JNIEXPORT void JNICALL Java_app_podlist_PcmEffects_destroy(JNIEnv *env, jobject self, jlong handle) {
    pl_destroy((PLAudio *)(intptr_t)handle);
}

JNIEXPORT void JNICALL Java_app_podlist_PcmEffects_render(JNIEnv *env, jobject self, jlong handle,
        jobject buffer, jint frames, jboolean normalize, jint speech, jboolean mono) {
    PLAudio *audio = (PLAudio *)(intptr_t)handle;
    if (!audio || !buffer || frames <= 0) return;
    // The Kotlin adapter passes a ByteBuffer. Its capacity is in bytes,
    // independent of its current position. Widen before multiplying.
    jlong capacity = (*env)->GetDirectBufferCapacity(env, buffer);
    jlong required = (jlong)frames * pl_channels(audio) * (jlong)sizeof(int16_t);
    if (required <= 0 || capacity < required) return;
    void *samples = (*env)->GetDirectBufferAddress(env, buffer);
    if (!samples || (uintptr_t)samples % _Alignof(int16_t) != 0) return;
    pl_render_i16(audio, samples, frames, normalize, speech, mono);
}

JNIEXPORT jint JNICALL Java_app_podlist_PcmEffects_window(JNIEnv *env, jobject self,
        jdoubleArray values, jdouble rms, jdouble peak, jint strength) {
    if ((*env)->GetArrayLength(env, values) != 2) return 0;
    jdouble state[2];
    (*env)->GetDoubleArrayRegion(env, values, 0, 2, state);
    PLDetector detector = {state[0], state[1]};
    jint flags = pl_window(&detector, rms, peak, strength);
    state[0] = detector.floor;
    state[1] = detector.quiet;
    (*env)->SetDoubleArrayRegion(env, values, 0, 2, state);
    return flags;
}

JNIEXPORT jdouble JNICALL Java_app_podlist_PcmEffects_resume(JNIEnv *env, jobject self,
        jdouble elapsed, jdouble paused, jdouble position, jdouble floor, jdoubleArray boundaries) {
    jsize count = (*env)->GetArrayLength(env, boundaries);
    if (count > 64) return -1;
    jdouble values[64];
    (*env)->GetDoubleArrayRegion(env, boundaries, 0, count, values);
    return pl_resume(elapsed, paused, position, floor, values, count);
}

JNIEXPORT void JNICALL Java_app_podlist_PcmEffects_gain(JNIEnv *env, jobject self, jlong handle,
        jfloat from, jfloat to, jint frames) {
    pl_gain((PLAudio *)(intptr_t)handle, from, to, frames);
}

JNIEXPORT jlong JNICALL Java_app_podlist_PcmEffects_scanCreate(JNIEnv *env, jobject self, jint rate, jint channels) {
    return (jlong)(intptr_t)pl_scan_create(rate, channels);
}

JNIEXPORT void JNICALL Java_app_podlist_PcmEffects_scanDestroy(JNIEnv *env, jobject self, jlong handle) {
    pl_scan_destroy((PLScan *)(intptr_t)handle);
}

JNIEXPORT jboolean JNICALL Java_app_podlist_PcmEffects_scanPush(JNIEnv *env, jobject self, jlong handle,
        jobject buffer, jint offset, jint length) {
    PLScan *scan = (PLScan *)(intptr_t)handle;
    if (!scan || !buffer || offset < 0 || length <= 0 || length % 2 ||
            (jlong)offset + length > (*env)->GetDirectBufferCapacity(env, buffer)) return JNI_FALSE;
    const uint8_t *base = (*env)->GetDirectBufferAddress(env, buffer);
    if (!base || (uintptr_t)(base + offset) % _Alignof(int16_t)) return JNI_FALSE;
    const int16_t *samples = (const int16_t *)(base + offset);
    int remaining = length / 2;
    while (remaining > 0) {
        int n = remaining > 4096 ? 4096 : remaining;
        float *dst = pl_scan_input(scan);
        for (int i = 0; i < n; ++i) dst[i] = samples[i] / 32768.f;
        if (!pl_scan_push(scan, n)) return JNI_FALSE;
        remaining -= n;
        samples += n;
    }
    return JNI_TRUE;
}

JNIEXPORT jfloatArray JNICALL Java_app_podlist_PcmEffects_scanFinish(JNIEnv *env, jobject self, jlong handle) {
    PLScan *scan = (PLScan *)(intptr_t)handle;
    if (!scan) return NULL;
    uintptr_t n = pl_scan_finish(scan);
    if (!n || n > INT32_MAX) return NULL;
    jfloatArray result = (*env)->NewFloatArray(env, (jsize)n);
    if (result) (*env)->SetFloatArrayRegion(env, result, 0, (jsize)n, pl_scan_gains(scan));
    return result;
}
