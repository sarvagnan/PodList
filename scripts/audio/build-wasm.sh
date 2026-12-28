#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
rustc +stable --edition=2021 --target wasm32-unknown-unknown --crate-type cdylib \
    -C panic=abort -C opt-level=3 -C strip=symbols packages/audio/src/lib.rs \
    -o "${1:-packages/web/src/platform/effects.wasm}"
