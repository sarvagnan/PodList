#!/bin/bash
# Times the shared Library storage and checks that nothing is lost, on synthetic data only.
#   scripts/core/qualify-library.sh check <new-dir> <episodes>
#   scripts/core/qualify-library.sh measure <new-dir> <episodes> <results.jsonl> [run] [variants]
# See docs/performance/library-qualification.md. `measure` needs about 18 KB of disk an Episode.
# With passwordless sudo on Linux it empties the page cache before each phase marked cold.
set -euo pipefail
mode=$1 dir=$2 size=$3
root=$(cd "$(dirname "$0")/../.." && pwd)
bin=${PODLIST_QUALIFY_BIN:-}
if [ -z "$bin" ]; then
  (cd "$root/packages/core" && cargo build --release --locked -j 1 --no-default-features \
    --features storage,sync,title-preview --example library_qualification)
  bin=${CARGO_TARGET_DIR:-$root/packages/core/target}/release/examples/library_qualification
fi
[ ! -e "$dir" ] || { echo "$dir exists. Choose a new directory" >&2; exit 2; }
[ "$mode" = measure ] || exec "$bin" check "$dir" "$size"

out=$4 run=${5:-1} variants=${6:-none staged narrow}
mkdir -p "$dir"
trap 'rm -rf "$dir"' EXIT
db=$dir/library.sqlite

phase() { # <warm|cold> <label> <arguments>
  local cache=$1 label=$2 result
  shift 2
  if [ "$cache" = cold ]; then
    sync
    if ! { [ "$(uname)" = Linux ] && echo 3 | sudo -n tee /proc/sys/vm/drop_caches >/dev/null 2>&1; }; then
      cache=warm
    fi
  fi
  result=$("$bin" "$@")
  printf '{"episodes":%s,"run":%s,"label":"%s","cache":"%s","result":%s}\n' "$size" "$run" "$label" "$cache" "$result" | tee -a "$out"
}
searches() { # Oldest title, a common word, a word in one old Episode's notes, and no match
  for text in "$size" railways quasarberry nowherefound; do phase cold "$1" search "$db" "$text"; done
}
copy() { rm -f "$db"-wal "$db"-shm; cp "$1" "$db"; }

for variant in $variants; do
  rm -f "$db" "$db"-wal "$db"-shm
  phase cold "$variant fresh" import "$db" "$size" "$variant"
  searches "$variant fresh, all waiting"
  phase cold "$variant fresh" index "$db"
  searches "$variant fresh, indexed"
  phase cold "$variant fresh" scroll "$db"
  if [ "$variant" = none ]; then
    phase warm "$variant fresh" digest "$db"
    cp "$db" "$dir/finished.sqlite"
  fi
  phase cold "$variant fresh" upkeep "$db" "$size"
done

[ -e "$dir/finished.sqlite" ] || exit 0
copy "$dir/finished.sqlite"
phase warm "older Rust" shape "$db" older-rust
phase cold "older Rust upgrade" open "$db"
searches "older Rust upgraded"
phase cold "older Rust upgraded" scroll "$db"
phase warm "older Rust upgraded" digest "$db"
phase cold "older Rust upgraded" backfill "$db"
copy "$dir/finished.sqlite"
phase warm "Android" shape "$db" android
phase warm "Android lent" shape "$db" lent
phase cold "Android lent" open "$db"
searches "Android lent"
phase cold "Android lent" scroll "$db"
phase warm "Android lent" digest "$db"
