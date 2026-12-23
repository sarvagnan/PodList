#!/bin/sh
# Compare output instead of compiler metadata. Keep the shipped module untouched.
set -eu
cd "$(dirname "$0")/../.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
sh scripts/audio/build-render-wasm.sh "$tmp/fresh.wasm"
ffmpeg -nostdin -v error -f lavfi -i 'anoisesrc=sample_rate=48000:seed=13:duration=2' \
    -ac 2 -f f32le "$tmp/input.f32"
for speed in 1 1.5 2 2.5; do
    node scripts/audio/engines/render-direct.mjs packages/web/src/platform/render.wasm \
        "$speed" "$tmp/input.f32" "$tmp/shipped.f32"
    node scripts/audio/engines/render-direct.mjs "$tmp/fresh.wasm" \
        "$speed" "$tmp/input.f32" "$tmp/fresh.f32"
    if ! test -s "$tmp/fresh.f32" || ! cmp -s "$tmp/shipped.f32" "$tmp/fresh.f32"; then
        echo "Audio differs at ${speed}x. Run sh scripts/audio/build-render-wasm.sh and check the output." >&2
        exit 1
    fi
done
