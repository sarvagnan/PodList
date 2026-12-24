#include <dlfcn.h>
#include <jni.h>
#include <stdint.h>

// android_getnetworkblockedreason came with Android 17, after the NDK that builds this app.
#define BLOCKED_BY_LOCAL_NETWORK_PROTECTION 1

JNIEXPORT jboolean JNICALL Java_app_podlist_LocalNetworkSockets_blocked(JNIEnv *env, jobject self, jint socket) {
    void *android = dlopen("libandroid.so", RTLD_NOW);
    int32_t (*reason)(int) = android ? (int32_t (*)(int))dlsym(android, "android_getnetworkblockedreason") : 0;
    return reason && reason(socket) == BLOCKED_BY_LOCAL_NETWORK_PROTECTION;
}
