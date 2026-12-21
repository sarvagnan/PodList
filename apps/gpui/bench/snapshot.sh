#!/bin/sh
# Freeze the working tree for a stable benchmark build and record its provenance.
# Usage: sh apps/gpui/bench/snapshot.sh <empty-destination>
# Copies tracked and unignored untracked files of the build inputs only.
set -eu
dest="$1"
cd "$(dirname "$0")/../../.."
[ ! -e "$dest" ] || { echo "$dest exists" >&2; exit 2; }
mkdir -p "$dest"
paths="apps/gpui apps/apple apps/cli packages/core packages/core-ffi packages/audio packages/domain scripts/audio scripts/core"
git ls-files -co --exclude-standard -z -- $paths | rsync -a --from0 --files-from=- ./ "$dest/"
{
    echo "{"
    echo "\"head\": \"$(git rev-parse HEAD)\","
    echo "\"created\": \"$(date -u +%Y-%m-%dT%H:%M:%SZ)\","
    echo "\"paths\": \"$paths\","
    echo "\"diff_sha256\": \"$(git diff HEAD --binary -- $paths | shasum -a 256 | cut -d' ' -f1)\","
    echo "\"untracked_sha256\": \"$(git ls-files -o --exclude-standard -z -- $paths | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)\","
    echo "\"tree_sha256\": \"$(cd "$dest" && find . -type f -print0 | LC_ALL=C sort -z | xargs -0 shasum -a 256 | shasum -a 256 | cut -d' ' -f1)\","
    echo "\"web_head\": \"$(git log -1 --format=%H -- packages/web packages/desktop packages/server)\","
    echo "\"web_dirty\": $(git status --porcelain -- packages/web packages/desktop packages/server | wc -l | tr -d ' ')"
    echo "}"
} > "$dest/provenance.json"
git status --porcelain -- $paths > "$dest/provenance-status.txt"
git diff HEAD --stat -- $paths > "$dest/provenance-diffstat.txt"
cat "$dest/provenance.json"
