# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==2.4.6", "scipy==1.17.1"]
# ///
"""Compare the Android shared renderer with Sonic on renders from one Gradle test.

Usage: android_renderer.py RECORDINGS RENDERS. The first holds recording-N.wav and
the second what SharedRendererRecordingTest wrote. Both are private and stay under
test-results/. See docs/performance/android-shared-renderer.md.
"""

import csv
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

from speech import FRAME, LOW, frames, low, measure, stereo_wav
from speed import table

ENGINES = ("sonic", "shared")
SPEEDS = (1.0, 1.5, 2.0, 2.5)
REACH = LOW * 6 // 10  # 600 ms each way
METRICS = {
    "length_error_ms": "Length error, ms",
    "similarity": "Similarity",
    "pitch_over_50_pct": "Pitch off by over 50 cents, %",
    "bursts_weak_pct": "Bursts over 6 dB weaker, %",
    "clicks": "Spikes",
    "dropouts": "Dropouts",
}


def render(path):
    return np.fromfile(path, "<i2").reshape(-1, 2) / 32768


def clock_errors(source, out, reports):
    """Reported minus heard source time in seconds, for each clearly matched 30 ms."""
    starts = np.arange(0, len(out) - FRAME, LOW // 20)
    body = frames(out, starts, FRAME)
    keep = np.sqrt((body**2).mean(axis=1)) > np.sqrt((source**2).mean()) / 3
    found = []
    padded = np.pad(source, (REACH, REACH + FRAME))
    for start, wave in zip(starts[keep], body[keep], strict=True):
        middle = (start + FRAME / 2) / LOW
        said = np.interp(middle, *reports)
        first = int(np.clip(round(said * LOW - FRAME / 2), 0, len(source) - FRAME))
        area = padded[first : first + 2 * REACH + FRAME]
        dots = np.fft.irfft(
            np.fft.rfft(area, 20480) * np.conj(np.fft.rfft(wave, 20480))
        )
        power = np.concatenate(([0], np.cumsum(area**2)))
        energy = (power[FRAME:] - power[:-FRAME])[: 2 * REACH + 1]
        scores = dots[: 2 * REACH + 1] / np.sqrt(
            np.maximum(energy * (wave**2).sum(), 1e-12)
        )
        best = int(scores.argmax())
        if scores[best] > 0.9:
            found.append(said - (first - REACH + best + FRAME / 2) / LOW)
    return np.array(found)


def job(item):
    source, path, speed = item
    pcm, out = stereo_wav(source), render(path)
    with open(path.with_suffix(".csv")) as f:
        rows = np.array([[float(v) for v in row] for row in csv.reader(f)])
    # The sink reports before it plays each step, so a frame can repeat. Keep the last.
    at, last = np.unique(rows[::-1, 0], return_index=True)
    reports = (at / 48_000, rows[::-1, 1][last])
    result = {"clock": np.abs(clock_errors(low(pcm), low(out), reports)) * 1000}
    if speed:
        result |= measure(pcm, out, speed)
    return result


def summary(speed, engine, results):
    pooled = np.concatenate([r["clock"] for r in results])
    p95 = np.percentile(pooled, 95)
    far = f"{(pooled > 50).mean() * 100:.1f}%"
    return [speed, engine, len(pooled), f"{np.median(pooled):.0f}", f"{p95:.0f}", far]


def main():
    recordings, renders = map(Path, sys.argv[1:])
    clips = sorted(p.stem for p in recordings.glob("recording-*.wav"))
    groups = [
        (trim, f"{s:g}×", s, f"{s}-{trim}")
        for trim in ("Off", "Balanced")
        for s in SPEEDS
    ]
    groups.append(("Balanced", "Changing", None, "changes"))
    jobs = {
        (clip, name, engine): (
            recordings / f"{clip}.wav",
            renders / f"{clip}-{name}-{engine}.s16",
            speed if trim == "Off" else None,
        )
        for trim, _, speed, name in groups
        for clip in clips
        for engine in ENGINES
    }
    with ProcessPoolExecutor(2) as pool:
        done = dict(zip(jobs, pool.map(job, jobs.values()), strict=True))
    clock, audio = {"Off": [], "Balanced": []}, []
    for trim, label, _, name in groups:
        for engine in ENGINES:
            results = [done[clip, name, engine] for clip in clips]
            clock[trim].append(summary(label, engine, results))
            if trim == "Off":
                means = [np.mean([r[m] for r in results]) for m in METRICS]
                audio.append([label, engine] + [f"{v:.2f}" for v in means])
    for trim, rows in clock.items():
        print(f"\nReported against heard source time, Trim Silence {trim}\n")
        print(
            table(
                ["Speed", "Engine", "Frames", "Median, ms", "p95, ms", "Over 50 ms"],
                rows,
            )
        )
    print("\nAudio, Trim Silence Off\n")
    print(table(["Speed", "Engine", *METRICS.values()], audio))


if __name__ == "__main__":
    main()
