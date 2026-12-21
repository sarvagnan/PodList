#!/bin/sh
# Run inside xvfb-run with a private session bus, using extracted package binaries.
# Checks that one PodList runs per profile: later launches hand over links,
# OPML files and actions and exit, while a separate profile opens its own window.
set -eu
bin=${1:?pass the package bin directory}
work=$(mktemp -d)
export PODLIST_UI_DATA_DIRECTORY="$work/profile" PODLIST_MCP_ENABLED=1
unset GPUI_HEADLESS WAYLAND_DISPLAY PODLIST_MCP_BRIDGE
pids=""
start() {
    "$bin/podlist-gpui" "$@" >> "$work/output" 2>&1 &
    pids="$pids $!"
}
cleanup() {
    for pid in $pids; do kill "$pid" 2>/dev/null || true; done
    for pid in $pids; do wait "$pid" 2>/dev/null || true; done
    cat "$work/output"
    rm -rf "$work"
}
trap cleanup EXIT
windows() {
    xdotool search --onlyvisible --name '^PodList$' 2>/dev/null | wc -l
}
expect_windows() {
    count=0
    for _ in $(seq 50); do
        count=$(windows)
        [ "$count" -eq "$1" ] && return 0
        sleep 0.2
    done
    echo "expected $1 PodList windows, found $count" >&2
    exit 1
}
mcp() {
    printf '%s\n' "$1" | timeout 10s "$bin/podlist-mcp"
}

start
first=$pids
# The headless GPUI backend can start a healthy session without creating any UI.
timeout 25s xdotool search --sync --onlyvisible --name '^PodList$' getwindowname
kill -0 "$first"
"$bin/podlist" --version

# A link, an action and a bare launch go to the running PodList and return.
timeout 15s "$bin/podlist-gpui" podlist://playlist/missing
timeout 15s "$bin/podlist-gpui" --action=play-pause
timeout 15s "$bin/podlist-gpui"
expect_windows 1

# An OPML file is handed over too. The running PodList opens its import
# review in Settings, which needs a person to confirm.
cat > "$work/feeds.opml" <<'OPML'
<?xml version="1.0"?>
<opml version="2.0"><body>
<outline type="rss" text="Activation Check Feed" xmlUrl="https://example.org/feed.xml"/>
</body></opml>
OPML
timeout 15s "$bin/podlist-gpui" "$work/feeds.opml"
expect_windows 1
# Local automation still answers for this profile alongside the handover.
mcp '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"now_playing","arguments":{},"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}' |
    grep -q '"result"'

# Desktop media controls are registered on the session bus.
dbus-send --session --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.ListNames |
    grep -q 'org.mpris.MediaPlayer2.app.podlist.gpui'

# A separate profile is its own PodList.
PODLIST_UI_DATA_DIRECTORY="$work/other" "$bin/podlist-gpui" >> "$work/output" 2>&1 &
pids="$pids $!"
expect_windows 2

# After the first PodList is killed its lock is released, and the next launch
# for that profile starts a window instead of waiting for it.
kill -9 "$first"
wait "$first" 2>/dev/null || true
expect_windows 1
start
expect_windows 2
echo "Linux activation checks passed"
