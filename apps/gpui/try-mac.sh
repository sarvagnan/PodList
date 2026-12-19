#!/bin/bash
# Opens PodList against a local server holding a synthetic library, or your own
# subscriptions from an OPML file.
#   open-benchmark.sh [mac|electron|gpui|both|all] [10000|100000|path/to/file.opml]
# Defaults: mac, 10000. Each synthetic run starts the apps on empty data folders in
# /private/tmp, so your real PodList data is never touched. With an OPML file, the
# first run fetches every feed (a few minutes) into opml-library/; later runs reuse
# it, and the apps keep their own data between runs. Delete opml-library/ to start over. Use "both" for Mac + Electron,
# or "all" to sync all three clients with the same server. Quit all to stop it.
set -euo pipefail
repo="$(cd "$(dirname "$0")/../.." && pwd)"
here="$repo/podlist-grading/try-mac"
gpui="$repo/apps/gpui/target/PodList GPUI Try.app"
which="${1:-mac}"
size="${2:-10000}"
usage="Usage: $0 [mac|electron|gpui|both|all] [10000|100000|path/to/file.opml]"
case "$which" in mac|electron|gpui|both|all) ;; *) echo "$usage" >&2; exit 2 ;; esac
if [ -f "$size" ]; then
    opml="$(cd "$(dirname "$size")" && pwd)/$(basename "$size")"
    size=opml
else
    case "$size" in 10000|100000) ;; *) echo "$usage" >&2; exit 2 ;; esac
fi

case "$which" in
    gpui|all)
        if [ ! -x "$gpui/Contents/MacOS/podlist" ]; then
            "$repo/apps/gpui/build.sh" --try
        fi
        [ "$(plutil -extract CFBundleIdentifier raw "$gpui/Contents/Info.plist")" = app.podlist.uitour.gpui.try ] ||
            { echo "Expected the isolated GPUI Try bundle." >&2; exit 1; }
        ;;
esac

# A second run must never erase a database a previous run still has open.
profile() {
    if [ "$size" = opml ]; then
        local data="/private/tmp/podlist-try-$1-opml"
        mkdir -p "$data"
        printf '%s\n' "$data"
    else
        mktemp -d "/private/tmp/podlist-try-$1-$size.XXXXXXXX"
    fi
}

ready="$(mktemp -t podlist-fixture)"
if [ "$size" = opml ]; then
    if [ -f "$here/opml-library/imported.json" ]; then
        echo "Starting the local server with your saved subscriptions..."
    else
        echo "First run: subscribing a local server to the feeds in $(basename "$opml")."
        echo "It fetches each feed once, which takes a few minutes; progress is in $here/server-opml.log"
    fi
    node "$here/opml-fixture.mjs" "$repo" "$opml" "$here/opml-library" 51390 "$ready" \
        >> "$here/server-opml.log" 2>&1 &
else
    echo "Starting a local server with $size Episodes (a few seconds)..."
    node "$here/fixture.mjs" "$repo/packages/web/ui-flows/demo.mjs" "$here/catalogue.tsv" "$size" "$ready" \
        > "$here/server-$size.log" 2>&1 &
fi
server=$!
trap 'kill "$server" 2>/dev/null || true; wait "$server" 2>/dev/null || true; rm -f "$ready"' EXIT
until [ -s "$ready" ]; do
    kill -0 "$server" 2>/dev/null || { echo "The server stopped; see $here/server-$size.log" >&2; exit 1; }
    sleep 1
done
origin="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["origin"])' "$ready")"
echo "Server ready at $origin."
if [ "$size" = opml ]; then
    python3 - "$ready" <<'PY' || true
import json, sys
r = json.load(open(sys.argv[1]))
print(f"Library: {r['added']} of {r['feeds']} feeds ({r['failed']} failed; see server-opml.log).")
PY
fi

apps=()
open_swift_client() {
    local data
    data="$(profile "$1")"
    open -n -W --env PODLIST_UI_DATA_DIRECTORY="$data" "$2" \
        --args -PodList.serverOrigin "$origin" -PodList.mcpEnabled NO -ApplePersistenceIgnoreState YES &
    apps+=($!)
    echo "Opening $(basename "$2") with $data"
}
case "$which" in
    mac|both|all) open_swift_client mac "$here/PodList Benchmark.app" ;;
esac
case "$which" in
    electron|both|all)
        data="$(profile electron)"
        # Electron-hosted terminals can set this flag, which runs Node instead of the app.
        env -u ELECTRON_RUN_AS_NODE PODLIST_URL="$origin" PODLIST_USER_DATA="$data" \
            "$here/PodList Electron.app/Contents/MacOS/PodList" &
        apps+=($!)
        echo "Opening PodList Electron with $data"
        ;;
esac
case "$which" in
    gpui|all) open_swift_client gpui "$gpui" ;;
esac
echo "Each app syncs the library first. Quit them to stop the server."
status=0
for pid in "${apps[@]}"; do
    wait "$pid" || status=$?
done
exit "$status"
