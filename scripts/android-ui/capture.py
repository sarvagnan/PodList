"""Capture PodList's settled visual flows. Run after start.py on the same host."""

import json
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from start import CLI, PROFILES


def labels(obj):
    if isinstance(obj, list):
        for item in obj:
            yield from labels(item)
    elif isinstance(obj, dict):
        text = obj.get("text") or obj.get("desc")
        if text and obj.get("shown"):
            yield text, obj["bounds"]
        for item in obj.values():
            yield from labels(item)


class Tour:
    def __init__(self, target):
        self.target = target
        self.root = Path("sim") / target
        self.tree = None

    def command(self, *args):
        return subprocess.check_output(
            CLI + list(map(str, args)), text=True, timeout=25
        )

    def ctl(self, *args):
        return self.command("ctl", self.target, *args)

    def read(self):
        self.tree = json.loads(self.ctl("dump-views"))
        if not any("app.podlist/" in w["name"] for w in self.tree["windows"]):
            raise RuntimeError("PodList lost foreground")

    def find(self, pattern):
        for _ in range(6):
            if self.tree is None:
                self.read()
            matches = [
                box for name, box in labels(self.tree) if re.search(pattern, name)
            ]
            if matches:
                return matches
            time.sleep(0.5)
            self.tree = None
        self.read()
        raise RuntimeError((self.target, pattern, list(labels(self.tree))[:30]))

    def save(self, step, expected):
        self.find(expected)
        base = self.root / self.mode / step
        base.parent.mkdir(exist_ok=True)
        if base.with_suffix(".png").exists():
            raise FileExistsError(base)
        self.command("screenshot", self.target, base.with_suffix(".png"))
        base.with_suffix(".json").write_text(json.dumps(self.tree))
        print(base, flush=True)

    def act(self, *args):
        self.ctl(*args)
        self.tree = None
        time.sleep(0.8)

    def tap(self, name, index=0):
        l, t, r, b = self.find(name)[index]
        self.act("input", "tap", (l + r) // 2, (t + b) // 2)

    def setup(self):
        self.mode = "setup"
        self.save("01-welcome", "^Connect to a server$")
        self.tap("^Connect to a server$")
        self.save("02-server", "Server address")
        self.tap("Server address")
        self.act("input", "text", (self.root / "origin.txt").read_text())
        self.tap("^Check and connect$")
        self.save("03-first", "^Now Playing: Market Hours")

    def playlist(self):
        self.tap("^Playlists$")
        self.save("10-playlists", "^Default$")
        self.tap("^Default$")
        self.save("11-queue", "^Play from here$")
        # Swipe within the first Entry, clear of the handle and the system edges.
        _, top, handle, bottom = self.find("^Drag to reorder Entry$")[0]
        play = self.find("^Play from here$")[0][0]
        y = (top + bottom) // 2
        distance = 130 * PROFILES[self.target][3] // 160  # Partial swipe in dp, never a full removal.
        self.act("input", "swipe", play - 8, y, max(handle + 8, play - 8 - distance), y, 300)
        self.save("12-actions", "Remove from this Playlist")
        self.act("back")
        self.save("13-return", "^Play from here$")
        if self.mode == "light":
            self.tap("^Play from here$")
            self.find("^Pause$")
            self.tap("^Pause$")
        self.save("14-paused", "^Now Playing: Deep Field")

    def player(self):
        self.tap("^Now Playing:")
        self.save("15-expanded", "^Collapse Now Playing$")
        self.tap("^Sleep,")
        self.save("16-sleep", "^Start timer$")
        self.act("back")
        self.save("17-return", "^Collapse Now Playing$")
        self.tap("^Entries,")
        self.save("18-entries", "^Switch Playlist$")
        self.act("back")
        self.save("19-player", "^Sleep,")
        self.tap("^Collapse Now Playing$")
        self.save("20-mini", "^Now Playing:")

    def library(self):
        self.tap("^Library$")
        self.save("30-library", "^Deep Field$")
        self.tap("^Deep Field$")
        self.save("31-podcast", "^Search Episodes")
        self.tap("^The quiet edge")
        self.save("32-episode", "^Show notes$")
        self.find("^Share Episode$")
        self.tap("^Add to a Playlist$")
        self.save("33-add-from-detail", "^Play [Ll]ast$")
        self.act("back")
        self.save("34-return", "^Show notes$")
        self.act("back")
        self.save("35-podcast", "^Search Episodes")
        self.tap("^Add to a Playlist$")
        self.save("36-add", "^Play [Ll]ast$")
        self.act("back")
        self.save("37-dismiss", "^Search Episodes")
        self.act("back")
        self.save("38-directory", "^Select Subscriptions$")

    def views(self):
        self.tap("^Views$")
        self.save("40-views", "^Under 30 minutes$")
        self.tap("^Under 30 minutes$")
        self.save("41-view", "^Inflation, explained")
        self.tap("^Add to a Playlist$")
        self.save("42-add", "^Play [Ll]ast$")
        self.act("back")
        self.save("43-return", "^Inflation, explained")
        self.act("back")
        self.save("44-views", "^New this week$")
        self.tap("^Settings$")
        self.settings()

    def scroll_settings(self, amount):
        x, y = (540, 1100) if self.target == "phone" else (1650, 900)
        self.act("input", "scroll", x, y, amount)

    def settings(self):
        if self.mode == "dark":
            # PodList restores the scroll position used to change Appearance.
            self.scroll_settings(35)
        self.save("50-settings", "^Playback [Ss]ettings$")
        self.act("back")
        self.save("51-return", "^New this week$")

    def dark(self):
        self.tap("^Settings$")
        self.find("^Playback [Ss]ettings$")
        self.scroll_settings(-35)
        self.tap("^Appearance$")
        self.tap("^Dark$")
        self.find("^Dark$")
        self.act("back")
        self.find("^New this week$")

    def run(self):
        self.setup()
        for self.mode in ("light", "dark"):
            if self.mode == "dark":
                self.dark()
            self.save("00-start", "^New this week$")
            self.playlist()
            self.player()
            self.library()
            self.views()
        (self.root / "complete").touch()


if __name__ == "__main__":
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(lambda name: Tour(name).run(), sys.argv[1:] or PROFILES))
