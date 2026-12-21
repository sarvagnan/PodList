#!/usr/bin/env bash
# One real Apple directory search and one publisher feed read through a temporary
# Rust server. Read-only public requests with a generic query; disposable library.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
bin="$here/../target/release/podlist-server"
dir=$(mktemp -d)
trap 'kill $pid 2>/dev/null; wait $pid 2>/dev/null; rm -rf "$dir"' EXIT
HOST=127.0.0.1 PORT=8791 DATABASE_PATH="$dir/library.db" PODLIST_LOG=quiet "$bin" 2>"$dir/log" &
pid=$!
for _ in $(seq 100); do curl -fsS http://127.0.0.1:8791/api/health >/dev/null 2>&1 && break; sleep 0.1; done
base=http://127.0.0.1:8791
token=$(node "$here/probe.mjs" pair "$base" "$dir/library.db.access.setup" Directory | jq -r .token)
api() { curl -fsS -H "authorization: Bearer $token" -H 'x-podlist-protocol-version: 12' "$@"; }
results=$(api "$base/api/directory/search?q=${1:-history}")
echo "$results" | jq -e 'length > 0 and all(.feedUrl | startswith("http"))' >/dev/null
feed=$(echo "$results" | jq -r '.[0].feedUrl')
echo "PASS Apple directory: $(echo "$results" | jq length) results, first $(echo "$results" | jq -r '.[0].title')"
podcast=$(api -H 'content-type: application/json' -d "$(jq -n --arg u "$feed" '{feedUrl:$u}')" "$base/api/podcasts/read")
echo "$podcast" | jq -e '(.title | length) > 0 and (.episodes | length) > 0' >/dev/null
echo "PASS publisher feed read: $(echo "$podcast" | jq '.episodes | length') episodes from $(echo "$feed" | sed -E 's#^(https?://[^/]+).*#\1#')"
