#!/bin/bash
set -euo pipefail

apple="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$#" -eq 2 ] && [ "$1" = fixture ]; then
    exec node "$apple/Benchmarks/sync-fixture.mjs" "$2"
fi
if [ "$#" -ne 3 ] || { [ "$2" != ingest ] && [ "$2" != app-like ]; }; then
    echo "Usage: $0 fixture <episode-count>" >&2
    echo "       $0 <origin|synthetic-100k|synthetic-1m> <ingest|app-like> <output.json>" >&2
    exit 2
fi

export PODLIST_SYNC_BENCH_MODE="$2"
case "$1" in
    synthetic-100k)
        unset PODLIST_SYNC_BENCH_ORIGIN
        export PODLIST_SYNC_BENCH_SYNTHETIC_COUNT=100000
        ;;
    synthetic-1m)
        unset PODLIST_SYNC_BENCH_ORIGIN
        export PODLIST_SYNC_BENCH_SYNTHETIC_COUNT=1000000
        ;;
    *) export PODLIST_SYNC_BENCH_ORIGIN="$1" ;;
esac
case "$3" in
    /*) export PODLIST_SYNC_BENCH_OUTPUT="$3" ;;
    *) export PODLIST_SYNC_BENCH_OUTPUT="$PWD/$3" ;;
esac
cd "$apple"
export CLANG_MODULE_CACHE_PATH="$PWD/.build/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$PWD/.build/module-cache"
exec swift test --scratch-path .build --configuration release --filter headlessSyncBenchmark
