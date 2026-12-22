"""Verify hybrid capture inputs, then compare selected same-state control bounds."""

import csv
import json
import re
import sys
import xml.etree.ElementTree as ET
from collections import Counter
from hashlib import sha256
from pathlib import Path

from capture import labels
from PIL import Image
from start import PROFILES

# One divergent reference switches the entire corresponding flow to the emulator.
REFERENCES = [
    (
        "setup",
        "setup/03-first",
        "setup/03-first",
        ["New this week", "Settings", "Play"],
    ),
    (
        "playlist",
        "light/11-queue",
        "light/11-f1-02-queue",
        [
            "History",
            "Listening Timeline",
            "Joinery without screws",
            "Playlist settings",
        ],
    ),
    (
        "player",
        "light/15-expanded",
        "player/02-f4-02-expanded",
        ["Position", "Play", "Sleep, Off", "Collapse Now Playing"],
    ),
    (
        "player",
        "light/16-sleep",
        "player/03-f4-03-sleep",
        ["Minutes", "Start timer"],
    ),
    (
        "library",
        "light/32-episode",
        "light/32-f2-03-episode",
        ["Show notes", "Mark Played", "Resume"],
    ),
    (
        "views",
        "light/41-view",
        "light/41-f3-02-view",
        ["Inflation, explained with sandwiches", "The economics of queues"],
    ),
    (
        "settings",
        "light/50-settings",
        "light/50-settings",
        ["Playback settings", "Skip intro"],
    ),
    (
        "playlist",
        "dark/12-actions",
        "dark/12-f1-03-actions",
        ["Add to a Playlist", "Remove from this Playlist"],
    ),
    (
        "player",
        "dark/15-expanded",
        "dark/02-f4-02-expanded",
        ["Position", "Play", "Sleep, Off"],
    ),
    ("library", "dark/36-add", "dark/26-f2-07-add", ["Play next", "Play last"]),
    (
        "views",
        "dark/41-view",
        "dark/31-f3-02-view",
        ["Inflation, explained with sandwiches", "The economics of queues"],
    ),
    (
        "settings",
        "dark/50-settings",
        "dark/33-settings",
        ["Playback settings", "Skip intro"],
    ),
]


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def check_manifest(manifest, base):
    verified = set()
    for row in manifest.read_text().splitlines():
        value, name = row.split("  ", 1)
        path = (base / name).resolve()
        if not path.is_relative_to(base.resolve()) or digest(path) != value:
            raise ValueError(f"Input mismatch: {name}")
        verified.add(path)
    return verified


def inspect_sim(root, target, checked):
    data = root / target
    if not (data / "complete").is_file():
        raise ValueError(f"Incomplete capture for {target}")
    _, width, height, dpi, _, _ = PROFILES[target]
    files = sorted(data.glob("*/*.png"))
    for png in files:
        if not {png.resolve(), png.with_suffix(".json").resolve()} <= checked:
            raise ValueError(f"Unverified screenshot or tree: {png}")
        tree = json.loads(png.with_suffix(".json").read_text())
        display = tree["display"]
        if (display["width"], display["height"], display["densityDpi"]) != (
            width,
            height,
            dpi,
        ):
            raise ValueError(f"Wrong profile: {png}")
        with Image.open(png) as image:
            if image.size != (width, height) or not list(labels(tree)):
                raise ValueError(f"Invalid pair: {png}")
            image.verify()
        if png.stem in ("00-start", "41-view", "50-settings"):
            with Image.open(png) as image:
                background = image.convert("L").histogram()
                if (sum(background[:128]) > width * height / 2) != (
                    png.parent.name == "dark"
                ):
                    raise ValueError(f"Appearance mismatch: {png}")
    groups = Counter(p.parent.name for p in files)
    if groups != {"light": 28, "dark": 28, "setup": 3}:
        raise ValueError(f"Unexpected steps for {target}: {groups}")
    return files


def unique(items):
    items = list(items)
    counts = Counter(name for name, _ in items)
    return {name: box for name, box in items if name and counts[name] == 1}


def compare(target, sim, emulator, report):
    dpi = PROFILES[target][3]
    flagged = set()
    for flow, new, control, anchors in REFERENCES:
        tree = json.loads((sim / (new + ".json")).read_text())
        actual = unique(labels(tree))
        nodes = ET.parse(emulator / (control + ".xml")).iter("node")
        expected = unique(
            (
                node.get("text") or node.get("content-desc"),
                list(map(int, re.findall(r"-?\d+", node.get("bounds")))),
            )
            for node in nodes
            if node.get("package") == "app.podlist"
        )
        for name in anchors:
            # Replay old captures only when both runtimes use the earlier label.
            if name not in actual and name not in expected:
                if name == "Resume":
                    name = "Play now" if "Play now" in actual else "Play Now"
                elif name == "Minutes":
                    name = "Custom duration (minutes)" if "Custom duration (minutes)" in actual else "Duration (minutes)"
                elif name in {"Play now", "Play next", "Play last", "Playback settings"}:
                    name = name.title()
            delta = None
            if name in actual and name in expected:
                delta = (
                    max(abs(x - y) for x, y in zip(actual[name], expected[name]))
                    * 160
                    / dpi
                )
            if delta is None or delta > 2:
                flagged.add((new.split("/")[0], flow))
            report.writerow(
                [
                    target,
                    flow,
                    new,
                    control,
                    name,
                    actual.get(name),
                    expected.get(name),
                    round(delta, 3) if delta is not None else "unmatched",
                ]
            )
    return flagged


