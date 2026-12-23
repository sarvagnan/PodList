#!/bin/bash
# Measures lending a synthetic Apple Library to Rust and taking it back. Each stage is a process of its own,
# so filling the Library doesn't count towards the memory of converting it. No real Library is read.
set -euo pipefail

usage() {
    echo "Usage: $0 <episode-count> <output.jsonl> [seed-directory]" >&2
    echo "Reuses the Library in seed-directory, or fills it there first. Without one, the Library is temporary." >&2
    echo "Set PODLIST_RUST_UPGRADE_BENCH_SKIP_BUILD=1 to use the last build, for example to repeat a run." >&2
    echo "Set PODLIST_RUST_UPGRADE_BENCH_QUICK=1 to leave out Rust's search index and the checks of whole files." >&2
    echo "Set PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB (default 25) for the free space to leave." >&2
    exit 2
}
[ "$#" -ge 2 ] && [ "$#" -le 3 ] || usage
case "$1" in ''|*[!0-9]*|0*) usage ;; esac
count="$1"
output="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"
cd "$(dirname "$0")/.."

work="$(mktemp -d "${TMPDIR:-/tmp}/podlist-rust-upgrade.XXXXXX")"
trap 'rm -rf "$work"' EXIT
seed="${3:-$work/seed}"
mkdir -p "$seed" "$work/run"
seed="$(cd "$seed" && pwd)"

# About 6.3 KB an Episode in Swift's file and 5.7 KB in Rust's, and the logs and sorting on top.
export PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB="${PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB:-25}"
free_kb="$(df -k "$work" | awk 'END { print $4 }')"
if [ "$free_kb" -lt $((count * 15 + PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB * 1048576)) ]; then
    echo "Not enough free space for $count Episodes with $PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB GB to spare" >&2
    exit 1
fi

export CLANG_MODULE_CACHE_PATH="$PWD/.build/module-cache"
export SWIFTPM_MODULECACHE_OVERRIDE="$PWD/.build/module-cache"
flags=(-c release -Xswiftc -enable-testing --scratch-path .build)
[ -z "${PODLIST_AGENT_SANDBOX:-}" ] || flags+=(--disable-sandbox)
if [ -z "${PODLIST_RUST_UPGRADE_BENCH_SKIP_BUILD:-}" ]; then
    swift build --build-tests -j "${PODLIST_BUILD_JOBS:-2}" "${flags[@]}"
fi

stage() {
    local log="$work/$1.log"
    if ! PODLIST_RUST_UPGRADE_BENCH="$count" PODLIST_RUST_UPGRADE_BENCH_STAGE="$1" PODLIST_RUST_UPGRADE_BENCH_DIR="$2" \
        swift test --skip-build "${flags[@]}" --filter RustUpgradeBenchmark > "$log" 2>&1; then
        cat "$log" >&2
        exit 1
    fi
    sed -n 's/^RUST-UPGRADE-BENCH //p' "$log" | tee -a "$output"
}

if [ -e "$seed/seeded-$count" ]; then
    echo "Using the Library in $seed" >&2
else
    [ ! -e "$seed/podlist.sqlite" ] || { echo "$seed has another Library, or an unfinished one" >&2; exit 1; }
    stage seed "$seed"
    touch "$seed/seeded-$count"
fi
# A clone shares its blocks with the seed until they change.
for file in "$seed"/podlist.sqlite*; do cp -c "$file" "$work/run/"; done
stage lend "$work/run"
stage return "$work/run"
