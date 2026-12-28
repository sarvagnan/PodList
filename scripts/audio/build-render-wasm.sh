#!/bin/sh
# The streaming renderer for the experimental web player. Apart from effects.wasm, so that
# rebuilding it cannot change what every listener gets.
set -eu
exec sh "$(dirname "$0")/build-wasm.sh" "${1:-packages/web/src/platform/render.wasm}"
