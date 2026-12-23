# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==2.4.6", "scipy==1.17.1"]
# ///
"""Measure the experimental browser renderer against the browser's own playback.

Everything is local and headless, and nothing opens an audio device. `--speech` takes a finished
folder of speech.py, whose excerpts and Chromium captures it reuses. See
docs/performance/browser-renderer.md.
"""

import argparse
import json
import subprocess
import tempfile
import wave
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import numpy as np
import speed as base
from quality import RESULTS
from scipy import signal
from speech import FAULTS, measure, stereo_wav
from speed import SPEEDS, stereo, table
from verify import RATE

MODULE = base.ROOT / "packages/web/src/platform/render.wasm"
STEP = 2**-26  # right channel of the ramp: the source frame, times this
CHANGES = [(3, 1.5), (7, 2.0), (12, 2.5), (18, 1.0), (21, 1.5)]
SEEKS = [30, 5.25, 20]
SEEK_SPEED = 1.5
FORMATS = {
    "MP3 128k, LAME header": ("cbr.mp3", ["-c:a", "libmp3lame", "-b:a", "128k"]),
    "MP3 128k, no header": (
        "bare.mp3",
        ["-c:a", "libmp3lame", "-b:a", "128k", "-write_xing", "0", "-id3v2_version", "0"],
    ),
    "MP3 VBR": ("vbr.mp3", ["-c:a", "libmp3lame", "-q:a", "4"]),
    "M4A AAC": ("aac.m4a", ["-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"]),
    "Ogg Opus": ("opus.ogg", ["-c:a", "libopus", "-b:a", "96k", "-ar", "48000"]),
    "WAV": ("plain.wav", ["-c:a", "pcm_s16le"]),
}  # fmt: skip


def job(file, rendered, **options):
    return {
        "browser": "chromium",
        "file": file,
        "rendered": rendered,
        "speed": 1,
        "start": 0,
        "stop": None,
        "changes": [],
        "seeks": [],
        "pauses": 0,
        "limit": 60_000,
        "far": None,
        "capture": False,
        "cost": False,
        "query": "",
        **options,
    }


def play(folder, jobs, lanes):
    """Play every job in real time and return its report, with `pcm` if it was recorded."""
    out = Path(tempfile.mkdtemp(prefix="run-", dir=folder))
    for i, item in enumerate(jobs):
        item["output"] = str(out / f"{i}.f32")
    path = out / "jobs.json"
    path.write_text(json.dumps({"jobs": jobs, "folder": str(folder), "lanes": lanes}))
    data = base.report("node", base.ENGINES / "render.mjs", path)
    for item, result in zip(jobs, data["results"], strict=True):
        if (saved := Path(item["output"])).exists():
            result["pcm"] = stereo(saved)
    return data["results"], data["assets"]


def encode(folder, source, name, args):
    base.run("ffmpeg", "-v", "error", "-nostdin", "-y", "-i", source, *args, folder / name)


def fixtures(folder):
    """A tone beside a ramp that numbers every frame, and noise in each format."""
    t = np.arange(45 * RATE)
    ramp = np.stack([0.3 * np.sin(2 * np.pi * 220 * t / RATE), (t + 1) * STEP], axis=1)
    raw = folder / "ramp.f32"
    ramp.astype("<f4").tofile(raw)
    base.run(
        *["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", RATE, "-ac", 2, "-i", raw],
        *["-c:a", "pcm_f32le", folder / "ramp.wav"],
    )
    # 44.1 kHz, as most Episodes are. Slow level changes make every moment distinct.
    rate = 44_100
    rng = np.random.default_rng(5)
    noise = signal.sosfilt(
        signal.butter(4, [200, 5000], "band", fs=rate, output="sos"), rng.normal(size=40 * rate)
    )
    pcm = np.round(noise / np.abs(noise).max() * 0.5 * 32767).astype("<i2")
    with wave.open(str(folder / "noise.wav"), "wb") as f:
        f.setparams((2, 2, rate, 0, "NONE", "uncompressed"))
        f.writeframes(np.repeat(pcm, 2).tobytes())
    with ThreadPoolExecutor(3) as pool:
        list(pool.map(lambda v: encode(folder, folder / "noise.wav", *v), FORMATS.values()))
    return pcm / 32768


