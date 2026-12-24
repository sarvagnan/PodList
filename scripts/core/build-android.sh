#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."

cargo +stable build --release --manifest-path packages/core-ffi/Cargo.toml

lib_dir="packages/core-ffi/target/release"
host_out="apps/android/build/core-host"
kotlin_out="apps/android/domain/src/main/kotlin"

case "$(uname -s)" in
    Darwin) ext=dylib ;;
    Linux) ext=so ;;
    *) echo "Unsupported host OS $(uname -s)" >&2; exit 1 ;;
esac

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT
binding="uniffi/podlist_core_ffi/podlist_core_ffi.kt"
mkdir -p "$host_out" "$kotlin_out/$(dirname "$binding")"
cp -f "$lib_dir/libpodlist_core_ffi.$ext" "$host_out/libpodlist_core_ffi.$ext"

root="$PWD"
# Keep the generated source identical whether or not ktlint is on PATH.
(cd packages/core-ffi && cargo +stable run --release --features bindgen-cli --bin uniffi-bindgen -- \
    generate --library "$root/$lib_dir/libpodlist_core_ffi.$ext" \
    --language kotlin --no-format --out-dir "$tmp_dir")
sh scripts/core/copy-binding.sh "$tmp_dir/$binding" "$kotlin_out/$binding"

if [ "${1:-}" = "--android-abis" ]; then
    ndk="${ANDROID_NDK_HOME:-}"
    if [ -z "$ndk" ] && [ -d "${HOME}/Library/Android/sdk/ndk" ]; then
        ndk="$(ls -d "${HOME}/Library/Android/sdk/ndk/"* | sort | tail -n 1)"
    fi
    if [ -z "$ndk" ] || [ ! -d "$ndk" ]; then
        echo "ANDROID_NDK_HOME not found; skipped Android ABI .so build" >&2
        exit 1
    fi
    host_tag="$(uname -s | tr '[:upper:]' '[:lower:]')-x86_64"
    [ -d "$ndk/toolchains/llvm/prebuilt/darwin-arm64" ] && host_tag="darwin-arm64"
    [ -d "$ndk/toolchains/llvm/prebuilt/darwin-x86_64" ] && host_tag="darwin-x86_64"
    tc="$ndk/toolchains/llvm/prebuilt/$host_tag/bin"
    jni_out="apps/android/app/src/main/jniLibs"

    build_abi() {
        target="$1" abi="$2" clang_prefix="$3"
        upper_key="$(echo "$target" | tr 'a-z-' 'A-Z_')"
        lower_key="$(echo "$target" | tr '-' '_')"
        cc="$tc/${clang_prefix}34-clang"
        [ -x "$cc" ] || cc="$tc/${clang_prefix}26-clang"
        ar="$tc/llvm-ar"
        ranlib="$tc/llvm-ranlib"
        mkdir -p "$jni_out/$abi"
        # libsqlite3-sys keeps temporary data in memory on Android, where SQLite once had no folder for
        # it. Now TMPDIR is the app's cache folder, and at a million Episodes an index takes 300 MB to sort.
        eval "LIBSQLITE3_FLAGS=\"-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=1\" \
            CC_${lower_key}=\"$cc\" AR_${lower_key}=\"$ar\" RANLIB_${lower_key}=\"$ranlib\" \
            CARGO_TARGET_${upper_key}_LINKER=\"$cc\" \
            CARGO_TARGET_${upper_key}_RUSTFLAGS=\"-C link-arg=-Wl,-z,max-page-size=16384\" \
            cargo +stable build --release --target \"$target\" --manifest-path packages/core-ffi/Cargo.toml"
        cp -f "packages/core-ffi/target/$target/release/libpodlist_core_ffi.so" \
            "$jni_out/$abi/libpodlist_core_ffi.so"
    }

    if [ -n "${PODLIST_ANDROID_ABIS:-}" ]; then
        for abi in $PODLIST_ANDROID_ABIS; do
            case "$abi" in
                arm64-v8a) build_abi aarch64-linux-android arm64-v8a aarch64-linux-android ;;
                armeabi-v7a) build_abi armv7-linux-androideabi armeabi-v7a armv7a-linux-androideabi ;;
                x86_64) build_abi x86_64-linux-android x86_64 x86_64-linux-android ;;
                x86) build_abi i686-linux-android x86 i686-linux-android ;;
                *) echo "Unknown Android ABI: $abi" >&2; exit 1 ;;
            esac
        done
    else
        build_abi aarch64-linux-android arm64-v8a aarch64-linux-android
        build_abi armv7-linux-androideabi armeabi-v7a armv7a-linux-androideabi
        build_abi x86_64-linux-android x86_64 x86_64-linux-android
        build_abi i686-linux-android x86 i686-linux-android
    fi
    echo "Built Android ABI libraries in $jni_out"
fi

echo "Generated Android UniFFI Kotlin bindings and host JVM library in $host_out"
