#!/bin/sh
# Same build matrix as the Android bridge plus the WebAssembly worklet.
# Install the target libraries with rustup first (see playback-effects.md).
set -eu
cd "$(dirname "$0")/../../packages/audio"
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --workspace --all-targets -- -D warnings
for target in wasm32-unknown-unknown aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android; do
    cargo +stable clippy --locked --target "$target" --lib -- -D warnings
done
cargo +stable test --workspace --locked
cargo +stable test --workspace --locked --release
