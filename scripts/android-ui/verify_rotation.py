"""Check the Boat rotation archive and make timestamped contact sheets for live review."""

import argparse
import json
import re
import subprocess
import sys
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image, ImageDraw

DPI = {"phone": 420, "tablet": 320, "fold": 390, "cover": 390}
DRAFTS = {"playlist": "Weekend", "view": "New View", "custom-view": "Travel"}
STEPS = ("1-portrait", "2-landscape", "3-portrait")
KEYBOARD_STEPS = ("1-dismiss", "2-bottom", "3-top", "4-retap", "5-dismiss")


def bounds(tree, label, *, editable=False):
    node = next((n for n in tree.iter("node") if n.get("text") == label
                 and (not editable or n.get("class") == "android.widget.EditText")), None)
    if node is None:
        raise ValueError(f"missing label {label!r}")
    return tuple(map(int, re.findall(r"-?\d+", node.attrib["bounds"])))


def editor_checks(scene, device, trees):
    # Compare the same label at the same text scale. A clipped accessibility
    # rectangle can expose a partial label even when the text value survives.
    labels = [bounds(tree, "Name") for tree in trees]
    heights = [bottom - top for _, top, _, bottom in labels]
    if min(heights) <= 0 or min(heights) < heights[0] - 1:
        yield f"Name height changed from {heights[0]} px to {min(heights)} px"
    if scene != "playlist":
        before = bounds(trees[0], "Show Episodes where")[1]
        after = bounds(trees[2], "Show Episodes where")[1]
        shift = (after - before) * 160 / DPI[device]
        if abs(shift) > 2:
            yield f"conditions shifted {shift:+.1f} dp on return"
    if device in ("phone", "cover"):
        action = "Create Playlist" if scene == "playlist" else "Create View"
        left, top, _, bottom = bounds(trees[1], action)
        field = bounds(trees[1], DRAFTS[scene], editable=True)
        if left < field[2] or top >= field[3] or bottom <= field[1]:
            yield f"{action} is not beside Name in landscape"


def player_checks(trees):
    times = []
    identities = []
    for tree in trees:
        labels = [n.get("text") or n.get("content-desc") or "" for n in tree.iter("node")]
        entry = [s for s in labels if " · Entry " in s]
        elapsed = [s for s in labels if re.fullmatch(r"\d+:\d\d", s)]
        if len(entry) != 1 or "Pause" not in labels or not elapsed:
            yield "missing active playback controls or position"
            return
        identities.append(entry[0])
        minutes, seconds = map(int, elapsed[0].split(":"))
        times.append(minutes * 60 + seconds)
    if len(set(identities)) != 1 or not times[0] < times[1] < times[2]:
        yield "playback changed Entry or stopped advancing"


