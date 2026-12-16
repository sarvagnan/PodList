"""Small synthetic checks for the evidence selection rules."""

import csv
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import verify


class EvidenceTests(unittest.TestCase):
    def test_flat_references_cannot_replace_platform_checks(self):
        paths = {control for _, _, control, _ in verify.REFERENCES}
        with self.assertRaisesRegex(ValueError, "07-1-tabletop"):
            verify.check_platform("fold", paths)
        paths.update({
            "light/00-start", "large/02-f4-02-expanded", "editing/23-f6-02-draft",
            "editing/24-f6-03-rotated", "editing/25-f6-04-restored",
            "lifecycle/02-f9-02-draft", "lifecycle/03-f9-03-reopen",
            "behaviour/03-rotated", "behaviour/07-rotated",
        })
        with self.assertRaisesRegex(ValueError, "F7"):
            verify.check_platform("phone", paths)
        verify.check_platform("phone", paths | {"repeat/04-f7-03-ctrl-a"})
        paths.add("probes/03-f7-03-ctrl-a")
        verify.check_platform("phone", paths)
        with self.assertRaisesRegex(ValueError, "11-right"):
            verify.check_platform("tablet", paths)

    def test_bounds_and_duplicate_label_fallback(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "dark").mkdir()
            (root / "control.xml").write_text(
                '<node package="app.podlist" text="Play" bounds="[0,0][80,80]"/>'
            )
            for offset, count, expected in [
                (4, 1, set()),
                (5, 1, {("dark", "player")}),
                (0, 2, {("dark", "player")}),
                (0, 0, {("dark", "player")}),
            ]:
                with self.subTest(offset=offset, count=count):
                    item = {
                        "text": "Play",
                        "shown": True,
                        "bounds": [0, offset, 80, 80 + offset],
                    }
                    (root / "dark/15-expanded.json").write_text(
                        json.dumps([item] * count)
                    )
                    refs = [("player", "dark/15-expanded", "control", ["Play"])]
                    with patch.object(verify, "REFERENCES", refs):
                        flags = verify.compare(
                            "tablet", root, root, csv.writer(io.StringIO())
                        )
                        self.assertEqual(flags, expected)

    def test_labels_must_match_across_runtimes(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "light").mkdir()
            for sim, emulator, expected in [
                ("Resume", "Resume", set()),
                ("Resume", "Play now", {("light", "library")}),
                ("Play now", "Resume", {("light", "library")}),
                ("Play Now", "Play Now", set()),
                ("Play now", "Play now", set()),
                ("Play Now", "Play now", {("light", "library")}),
                ("Play now", "Play Now", {("light", "library")}),
                ("Minutes", "Minutes", set()),
                ("Minutes", "Custom duration (minutes)", {("light", "player")}),
                ("Custom duration (minutes)", "Minutes", {("light", "player")}),
                ("Duration (minutes)", "Duration (minutes)", set()),
                ("Custom duration (minutes)", "Custom duration (minutes)", set()),
                ("Duration (minutes)", "Custom duration (minutes)", {("light", "player")}),
                ("Custom duration (minutes)", "Duration (minutes)", {("light", "player")}),
            ]:
                with self.subTest(sim=sim, emulator=emulator):
                    if "minutes" in sim.lower():
                        flow, screen, label = "player", "light/16-sleep", "Minutes"
                    else:
                        flow, screen, label = "library", "light/32-episode", "Resume"
                    refs = [(flow, screen, "control", [label])]
                    (root / "control.xml").write_text(
                        f'<node package="app.podlist" text="{emulator}" bounds="[0,0][80,80]"/>'
                    )
                    (root / f"{screen}.json").write_text(json.dumps([
                        {"text": sim, "shown": True, "bounds": [0, 0, 80, 80]}
                    ]))
                    with patch.object(verify, "REFERENCES", refs):
                        flags = verify.compare("tablet", root, root, csv.writer(io.StringIO()))
                        self.assertEqual(flags, expected)

    def test_equivalent_flows_use_the_same_key(self):
        for flow, sim, avd, _ in verify.REFERENCES:
            with self.subTest(sim=sim):
                key = (sim.split("/")[0], flow)
                self.assertEqual(verify.flow_for(Path(sim)), key)
                self.assertEqual(verify.emulator_flow(Path(avd)), key)
        for mode in ("editing", "behaviour", "probes", "lifecycle", "large", "repeat"):
            self.assertEqual(verify.emulator_flow(Path(mode, "01-first")), (mode, mode))

    def test_changed_input_invalidates_manifest(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            apk = root / "app.apk"
            apk.write_bytes(b"first")
            manifest = root / "manifest"
            manifest.write_text(verify.digest(apk) + "  app.apk\n")
            self.assertEqual(verify.check_manifest(manifest, root), {apk.resolve()})
            apk.write_bytes(b"second")
            with self.assertRaises(ValueError):
                verify.check_manifest(manifest, root)

    def test_light_tour_uses_each_runtimes_player_boundaries(self):
        for sim, emulator, flow in [
            ("14-paused", "12b-f1-paused", "playlist"),
            ("15-expanded", "13-f1-04-expanded", "player"),
            ("20-mini", "19-f1-10-mini", "player"),
            ("12-actions", "20-actions", "playlist"),
            ("30-library", "30-f2-01-library", "library"),
        ]:
            with self.subTest(emulator=emulator):
                key = ("light", flow)
                self.assertEqual(verify.flow_for(Path("light", sim)), key)
                self.assertEqual(verify.emulator_flow(Path("light", emulator)), key)


if __name__ == "__main__":
    unittest.main()
