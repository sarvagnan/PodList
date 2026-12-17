#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
dest=apps/apple/.build/audio
mkdir -p "$dest"
rustc +stable --edition=2021 --crate-type staticlib -C panic=abort -C opt-level=3 \
    --crate-name podlist_audio packages/audio/src/lib.rs -o "$dest/libpodlist_audio.a"
