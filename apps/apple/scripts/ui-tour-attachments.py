#!/usr/bin/env python3
"""Validate the tour capture catalog and export its xcresult attachments."""

import json
import re
import shutil
import sys
from pathlib import Path


def catalog(source):
    screens = set(re.findall(r'try capture\("([^"\n]+)"', source.read_text()))
    if len(screens) != 51:
        raise SystemExit("Tour screen catalog must have 51 distinct screens")
    borders = {
        "02-new-this-week", "03-episode-inspector", "13-new-playlist",
        "27-settings-playback", "28-settings-playlists", "28a-settings-appearance",
        "28b-settings-help", "29-settings-server", "30-settings-automation",
    }
    if not borders <= screens:
        raise SystemExit("Show Borders screens must match baseline screen names")
    return (
        {f"{style}/{screen}.{ext}" for style in ("light", "dark") for screen in screens for ext in ("png", "txt")}
        | {f"{style}/{screen}.{ext}" for style in ("borders-light", "borders-dark") for screen in borders for ext in ("png", "txt")}
        | {"menus.txt", "light/timings.txt", "dark/timings.txt"}
    )


def attachment_destination(name, expected):
    match = re.fullmatch(
        r"(?:(borders-light|borders-dark|light|dark)--)?([a-z0-9-]+?)(?:_[0-9]+_[0-9A-Fa-f-]+)?\.(png|txt)", name
    )
    if match is None:
        return None
    style, stem, extension = match.groups()
    destination = f"{style}/{stem}.{extension}" if style else f"{stem}.{extension}"
    return destination if destination in expected else None


def check_round_trip(expected):
    """Match the filenames XCTest emits, with and without xcresult's suffix."""
    for destination in expected:
        bare = destination.replace("/", "--")
        stem, extension = bare.rsplit(".", 1)
        for name in (bare, f"{stem}_1_12345678-1234-1234-1234-123456789ABC.{extension}"):
            if attachment_destination(name, expected) != destination:
                raise SystemExit(f"Tour attachment does not round-trip: {name} -> {destination}")
    if attachment_destination("light--unknown-screen.png", expected) is not None:
        raise SystemExit("Tour exporter accepted a screen outside the catalog")


def export(out, expected, statuses):
    written = set()
    for attachments in (out / 'attachments', out / 'borders-attachments'):
        manifest = attachments / 'manifest.json'
        if not manifest.exists():
            continue
        for test in json.loads(manifest.read_text()):
            for item in test['attachments']:
                destination = attachment_destination(item['suggestedHumanReadableName'], expected)
                if destination is None:
                    continue
                if destination in written:
                    raise SystemExit(f'Duplicate tour attachment: {destination}')
                exported = attachments / item['exportedFileName']
                if exported.parent.resolve() != attachments.resolve():
                    raise SystemExit('Unexpected exported attachment path')
                target = out / destination
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(exported, target)
                written.add(destination)
    missing = sorted(expected - written)
    complete = not missing and statuses == ['0', '0']
    readme = '# PodList Mac XCUITest tour\n\n'
    readme += f'Status: {"complete" if complete else "incomplete"}. {len(written)}/{len(expected)} required attachments exported.\n\n'
    readme += 'Window screenshots include attached sheets. Text trees use public XCUI snapshots; role is XCUIElementType, and AX subrole and keyboard shortcuts are unavailable. Inspect NSMenuItem.keyEquivalent/keyEquivalentModifierMask in Xcode/LLDB for shortcuts. Apple and Services are excluded.\n\n'
    readme += 'Each appearance starts with its own seeded demo server, disposable identity, data directory and defaults. The tour briefly plays fixture Episodes to verify transport and listening continuity. The test app quits at teardown and its files are removed. No owner Library is used.\n\n'
    readme += 'The focused APPEAR-03 pass runs with macOS Show Borders on. Test results: Tour.xcresult and ShowBorders.xcresult. Logs: build.log, demo.log, xcodebuild.log. Raw exports: attachments/ and borders-attachments/. UI execution is confined to the throwaway VM desktop.\n\n'
    readme += 'Screens 37–39 use Window → Move & Resize → Left to tile the Library to half the display. Screen 39 keeps scoped Playlist Search in the toolbar.\n\n'
    readme += 'Screens 40–42 show a sidebar with 30 Views and 30 Playlists, using a separate demo Library: top, bottom, and Playlists folded.\n\n'
    readme += 'Screen 11a shows deleted Playlist Settings with Restore Playlist and Close. A click, Return, and Escape preserve the draft through Trash Restore. Screen 32 shows the Getting Started window. Screen 34a shows the selected Timeline row with Rewind. Screen 43 shows the Inspector explicitly opened at minimum width. Screen 44 shows a delayed Entry Undo after completion, with the typed Search, retained selection, and Show Restored Entries action, also available in Edit.\n\n'
    readme += 'Response timings are in light/timings.txt and dark/timings.txt. The app measures them in the VM, from the input event to the first display frame that can show the result. RESP-01 sets a 200 ms limit at the 75th percentile. The tour records timings without enforcing the limit. The tour does not measure RESP-02 keystroke and drag frame timing.\n\n'
    readme += '| Screen | Light / Dark files | Show Borders Light / Dark files |\n|---|---|---|\n'
    screens = sorted(Path(name).stem for name in expected if name.startswith('light/') and name.endswith('.png'))
    for screen in screens:
        borders = f'borders-light/{screen}.png + .txt; borders-dark/{screen}.png + .txt' if f'borders-light/{screen}.png' in expected else ''
        readme += f'| {screen} | light/{screen}.png + .txt; dark/{screen}.png + .txt | {borders} |\n'
    if missing:
        readme += '\nMissing attachments:\n\n' + '\n'.join(f'- {name}' for name in missing) + '\n'
    (out / 'README.md').write_text(readme)
    if not complete:
        raise SystemExit('UI tour incomplete; see README.md and xcodebuild.log')

if __name__ == "__main__":
    if sys.argv[1] == "--check":
        expected = catalog(Path(sys.argv[2]))
        check_round_trip(expected)
        print(f"Checked {len(expected)} tour attachment filenames")
    else:
        out, source = map(Path, sys.argv[1:3])
        expected = catalog(source)
        check_round_trip(expected)
        export(out, expected, sys.argv[3:])
