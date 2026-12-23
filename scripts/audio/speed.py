# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==2.4.6"]
# ///
"""Compare pitch-preserving playback speed across engines on matched local input.

Offline renders, transport timing and simulated controls are reported apart.
Nothing here opens an audio device. See docs/performance/playback-speed.md.
"""

import argparse
import array
import hashlib
import itertools
import json
import os
import platform
import re
import shutil
import subprocess
import tempfile
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from quality import RESULTS, blind_pair, save_pcm
from verify import RATE

ROOT = Path(__file__).resolve().parents[2]
ENGINES = Path(__file__).resolve().with_name("engines")
SPEEDS = (1.0, 1.5, 2.0, 2.5)
SECONDS = 9
LEVEL = 0.3
TONES = (100, 220, 1000)
SWEEP = (400, 300)  # Hz at the start, Hz per source second
CHANGES = ((1.5, 1.5), (3, 2.0), (5, 2.5), (7, 1.0), (8, 1.5))  # starts at 1x
SEEKS = (6.3, 1.7, 7.2)
SEEK_SPEED = 1.5
TEXT = (
    "The birch canoe slid on the smooth planks. Glue the sheet to the dark blue "
    "background. It is easy to tell the depth of a well. These days a chicken leg "
    "is a rare dish."
)
UNVERIFIED = [
    "Physical output on every platform: device latency, routing, power and dropouts",
    "Rust engine through cpal. The worker ran on its virtual clock without a device",
    "AVPlayer live playback: rate changes, seeks, buffering and any difference from AVAssetReader",
    "Android playback: DefaultAudioSink, AudioTrack buffering, seeks, rate-change delay and OEM output",
    "Safari, Firefox and the Electron build. Only the Chromium named above was captured",
    "Listener preference. Blind pairs are saved but unrated",
]


# --- Matched input ---------------------------------------------------------


def voice_pitch(t):
    return 155 + 55 * np.sin(2 * np.pi * 0.23 * t) + 12 * np.sin(2 * np.pi * 0.9 * t)


def click_times():
    rng = np.random.default_rng(12)
    return np.cumsum(0.25 + rng.uniform(0, 0.05, 40))[:30]


def click():
    t = np.arange(round(0.008 * RATE)) / RATE
    return 0.5 * np.exp(-t / 0.0012) * np.sin(2 * np.pi * 2500 * t)


def fixtures():
    """Mono sources. Every engine gets the same PCM16 grid, right at half level."""
    n = SECONDS * RATE
    t = np.arange(n) / RATE
    rng = np.random.default_rng(890)
    part = np.minimum((t / 3).astype(int), 2)
    edge = np.minimum(t % 3, 3 - t % 3)
    tones = LEVEL * np.sin(2 * np.pi * np.array(TONES)[part] * t)
    tones *= np.minimum(1, edge / 0.01)
    sweep = LEVEL * np.sin(2 * np.pi * (SWEEP[0] * t + SWEEP[1] * t**2 / 2))
    clicks = rng.normal(0, 0.0005, n)
    shape = click()
    for at in click_times():
        clicks[round(at * RATE) :][: len(shape)] += shape
    # Voiced syllables with moving formants, separated by a hiss and a pause.
    pitch = voice_pitch(t)
    phase = 2 * np.pi * np.cumsum(pitch) / RATE
    formants = [
        (600 + 150 * np.sin(2 * np.pi * 0.7 * t), 90, 1),
        (1300 + 350 * np.sin(2 * np.pi * 0.5 * t), 120, 0.5),
        (2600 + 0 * t, 180, 0.25),
    ]
    voice = np.zeros(n)
    for k in range(1, 45):
        gain = sum(a / (1 + ((k * pitch - f) / w) ** 2) for f, w, a in formants)
        voice += gain * np.sin(k * phase) * (k * pitch < 6000)
    into = t % 0.5
    voice *= np.clip(np.minimum(into, 0.38 - into) / 0.02, 0, 1)
    voice *= LEVEL / np.abs(voice).max()
    voice += 0.03 * rng.normal(size=n) * ((into > 0.39) & (into < 0.44))
    voice += rng.normal(0, 0.0005, n)
    steady = LEVEL * np.sin(2 * np.pi * 220 * t)
    return {
        "tones": tones,
        "sweep": sweep,
        "clicks": clicks,
        "voice": voice,
        "steady": steady,
    }


def spoken(tmp):
    """Deterministic for one macOS voice. Written to a file, never played."""
    if not shutil.which("say"):
        return None
    path = tmp / "spoken.aiff"
    result = subprocess.run(["say", "-v", "Samantha", "-o", path, TEXT], check=False)
    if result.returncode or not path.exists():
        return None
    raw = subprocess.check_output(
        ["ffmpeg", "-v", "error", "-nostdin", "-i", path, "-t", str(SECONDS)]
        + ["-ar", str(RATE), "-ac", "1", "-f", "f32le", "-"]
    )
    pcm = np.frombuffer(raw, "<f4").astype(float)
    if len(pcm) < 5 * RATE or np.abs(pcm).max() < 0.01:
        return None
    return pcm * LEVEL / np.abs(pcm).max()


