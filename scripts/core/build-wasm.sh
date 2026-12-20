#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
cargo +stable build --release --target wasm32-unknown-unknown \
    --manifest-path packages/core-wasm/Cargo.toml
cp -f packages/core-wasm/target/wasm32-unknown-unknown/release/podlist_core_wasm.wasm \
    packages/web/src/platform/core.wasm
ls -lh packages/web/src/platform/core.wasm