def flow_for(path):
    mode, name = path.parts[-2:]
    if mode == "setup":
        return mode, "setup"
    step = int(name[:2])
    if step < 10:
        return mode, "views"
    if step < 15:
        return mode, "playlist"
    if step < 30:
        return mode, "player"
    if step < 40:
        return mode, "library"
    return mode, "views" if step < 50 else "settings"


def emulator_flow(path):
    mode, name = path.parts[-2:]
    if mode == "player":
        return "light", "player"
    if mode == "light":
        # The emulator expands the player earlier than APKsim, then visits the
        # queue menu and history after collapsing it. Keep fallbacks together.
        step = int(name[:2])
        if 13 <= step < 20:
            return mode, "player"
        if 20 <= step < 30:
            return mode, "playlist"
    if mode == "dark":
        step = int(name[:2])
        if step < 10:
            return mode, "player"
        if step < 20:
            return mode, "playlist"
        if step < 30:
            return mode, "library"
        return mode, "views" if step < 33 else "settings"
    return flow_for(path) if mode in ("light", "setup") else (mode, mode)


def check_platform(target, paths):
    """Require platform evidence even when every flat visual reference matched."""
    required = [
        "light/00-start",
        "large/02-f4-02-expanded",
        "editing/23-f6-02-draft",
        "editing/25-f6-04-restored",
        "lifecycle/02-f9-02-draft",
        "lifecycle/03-f9-03-reopen",
    ]
    if target != "phone":
        required.extend(["behaviour/11-hover", "behaviour/11-right"])
    if target == "fold":
        required.append("editing/24-f6-03-closed")
        for step in ("03", "07"):
            for posture in ("0-book", "1-tabletop", "2-closed", "3-flat"):
                required.append(f"behaviour/{step}-{posture}")
    else:
        required.extend(["editing/24-f6-03-rotated", "behaviour/03-rotated", "behaviour/07-rotated"])
    missing = set(required) - paths
    if not {"repeat/04-f7-03-ctrl-a", "probes/03-f7-03-ctrl-a"} & paths:
        missing.add("F7 Ctrl+A")
    if missing:
        raise ValueError(f"Missing platform evidence for {target}: {sorted(missing)}")


def verify(baseline, pilot):
    sim = pilot / "sim"
    inputs = baseline / "input"
    verified = check_manifest(sim / "inputs.sha256", inputs)
    required = {
        inputs / "app.apk",
        inputs / "fixture.py",
        *list((inputs / "seed").glob("*")),
    }
    if verified != {p.resolve() for p in required}:
        raise ValueError("Incomplete APK or fixture identity")
    sim_files = check_manifest(sim / "SHA256SUMS", sim)
    references = {control for _, _, control, _ in REFERENCES}
    with (
        (pilot / "comparison.tsv").open("w") as results,
        (pilot / "inventory.tsv").open("w") as index,
    ):
        report = csv.writer(results, delimiter="\t", lineterminator="\n")
        report.writerow(
            [
                "target",
                "flow",
                "sim",
                "emulator",
                "anchor",
                "sim_px",
                "avd_px",
                "max_dp",
            ]
        )
        inventory = csv.writer(index, delimiter="\t", lineterminator="\n")
        inventory.writerow(["target", "mode", "flow", "runtime", "role", "png", "tree"])
        for target in PROFILES:
            control = baseline / target
            checked = check_manifest(control / "SHA256SUMS", control)
            emulator = sorted(p for p in checked if p.suffix == ".png")
            check_platform(target, {
                str(p.relative_to(control.resolve()).with_suffix("")) for p in emulator
            })
            _, width, height, dpi, *_ = PROFILES[target]
            info = (control / "run-info.txt").read_text().splitlines()
            if info[1:4] != [
                f"Physical size: {width}x{height}",
                f"Physical density: {dpi}",
                "36",
            ]:
                raise ValueError(f"Unexpected emulator configuration for {target}")
            for name in references:
                if (control / (name + ".png")).resolve() not in checked:
                    raise ValueError(f"Unverified reference: {target}/{name}")
            captures = inspect_sim(sim, target, sim_files)
            flagged = compare(target, sim / target, control, report)
            for png in captures:
                mode, flow = flow_for(png)
                role = "diagnostic" if (mode, flow) in flagged else "visual"
                inventory.writerow(
                    [
                        target,
                        mode,
                        flow,
                        "apksim-37",
                        role,
                        png,
                        png.with_suffix(".json"),
                    ]
                )
            for png in emulator:
                if png.with_suffix(".xml") not in checked:
                    raise ValueError(f"Missing XML for {png}")
                rel = png.relative_to(control.resolve())
                mode, flow = emulator_flow(rel)
                role = "platform"
                if mode in ("setup", "light", "dark"):
                    if (mode, flow) in flagged:
                        role = "fallback"
                    elif str(rel.with_suffix("")) in references:
                        role = "reference"
                    else:
                        role = "control"
                base = control / rel
                inventory.writerow(
                    [
                        target,
                        mode,
                        flow,
                        "emulator-36",
                        role,
                        base,
                        base.with_suffix(".xml"),
                    ]
                )
            print(
                target,
                len(captures),
                "sim pairs,",
                len(emulator),
                "emulator pairs,",
                "fallback:",
                sorted(flagged),
            )


if __name__ == "__main__":
    verify(Path(sys.argv[1]), Path(sys.argv[2]))