def write_fixture(folder, name, mono):
    pcm = np.round(np.column_stack((mono, mono / 2)) * 32768).astype("<i2")
    save_pcm(folder / f"{name}.wav", array.array("h", pcm.tobytes()))
    (folder / f"{name}.s16").write_bytes(pcm.tobytes())
    (folder / f"{name}.f32").write_bytes((pcm / 32768).astype("<f4").tobytes())


# --- Metrics ---------------------------------------------------------------


def db(ratio, floor=1e-12):
    return float(20 * np.log10(max(ratio, floor)))


def parabola(y):
    """Sub-bin offset of the middle of three samples around a maximum."""
    a, b, c = y
    return 0.0 if a - 2 * b + c == 0 else float((a - c) / (2 * (a - 2 * b + c)))


def frequency(x):
    size = 1 << 19
    spectrum = np.abs(np.fft.rfft(x * np.blackman(len(x)), size))
    i = int(spectrum[1:-1].argmax()) + 1
    return (i + parabola(np.log(spectrum[i - 1 : i + 2] + 1e-20))) * RATE / size


def sidebands(x, hz):
    """Energy more than 15 Hz from the tone, relative to the total."""
    power = np.abs(np.fft.rfft(x * np.blackman(len(x)))) ** 2
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    return db(np.sqrt(power[np.abs(f - hz) > 15].sum() / power.sum()))


def envelope(x, ms=20):
    n = round(ms * RATE / 1000)
    total = np.concatenate(([0], np.cumsum(x**2)))
    return np.sqrt(np.maximum(total[n:] - total[:-n], 0) / n)


def longest_silence(stereo):
    quiet = np.concatenate(([0], np.all(np.abs(stereo) < 1e-5, axis=1), [0]))
    edges = np.flatnonzero(np.diff(quiet.astype(int)))
    runs = edges[1::2] - edges[::2]
    # A zero crossing can round to a few silent samples.
    longest = runs.max(initial=0)
    return float(longest / RATE * 1000) if longest > 8 else 0.0


def continuity(stereo, hz):
    """A clean tone has a step ratio of 1, no level change and no silent run."""
    x = stereo[:, 0]
    level = envelope(x)
    return {
        "step_ratio": float(
            np.abs(np.diff(x)).max() / (2 * LEVEL * np.sin(np.pi * hz / RATE))
        ),
        "dip_db": db(level.min() / (LEVEL / np.sqrt(2)), 1e-4),
        "rise_db": db(level.max() / (LEVEL / np.sqrt(2))),
        "silence_ms": longest_silence(stereo),
    }


def tone_metrics(stereo, speed):
    out = {}
    for i, hz in enumerate(TONES):
        a, b = (round((3 * i + edge) / speed * RATE) for edge in (0.3, 2.7))
        part = stereo[a:b]
        measured = frequency(part[:, 0])
        out[str(hz)] = {
            "cents": 1200 * float(np.log2(measured / hz)),
            "sidebands_db": sidebands(part[:, 0], measured),
            **continuity(part, hz),
        }
    return out


def source_map(x, hop=240, size=2048):
    """Read the source position at each output time from the sweep's pitch."""
    if len(x) < size:
        return np.zeros((0, 2))
    starts = np.arange(0, len(x) - size + 1, hop)
    frames = x[starts[:, None] + np.arange(size)]
    loud = np.sqrt((frames**2).mean(axis=1)) > LEVEL / 4
    spectrum = np.abs(np.fft.rfft(frames * np.hanning(size), 8192))
    peak = spectrum[:, 1:-1].argmax(axis=1) + 1
    result = []
    for i in np.flatnonzero(loud):
        near = np.log(spectrum[i, peak[i] - 1 : peak[i] + 2] + 1e-20)
        hz = (peak[i] + parabola(near)) * RATE / 8192
        result.append(((starts[i] + size / 2) / RATE, (hz - SWEEP[0]) / SWEEP[1]))
    return np.array(result).reshape(-1, 2)


def sweep_metrics(x, speed):
    points = source_map(x)
    middle = points[(points[:, 1] > 0.3) & (points[:, 1] < SECONDS - 0.3)]
    rate = float(np.polyfit(middle[:, 0], middle[:, 1], 1)[0])
    error = (middle[:, 1] - middle[:, 0] * speed) * 1000
    return {
        "duration_error_ms": (len(x) / RATE - SECONDS / speed) * 1000,
        "rate_error_pct": (rate / speed - 1) * 100,
        "source_offset_ms": float(np.median(error)),
        "source_jitter_p95_ms": float(
            np.percentile(np.abs(error - np.median(error)), 95)
        ),
    }