# --- Analysis ----------------------------------------------------------------


def ramp_time(result):
    """The source second in every recorded frame, NaN where nothing played."""
    right = result["pcm"][:, 1]
    return np.where(right > 0, right / STEP / RATE, np.nan)


def clock_error(result):
    """`currentTime` minus what was in the recording then, in ms."""
    source = ramp_time(result)
    errors = []
    for frame, said in result["clock"]:
        i = round(frame) - result["first"]
        if 0 <= i < len(source) and not np.isnan(source[i]):
            errors.append((said - source[i]) * 1000)
    errors = np.array(errors)
    return {
        "samples": len(errors),
        "over_100_ms": int((np.abs(errors) > 100).sum()),
        "median": float(np.median(errors)),
        "p95": float(np.percentile(np.abs(errors), 95)),
        "worst": float(np.abs(errors).max()),
    }


def change_delays(result):
    """Where the old and new pace meet, after each request, and the largest step in the tone."""
    source, tone = ramp_time(result), result["pcm"][:, 0]
    normal = 0.3 * 2 * np.pi * 220 / RATE
    rows, speed = [], 1.0
    for frame, new in result["changes"]:
        i = round(frame) - result["first"]
        fits = []
        for a, b in ((i - RATE, i), (i + round(0.6 * RATE), i + round(1.6 * RATE))):
            x = np.arange(a, b)
            y = source[a:b]
            fits.append(np.polyfit((x[~np.isnan(y)] - i) / RATE, y[~np.isnan(y)], 1))
        (m1, c1), (m2, c2) = fits
        step = np.abs(np.diff(tone[i - 480 : i + RATE // 2])).max() / normal
        rows.append(
            {"from": speed, "to": new, "ms": float((c1 - c2) / (m2 - m1) * 1000), "step": float(step)}
        )
        speed = new
    return rows


def seek_delays(result):
    source = ramp_time(result)
    rows = []
    for frame, target in result["seeks"]:
        i = round(frame) - result["first"]
        near = i + np.flatnonzero(np.abs(source[i:] - target) < 0.3)[0]
        # Both paths fade in, which bends the ramp, so read the start off the audio after it.
        settled = near + RATE // 5
        start = near - np.flatnonzero(np.isnan(source[near:i:-1]))[:1]
        start = int(start[0]) if len(start) else near
        landed = source[settled] - (settled - start) / RATE * SEEK_SPEED - target
        rows.append(
            {"target": target, "ms": (start - i) / RATE * 1000, "landed_ms": float(landed) * 1000}
        )
    return rows


def pause_holes(result):
    """The silence and the source lost where playing resumes. Zeros before a pause don't count."""
    source = ramp_time(result)
    rows = []
    for frame in result["resumed"]:
        i = round(frame) - result["first"]
        near = source[max(0, i - RATE // 10) : i + RATE // 5]
        heard = np.flatnonzero(~np.isnan(near))
        rows.append(
            {
                "silent_ms": float(np.isnan(near[heard[0] : heard[-1]]).sum() / RATE * 1000),
                "source_jump_ms": float(np.abs(np.diff(near[heard])).max() * 1000),
            }
        )
    return rows


def content_offset(result, source):
    """Claimed Position minus the real one, by correlating the recording with the source."""
    rate = result["rate"]
    x = source if rate == 44_100 else signal.resample_poly(source, 160, 147)
    # Half a second, one second after the audio started.
    heard = np.flatnonzero(np.abs(result["pcm"][:, 0]) > 1e-4)[0]
    at = heard + rate
    said = [(f, s) for f, s in result["clock"] if f - result["first"] >= at - rate // 2]
    piece = result["pcm"][at : at + rate // 2, 0]
    frames = np.array([f - result["first"] for f, _ in said])
    # Position runs at 1x here, so every sample of the clock gives the same origin.
    claimed = float(np.median([s - f / rate for (_, s), f in zip(said, frames, strict=True)]))
    begin = max(0, round((claimed + at / rate - 1.5) * rate))
    area = x[begin : begin + 4 * rate]
    dots = signal.correlate(area, piece, "valid", "fft")
    k = int(dots.argmax())
    match = dots[k] / np.sqrt((piece**2).sum() * (area[k : k + len(piece)] ** 2).sum())
    return (claimed + at / rate - (begin + k) / rate) * 1000, float(match)


def longest_hole(pcm):
    """Digital silence in the first second, where a slow start of the renderer would show."""
    quiet = np.concatenate(([0], np.all(pcm[:RATE] == 0, axis=1), [0])).astype(int)
    edges = np.flatnonzero(np.diff(quiet)).reshape(-1, 2)
    return float(np.diff(edges, axis=1).max() / RATE * 1000) if len(edges) else 0.0


def trimmed(pcm, source, speed):
    """As speech.py does it: from the first sound, after the silence the source starts with."""
    heard = np.flatnonzero(np.abs(pcm).max(axis=1) > 1e-5)
    sounds = np.flatnonzero(np.abs(source).max(axis=1))
    lead = np.zeros((round(sounds[0] / speed), 2))
    return np.concatenate((lead, pcm[heard[0] : heard[-1] + 1]))


# --- Parts -------------------------------------------------------------------


def sound(folder, speech):
    names = sorted(p.stem for p in speech.glob("recording-*.wav"))
    sources = {n: stereo_wav(speech / f"{n}.wav") for n in names}
    for name, pcm in sources.items():
        (folder / f"{name}.wav").write_bytes((speech / f"{name}.wav").read_bytes())
        pcm.astype("<f4").tofile(folder / f"{name}.f32")
    keys = [(n, s) for s in SPEEDS for n in names]
    results, assets = play(
        folder, [job(f"{n}.wav", True, speed=s, capture=True) for n, s in keys], 8
    )
    items, checks, cost = [], [], {}
    for (name, speed), result in zip(keys, results, strict=True):
        if "pcm" not in result:
            raise RuntimeError(f"{name} {speed}x: {result}")
        out = folder / f"{name}-{speed:g}x-direct.f32"
        direct = base.report(
            "node", base.ENGINES / "render-direct.mjs", MODULE, speed, folder / f"{name}.f32", out
        )
        cost.setdefault(speed, []).append(direct["ms"] / (len(sources[name]) / RATE))
        expected, played = stereo(out), result["pcm"]
        first = np.flatnonzero(np.abs(played).max(axis=1))[0]
        lead = np.flatnonzero(np.abs(expected).max(axis=1))[0]
        same = played[first : first + len(expected) - lead]
        checks.append(
            {
                "clip": name,
                "speed": speed,
                "exact": bool(np.array_equal(same, expected[lead:])),
                "missed": result["missed"],
                "longest_hole_ms": longest_hole(played[first:]),
                "reasons": result["reasons"],
            }
        )
        items.append(("Shared renderer", name, speed, trimmed(played, sources[name], speed)))
        native = sorted((speech / "raw").glob(f"{name}-{speed:g}x-chromium-pass*.wav"))
        items += [("Chromium", name, speed, stereo_wav(p)) for p in native]
    with ProcessPoolExecutor(4) as pool:
        metrics = list(
            pool.map(
                measure,
                [sources[n] for _, n, _, _ in items],
                [p for *_, p in items],
                [s for _, _, s, _ in items],
            )
        )
    summary = {}
    for (path, _, speed, _), row in zip(items, metrics, strict=True):
        summary.setdefault((speed, path), []).append(row)
    rows = []
    for (speed, path), found in sorted(summary.items()):
        passes = len(found) / len(names)
        row = {"path": path, "speed": speed}
        for key in found[0]:
            values = [f[key] for f in found if f[key] is not None]
            row[key] = float(
                sum(values) / passes if key in FAULTS else np.mean(values) if values else np.nan
            )
        rows.append(row)
    return {
        "rows": rows,
        "checks": checks,
        "wasm_ms_per_source_second": {s: float(np.mean(v)) for s, v in cost.items()},
        "wasm_memory": direct["memory"],
        "assets": assets,
    }


def steps(folder):
    """Clock, speed changes and seeks on the ramp, and a host that stops for a while."""
    changes = {"changes": CHANGES, "stop": 25, "capture": True}
    seeks = {"seeks": SEEKS, "speed": SEEK_SPEED, "start": 8, "stop": 21, "capture": True}
    second = RATE * 8  # bytes
    stall = {"start": 0, "stop": 16, "capture": True}
    results, _ = play(
        folder,
        [job("ramp.wav", r, **o) for o in (changes, seeks) for r in (True, False)]
        + [
            job("ramp.wav", True, **stall, query=f"rate={3 * second}&stall={12 * second}&hold=15000"),
            job(
                "ramp.wav",
                True,
                limit=20_000,
                query=f"rate={3 * second}&stall={12 * second}&gone=1",
            ),
            job("ramp.wav", True, stop=16, query=f"rate={3 * second}&stall={12 * second}&drop=1"),
            job("ramp.wav", True, stop=3, query="cors=0"),
            *(
                job("ramp.wav", True, browser=b, speed=1.5, stop=6, capture=True)
                for b in ("firefox", "webkit")
            ),
            *(
                job("cbr.mp3", True, browser=b, start=10, stop=13, capture=True)
                for b in ("firefox", "webkit")
            ),
            *(job("ramp.wav", r, pauses=6, stop=5, capture=True) for r in (True, False)),
        ],
        8,
    )
    data = {}
    labels = ("Shared renderer", "Chromium")
    for i, label in enumerate(labels):
        if "pcm" in results[i]:
            data[f"changes {label}"] = change_delays(results[i])
            data[f"clock {label}"] = clock_error(results[i])
        if "pcm" in results[i + 2]:
            data[f"seeks {label}"] = seek_delays(results[i + 2])
            data[f"clock over seeks {label}"] = clock_error(results[i + 2])
    held = results[4]
    if "pcm" in held:
        source = ramp_time(held)
        quiet = np.flatnonzero(np.isnan(source[: np.flatnonzero(~np.isnan(source))[-1]]))
        start = np.flatnonzero(~np.isnan(source))[0]
        jumps = np.diff(source[~np.isnan(source)]) * 1000
        data["stall"] = {
            "quiet_s": float((quiet > start).sum() / RATE),
            "largest_source_jump_ms": float(np.abs(jumps).max()),
            "events": held["events"],
        }
    for name, result in zip(
        ["stall", "host gone", "one drop", "no CORS", "firefox", "webkit", "firefox mp3", "webkit mp3"],
        results[4:12],
        strict=True,
    ):
        data[f"run {name}"] = {k: v for k, v in result.items() if k not in ("pcm", "clock")}
        if name in ("firefox", "webkit") and "pcm" in result:
            data[f"clock {name}"] = clock_error(result)
    for i, result in enumerate((*results[:4], *results[12:])):
        name = f"{('changes', 'seeks', 'pauses')[i // 2]} {labels[i % 2]}"
        data[f"run {name}"] = {k: v for k, v in result.items() if k not in ("pcm", "clock")}
        if i > 3 and "pcm" in result:
            data[name] = pause_holes(result)
    return data


def formats(folder, source):
    keys = [(label, r) for label in FORMATS for r in (True, False)]
    results, _ = play(
        folder,
        [job(FORMATS[k][0], r, start=20, stop=22.5, capture=True) for k, r in keys],
        8,
    )
    rows = []
    for (label, rendered), result in zip(keys, results, strict=True):
        row = {"format": label, "path": "Shared renderer" if rendered else "Chromium"}
        row |= {"duration": result.get("duration"), "reasons": result.get("reasons")}
        if "pcm" in result:
            row["offset_ms"], row["match"] = content_offset(result, source)
        else:
            row["failed"] = result
        rows.append(row)
    return rows


def network(folder):
    for short, long in (("cbr.mp3", "hour.mp3"), ("aac.m4a", "hour.m4a")):
        base.run(
            *["ffmpeg", "-v", "error", "-nostdin", "-y", "-stream_loop", "89"],
            *["-i", folder / short, "-c", "copy", "-movflags", "+faststart", folder / long],
        )
    cases = [
        ("Start of an MP3", "hour.mp3", 0, None),
        ("MP3 at 40 minutes", "hour.mp3", 2400, None),
        ("MP3 at 40 minutes, far start allowed", "hour.mp3", 2400, 1e9),
        ("Start of an M4A", "hour.m4a", 0, None),
        ("M4A at 40 minutes", "hour.m4a", 2400, None),
    ]
    keys = [(c, r) for c in cases for r in (True, False) if r or c[3] is None]
    results, _ = play(
        folder,
        [
            job(file, r, start=at, stop=at + 5, far=far, query="rate=2000000")
            for (_, file, at, far), r in keys
        ],
        9,
    )
    return [
        {
            "case": case[0],
            "path": "Shared renderer" if rendered else "Chromium",
            **{k: result.get(k) for k in ("play_ms", "sent", "reasons", "duration", "failed")},
        }
        for (case, rendered), result in zip(keys, results, strict=True)
    ]


def cost(folder, turns):
    """CPU time of a whole browser over 12 played seconds, and its memory above an empty page."""
    keys = [(s, r) for _ in range(turns) for s in (1, 2) for r in (True, False)]
    results, _ = play(
        folder,
        [job("cbr.mp3", r, speed=s, stop=12 * s, cost=True) for s, r in keys],
        4,
    )
    return [
        {
            "path": "Shared renderer" if r else "Chromium",
            "speed": s,
            "cost": result.get("cost"),
            "reasons": result.get("reasons"),
            "failed": result.get("failed"),
        }
        for (s, r), result in zip(keys, results, strict=True)
    ]


PARTS = ("sound", "steps", "formats", "network", "cost")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--speech", type=Path, help="a finished folder of speech.py")
    parser.add_argument("--only", action="append", choices=PARTS)
    parser.add_argument("--turns", type=int, default=3, help="cost measurements of each kind")
    args = parser.parse_args()
    parts = args.only or [p for p in PARTS if p != "sound" or args.speech]
    folder = Path(tempfile.mkdtemp(prefix="render-", dir=RESULTS))
    source = fixtures(folder) if parts != ["sound"] else None
    data = {"module": base.digest(MODULE), "load": subprocess.getoutput("uptime")}
    run = {
        "sound": lambda: sound(folder, args.speech),
        "steps": lambda: steps(folder),
        "formats": lambda: formats(folder, source),
        "network": lambda: network(folder),
        "cost": lambda: cost(folder, args.turns),
    }
    for part in parts:
        data[part] = run[part]()
        (folder / "report.json").write_text(json.dumps(data, indent=2) + "\n")
    print(folder / "report.json")
    if "sound" in data:
        keys = [k for k in data["sound"]["rows"][0] if k not in ("path", "speed")]
        print(table(["Path", "Speed", *keys], [list(r.values()) for r in data["sound"]["rows"]]))


if __name__ == "__main__":
    main()
