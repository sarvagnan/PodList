#!/bin/sh
# Host JNI for the Android unit tests, using the exact production bridge.
set -eu
cd "$(dirname "$0")/../.."
dest="$1"
mkdir -p "$dest"
case "$(uname -s)" in
    Darwin) platform=darwin; ext=dylib ;;
    Linux) platform=linux; ext=so ;;
    *) exit 1 ;;
esac
rustc +stable --edition=2021 --crate-type staticlib -C panic=abort -C opt-level=3 \
    --crate-name podlist_audio packages/audio/src/lib.rs -o "$dest/libpodlist_dsp.a"
if [ ! -f "$JAVA_HOME/include/jni.h" ] && [ -f /opt/homebrew/opt/openjdk/include/jni.h ]; then
    JAVA_HOME=/opt/homebrew/opt/openjdk
fi
cc -shared -fPIC -I"$JAVA_HOME/include" -I"$JAVA_HOME/include/$platform" \
   -Iapps/apple/Sources/PodListAudio/include -Ipackages/audio/include \
   apps/android/app/src/main/cpp/AudioBridge.c packages/audio/jni/render_jni.c \
   "$dest/libpodlist_dsp.a" -lm -o "$dest/libpodlist_audio.$ext"