def click_metrics(x, speed):
    peak = np.abs(click()).max()
    hits = np.flatnonzero(np.abs(x) > peak / 4)
    # Samples closer than 5 ms belong to one click.
    groups = np.split(hits, np.flatnonzero(np.diff(hits) > 0.005 * RATE) + 1)
    found = [(g[0] / RATE, np.abs(x[g]).max()) for g in groups if len(g)]
    expected = click_times() / speed
    owners = {}
    for at, level in found:
        i = int(np.abs(expected - at).argmin())
        if abs(expected[i] - at) < 0.06:
            owners.setdefault(i, []).append((at - expected[i], level))
    levels = [db(max(v for _, v in o) / peak) for o in owners.values()]
    return {
        "clicks": len(expected),
        "missing": len(expected) - len(owners),
        "repeated": sum(len(o) - 1 for o in owners.values()),
        "stray": len(found) - sum(map(len, owners.values())),
        "level_min_db": min(levels, default=None),
    }


def voice_metrics(x, speed, offset):
    """Pitch error against the known contour inside voiced syllables.

    The offset is where the sweep says the engine reads its source, in seconds,
    so a constant lead or lag is not counted as a pitch error.
    """
    size, pad = 2400, 8192
    window = np.hanning(size)
    norm = np.fft.irfft(np.abs(np.fft.rfft(window, pad)) ** 2)
    errors = []
    for start in range(0, len(x) - size, 480):
        a, b = ((v / RATE * speed + offset) % 0.5 for v in (start, start + size))
        if not 0.04 < a < b < 0.34:
            continue
        hz = voice_pitch((start + size / 2) / RATE * speed + offset)
        r = np.fft.irfft(
            np.abs(np.fft.rfft(x[start : start + size] * window, pad)) ** 2
        )
        r = r[:800] / norm[:800] / r[0] * norm[0]
        # The first strong peak between 60 and 600 Hz, so an octave error counts.
        peaks = np.flatnonzero((r[80:-1] >= r[79:-2]) & (r[80:-1] >= r[81:])) + 80
        if not len(peaks):
            errors.append(1200.0)
            continue
        lag = int(peaks[r[peaks] > 0.9 * r[peaks].max()][0])
        lag += parabola(r[lag - 1 : lag + 2])
        errors.append(abs(1200 * np.log2(RATE / lag / hz)))
    return {
        "median_cents": float(np.median(errors)),
        "p95_cents": float(np.percentile(errors, 95)),
        "over_50_cents_pct": float(np.mean(np.array(errors) > 50) * 100),
    }


