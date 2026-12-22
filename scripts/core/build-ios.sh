#!/bin/sh
# Builds the Rust core's static library for the iPhone and iPad app. Each SDK gets its own folder
# (apps/apple/.build/core/<PLATFORM_NAME>), which Package.swift adds to the iOS linker search path.
# The Swift bindings are platform independent; run scripts/core/build-apple.sh to regenerate them.
#
# Usage: scripts/core/build-ios.sh [iphonesimulator|iphoneos]...   (default: both)
set -eu
cd "$(dirname "$0")/../.."

export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-26.0}"
# Two jobs by default so a phone build doesn't swamp a shared Mac.
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
# A target folder of its own keeps iOS builds from holding the lock on the Mac and Android one.
export CARGO_TARGET_DIR="${PODLIST_IOS_CARGO_TARGET_DIR:-$PWD/apps/apple/.build/core-target}"

platforms="${*:-iphonesimulator iphoneos}"
for platform in $platforms; do
    case "$platform" in
        iphonesimulator) triple=aarch64-apple-ios-sim ;;
        iphoneos) triple=aarch64-apple-ios ;;
        *) echo "Unknown platform $platform (use iphonesimulator or iphoneos)" >&2; exit 1 ;;
    esac
    rustup +stable target list --installed | grep -qx "$triple" || rustup +stable target add "$triple"
    cargo +stable build --release --lib --target "$triple" --manifest-path packages/core-ffi/Cargo.toml
    out="apps/apple/.build/core/$platform"
    mkdir -p "$out"
    cp -f "$CARGO_TARGET_DIR/$triple/release/libpodlist_core_ffi.a" "$out/libpodlist_core_ffi.a"
    echo "Built $triple into $out"
done