def contact_sheet(video, path):
    # Preserve presentation timestamps and every encoded frame, including
    # short-lived states that sampling at a fixed frame rate would skip.
    times = subprocess.check_output([
        "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
        "frame=best_effort_timestamp_time", "-of", "csv=p=0", video,
    ]).decode().splitlines()
    times = [float(line.split(",")[0]) for line in times if line.strip()]
    size, columns = 240, 6
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-xerror", "-i", video, "-vf", f"scale={size}:{size}",
        "-fps_mode", "passthrough", "-enc_time_base", "demux", "-pix_fmt", "rgb24", "-f", "rawvideo", "-",
    ])
    stride = size * size * 3
    if not times or len(raw) != len(times) * stride:
        raise ValueError(f"{path}: recording did not decode completely")
    height = size + 18
    sheet = Image.new("RGB", (columns * size, ((len(times) + columns - 1) // columns) * height), "#202124")
    draw = ImageDraw.Draw(sheet)
    for index, t in enumerate(times):
        x, y = index % columns * size, index // columns * height
        frame = Image.frombytes("RGB", (size, size), raw[index * stride:(index + 1) * stride])
        sheet.paste(frame, (x, y))
        draw.text((x + 4, y + size + 2), f"{t:.3f} s", fill="white")
    sheet.save(path, quality=92)
    return len(times)


def keyboard_checks(read, device):
    base = f"{device}/keyboard"
    start = f"{device}/custom-view/3-portrait"
    pid = json.loads(read(start + ".json"))["pid"]
    initial = ElementTree.fromstring(read(start + ".xml"))
    _, top, _, bottom = bounds(initial, "Name")
    name = DRAFTS["custom-view"]
    _, field_top, _, field_bottom = bounds(initial, name, editable=True)
    for step in KEYBOARD_STEPS:
        stem = f"{base}/{step}"
        state = json.loads(read(stem + ".json"))
        tree = ElementTree.fromstring(read(stem + ".xml"))
        read(stem + ".png")
        if state["pid"] != pid or state["ime"] != (step == "4-retap"):
            yield f"{stem}: process or keyboard state changed unexpectedly"
        try:
            bounds(tree, "Create View")
            if step == "2-bottom":
                bounds(tree, "Show")  # Last option in the seeded View editor.
                if any(node.get("class") == "android.widget.EditText" and
                       node.get("text") == name and node.get("focused") == "true"
                       for node in tree.iter("node")):
                    _, y, _, end = bounds(tree, name, editable=True)
                    if end - y < field_bottom - field_top - 1:
                        yield f"{stem}: cropped Name still has focus"
                continue
            bounds(tree, DRAFTS["custom-view"], editable=True)
            _, y, _, end = bounds(tree, "Name")
            if end - y < bottom - top - 1:
                yield f"{stem}: clipped Name label"
            if step == "4-retap" and not any(
                node.get("class") == "android.widget.EditText" and
                node.get("text") == DRAFTS["custom-view"] and node.get("focused") == "true"
                for node in tree.iter("node")
            ):
                yield f"{stem}: Name did not regain focus"
        except ValueError as error:
            yield f"{stem}: {error}"
    read(base + "/events.json")


def resumed_edit_checks(read, device):
    stem = f"{device}/keyboard/4b-typed"
    state = json.loads(read(stem + ".json"))
    retap = json.loads(read(f"{device}/keyboard/4-retap.json"))
    tree = ElementTree.fromstring(read(stem + ".xml"))
    read(stem + ".png")
    if not state["ime"] or state["pid"] != retap["pid"]:
        yield f"{stem}: keyboard or process changed while typing"
    # End, Left x3 and Q must insert at the midpoint, even within one frame.
    value = next((node.get("text", "") for node in tree.iter("node")
                  if node.get("class") == "android.widget.EditText" and node.get("focused") == "true"), "")
    if "Q" not in value or value.replace("Q", "", 1) != DRAFTS["custom-view"]:
        yield f"{stem}: Name did not accept the edit"
    elif value != "TraQvel":
        yield f"{stem}: wrong insertion point, observed {value!r} instead of 'TraQvel'"


def verify(archive, sheets, draft_only=False):
    hashes = {}
    for line in archive.read("SHA256SUMS").decode().splitlines():
        digest, path = line.split("  ", 1)
        hashes[path] = digest

    def read(name):
        data = archive.read(name)
        if sha256(data).hexdigest() != hashes[name]:
            raise ValueError(f"checksum mismatch for {name}")
        return data

    def video_check(device, scene):
        base = f"{device}/{scene}"
        video = read(base + "/raw.mp4")
        if sheets:
            with TemporaryDirectory() as temp:
                clip = Path(temp) / "raw.mp4"
                clip.write_bytes(video)
                frames = contact_sheet(clip, sheets / f"{device}-{scene}.jpg")
            print(f"{base}: {frames} frames")

    has_keyboard = any("/keyboard/" in path for path in archive.namelist())
    for device in DPI:
        for scene in (("custom-view",) if draft_only else ("player", "library", *DRAFTS)):
            base = f"{device}/{scene}"
            trees, states = [], []
            for step in STEPS:
                stem = f"{base}/{step}"
                state = json.loads(read(stem + ".json"))
                states.append(state)
                tree = ElementTree.fromstring(read(stem + ".xml"))
                trees.append(tree)
                with Image.open(BytesIO(read(stem + ".png"))) as image:
                    if image.size != (state["w"], state["h"]) or (image.width > image.height) != ("landscape" in step):
                        yield f"{stem}: wrong size or orientation"
                if scene in DRAFTS and (not state["ime"] or state["edit"] != [[DRAFTS[scene], True]]):
                    yield f"{stem}: draft, keyboard or focus changed"
                if scene == "library":
                    counts = [n.get("text") for n in tree.iter("node") if re.fullmatch(r"\d+ Episodes", n.get("text", ""))]
                    if "5 Episodes" not in counts or "0 Episodes" in counts or state["ime"]:
                        yield f"{stem}: expected five Episodes and an inactive search"
            if not states[0]["pid"] or len({s["pid"] for s in states}) != 1:
                yield f"{base}: process changed"
            try:
                if scene in DRAFTS:
                    for failure in editor_checks(scene, device, trees):
                        yield f"{base}: {failure}"
                if scene == "player":
                    for failure in player_checks(trees):
                        yield f"{base}: {failure}"
            except ValueError as error:
                yield f"{base}: {error}"
            events = json.loads(read(base + "/events.json"))
            if [event[:2] for event in events] != [[2, states[1]["rotation"]], [3, states[2]["rotation"]]]:
                yield f"{base}: missing or mismatched turn"
            read(base + "/screenrecord.log")
            video_check(device, scene)
        if has_keyboard or draft_only:
            yield from keyboard_checks(read, device)
            if draft_only:
                yield from resumed_edit_checks(read, device)
            video_check(device, "keyboard")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--draft-only", action="store_true", help="check the four New View rotation and typing runs")
    parser.add_argument("--sheets", type=Path, help="decode every recording with FFmpeg for visual review")
    args = parser.parse_args()
    if args.sheets:
        args.sheets.mkdir(parents=True, exist_ok=True)
    with ZipFile(args.archive) as archive:
        failures = list(verify(archive, args.sheets, args.draft_only))
        keyboard = " and 4 keyboard runs" if "phone/keyboard/raw.mp4" in archive.namelist() else ""
    if failures:
        sys.exit("\n".join(failures))
    print(f"{4 if args.draft_only else 20} rotation runs{keyboard} passed checkpoint checks. Review intermediate frames separately.")