def spectrum_change(before, after):
    """Mean absolute change in third-octave level after matching loudness."""

    def bands(x):
        frames = x[: len(x) // 4096 * 4096].reshape(-1, 4096) * np.hanning(4096)
        power = (np.abs(np.fft.rfft(frames)) ** 2).mean(axis=0)
        f = np.fft.rfftfreq(4096, 1 / RATE)
        edges = 100 * 2 ** (np.arange(20) / 3)
        return np.array(
            [
                10 * np.log10(power[(f >= a) & (f < b)].sum() + 1e-12)
                for a, b in itertools.pairwise(edges)
            ]
        )

    change = bands(after) - bands(before)
    return float(np.abs(change - np.median(change)).mean())


def change_metrics(sweep, steady, sweep_marks, steady_marks):
    points = source_map(sweep[:, 0])
    rows = []
    speed, previous = 1.0, 0.0
    ends = [m["frame"] / RATE for m in sweep_marks[1:]] + [len(sweep) / RATE]
    for mark, other, end in zip(sweep_marks, steady_marks, ends, strict=True):
        at, wanted = mark["frame"] / RATE, mark["speed"]

        def offset(a, b, rate):
            near = points[(points[:, 0] > a) & (points[:, 0] < b)]
            return float(np.median(near[:, 1] - near[:, 0] * rate))

        before = offset(max(previous + 0.3, at - 0.6), at - 0.03, speed)
        after = offset(at + 0.3, end - 0.03, wanted)
        frame = other["frame"]
        part = steady[max(0, frame - 480) : frame + RATE // 2]
        rows.append(
            {
                "from": speed,
                "to": wanted,
                # Where the two constant-speed lines cross.
                "delay_ms": ((before - after) / (wanted - speed) - at) * 1000,
                **continuity(part, 220),
            }
        )
        speed, previous = wanted, at
    return rows


def seek_metrics(sweep, marks):
    rows = []
    for mark in marks:
        part = sweep[mark["frame"] : mark["frame"] + RATE]
        points = source_map(part[:, 0])
        near = points[points[:, 0] > 0.4]
        offset = float(np.median(near[:, 1] - near[:, 0] * SEEK_SPEED))
        level = envelope(part[: RATE // 2, 0], 5)
        rows.append(
            {
                "target": mark["target"],
                "landing_error_ms": (mark["position"] - mark["target"]) * 1000,
                "call_ms": mark["ms"],
                # Output time from the request until the target would be heard.
                "target_heard_ms": (mark["target"] - offset) / SEEK_SPEED * 1000,
                "below_half_level_ms": float(
                    (level < LEVEL / np.sqrt(8)).sum() / RATE * 1000
                ),
                "silence_ms": longest_silence(part[: RATE // 2]),
            }
        )
    return rows


# --- Engines ---------------------------------------------------------------


def run(*command):
    result = subprocess.run(
        [str(c) for c in command], capture_output=True, text=True, check=False
    )
    if result.returncode:
        raise RuntimeError(f"{Path(str(command[0])).name}: {result.stderr[-600:]}")
    return result.stdout


def report(*command):
    return json.loads(run(*command).splitlines()[-1])


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def stereo(path):
    if path.suffix == ".s16":
        return np.fromfile(path, "<i2").reshape(-1, 2) / 32768
    return np.fromfile(path, "<f4").reshape(-1, 2).astype(float)


def changes_args():
    return [f"{at}:{speed}" for at, speed in CHANGES]


def timing_passes(name, count):
    """Only one fixture supplies timings. Render the others once."""
    return count if name == "sweep" else 1


class Rust:
    label = "Rust WSOLA"
    renders = 2
    exact = True

    def __init__(self, tmp, root=ROOT):
        core = root / "packages/core"
        run(
            *[
                "cargo",
                "build",
                "-j",
                "1",
                "--release",
                "--locked",
                "--no-default-features",
            ],
            *[
                "--features",
                "playback",
                "--example",
                "playback_speed",
                "--manifest-path",
            ],
            core / "Cargo.toml",
        )
        target = Path(os.environ.get("CARGO_TARGET_DIR", core / "target"))
        self.tool = target / "release/examples/playback_speed"
        playback = core / "src/playback"
        # speech.py can also build older snapshots, before the scaler moved.
        scaler = root / "packages/audio/src/time_scale.rs"
        if not scaler.is_file():
            scaler = playback / "time_scale.rs"
        self.version = ", ".join(
            f"{path.name} {digest(path)[:12]}"
            for path in (scaler, playback / "decoder.rs", playback / "engine.rs")
        )

    def scale(self, folder, name, speed, out):
        path = out.with_suffix(".f32")
        source = folder / f"{name}.f32"
        passes = timing_passes(name, 5)
        return path, report(self.tool, "scale", source, path, speed, passes)

    def file(self, folder, speed, out):
        """The app's decoder feeds WSOLA whole packets, here 1,152 frames."""
        path = out / f"decoded-{speed}.f32"
        report(self.tool, "decode", folder / "sweep.wav", path, speed)
        return sweep_metrics(stereo(path)[:, 0], speed)

    def changes(self, folder, name, out):
        path = out.with_suffix(".f32")
        wav = folder / f"{name}.wav"
        return path, report(self.tool, "changes", wav, path, 1, *changes_args())

    def seek(self, folder, out):
        path = out.with_suffix(".f32")
        wav = folder / "sweep.wav"
        return path, report(self.tool, "seek", wav, path, SEEK_SPEED, *SEEKS)

    def transport(self, folder, speed):
        return report(self.tool, "transport", folder / "sweep.wav", speed)


class Sonic:
    label = "Android Sonic"
    renders = 2
    exact = True

    def __init__(self, tmp):
        gradle = (ROOT / "apps/android/app/build.gradle.kts").read_text()
        version = re.search(r"media3-exoplayer:([\d.]+)", gradle).group(1)
        cache = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle"))
        cache /= "caches/modules-2/files-2.1"

        def newest(pattern, base=cache):
            found = sorted(base.glob(pattern))
            if not found:
                raise RuntimeError(f"{pattern} is missing. Build the Android app first")
            return found[-1]

        aar = newest(f"androidx.media3/media3-common/{version}/*/*.aar")
        with zipfile.ZipFile(aar) as archive:
            (tmp / "media3.jar").write_bytes(archive.read("classes.jar"))
        sdk = Path(os.environ.get("ANDROID_HOME", Path.home() / "Library/Android/sdk"))
        jars = [
            tmp / "media3.jar",
            newest("com.google.guava/guava/*/*/guava-*-android.jar"),
            newest("platforms/android-*/android.jar", sdk),  # signatures only
        ]
        studio = "/Applications/Android Studio.app/Contents/jbr/Contents/Home"
        java = Path(
            os.environ.get("PODLIST_JAVA_HOME")
            or (studio if Path(studio).exists() else os.environ.get("JAVA_HOME", ""))
        )
        classes = tmp / "java"
        path = os.pathsep.join(map(str, [*jars, classes]))
        source = ENGINES / "Sonic.java"
        run(java / "bin/javac", "-nowarn", "-cp", path, "-d", classes, source)
        self.command = [java / "bin/java", "-cp", path, "Sonic"]
        self.version = f"Media3 {version}"

    def go(self, mode, folder, name, out, speed, *rest):
        path = out.with_suffix(".s16")
        source = folder / f"{name}.s16"
        return path, report(*self.command, mode, source, path, speed, *rest)

    def scale(self, folder, name, speed, out):
        # Later passes run compiled code.
        return self.go("scale", folder, name, out, speed, timing_passes(name, 8))

    def changes(self, folder, name, out):
        return self.go("changes", folder, name, out, 1, *changes_args())

    def seek(self, folder, out):
        return self.go("seek", folder, "sweep", out, SEEK_SPEED, *SEEKS)


class Apple:
    label = "Apple time-domain"
    renders = 3  # AVFoundation does not repeat itself exactly
    exact = False

    def __init__(self, tmp):
        if platform.system() != "Darwin":
            raise RuntimeError("AVFoundation needs macOS")
        source = tmp / "main.swift"  # top-level await needs this name
        shutil.copy(ENGINES / "apple.swift", source)
        self.tool = tmp / "apple"
        run(*["xcrun", "swiftc", "-O", "-suppress-warnings"], source, "-o", self.tool)
        self.version = f"macOS {platform.mac_ver()[0]} AVAssetReader"

    def scale(self, folder, name, speed, out):
        path = out.with_suffix(".f32")
        wav = folder / f"{name}.wav"
        return path, report(self.tool, wav, path, speed, timing_passes(name, 3))


class Browser:
    label = "Chromium"

    def __init__(self, tmp):
        self.version = "Chromium, headless"

    def capture(self, folder, names, out, tmp):
        """Every real-time capture for one repeat, sharing one browser."""
        jobs = [
            {"key": ("scale", n, s), "name": n, "speed": s}
            for s in SPEEDS
            for n in names
        ]
        for n in ("sweep", "steady"):
            jobs.append(
                {"key": ("changes", n), "name": n, "speed": 1, "changes": CHANGES}
            )
        jobs.append(
            {"key": ("seek",), "name": "sweep", "speed": SEEK_SPEED, "seeks": SEEKS}
        )
        for i, job in enumerate(jobs):
            job["input"] = str(folder / f"{job['name']}.wav")
            job["output"] = str(out / f"browser-{i}.f32")
        path = tmp / "jobs.json"
        path.write_text(json.dumps(jobs))
        result = report("node", ENGINES / "browser.mjs", path)
        self.version = f"Chromium {result['version']}, headless"
        captures = {}
        for job, details in zip(jobs, result["results"], strict=True):
            pcm = stereo(Path(job["output"]))
            for mark in details["changes"] + details["seeks"]:
                mark["frame"] = max(0, mark["frame"] - details["first"])
            if job["key"][0] == "scale":
                # The graph runs before and after the media does.
                heard = np.flatnonzero(np.abs(pcm[:, 0]) > 1e-5)
                pcm = pcm[heard[0] : heard[-1] + 1]
            captures[job["key"]] = pcm, details
        return captures


def controls(source, speed):
    """Simulated faults with known answers. These are not PodList engines."""
    n = int(len(source) / speed)
    at = np.arange(n) * speed
    resampled = np.interp(at, np.arange(len(source)), source)
    block = round(0.0313 * RATE)
    index = np.arange(n)
    cut = source[
        np.minimum(
            (index // block * block * speed).astype(int) + index % block,
            len(source) - 1,
        )
    ]
    return {
        "Control: resampled": np.column_stack((resampled, resampled / 2)),
        "Control: hard cuts": np.column_stack((cut, cut / 2)),
    }


# --- Report ----------------------------------------------------------------


def measure(name, pcm, speed, source, offset=0.0):
    x = pcm[:, 0]
    if name == "tones":
        return tone_metrics(pcm, speed)
    if name == "sweep":
        return sweep_metrics(x, speed)
    if name == "clicks":
        return click_metrics(x, speed)
    if name == "voice":
        return voice_metrics(x, speed, offset)
    return {"spectrum_change_db": spectrum_change(source, x)}


# A fault in any repeat counts, so these report the worst one instead.
WORST = dict.fromkeys(
    ("step_ratio", "sidebands_db", "rise_db", "silence_ms", "missing", "repeated"), max
) | {"dip_db": min, "level_min_db": min}


def middle(values, name=""):
    """Combine matching leaves across repeats: the median, or the worst fault."""
    first = values[0]
    if isinstance(first, dict):
        return {k: middle([v[k] for v in values], k) for k in first}
    if isinstance(first, list):
        return [middle(list(v)) for v in zip(*values, strict=True)]
    if isinstance(first, (int, float)) and not isinstance(first, bool):
        known = [v for v in values if v is not None] or [np.nan]
        return float(WORST.get(name, np.median)(known))
    return first


def spread(values):
    """The largest range of any leaf metric, keyed by metric name."""
    out = {}

    def visit(items, key):
        if isinstance(items[0], dict):
            for k in items[0]:
                visit([v[k] for v in items], k)
        elif isinstance(items[0], list):
            for v in zip(*items, strict=True):
                visit(list(v), key)
        elif all(isinstance(v, (int, float)) for v in items):
            out[key] = max(out.get(key, 0), float(max(items) - min(items)))

    visit(values, "")
    return out


def table(headings, rows):
    def cell(v):
        if v is None or (isinstance(v, float) and np.isnan(v)):
            return "–"
        if not isinstance(v, float):
            return str(v)
        text = f"{v:.2f}" if abs(v) < 10 else f"{v:.1f}"
        return "0.00" if text == "-0.00" else text.replace("-", "−")

    lines = ["| " + " | ".join(headings) + " |"]
    lines.append("| --- |" + " ---: |" * (len(headings) - 1))
    lines += ["| " + " | ".join(map(cell, row)) + " |" for row in rows]
    return "\n".join(lines) + "\n"


def markdown(data):
    text = ["# Playback speed comparison\n"]
    for name, info in data["engines"].items():
        text.append(
            f"- {name}: {info.get('version') or 'NOT MEASURED, ' + info['error']}"
        )
    measured = {n: i for n, i in data["engines"].items() if "scale" in i}
    everything = {**measured, **data["controls"]}

    def rows(pick, source=everything):
        return [
            [name, f"{speed}x", *pick(info["scale"][str(speed)])]
            for speed in SPEEDS
            for name, info in source.items()
            if str(speed) in info["scale"]
        ]

    text.append("\n## Offline and captured samples\n\n### Length and source position\n")
    text.append(
        table(
            [
                "Path",
                "Speed",
                "Length error ms",
                "Rate error %",
                "Source offset ms",
                "Jitter p95 ms",
            ],
            rows(lambda s: list(s["sweep"].values()), measured),
        )
    )
    if files := measured.get(Rust.label, {}).get("file"):
        text.append(
            "\nThe Rust file decoder, which feeds WSOLA one packet at a time:\n"
        )
        head = ["Speed", "Length error ms", "Rate error %"]
        rows_ = [[f"{s}x", *list(m.values())[:2]] for s, m in files.items()]
        text.append(table(head, rows_))
    text.append("\n### Pitch\n")
    text.append(
        table(
            [
                "Path",
                "Speed",
                *(f"{hz} Hz cents" for hz in TONES),
                "Voice median cents",
                "Voice p95 cents",
                "Voice >50 cents %",
            ],
            rows(
                lambda s: [
                    *(s["tones"][str(hz)]["cents"] for hz in TONES),
                    *s["voice"].values(),
                ]
            ),
        )
    )
    text.append("\n### Discontinuities on steady tones\n")
    text.append(
        table(
            [
                "Path",
                "Speed",
                *(
                    f"{hz} Hz {m}"
                    for hz in TONES
                    for m in ("step ×", "sidebands dB", "dip dB")
                ),
                "Silence ms",
            ],
            rows(
                lambda s: [
                    *(
                        s["tones"][str(hz)][k]
                        for hz in TONES
                        for k in ("step_ratio", "sidebands_db", "dip_db")
                    ),
                    max(t["silence_ms"] for t in s["tones"].values()),
                ]
            ),
        )
    )
    text.append("\n### Clicks and spectrum\n")
    text.append(
        table(
            [
                "Path",
                "Speed",
                "Lost",
                "Repeated",
                "Stray",
                "Weakest kept dB",
                "Spoken spectrum change dB",
            ],
            rows(
                lambda s: [
                    *(
                        f"{s['clicks'][k]:.0f}/{s['clicks']['clicks']:.0f}"
                        for k in ("missing", "repeated", "stray")
                    ),
                    s["clicks"]["level_min_db"],
                    s.get("spoken", {}).get("spectrum_change_db"),
                ]
            ),
        )
    )
    text.append("\n### Changing speed\n")
    text.append(
        table(
            ["Path", "Change", "Delay ms", "Step ×", "Dip dB", "Silence ms"],
            [
                [
                    n,
                    f"{c['from']:g} to {c['to']:g}x",
                    c["delay_ms"],
                    c["step_ratio"],
                    c["dip_db"],
                    c["silence_ms"],
                ]
                for n, i in measured.items()
                for c in i.get("changes", [])
            ],
        )
    )
    text.append(f"\n### Seeking at {SEEK_SPEED}x\n")
    text.append(
        table(
            [
                "Path",
                "Target s",
                "Landing error ms",
                "Call ms",
                "Target heard ms",
                "Below half level ms",
                "Silence ms",
            ],
            [
                [n, *(float(v) for v in s.values())]
                for n, i in measured.items()
                for s in i.get("seeks", [])
            ],
        )
    )
    text.append("\n## Processing cost, best pass\n")
    text.append(
        table(
            ["Path", "Speed", "ms per source second"],
            [
                [n, f"{s}x", i["scale"][str(s)]["ms_per_second"]]
                for s in SPEEDS
                for n, i in measured.items()
                if i["scale"][str(s)].get("ms_per_second") is not None
            ],
        )
    )
    text.append("\n## Transport without a device\n")
    text.append(
        table(
            [
                "Path",
                "Speed",
                "End error ms",
                "Change ack ms",
                "Change heard ms",
                "Seek ack ms",
            ],
            [
                [
                    n,
                    f"{s}x",
                    t["end_error_ms"],
                    t.get("change_ack_ms"),
                    t.get("change_heard_ms"),
                    t.get("seek_ack_ms"),
                ]
                for n, i in measured.items()
                for s, t in i.get("transport", {}).items()
            ],
        )
    )
    text.append("\n## Largest range across repeats\n")
    varied = {
        n: i["spread"] for n, i in measured.items() if len(i.get("passes", [])) > 1
    }
    names = sorted({k for ranges in varied.values() for k in ranges})
    if varied:
        ranges = [[k, *(v.get(k) for v in varied.values())] for k in names]
        text.append(table(["Metric", *varied], ranges))
    for name, info in measured.items():
        if "renders" in info:
            same = info["renders"] - info["renders_differ"]
            text.append(
                f"- {name}: {same} of {info['renders']} renders repeated exactly"
            )
    text.append("\n## Unverified\n")
    text += [f"- {line}" for line in data["unverified"]]
    text.append("\n## Checks\n")
    text += [f"- {p}" for p in data["problems"]] or ["All harness checks passed."]
    return "\n".join(text) + "\n"


def offline(engine, sources, folder, out):
    """Every complete render, with a digest to compare them."""
    jobs = [("scale", n, s) for s in SPEEDS for n in sources if n != "steady"]
    if hasattr(engine, "changes"):
        jobs += [("changes", n, None) for n in ("sweep", "steady")]
    if hasattr(engine, "seek"):
        jobs.append(("seek", "sweep", None))

    def render(item):
        turn, (kind, name, speed) = item
        stem = out / f"{engine.label}-{kind}-{name}-{speed}-{turn}".replace(".", "_")
        if kind == "scale":
            path, details = engine.scale(folder, name, speed, stem)
        elif kind == "changes":
            path, details = engine.changes(folder, name, stem)
        else:
            path, details = engine.seek(folder, stem)
        details["digest"] = digest(path)
        return stereo(path), details

    items = [(turn, job) for turn in range(engine.renders) for job in jobs]
    with ThreadPoolExecutor(2) as pool:
        results = list(pool.map(render, items))
    size = len(jobs)
    return [
        dict(zip(jobs, results[i : i + size], strict=True))
        for i in range(0, len(results), size)
    ]


def summarize(captures, sources):
    """Metrics for one complete pass of one engine."""
    result = {"scale": {str(s): {} for s in SPEEDS}}
    for speed in SPEEDS:
        row = result["scale"][str(speed)]
        for name in [n for n in ("sweep", *sources) if n != "steady"]:
            if name not in row:
                offset = row["sweep"]["source_offset_ms"] / 1000 if row else 0
                pcm = captures["scale", name, speed][0]
                row[name] = measure(name, pcm, speed, sources[name], offset)
    if ("changes", "sweep", None) in captures:
        a, b = (captures["changes", n, None] for n in ("sweep", "steady"))
        result["changes"] = change_metrics(a[0], b[0], a[1]["changes"], b[1]["changes"])
    if ("seek", "sweep", None) in captures:
        pcm, details = captures["seek", "sweep", None]
        result["seeks"] = seek_metrics(pcm, details["seeks"])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeat", type=int, default=1, help="browser captures")
    parser.add_argument(
        "--engine", action="append", choices=["rust", "sonic", "apple", "browser"]
    )
    args = parser.parse_args()
    if args.repeat < 1:
        parser.error("--repeat must be at least 1")
    kinds = {"rust": Rust, "sonic": Sonic, "apple": Apple, "browser": Browser}
    chosen = [kinds[k] for k in args.engine or kinds]
    RESULTS.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="speed-", dir=RESULTS))
    data = {
        "machine": f"{platform.platform()} {platform.machine()}",
        "engines": {},
        "controls": {},
        "unverified": list(UNVERIFIED),
        "problems": [],
    }
    problems = data["problems"]
    renders = {}
    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        out = tmp / "out"
        out.mkdir()
        sources = fixtures()
        speech = spoken(tmp)
        if speech is None:
            data["unverified"].append("Spoken input and blind pairs: no macOS voice")
        else:
            sources["spoken"] = speech
        for name, pcm in sources.items():
            write_fixture(folder, name, pcm)
        data["fixtures"] = {
            n: hashlib.sha256((folder / f"{n}.s16").read_bytes()).hexdigest()
            for n in sources
        }

        def prepare(kind):
            home = tmp / kind.__name__
            home.mkdir()
            try:
                return kind(home)
            except (RuntimeError, OSError) as error:
                return error

        with ThreadPoolExecutor(len(chosen)) as pool:
            engines = dict(zip(chosen, pool.map(prepare, chosen), strict=True))
        for kind, engine in engines.items():
            if isinstance(engine, Exception):
                data["engines"][kind.label] = {"error": str(engine)}
                data["unverified"].append(f"{kind.label}: {engine}")
                continue
            info = data["engines"][kind.label] = {}
            if kind is Browser:
                continue
            passes = offline(engine, sources, folder, out)
            captures = passes[0]
            changed = [
                job
                for job in captures
                if len({p[job][1]["digest"] for p in passes}) > 1
            ]
            if engine.exact:
                problems += [f"{kind.label} did not repeat {job}" for job in changed]
                passes = passes[:1]
            with ThreadPoolExecutor(2) as pool:
                metrics = list(pool.map(lambda p: summarize(p, sources), passes))
            info.update(middle(metrics), version=engine.version)
            info.update(renders_differ=len(changed), renders=len(captures))
            if len(metrics) > 1:
                info.update(spread=spread(metrics), passes=metrics)
            for job, (pcm, _) in captures.items():
                if job[:2] == ("scale", "spoken"):
                    renders[kind.label, job[2]] = pcm
            if kind is Rust:
                info["file"] = {
                    str(s): engine.file(folder, s, out) for s in (*SPEEDS, 3.0)
                }
            for speed in SPEEDS:
                info["scale"][str(speed)]["ms_per_second"] = (
                    min(p["scale", "sweep", speed][1]["ms"] for p in passes) / SECONDS
                )
        rust, browser = (engines.get(k) for k in (Rust, Browser))
        # Real-time work runs after the CPU-heavy renders, side by side.
        with ThreadPoolExecutor(len(SPEEDS)) as pool:
            if isinstance(rust, Rust):
                rows = pool.map(lambda s: rust.transport(folder, s), SPEEDS)
                data["engines"][Rust.label]["transport"] = rows
            if isinstance(browser, Browser):
                info = data["engines"][Browser.label]
                passes, ends = [], []
                names = [n for n in sources if n != "steady"]
                try:
                    for _ in range(args.repeat):
                        raw = browser.capture(folder, names, out, tmp)
                        captures = {
                            (
                                k[0],
                                k[1] if len(k) > 1 else "sweep",
                                k[2] if len(k) > 2 else None,
                            ): v
                            for k, v in raw.items()
                        }
                        passes.append(summarize(captures, sources))
                        passes[-1]["missed_quanta"] = sum(
                            d["missed"] for _, d in raw.values()
                        )
                        ends.append(
                            {
                                str(s): {
                                    "ended_ms": raw["scale", "sweep", s][1]["ended_ms"]
                                }
                                for s in SPEEDS
                            }
                        )
                        for s in SPEEDS:
                            if "spoken" in sources:
                                renders[Browser.label, s] = raw["scale", "spoken", s][0]
                    info.update(middle(passes), version=browser.version)
                    info.update(
                        spread=spread(passes), passes=passes, transport=middle(ends)
                    )
                except (RuntimeError, OSError) as error:
                    info["error"] = str(error)
                    data["unverified"].append(f"{Browser.label}: {error}")
            if isinstance(rust, Rust):
                data["engines"][Rust.label]["transport"] = {
                    str(s): r for s, r in zip(SPEEDS, rows, strict=True)
                }
        for info in data["engines"].values():
            for speed, row in info.get("transport", {}).items():
                row["end_error_ms"] = row["ended_ms"] - SECONDS / float(speed) * 1000

    for speed in SPEEDS[1:]:
        for label in ("Control: resampled", "Control: hard cuts"):
            info = data["controls"].setdefault(label, {"scale": {}})
            info["scale"][str(speed)] = {
                n: measure(n, controls(sources[n], speed)[label], speed, sources[n])
                for n in sources
                if n not in ("steady", "sweep")
            }
        shifted = data["controls"]["Control: resampled"]["scale"][str(speed)]
        expected = 1200 * np.log2(speed)
        if abs(shifted["tones"]["220"]["cents"] - expected) > 1:
            problems.append(
                f"The pitch metric missed the resampled control at {speed}x"
            )
        cut = data["controls"]["Control: hard cuts"]["scale"][str(speed)]
        if cut["tones"]["220"]["step_ratio"] < 3:
            problems.append(f"The step metric missed the hard-cut control at {speed}x")
    for name, info in data["engines"].items():
        for hz, tone in info.get("scale", {}).get("1.0", {}).get("tones", {}).items():
            if abs(tone["cents"]) > 0.5 or tone["step_ratio"] > 1.05:
                problems.append(f"{name} is not clean at 1x and {hz} Hz")

    for (label, speed), pcm in renders.items():
        name = f"{label.lower().replace(' ', '-')}-{speed:g}x.wav"
        ints = np.round(np.clip(pcm, -1, 32767 / 32768) * 32768).astype("<i2")
        save_pcm(folder / name, array.array("h", ints.tobytes()))
    pairs = folder / "listening"
    key = {}
    for speed in SPEEDS[1:]:
        ready = [(n, renders[n, s]) for n, s in renders if s == speed]
        for a, b in itertools.combinations(ready, 2):
            pairs.mkdir(exist_ok=True)
            choices = [
                (n, array.array("f", p.astype("<f4").tobytes())) for n, p in (a, b)
            ]
            number = len(key) + 1
            key[number] = dict(speed=speed, **blind_pair(pairs, number, choices))
    if key:
        head = "Pair,Clearer words (A/B/tie),Fewer artifacts (A/B/tie),Preferred (A/B/tie),Time and notes\n"
        (pairs / "ratings.csv").write_text(head + "".join(f"{n},,,,\n" for n in key))
        names = (p.name for p in sorted(pairs.glob("*.wav")))
        (pairs / "listen.m3u8").write_text("".join(f"{n}\n" for n in names))
        (pairs / "reveal.json").write_text(json.dumps(key, indent=2) + "\n")
    for path in (*folder.glob("*.f32"), *folder.glob("*.s16")):
        path.unlink()
    (folder / "report.json").write_text(json.dumps(data, indent=2) + "\n")
    (folder / "report.md").write_text(markdown(data))
    print((folder / "report.md").read_text())
    print(f"Saved in {folder}")
    return 1 if problems else 0


if __name__ == "__main__":
    raise SystemExit(main())
