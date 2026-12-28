# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==2.4.6", "scipy==1.17.1"]
# ///
"""Compare playback engines on matched speech and save a blind listening set.

Pass local recordings as `path@seconds`. Everything derived from them stays under
test-results/. Nothing here opens an audio device or the network. See
docs/performance/playback-speech.md.
"""

import argparse
import array
import difflib
import io
import json
import os
import platform
import random
import re
import shutil
import subprocess
import tarfile
import tempfile
import wave
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import numpy as np
import speed as base
from quality import RESULTS, save_pcm
from scipy import signal
from speed import SPEEDS, digest, report, spectrum_change, stereo, table
from verify import RATE, meter

BASE = "649639dd"
SECONDS = 18
PEAK = 0.5
LOW = 16_000  # rate used to match waveforms
FRAME, HOP, REACH = 480, 160, 1920  # 30 ms, 10 ms and 120 ms at LOW
MODEL = (
    Path.home()
    / "Library/Application Support/MacWhisper/models/ggml-model-whisper-small.en.bin"
)
CONTROLS = ("Control: resampled", "Control: hard cuts", "Control: gaps")
# Faults add up across clips. Everything else is averaged.
FAULTS = ("clicks", "dropouts")


# --- Input -----------------------------------------------------------------


def excerpt(item):
    """One matched excerpt, starting at the quietest point near the request."""
    path, _, at = item.rpartition("@")
    at = float(at)
    raw = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-nostdin", "-protocol_whitelist", "file,pipe"]
        + ["-i", str(Path(path).resolve(strict=True)), "-vn", "-ss", str(at - 0.5)]
        + ["-t", str(SECONDS + 1), "-ar", str(RATE), "-ac", "2", "-f", "f32le", "-"]
    )
    pcm = np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float)
    if len(pcm) < (SECONDS + 1) * RATE - 100:
        raise ValueError(f"Expected {SECONDS + 1} seconds at {at - 0.5}s")
    start = int(base.envelope(pcm[:RATE].mean(axis=1), 40).argmin())
    pcm = pcm[start : start + SECONDS * RATE].copy()
    fade = np.linspace(0, 1, RATE // 100)[:, None]
    pcm[: len(fade)] *= fade
    pcm[-len(fade) :] *= fade[::-1]
    # Headroom keeps the PCM16 path from clipping where Float32 would not.
    return pcm * PEAK / np.abs(pcm).max()


def ints(pcm):
    return np.round(np.clip(pcm, -1, 32767 / 32768) * 32768).astype("<i2")


def save(path, pcm):
    save_pcm(path, array.array("h", ints(pcm).tobytes()))


def fixture(folder, name, pcm):
    save(folder / f"{name}.wav", pcm)
    (folder / f"{name}.s16").write_bytes(ints(pcm).tobytes())
    (folder / f"{name}.f32").write_bytes((ints(pcm) / 32768).astype("<f4").tobytes())


# --- Metrics ---------------------------------------------------------------


def low(pcm):
    return signal.resample_poly(pcm.mean(axis=1), 1, RATE // LOW)


def frames(x, starts, size):
    return x[starts[:, None] + np.arange(size)]


def match(source, out, speed):
    """Find each output frame in the source by waveform correlation.

    Pitch-preserving engines copy short pieces of the source, so a 30 ms frame
    matches it closely unless two pieces overlap badly. Returns the output time,
    position error and similarity of each audible frame, in seconds.
    """
    starts = np.arange(0, len(out) - FRAME, HOP)
    body = frames(out, starts, FRAME)
    level = np.sqrt((body**2).mean(axis=1))
    keep = level > np.sqrt((source**2).mean()) / 10
    starts, body = starts[keep], body[keep]
    # Compare frame centers, where the constant-rate line should pass.
    ideal = (starts + FRAME / 2) * speed - FRAME / 2
    first = np.round(ideal).astype(int) - REACH
    padded = np.pad(source, (2 * REACH, 2 * REACH + FRAME))
    first = np.clip(first + 2 * REACH, 0, len(padded) - 2 * REACH - FRAME)
    area = frames(padded, first, 2 * REACH + FRAME)
    size = 8192
    dots = np.fft.irfft(
        np.fft.rfft(area, size) * np.conj(np.fft.rfft(body, size)), size
    )[:, : 2 * REACH + 1]
    power = np.pad(np.cumsum(area**2, axis=1), ((0, 0), (1, 0)))
    energy = power[:, FRAME:] - power[:, :-FRAME]
    scores = dots / np.sqrt(np.maximum(energy * (body**2).sum(axis=1)[:, None], 1e-12))
    best = scores.argmax(axis=1)
    error = (first - 2 * REACH + best - ideal) / LOW
    return (starts + FRAME / 2) / LOW, error, scores[np.arange(len(best)), best]


def pitch(body):
    """Autocorrelation pitch and its strength for 40 ms frames, 60 to 600 Hz."""
    window = np.hanning(body.shape[1])
    norm = np.fft.irfft(np.abs(np.fft.rfft(window, 2048)) ** 2)[:300]
    r = np.fft.irfft(np.abs(np.fft.rfft(body * window, 2048)) ** 2, axis=1)[:, :300]
    r = r / norm / np.maximum(r[:, :1], 1e-12) * norm[0]
    lags = np.arange(LOW // 600, LOW // 60)
    peaks = (r[:, lags] >= r[:, lags - 1]) & (r[:, lags] >= r[:, lags + 1])
    r_peaks = np.where(peaks, r[:, lags], -1)
    # The first strong peak, so an octave error counts.
    lag = lags[(r_peaks > 0.9 * r_peaks.max(axis=1, keepdims=True)).argmax(axis=1)]
    rows = np.arange(len(lag))
    a, b, c = (r[rows, lag + d] for d in (-1, 0, 1))
    curve = a - 2 * b + c
    shift = np.where(np.abs(curve) > 1e-12, (a - c) / (2 * curve + 1e-20), 0)
    return LOW / (lag + np.clip(shift, -1, 1)), np.clip(b, 0, 0.9999)


def levels(x, ms):
    """RMS level in dB of consecutive short blocks."""
    n = round(ms * RATE / 1000)
    rows = x[: len(x) // n * n].reshape(-1, n)
    return 10 * np.log10((rows**2).mean(axis=1) + 1e-12)


def nearby(values, step, times, reach, pick):
    """The largest or smallest value within `reach` of each time, in seconds."""
    first = np.floor((times - reach) / step).astype(int)
    index = first[:, None] + np.arange(int(np.ceil(2 * reach / step)) + 1)
    return pick(values[np.clip(index, 0, len(values) - 1)], axis=1)


def groups(hits, gap):
    return 0 if not len(hits) else 1 + int((np.diff(hits) > gap).sum())


def added_silence(source, out, speed):
    """The longest digital silence beyond what the source itself contains."""
    longest = [base.longest_silence(x[RATE // 10 : -RATE // 10]) for x in (source, out)]
    return max(0.0, longest[1] - longest[0] / speed)


def silent_runs(pcm):
    """Start and end, in seconds, of PCM16 digital silence over 2 ms."""
    quiet = np.concatenate(([0], np.all(ints(pcm) == 0, axis=1), [0])).astype(int)
    edges = np.flatnonzero(np.diff(quiet)).reshape(-1, 2)
    return edges[edges[:, 1] - edges[:, 0] > 0.002 * RATE] / RATE


def gaps(source, out, speed):
    """Silences an engine put inside audible sound, as (output s, length ms)."""
    own = silent_runs(source)
    found = []
    for a, b in silent_runs(out):
        i, j = round(a * RATE), round(b * RATE)
        near = np.concatenate((out[max(0, i - 960) : i], out[j : j + 960]))
        inherited = np.any(
            (own[:, 0] < b * speed + 0.12) & (own[:, 1] > a * speed - 0.12)
        )
        if len(near) and np.sqrt((near**2).mean()) > 10 ** (-45 / 20) and not inherited:
            found.append((round(float(a), 3), round(float(b - a) * 1000, 1)))
    return found


def add_gaps(folder):
    """Fill in the gap list from the saved renders, for one finished run."""
    path = folder / "report.json"
    data = json.loads(path.read_text())
    sources = {n: stereo_wav(folder / f"{n}.wav") for n in data["clips"]}
    for job in data["renders"]:
        if job["engine"] in CONTROLS:
            continue
        turns = [
            j
            for j in data["renders"]
            if (j["engine"], j["clip"], j["speed"])
            == (job["engine"], job["clip"], job["speed"])
        ]
        name = raw_name(
            job["clip"], job["speed"], job["engine"], job["pass"], len(turns)
        )
        pcm = stereo_wav(folder / "raw" / name)
        job["gaps"] = gaps(sources[job["clip"]], pcm, job["speed"])
    path.write_text(json.dumps(data, indent=2) + "\n")
    (folder / "report.md").write_text(markdown(data))


def stereo_wav(path):
    with wave.open(str(path)) as f:
        return np.frombuffer(f.readframes(f.getnframes()), "<i2").reshape(-1, 2) / 32768


def raw_name(clip, speed, engine, turn, passes):
    suffix = f"-pass{turn + 1}" if passes > 1 else ""
    return f"{clip}-{speed:g}x-{engine.lower().replace(' ', '-')}{suffix}.wav"


def measure(source, out, speed):
    a, b = low(source), low(out)
    at, error, similar = match(a, b, speed)
    sure = similar > 0.8
    offset = float(np.median(error[sure] if sure.any() else error))
    jitter = np.abs(error[sure] - offset)

    # Pitch and harmonic strength against the same moment in the source.
    size = 640
    center_out, center_in = at * LOW, (at * speed + error) * LOW
    fits = (np.minimum(center_out, center_in) > size) & (
        (center_out < len(b) - size) & (center_in < len(a) - size)
    )
    rows = [
        pitch(frames(x, np.round(c[fits] - size / 2).astype(int), size))
        for x, c in ((a, center_in), (b, center_out))
    ]
    (hz_in, strong_in), (hz_out, strong_out) = rows
    voiced = strong_in > 0.8
    cents = np.abs(1200 * np.log2(hz_out / hz_in))[voiced]
    noise = [
        10 * np.log10(s[voiced] / (1 - s[voiced])) for s in (strong_in, strong_out)
    ]

    # Consonants and other bursts: sharp rises above 2 kHz.
    x, y = source.mean(axis=1), out.mean(axis=1)
    treble = signal.butter(4, 2000, "high", fs=RATE, output="sos")
    fine_in, fine_out = (levels(signal.sosfiltfilt(treble, v), 5) for v in (x, y))
    speech = 20 * np.log10(np.sqrt((x**2).mean()))
    before = nearby(fine_in, 1, np.arange(len(fine_in)) - 3.0, 1, np.max)
    rises = np.flatnonzero((fine_in - before > 12) & (fine_in > speech - 30))
    rises = rises[np.diff(rises, prepend=-99) > 8]
    onsets = (rises + 0.5) * 0.005
    peaks = nearby(fine_in, 0.005, onsets + 0.01, 0.015, np.max)
    heard = nearby(fine_out, 0.005, (onsets + 0.01 - offset) / speed, 0.03, np.max)

    # Added broadband spikes and level holes, judged against nearby source.
    # Voice and fricatives have their own spikes, so only a clear excess counts.
    sharp = signal.butter(4, 7000, "high", fs=RATE, output="sos")
    tick_in, tick_out = (levels(signal.sosfiltfilt(sharp, v), 1) for v in (x, y))
    when = (np.arange(len(tick_out)) + 0.5) / 1000
    local = nearby(tick_in, 0.001, when * speed + offset, 0.06, np.max)
    clicks = np.flatnonzero((tick_out > local + 10) & (tick_out > speech - 45))
    full_in, full_out = levels(x, 5), levels(y, 5)
    when = (np.arange(len(full_out)) + 0.5) * 0.005
    floor = nearby(full_in, 0.005, when * speed + offset, 0.05, np.min)
    holes = np.flatnonzero((floor > speech - 25) & (full_out < floor - 10))

    active = base.envelope(y, 20)[:: RATE // 100] > 10 ** ((speech - 25) / 20)
    return {
        "length_error_ms": (len(out) - len(source) / speed) / RATE * 1000,
        "offset_ms": offset * 1000,
        "jitter_p95_ms": float(np.percentile(jitter, 95)) * 1000
        if sure.any()
        else None,
        "similarity": float(np.median(similar)),
        "similarity_p10": float(np.percentile(similar, 10)),
        "pitch_median_cents": float(np.median(cents)),
        "pitch_p95_cents": float(np.percentile(cents, 95)),
        "pitch_over_50_pct": float((cents > 50).mean() * 100),
        "harmonic_loss_db": float(np.median(noise[0]) - np.median(noise[1])),
        "bursts": len(onsets),
        "bursts_weak_pct": float((peaks - heard > 6).mean() * 100),
        "burst_change_db": float(np.median(heard - peaks)),
        "clicks": groups(clicks, 20),
        "dropouts": groups(holes, 4),
        "silence_ms": added_silence(source, out, speed),
        "spectrum_db": spectrum_change(x, y),
        "active_pct": float(active.mean() * 100),
        "voiced_pct": float((strong_out > 0.6).mean() * 100),
        "lufs": meter(array.array("f", out.astype("<f4").tobytes()))[0],
    }


def controls(source, speed):
    """Simulated faults with known answers. These are not PodList engines."""
    pair = base.controls(source.mean(axis=1), speed)
    made = {name: pcm[:, :1].repeat(2, axis=1) for name, pcm in pair.items()}
    gaps = source.copy()
    # An odd spacing, so the gaps do not keep landing in regular pauses.
    for at in range(RATE // 2, len(gaps), round(0.43 * RATE)):
        gaps[at : at + RATE // 50] = 0
    made[CONTROLS[2]] = gaps
    return made


# --- Speech recognition ----------------------------------------------------


def words(text):
    text = re.sub(r"\[[^\]]*\]|\([^)]*\)", " ", text.lower().replace("’", "'"))
    return re.findall(r"[a-z0-9']+", text)


def word_errors(wanted, got):
    """Edit distance in words."""
    row = np.arange(len(got) + 1)
    for i, w in enumerate(wanted, 1):
        last, row[0] = row[0], i
        for j, g in enumerate(got, 1):
            last, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, last + (w != g))
    return int(row[-1])


def transcribe(items, tmp, model):
    """Local whisper.cpp. Greedy, so one engine's text cannot vary by sampling."""
    folder = tmp / "words"
    folder.mkdir()
    paths = []
    for i, pcm in enumerate(items):
        path = folder / f"{i}.wav"
        x = np.round(np.clip(low(pcm), -1, 0.9999) * 32768).astype("<i2")
        with wave.open(str(path), "wb") as f:
            f.setparams((1, 2, LOW, 0, "NONE", "uncompressed"))
            f.writeframes(x.tobytes())
        paths.append(path)
    base.run(
        *["whisper-cli", "-m", model, "-np", "-nt", "-nf", "-bs", "1", "-bo", "1"],
        *["-otxt", "-t", "4", *paths],
    )
    return [words(Path(f"{p}.txt").read_text()) for p in paths]


# --- Engines ---------------------------------------------------------------


def frozen(revision):
    """Export one commit, so other work in this checkout cannot change the build."""
    commit = base.run(
        "git", "-C", base.ROOT, "rev-parse", "--short=8", revision
    ).strip()
    root = RESULTS / f"base-{commit}"
    if not root.exists():
        data = subprocess.check_output(
            ["git", "-C", str(base.ROOT), "archive", commit]
            + ["packages/core", "packages/audio"]
        )
        with tarfile.open(fileobj=io.BytesIO(data)) as archive:
            archive.extractall(root, filter="data")
    return commit, root


def rust_render(engine, folder, name, speed, out):
    """The app's file decoder, with the bare scaler as a cross-check."""
    path = out.with_suffix(".f32")
    details = report(engine.tool, "decode", folder / f"{name}.wav", path, speed)
    other = out.with_name(out.name + "-scaler.f32")
    report(engine.tool, "scale", folder / f"{name}.f32", other, speed, 1)
    a, b = stereo(path), stereo(other)
    details["scaler_peak_difference"] = (
        float(np.abs(a - b).max()) if a.shape == b.shape else None
    )
    return path, details


def trimmed(pcm, source, speed, *, source_threshold=0):
    """Trim capture padding and restore the source's leading silence at playback speed."""
    heard = np.flatnonzero(np.abs(pcm).max(axis=1) > 1e-5)
    sounds = np.flatnonzero(np.abs(source).max(axis=1) > source_threshold)
    lead = np.zeros((round(sounds[0] / speed), 2))
    return np.concatenate((lead, pcm[heard[0] : heard[-1] + 1]))


def browser_jobs(folder, names, repeat, out, tmp):
    """Real-time captures. Returns {(name, speed): [(pcm, details)]}."""
    jobs = [
        {"key": (n, s), "speed": s, "input": str(folder / f"{n}.wav")}
        for _ in range(repeat)
        for s in SPEEDS  # longest first
        for n in names
    ]
    for i, job in enumerate(jobs):
        job["output"] = str(out / f"browser-{i}.f32")
    path = tmp / "jobs.json"
    details_for, waiting, discarded = {}, list(range(len(jobs))), 0
    for _ in range(3):
        path.write_text(json.dumps([jobs[i] for i in waiting]))
        result = report("node", base.ENGINES / "browser.mjs", path)
        details_for.update(zip(waiting, result["results"], strict=True))
        # A busy Mac can drop blocks from the capture. That is not Chromium's
        # speed processing, so record those takes again.
        waiting = [i for i in waiting if details_for[i]["missed"]]
        if not waiting:
            break
        discarded += len(waiting)
    captures = {}
    for i, job in enumerate(jobs):
        details = details_for[i]
        name, speed = job["key"]
        pcm = stereo(Path(job["output"]))
        pcm = trimmed(pcm, stereo(folder / f"{name}.f32"), speed)
        captures.setdefault(job["key"], []).append((pcm, details))
    return f"Chromium {result['version']}, headless", captures, discarded


# --- Listening set ---------------------------------------------------------


def blind(folder, number, choices, length):
    """Shuffle, trim to one length and match loudness. Returns the private key."""
    items = list(choices.items())
    random.SystemRandom().shuffle(items)
    fade = np.linspace(0, 1, RATE // 100)[:, None]
    fitted = []
    for label, pcm in items:
        if pcm.ndim != 2 or pcm.shape[1] != 2 or len(pcm) < length // 2:
            raise ValueError(f"Trial {number}: expected a stereo excerpt for {label}, got {pcm.shape}")
        # Equal lengths, or an engine's own length error would identify it.
        x = np.zeros((length, 2))
        x[: min(length, len(pcm))] = pcm[:length]
        x[: len(fade)] *= fade
        x[-len(fade) :] *= fade[::-1]
        fitted.append((label, x, *meter(array.array("f", x.astype("<f4").tobytes()))))
    target = min(-20, *(lufs - peak - 2 for _, _, lufs, peak in fitted))
    key, measured = {}, []
    for letter, (label, x, lufs, _) in zip("ABCD", fitted, strict=False):
        x = x * 10 ** ((target - lufs) / 20)
        save(folder / f"{number:02}-{letter}.wav", x)
        final = array.array("f", (ints(x) / 32768).astype("<f4").tobytes())
        measured.append(meter(final))
        key[letter] = label
    loud = [v for v, _ in measured]
    if not all(np.isfinite(v) and abs(v - target) <= 0.2 and v > -60 for v in loud):
        raise RuntimeError(f"Trial {number} missed its {target:g} LUFS target: {measured}")
    if max(loud) - min(loud) > 0.2 or max(p for _, p in measured) > -1:
        raise RuntimeError(f"Trial {number} is not level matched: {measured}")
    return key, max(loud) - min(loud)


README = """Compare the four files in each trial at one fixed volume. Turn off EQ,
loudness correction and crossfade. Each trial is the same speech at the same speed
from four engines in a random order, matched for loudness and length.

Fill in ratings.csv, then open ../key/reveal.json. The originals folder has each
excerpt at normal speed. ../raw names its engines, so leave it until you finish.
"""


def listening(folder, renders, sources):
    pack, key_folder = folder / "blind", folder / "key"
    (pack / "originals").mkdir(parents=True)
    key_folder.mkdir()
    trials = [(n, s) for n in sources for s in SPEEDS[1:]]
    random.SystemRandom().shuffle(trials)
    trials += [(n, SPEEDS[0]) for n in sources]  # expected to match
    key, spans = {}, []
    for number, (name, speed) in enumerate(trials, 1):
        choices = {e: r[name, speed][0] for e, r in renders.items()}
        length = round(SECONDS * RATE / speed)
        letters, span = blind(pack, number, choices, length)
        key[number] = {"recording": name, "speed": speed, **letters}
        spans.append(span)
    for name, pcm in sources.items():
        save(pack / "originals" / f"{name}.wav", pcm)
    head = (
        "Trial,Speed,Clearest words,Fewest artifacts,Preferred,Worst,Time and notes\n"
    )
    rows = "".join(f"{n},{k['speed']}x,,,,,\n" for n, k in key.items())
    (pack / "ratings.csv").write_text(head + rows)
    (pack / "README.txt").write_text(README)
    names = (p.name for p in sorted(pack.glob("*.wav")))
    (pack / "listen.m3u8").write_text("".join(f"{n}\n" for n in names))
    (key_folder / "reveal.json").write_text(json.dumps(key, indent=2) + "\n")
    return len(key), max(spans)


# --- Report ----------------------------------------------------------------


def combine(rows):
    """Average across clips and repeats. Faults report the total per pass."""
    out = {}
    passes = max(r["pass"] for r in rows) + 1
    for name in rows[0]["metrics"]:
        values = [v for r in rows if (v := r["metrics"][name]) is not None]
        if not values:
            out[name] = None
        elif name in ("word_errors", "words"):
            out[name] = sum(values)  # one pass only
        elif name in FAULTS or name == "bursts":
            out[name] = sum(values) / passes
        elif name == "silence_ms":
            out[name] = max(values)
        else:
            out[name] = float(np.mean(values))
    if out.get("words"):
        out["word_error_pct"] = out["word_errors"] / out["words"] * 100
    return out


def markdown(data):
    text = ["# Matched speech comparison\n"]
    for name, info in data["engines"].items():
        text.append(
            f"- {name}: {info.get('version') or 'NOT MEASURED, ' + info['error']}"
        )
    text.append(
        f"\nRust base {data['base']}. {len(data['clips'])} clips of {SECONDS} s.\n"
    )

    def section(title, columns):
        text.append(f"\n## {title}\n")
        rows = [
            [name, f"{s}x", *(cells.get(k) for k in columns.values())]
            for s in SPEEDS
            for name, by_speed in data["summary"].items()
            if (cells := by_speed.get(str(s)))
        ]
        text.append(table(["Path", "Speed", *columns], rows))

    section(
        "Length and position",
        {
            "Length error ms": "length_error_ms",
            "Source offset ms": "offset_ms",
            "Jitter p95 ms": "jitter_p95_ms",
            "Level LUFS": "lufs",
        },
    )
    section(
        "Quality",
        {
            "Waveform match": "similarity",
            "Weakest tenth": "similarity_p10",
            "Pitch median cents": "pitch_median_cents",
            "Pitch p95 cents": "pitch_p95_cents",
            "Pitch >50 cents %": "pitch_over_50_pct",
            "Harmonic loss dB": "harmonic_loss_db",
            "Spectrum change dB": "spectrum_db",
        },
    )
    section(
        "Glitches and consonants",
        {
            "Spikes": "clicks",
            "Dropouts": "dropouts",
            "Digital silence ms": "silence_ms",
            "Bursts": "bursts",
            "Bursts 6 dB weaker %": "bursts_weak_pct",
            "Burst change dB": "burst_change_db",
        },
    )
    section(
        "Speech check",
        {
            "Active %": "active_pct",
            "Voiced %": "voiced_pct",
            "Words": "words",
            "Word errors %": "word_error_pct",
        },
    )
    text.append("\n## Runs\n")
    for name, info in data["engines"].items():
        for key in ("repeats", "timing", "note"):
            if key in info:
                text.append(f"- {name}: {info[key]}")
    text.append("\n## Silences added inside speech\n")
    for name in data["engines"]:
        for speed in SPEEDS:
            rows = [
                j
                for j in data["renders"]
                if j["engine"] == name and j["speed"] == speed and j.get("gaps")
            ]
            found = [g for j in rows for g in j["gaps"]]
            if found:
                passes = (
                    max(j["pass"] for j in data["renders"] if j["engine"] == name) + 1
                )
                text.append(
                    f"- {name} {speed}x: {len(found) / passes:.1f} per pass, "
                    f"longest {max(v for _, v in found):.1f} ms, at source seconds "
                    + ", ".join(
                        sorted({f"{t * speed:.1f}" for t, _ in found}, key=float)
                    )
                )
    text.append("\n## Checks\n")
    text += [f"- {p}" for p in data["problems"]] or ["All harness checks passed."]
    return "\n".join(text) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("recordings", nargs="+", help="local file and start, path@48")
    parser.add_argument("--base", default=BASE, help="commit for the Rust build")
    parser.add_argument("--repeat", type=int, default=2, help="browser captures")
    parser.add_argument("--model", type=Path, default=MODEL, help="whisper.cpp model")
    args = parser.parse_args()
    commit, root = frozen(args.base)
    folder = Path(tempfile.mkdtemp(prefix="speech-", dir=RESULTS))
    raw = folder / "raw"
    raw.mkdir()
    problems = []
    data = {
        "base": commit,
        "machine": f"{platform.platform()} {platform.machine()}",
        "engines": {},
        "problems": problems,
    }
    sources = {f"recording-{i}": excerpt(r) for i, r in enumerate(args.recordings, 1)}
    for name, pcm in sources.items():
        fixture(folder, name, pcm)
        sources[name] = stereo(folder / f"{name}.s16")
    data["clips"] = {n: digest(folder / f"{n}.s16") for n in sources}

    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        out = tmp / "out"
        out.mkdir()
        renders = {}

        def add(kind, build, render, passes):
            home = tmp / kind.__name__
            home.mkdir()
            try:
                engine = build(home)
            except (RuntimeError, OSError) as error:
                data["engines"][kind.label] = {"error": str(error)}
                problems.append(f"{kind.label} did not run: {error}")
                return
            jobs = [(n, s, i) for s in SPEEDS for n in sources for i in range(passes)]

            def go(job):
                name, speed, turn = job
                stem = out / f"{kind.__name__}-{name}-{speed}-{turn}".replace(".", "_")
                path, details = render(engine, folder, name, speed, stem)
                return stereo(path), {**details, "digest": digest(path)}

            with ThreadPoolExecutor(2) as pool:
                done = list(pool.map(go, jobs))
            found = {}
            for (name, speed, _), item in zip(jobs, done, strict=True):
                found.setdefault((name, speed), []).append(item)
            same = sum(len({d["digest"] for _, d in v}) == 1 for v in found.values())
            if kind.exact and same < len(found):
                problems.append(f"{kind.label} did not repeat every render")
            costs = {
                s: sum(min(d["ms"] for _, d in found[n, s]) for n in sources)
                / (len(sources) * SECONDS)
                for s in SPEEDS
            }
            info = data["engines"][kind.label] = {
                "version": engine.version,
                "repeats": f"{same} of {len(found)} renders identical over {passes} passes",
                "timing": "best pass, ms per source second: "
                + ", ".join(f"{s}x {v:.1f}" for s, v in costs.items()),
            }
            gaps = [
                d["scaler_peak_difference"]
                for _, d in done
                if "scaler_peak_difference" in d
            ]
            if gaps:
                worst = "different lengths" if None in gaps else f"{max(gaps):.2g}"
                info["note"] = (
                    f"file decoder against bare scaler, largest difference {worst}"
                )
            renders[kind.label] = {
                k: [pcm for pcm, _ in (v[:1] if kind.exact else v)]
                for k, v in found.items()
            }

        plain = lambda e, *a: e.scale(*a)
        add(base.Rust, lambda t: base.Rust(t, root), rust_render, 2)
        add(base.Sonic, base.Sonic, plain, 2)
        add(base.Apple, base.Apple, plain, 3)
        # Real-time capture runs alone, after the CPU-heavy work.
        try:
            version, captures, discarded = browser_jobs(
                folder, sources, args.repeat, out, tmp
            )
            rows = [d for v in captures.values() for _, d in v]
            late = [
                d["ended_ms"] - SECONDS / s * 1000
                for (_, s), v in captures.items()
                for _, d in v
            ]
            data["engines"]["Chromium"] = {
                "version": version,
                "load": os.getloadavg()[0],
                "repeats": f"{args.repeat} real-time captures of each clip and speed",
                "timing": f"ended {min(late):.0f} to {max(late):.0f} ms from ideal, "
                f"{sum(d['missed'] for d in rows)} render quanta lost, "
                f"{discarded} incomplete takes recorded again",
            }
            renders["Chromium"] = {k: [p for p, _ in v] for k, v in captures.items()}
        except (RuntimeError, OSError) as error:
            data["engines"]["Chromium"] = {"error": str(error)}
            problems.append(f"Chromium did not run: {error}")

        for label, found in renders.items():
            for (name, speed), passes in found.items():
                for i, pcm in enumerate(passes):
                    save(raw / raw_name(name, speed, label, i, len(passes)), pcm)

        fakes = {label: {} for label in CONTROLS}
        for name, source in sources.items():
            for speed in SPEEDS:
                made = controls(source, speed)
                labels = CONTROLS[2:] if speed == 1 else CONTROLS[:2]
                for label in labels:
                    fakes[label][name, speed] = [made[label]]
        jobs = [
            {"engine": e, "clip": n, "speed": s, "pass": i, "pcm": pcm}
            for e, found in {**renders, **fakes}.items()
            for (n, s), passes in found.items()
            for i, pcm in enumerate(passes)
        ]
        with ProcessPoolExecutor(3) as pool:
            results = pool.map(
                measure,
                [sources[j["clip"]] for j in jobs],
                [j["pcm"] for j in jobs],
                [j["speed"] for j in jobs],
            )
            for job, metrics in zip(jobs, results, strict=True):
                job["metrics"] = metrics
        if shutil.which("whisper-cli") and args.model.exists():
            # One pass of each engine is enough. Controls only need the fast cuts.
            chosen = [j for j in jobs if j["pass"] == 0]
            heard = transcribe(
                [*sources.values(), *(j["pcm"] for j in chosen)], tmp, args.model
            )
            wanted = dict(zip(sources, heard, strict=False))
            for job, got in zip(chosen, heard[len(sources) :], strict=True):
                reference = wanted[job["clip"]]
                job["metrics"]["words"] = len(reference)
                job["metrics"]["word_errors"] = word_errors(reference, got)
                job["missed"] = [
                    " ".join(reference[a:b]) + " > " + " ".join(got[c:d])
                    for tag, a, b, c, d in difflib.SequenceMatcher(
                        None, reference, got, autojunk=False
                    ).get_opcodes()
                    if tag != "equal"
                ]
            data["recogniser"] = args.model.name
        else:
            problems.append("Word recognition did not run: no whisper-cli or model")
        for job in jobs:
            del job["pcm"]
            if "words" not in job["metrics"]:
                job["metrics"].update(words=None, word_errors=None)
        if len(renders) == 4:
            count, span = listening(folder, renders, sources)
            data["blind"] = {"trials": count, "largest_level_difference_lu": span}
        else:
            problems.append("The blind set needs all four engines")

    data["renders"] = jobs
    summary = data["summary"] = {}
    for engine in dict.fromkeys(j["engine"] for j in jobs):
        for speed in SPEEDS:
            rows = [j for j in jobs if j["engine"] == engine and j["speed"] == speed]
            if rows:
                summary.setdefault(engine, {})[str(speed)] = combine(rows)
    check(data, summary)
    for path in (*folder.glob("*.f32"), *folder.glob("*.s16")):
        path.unlink()
    (folder / "report.json").write_text(json.dumps(data, indent=2) + "\n")
    add_gaps(folder)
    print((folder / "report.md").read_text())
    print(f"Saved in {folder}")
    return 1 if problems else 0


def check(data, summary):
    """The metrics must see known faults, and unchanged audio must pass."""
    problems = data["problems"]
    faults = len(data["clips"]) * SECONDS / 7  # one fault per seven source seconds
    for s in SPEEDS[1:]:
        shifted = summary[CONTROLS[0]][str(s)]["pitch_median_cents"]
        # A pitch near the top of the search range can fold, so allow a margin.
        if shifted < 400:
            problems.append(f"The pitch metric missed the resampled control at {s}x")
        if summary[CONTROLS[1]][str(s)]["clicks"] < faults:
            problems.append(f"The spike metric missed the hard-cut control at {s}x")
    if summary[CONTROLS[2]]["1.0"]["dropouts"] < faults:
        problems.append("The dropout metric missed the gap control")
    for job in data["renders"]:
        m, name = job["metrics"], f"{job['engine']} {job['clip']} {job['speed']}x"
        if job["engine"] in CONTROLS:
            continue
        if job["speed"] == 1 and (
            m["pitch_p95_cents"] > 1
            or m["clicks"]
            or m["dropouts"]
            or m["similarity"] < 0.999
        ):
            problems.append(f"{name} is not clean")
        if m["active_pct"] < 40 or m["voiced_pct"] < 20:
            problems.append(f"{name} may not contain speech")
        if m["words"] and m["word_errors"] > m["words"] * 0.8:
            problems.append(f"{name} has few recognisable words")


if __name__ == "__main__":
    raise SystemExit(main())
