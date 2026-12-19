# /// script
# requires-python = "==3.11.*"
# dependencies = [
#   "numpy==2.4.6", "scipy==1.17.1", "soundfile==0.14.0", "soxr==1.2.0",
#   "visqol-python==3.8.0", "cdpam==0.0.6", "torch==2.8.0",
#   "librosa==0.11.0", "resampy==0.4.3",
# ]
# ///
"""Compare native online and downloaded normalization on local 24-second excerpts."""

import argparse
import csv
import hashlib
import json
import random
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from buffered import SEEKS, seek_error
from downloaded import analyze, mapped
from perceptual import Models, align, bark
from quality import RESULTS, decode, save_pcm, uneven_levels
from verify import RATE, build, meter, render


def stereo(pcm):
    return np.frombuffer(pcm, dtype="f").reshape(-1, 2)


def gain_stats(source, output):
    """Unmatched, source-relative gain on audible windows. Don't bridge pauses."""

    def power(samples):
        return np.mean(
            samples.astype(float).reshape(-1, RATE // 10, 2) ** 2, axis=(1, 2)
        )

    x, y = power(source), power(output)
    gain = 10 * np.log10(np.maximum(y, 1e-12) / np.maximum(x, 1e-12))
    active = x > 1e-6
    steps = np.abs(np.diff(gain))[active[:-1] & active[1:]]
    if not len(steps):
        raise ValueError("No consecutive active 100 ms frames")

    def interval(i, j):
        valid = active[i:j]
        return float(gain[i:j][valid].mean()) if valid.any() else None

    early, late = interval(60, 70), interval(70, 80)
    return {
        "step_p95_db": float(np.percentile(steps, 95)),
        "step_max_db": float(steps.max()),
        "opening_gain_db": interval(0, 4),
        "pre_break_change_db": None if early is None or late is None else late - early,
    }


def residual_db(reference, matched):
    # Project out a varying common gain every 10 ms. Stereo imbalance and
    # waveform changes survive. Some deliberate fast gain changes do too.
    a, b = [v.reshape(-1, RATE // 100 * 2) for v in (reference, matched)]
    scale = (a * b).sum(axis=1) / np.maximum((a * a).sum(axis=1), 1e-20)
    error = b - a * scale[:, None]
    return float(10 * np.log10(max(1e-15, np.sum(error**2) / np.sum(b**2))))


def score(models, source, output):
    x, y, metrics = align(source, output)
    return {
        **metrics,
        **bark(x, y),
        **models.compare(x, y),
        "residual_db": residual_db(x, y),
    }


def controls(models):
    rng = np.random.default_rng(481)
    source = rng.normal(0, 0.05, (24 * RATE, 2))
    delayed = np.roll(source * 0.5, 173, axis=0)
    damaged = np.clip(source, -0.035, 0.035)
    clean = score(models, source, delayed)
    bad = score(models, source, damaged)
    if not (
        clean["lag_samples"] == 173
        and abs(clean["stereo_gain"] - 2) < 1e-6
        and clean["lsd_db"] < 1e-6
        and clean["residual_db"] < -120
        and clean["visqol_audio"] > bad["visqol_audio"]
        and clean["cdpam_x1000"] < bad["cdpam_x1000"]
        and bad["residual_db"] > -30
    ):
        raise ValueError(f"Reference control failed: {clean}, {bad}")
    return {"delayed_half_level": clean, "hard_clipped": bad}


def evaluate(lib, models, pcm):
    gains = analyze(lib, pcm)
    outputs = {}
    for label, process in (
        ("online", lambda samples, offset: render(lib, samples, frames=1024)[0]),
        ("downloaded", lambda samples, offset: mapped(lib, samples, gains, offset)),
    ):
        out = process(pcm, 0)
        loudness, peak = meter(out)
        if peak > -1:
            raise ValueError(f"{label} exceeds -1 dBTP ({peak})")
        errors = [
            seek_error(process(pcm[2 * f : 2 * f + RATE], f), out, f) for f in SEEKS
        ]
        metrics = dict(
            lufs=loudness,
            peak_dbtp=peak,
            seek_mean_db=float(np.mean(errors)),
            seek_max_db=max(errors),
            seek_errors_db=errors,
            **gain_stats(stereo(pcm), stereo(out)),
            **score(models, stereo(pcm), stereo(out)),
        )
        print(label, metrics, flush=True)
        outputs[label] = (out, metrics)
    return outputs


def pair(folder, number, outputs, first, matched):
    target = min(-20, *(m["lufs"] - m["peak_dbtp"] - 2 for _, m in outputs.values()))
    measurements = []
    files = []
    for letter, label in zip(
        "AB", sorted(outputs, key=lambda k: k != first), strict=True
    ):
        out, m = outputs[label]
        gain = 10 ** ((target - m["lufs"]) / 20) if matched else 1.0
        samples = np.rint(stereo(out) * gain * 32767)
        if np.max(np.abs(samples)) > 32767:
            raise ValueError("PCM conversion would clip")
        path = folder / f"{number:02}-{letter}.wav"
        save_pcm(path, samples.astype("<i2"))
        files.append(path.name)
        measurements.append(meter((samples / 32768).astype("<f4")))
    if max(p for _, p in measurements) > -1 or (
        matched and abs(measurements[0][0] - measurements[1][0]) > 0.2
    ):
        raise ValueError(f"Invalid listening levels: {measurements}")
    return files, measurements


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("recordings", type=Path, nargs="+")
    parser.add_argument("--offset", type=float, default=0)
    args = parser.parse_args()
    RESULTS.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="comparison-", dir=RESULTS))
    print(folder, flush=True)
    models = Models()
    report = {
        "rate": RATE,
        "cdpam_device": models.device,
        "offset_s": args.offset,
        "seek_frames": SEEKS,
        "ffmpeg": subprocess.check_output(
            ["ffmpeg", "-version"], text=True
        ).splitlines()[0],
        "controls": controls(models),
        "trials": [],
    }
    print(report["controls"], flush=True)
    rng = random.SystemRandom()
    conditions = [
        (i, kind)
        for i in range(len(args.recordings))
        for kind in ("original", "uneven")
    ]
    orders = {}
    for mode in ("natural", "matched"):
        (folder / mode).mkdir()
        order = conditions.copy()
        rng.shuffle(order)
        leading = ["online", "downloaded"] * len(args.recordings)
        rng.shuffle(leading)
        orders[mode] = {
            key: (i, first)
            for i, (key, first) in enumerate(zip(order, leading, strict=True), 1)
        }
    with tempfile.TemporaryDirectory() as temp:
        lib, _ = build(Path(temp))
        for i, path in enumerate(args.recordings):
            original = decode(path, args.offset)
            for kind, pcm in (
                ("original", original),
                ("uneven", uneven_levels(original)),
            ):
                print(i + 1, kind, flush=True)
                outputs = evaluate(lib, models, pcm)
                trial = dict(
                    clip=i + 1,
                    condition=kind,
                    pcm_sha256=hashlib.sha256(pcm).hexdigest(),
                    input_lufs=meter(pcm)[0],
                    **{label: m for label, (_, m) in outputs.items()},
                )
                for mode, order in orders.items():
                    n, first = order[i, kind]
                    files, levels = pair(
                        folder / mode, n, outputs, first, mode == "matched"
                    )
                    trial[mode] = {
                        "pair": n,
                        "A": first,
                        "files": files,
                        "levels": levels,
                    }
                report["trials"].append(trial)
                (folder / "reveal.json").write_text(
                    json.dumps(report, indent=2, allow_nan=False) + "\n"
                )
    with (folder / "ratings.csv").open("w", newline="") as fp:
        rows = csv.writer(fp)
        rows.writerow(
            [
                "mode",
                "pair",
                "preference (A/B/tie)",
                "pumping",
                "lost words",
                "distortion",
                "notes",
            ]
        )
        for mode in orders:
            files = sorted(p.name for p in (folder / mode).glob("*.wav"))
            (folder / mode / "listen.m3u8").write_text("\n".join(files) + "\n")
            for i in range(len(conditions)):
                rows.writerow([mode, i + 1, "", "", "", "", ""])
    print("Complete", folder)


if __name__ == "__main__":
    main()
