"""Metric tests on signals with known faults. No engine, tool or recording."""

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import numpy as np
import speed
from verify import RATE


def stereo(x):
    return np.column_stack((x, x / 2))


class SpeedTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.source = speed.fixtures()

    def test_fingerprint_tracks_the_scaler_in_both_source_layouts(self):
        with TemporaryDirectory() as tmp, patch.object(speed, "run"):
            root = Path(tmp)
            playback = root / "packages/core/src/playback"
            playback.mkdir(parents=True)
            for name in ("time_scale.rs", "decoder.rs", "engine.rs"):
                (playback / name).write_text(name)
            original = speed.Rust(tmp, root).version
            scaler = root / "packages/audio/src/time_scale.rs"
            scaler.parent.mkdir(parents=True)
            (playback / "time_scale.rs").rename(scaler)
            (playback / "time_scale.rs").write_text("pub use podlist_audio::WsolaTimeScaler;")
            self.assertEqual(original, speed.Rust(tmp, root).version)
            scaler.write_text("updated implementation")
            self.assertNotEqual(original, speed.Rust(tmp, root).version)

    def test_unchanged_input_is_clean(self):
        for tone in speed.tone_metrics(stereo(self.source["tones"]), 1).values():
            self.assertAlmostEqual(tone["cents"], 0, places=2)
            self.assertAlmostEqual(tone["step_ratio"], 1, places=2)
            self.assertLess(tone["sidebands_db"], -80)
            self.assertEqual(tone["silence_ms"], 0)
        sweep = speed.sweep_metrics(self.source["sweep"], 1)
        self.assertEqual(sweep["duration_error_ms"], 0)
        self.assertAlmostEqual(sweep["source_offset_ms"], 0, places=1)
        self.assertLess(speed.voice_metrics(self.source["voice"], 1, 0)["p95_cents"], 1)

    def test_pitch_shift_is_not_hidden_by_octaves(self):
        for rate in (1.5, 2.0, 2.5):
            shifted = speed.controls(self.source["voice"], rate)["Control: resampled"]
            cents = speed.voice_metrics(shifted[:, 0], rate, 0)["median_cents"]
            self.assertAlmostEqual(cents, 1200 * np.log2(rate), delta=2)

    def test_offset_and_rate_are_separate(self):
        late = np.concatenate((np.zeros(RATE // 50), self.source["sweep"]))
        moved = speed.sweep_metrics(late, 1)
        self.assertAlmostEqual(moved["source_offset_ms"], -20, delta=0.5)
        self.assertAlmostEqual(moved["rate_error_pct"], 0, places=2)
        self.assertAlmostEqual(moved["duration_error_ms"], 20)

    def test_splice_dip_and_gap_are_reported(self):
        tone = self.source["steady"][:RATE].copy()
        cut = np.delete(tone, slice(10_000, 10_109))  # half a period
        self.assertGreater(speed.continuity(stereo(cut), 220)["step_ratio"], 5)
        tone[20_000:20_480] = 0
        gap = speed.continuity(stereo(tone), 220)
        self.assertAlmostEqual(gap["silence_ms"], 10, delta=0.1)
        self.assertLess(gap["dip_db"], -2)

    def test_lost_and_repeated_clicks(self):
        x = self.source["clicks"].copy()
        first, second = (round(t * RATE) for t in speed.click_times()[:2])
        x[first : first + 400] = 0
        x[second + 960 : second + 1360] = x[second : second + 400]
        result = speed.click_metrics(x, 1)
        self.assertEqual(
            (result["missing"], result["repeated"], result["stray"]), (1, 1, 0)
        )

    def test_change_delay_and_seek_position(self):
        t = np.arange(3 * RATE) / RATE
        # Pitch stays at the source's own, as a perfect engine would keep it.
        bend = np.where(t < 1.05, t, 1.05 + (t - 1.05) * 2)
        hz = speed.SWEEP[0] + speed.SWEEP[1] * bend
        changed = stereo(speed.LEVEL * np.sin(2 * np.pi * np.cumsum(hz) / RATE))
        marks = [{"frame": RATE, "speed": 2.0}]
        row = speed.change_metrics(changed, stereo(self.source["steady"]), marks, marks)
        self.assertAlmostEqual(row[0]["delay_ms"], 50, delta=1)

        hz = speed.SWEEP[0] + speed.SWEEP[1] * (4 + (t - 0.02) * speed.SEEK_SPEED)
        landed = stereo(speed.LEVEL * np.sin(2 * np.pi * np.cumsum(hz) / RATE))
        marks = [{"frame": 0, "target": 4, "position": 4, "ms": 1}]
        self.assertAlmostEqual(
            speed.seek_metrics(landed, marks)[0]["target_heard_ms"], 20, delta=1
        )


if __name__ == "__main__":
    unittest.main()
