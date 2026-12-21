#!/bin/sh
# Build both Mac benchmark clients from one frozen copy of the working tree.
# Usage: sh bench/build.sh [snapshot-directory]
# With no argument, builds in place. bench/snapshot.sh makes the copy and
# records provenance. Electron runs from the repository's own build.
set -eu
cd "$(dirname "$0")/../../.."
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-26.0}"
sh scripts/audio/build-apple.sh
sh scripts/core/build-apple.sh
cd apps/gpui
python3 bench/stage.py
root="$PWD/target/full"
swift build --package-path "$root/apple" -j "${CARGO_BUILD_JOBS:-3}" -c release -Xswiftc -DPODLIST_UI_TOUR --product PodListMac
sh bench/package.sh
