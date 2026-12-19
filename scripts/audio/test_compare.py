"""Metric sanity tests without loading the perceptual models or private recordings."""

import tempfile
import unittest
from pathlib import Path

import numpy as np
from compare import gain_stats, residual_db
from perceptual import MAX_LAG, align, bark, cdpam_weights
from verify import RATE


class QualityTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        signal = np.random.default_rng(12).normal(0, 0.04, 24 * RATE)
        cls.source = np.column_stack((signal, -signal))

    def test_opposite_channels_and_negative_lag(self):
        x, y, fit = align(self.source, np.roll(self.source * 0.125, -331, axis=0))
        self.assertEqual(fit["lag_samples"], -331)
        self.assertAlmostEqual(fit["stereo_gain"], 8)
        self.assertLess(residual_db(x, y), -120)
        self.assertAlmostEqual(bark(x, y)["lsd_db"], 0)

    def test_reject_unrelated_or_missing_audio(self):
        for candidate in [
            np.zeros_like(self.source),
            self.source[:-1],
            np.roll(self.source, MAX_LAG + 100, axis=0),
        ]:
            with self.assertRaises(ValueError):
                align(self.source, candidate)

    def test_gain_does_not_hide_a_stereo_fault(self):
        x, y, fit = align(self.source, self.source * [1, 0.1])
        self.assertEqual(fit["lag_samples"], 0)
        self.assertGreater(residual_db(x, y), -10)

    def test_gain_change_excludes_silence(self):
        source = self.source.copy()
        source[RATE : 2 * RATE] = 0
        out = source.copy()
        out[:RATE] *= 0.1
        out[7 * RATE :] *= 0.5
        metrics = gain_stats(source, out)
        self.assertAlmostEqual(metrics["step_max_db"], 6.0206, places=4)
        self.assertAlmostEqual(metrics["pre_break_change_db"], -6.0206, places=4)
        self.assertAlmostEqual(metrics["opening_gain_db"], -20)

    def test_reject_changed_weights(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "untrusted.pth"
            path.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "Unexpected CDPAM"):
                cdpam_weights(path)


if __name__ == "__main__":
    unittest.main()
