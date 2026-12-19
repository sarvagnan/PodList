"""Summarize a complete offline comparison without printing the blind key."""

import argparse
import csv
import json
import statistics
import wave
from collections import Counter
from pathlib import Path

METRICS = (
    "lufs",
    "peak_dbtp",
    "seek_mean_db",
    "opening_gain_db",
    "step_p95_db",
    "pre_break_change_db",
    "residual_db",
    "visqol_audio",
    "cdpam_x1000",
    "lsd_db",
    "magnitude_nmr_db",
    "voice_lsd_db",
    "treble_lsd_db",
    "treble_loss_pct",
)
ENGINES = ("online", "downloaded")


def summarize(folder):
    report = json.loads((folder / "reveal.json").read_text())
    trials = report["trials"]
    if not trials or Counter((t["clip"], t["condition"]) for t in trials) != Counter(
        (i, kind)
        for i in range(1, len(trials) // 2 + 1)
        for kind in ("original", "uneven")
    ):
        raise ValueError("Expected one original and one uneven trial per clip")
    with (folder / "ratings.csv").open(newline="") as fp:
        votes = list(csv.reader(fp))[1:]
    pairs = set(range(1, len(trials) + 1))
    if Counter((row[0], int(row[1])) for row in votes) != Counter(
        (mode, n) for mode in ("natural", "matched") for n in pairs
    ):
        raise ValueError("Missing or duplicate ratings rows")
    for trial in trials:
        for engine in ENGINES:
            row = trial[engine]
            errors = row["seek_errors_db"]
            if (
                len(errors) != len(report["seek_frames"])
                or abs(statistics.mean(errors) - row["seek_mean_db"]) > 1e-8
                or max(errors) != row["seek_max_db"]
            ):
                raise ValueError("Inconsistent seek results")
        left, right = trial["matched"]["levels"]
        if abs(left[0] - right[0]) > 0.2 or max(left[1], right[1]) > -1:
            raise ValueError("Invalid matched levels")
    for mode in ("natural", "matched"):
        rows = {t[mode]["pair"]: t[mode] for t in trials}
        if set(rows) != pairs or Counter(v["A"] for v in rows.values()) != Counter(
            dict.fromkeys(ENGINES, len(trials) // 2)
        ):
            raise ValueError("Missing or unbalanced pairs")
        playlist = (folder / mode / "listen.m3u8").read_text().splitlines()
        if playlist != sorted(name for v in rows.values() for name in v["files"]):
            raise ValueError("Incomplete playlist")
        for name in playlist:
            with wave.open(str(folder / mode / name)) as wav:
                if (
                    wav.getnchannels(),
                    wav.getsampwidth(),
                    wav.getframerate(),
                    wav.getnframes(),
                ) != (2, 2, report["rate"], 24 * report["rate"]):
                    raise ValueError("Wrong listening format")
                if len(wav.readframes(wav.getnframes())) != 4 * wav.getnframes():
                    raise ValueError("Truncated listening file")
        choices = Counter()
        for block, n, choice, *_ in votes:
            if block != mode or not choice.strip():
                continue
            winner = choice.strip().upper()
            if winner not in ("A", "B", "TIE"):
                raise ValueError("Use A, B or tie")
            a = rows[int(n)]["A"]
            b = next(e for e in ENGINES if e != a)
            choices[{"A": a, "B": b, "TIE": "tie"}[winner]] += 1
        if choices.total() == len(rows):
            print(mode, dict(choices))
        else:
            print(mode, choices.total(), "of", len(rows), "rated")
    for kind in ("original", "uneven"):
        group = [t for t in trials if t["condition"] == kind]
        print(f"\n{kind}, {len(group)} clips, means except maxima")
        print(f"{'metric':23} {'online':>12} {'downloaded':>12}")
        for key in (*METRICS, "seek_max_db", "max_dbtp"):
            values = []
            for engine in ENGINES:
                field = "peak_dbtp" if key == "max_dbtp" else key
                cells = [
                    t[engine][field] for t in group if t[engine].get(field) is not None
                ]
                aggregate = (
                    max if key in ("seek_max_db", "max_dbtp") else statistics.mean
                )
                suffix = "" if len(cells) == len(group) else f" ({len(cells)})"
                values.append(f"{aggregate(cells):.4f}{suffix}" if cells else "N/A")
            print(f"{key:23} {values[0]:>12} {values[1]:>12}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    summarize(parser.parse_args().folder)
