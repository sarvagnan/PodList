#!/bin/bash
set -euo pipefail

apple="$(cd "$(dirname "$0")/.." && pwd)"
if [ "$#" -eq 2 ] && [ "$1" = fixture ]; then
    exec node "$apple/Benchmarks/sync-fixture.mjs" "$2"
fi
if [ "$#" -ne 3 ] || { [ "$2" != ingest ] && [ "$2" != app-like ] && [ "$2" != state-heavy-30 ] && [ "$2" != state-heavy-80 ]; }; then
    echo "Usage: $0 fixture <episode-count>" >&2
    echo "       $0 <origin|synthetic-100k|synthetic-1m> <ingest|app-like> <output.json>" >&2
    echo "       $0 <synthetic-100k|synthetic-1m> <state-heavy-30|state-heavy-80> <output.json>" >&2
    echo "Set PODLIST_SYNC_BENCH_NO_PLAYBACK=1 to disable position probes in ingest or app-like mode." >&2
    echo "Set PODLIST_SYNC_BENCH_GENERATED_IDS=1 to use server-style IDs in synthetic ingest or app-like mode." >&2
    echo "Set PODLIST_SYNC_BENCH_VFS_TRACE=<file.tsv> to record slow SQLite file operations; read it with scripts/bench-vfs-trace.py." >&2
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
../../scripts/audio/build-apple.sh
export CLANG_MODULE_CACHE_PATH="$PWD/.build/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$PWD/.build/module-cache"
if [[ "$2" == state-heavy-* ]]; then
    if [ -n "${PODLIST_SYNC_BENCH_ORIGIN:-}" ]; then
        echo "State-heavy mode requires a synthetic catalogue" >&2
        exit 2
    fi
    export PODLIST_STATE_BENCH_PLAYED="${2#state-heavy-}"
    export PODLIST_STATE_BENCH_COUNT="$PODLIST_SYNC_BENCH_SYNTHETIC_COUNT"
    unset PODLIST_SYNC_BENCH_SYNTHETIC_COUNT
    exec swift test --scratch-path .build/state-bench --configuration release \
        -Xswiftc -DPODLIST_STATE_BENCH --filter headlessStateBenchmark
fi
exec swift test --scratch-path .build --configuration release --filter headlessSyncBenchmark
