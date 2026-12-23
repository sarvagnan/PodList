"""Speech metric tests on signals with known faults. No engine or recording."""

import csv
import json
import tempfile
import unittest
import wave
from pathlib import Path

import numpy as np
import speech
import speed
from verify import RATE


class SpeechTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        voice = speed.fixtures()["voice"]
        cls.source = np.column_stack((voice, voice / 2))

    def test_unchanged_input_is_clean(self):
        m = speech.measure(self.source, self.source, 1)
        self.assertAlmostEqual(m["offset_ms"], 0, places=2)
        self.assertLess(m["pitch_p95_cents"], 0.01)
        self.assertGreater(m["similarity_p10"], 0.999)
        self.assertEqual((m["clicks"], m["dropouts"], m["bursts_weak_pct"]), (0, 0, 0))
        self.assertGreater(m["bursts"], 5)

    def test_known_faults_are_reported(self):
        for rate in (1.5, 2.0, 2.5):
            made = speech.controls(self.source, rate)
            shifted = speech.measure(self.source, made["Control: resampled"], rate)
            self.assertAlmostEqual(
                shifted["pitch_median_cents"], 1200 * np.log2(rate), delta=20
            )
            cut = speech.measure(self.source, made["Control: hard cuts"], rate)
            self.assertGreater(cut["clicks"], 10)
        gaps = speech.controls(self.source, 1)["Control: gaps"]
        m = speech.measure(self.source, gaps, 1)
        self.assertGreater(m["dropouts"], 5)

    def test_only_added_silence_counts_as_a_gap(self):
        x = self.source.copy()
        x[RATE : RATE + 4800] = 0  # the recording's own silence
        out = x.copy()
        out[round(2.2 * RATE) : round(2.21 * RATE)] = 0
        self.assertEqual(speech.gaps(x, x, 1), [])
        self.assertEqual(speech.gaps(x, out, 1), [(2.2, 10.0)])

    def test_offset_is_measured_in_source_time(self):
        late = np.concatenate((np.zeros((RATE // 50, 2)), self.source))
        m = speech.measure(self.source, late, 1)
        self.assertAlmostEqual(m["offset_ms"], -20, delta=0.5)
        self.assertAlmostEqual(m["length_error_ms"], 20)

    def test_missing_burst_is_reported(self):
        x = self.source.copy()
        whole = speech.measure(self.source, x, 1)
        x[round(2.38 * RATE) : round(2.45 * RATE)] = 0
        cut = speech.measure(self.source, x, 1)
        self.assertGreater(cut["bursts_weak_pct"], whole["bursts_weak_pct"])

    def test_word_errors(self):
        a = speech.words("The birch canoe, it's fine. [Music]")
        self.assertEqual(a, ["the", "birch", "canoe", "it's", "fine"])
        self.assertEqual(speech.word_errors(a, a), 0)
        self.assertEqual(speech.word_errors(a, ["the", "canoe", "was", "fine"]), 2)
        self.assertEqual(speech.word_errors(a, []), 5)

    def test_listening_rejects_a_single_frame_or_identically_silent_clips(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            with self.assertRaisesRegex(ValueError, "stereo excerpt"):
                speech.blind(folder, 1, {"one": self.source[0]}, RATE)
            silent = np.zeros((RATE, 2))
            with self.assertRaisesRegex(RuntimeError, "LUFS target"):
                speech.blind(folder, 1, {"one": silent, "two": silent}, RATE)

    def test_listening_set_is_level_matched_and_keeps_its_key_apart(self):
        clip = np.tile(self.source, (2, 1))
        renders = {
            name: {
                ("one", s): [clip[: round(len(clip) / s) + extra] * gain]
                for s in speech.SPEEDS
            }
            for name, gain, extra in (
                ("a", 1, 0),
                ("b", 0.5, 900),
                ("c", 0.8, -900),
                ("d", 1, 9),
            )
        }
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            count, span = speech.listening(folder, renders, {"one": clip})
            self.assertEqual(count, 4)
            self.assertLessEqual(span, 0.2)
            key = json.loads((folder / "key/reveal.json").read_text())
            for number, trial in key.items():
                self.assertEqual({trial[x] for x in "ABCD"}, set("abcd"))
                sizes = set()
                for letter in "ABCD":
                    path = folder / f"blind/{int(number):02}-{letter}.wav"
                    with wave.open(str(path)) as f:
                        sizes.add(f.getnframes())
                self.assertEqual(len(sizes), 1)
            self.assertFalse(list((folder / "blind").glob("*.json")))
            with (folder / "blind/ratings.csv").open() as f:
                self.assertEqual(len(list(csv.reader(f))), 5)


if __name__ == "__main__":
    unittest.main()
