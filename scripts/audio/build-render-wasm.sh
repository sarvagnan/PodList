#!/bin/sh
# The streaming renderer for the experimental web player. Apart from effects.wasm, so that
# rebuilding it cannot change what every listener gets.
set -eu
cd "$(dirname "$0")/../.."
rustc +stable --edition=2021 --target wasm32-unknown-unknown --crate-type cdylib \
    -C panic=abort -C opt-level=3 -C strip=symbols packages/audio/src/lib.rs \
    -o "${1:-packages/web/src/platform/render.wasm}"
