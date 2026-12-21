#!/usr/bin/env bash
# Read PodList GPUI's AT-SPI tree in a throwaway Linux session.
#
# Meant for a disposable VM or container, never a desktop you use: it starts
# its own Xvfb display, private D-Bus session bus and AT-SPI registry, turns
# accessibility on for that bus only, and runs the app against a temporary
# HOME and data directory. Needs Xvfb, xdotool, dbus-x11, at-spi2-core,
# python3-pyatspi and mesa-vulkan-drivers (software Vulkan).
#
# Usage: a11y/linux-atspi.sh [path/to/podlist] [report.json]
# PODLIST_A11Y_IME=1 also checks XKB dead keys and an IBus Mozc composition.
# Build first: cargo build --locked --features native --bin podlist
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
bin="${1:-$here/../target/debug/podlist}"
report="${2:-$PWD/atspi-report.json}"
work="$(mktemp -d)"
cleanup() {
    [ -n "${PODLIST_A11Y_IME:-}" ] && ibus exit 2>/dev/null || true
    kill $(jobs -p) 2>/dev/null || true
    [ -n "${DBUS_SESSION_BUS_PID:-}" ] && kill "$DBUS_SESSION_BUS_PID" 2>/dev/null || true
    sleep 1
    rm -rf "$work" 2>/dev/null || true
}
trap cleanup EXIT

export HOME="$work/home" XDG_RUNTIME_DIR="$work/run" XDG_CONFIG_HOME="$work/home/.config"
export XDG_DATA_HOME="$work/home/.local/share" PODLIST_UI_DATA_DIRECTORY="$work/data"
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$PODLIST_UI_DATA_DIRECTORY"
chmod 700 "$XDG_RUNTIME_DIR"
export DISPLAY=:97 WAYLAND_DISPLAY= NO_AT_BRIDGE=0 GTK_A11Y=atspi
unset WAYLAND_DISPLAY

Xvfb "$DISPLAY" -screen 0 1440x900x24 -nolisten tcp &
sleep 1

# A private session bus; AT-SPI's bus launcher starts on demand.
eval "$(dbus-launch --sh-syntax)"
/usr/libexec/at-spi-bus-launcher --launch-immediately &
sleep 1
# What a screen reader sets when it starts; AccessKit waits for it.
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status IsEnabled b true
busctl --user set-property org.a11y.Bus /org/a11y/bus org.a11y.Status ScreenReaderEnabled b true
/usr/libexec/at-spi2-registryd &
sleep 1

if [ -n "${PODLIST_A11Y_IME:-}" ]; then
    # IBus with Mozc, reached through XIM. Needs ibus and ibus-mozc.
    export XMODIFIERS=@im=ibus
    ibus-daemon --daemonize --replace --xim --panel=disable
    sleep 3
fi

"$bin" >"$work/app.log" 2>&1 &
app=$!
for _ in $(seq 60); do
    win="$(xdotool search --pid "$app" 2>/dev/null | head -n 1 || true)"
    [ -n "$win" ] && break
    sleep 1
done
if [ -z "${win:-}" ]; then
    echo "no PodList window appeared" >&2
    cat "$work/app.log" >&2
    exit 1
fi
# No window manager: give the window the keyboard directly.
xdotool windowactivate --sync "$win" 2>/dev/null || xdotool windowfocus --sync "$win"
sleep 3

status=0
python3 "$here/atspi_probe.py" "$report" || status=$?
echo "report: $report"
if [ "$status" -ne 0 ]; then
    tail -n 40 "$work/app.log" >&2
fi
exit "$status"
