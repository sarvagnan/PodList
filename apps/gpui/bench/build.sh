#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
sh ../../scripts/audio/build-apple.sh
python3 bench/stage.py
export PODLIST_BUILD_GPUI=1
root="$PWD/target/full"
for product in PodListGPUI PodListMac; do
    swift build --package-path "$root/apple" -j 3 -c release -Xswiftc -DPODLIST_UI_TOUR --product "$product"
done
sh bench/package.sh
