# /// script
# requires-python = "==3.11.*"
# dependencies = ["numpy==2.4.6", "scipy==1.17.1"]
# ///
"""Compare AVPlayer with the sample-buffer prototype, through the app's own player class.

Give it the folder of a finished speech.py run. This opens the default output at zero
volume and plays in real time, for about a minute. Everything it saves is derived from
the recordings and stays under test-results/. See docs/performance/apple-sample-buffer.md.
"""

import argparse
import hashlib
import json
import os
import subprocess
import tempfile
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import numpy as np
import speech
import speed as base
from quality import RESULTS
from verify import RATE

APPLE = base.ROOT / "apps/apple/Sources"
SOURCES = ("PlayerAudio", "PlaybackTiming", "SampleBufferAudio")
ENGINES = {"avplayer": "AVPlayer", "samples": "Sample buffers"}
# The player files need only these types from the app's domain module.
DOMAIN = """
public enum TrimSilence: Sendable { case off, gentle, balanced, aggressive }
public enum EnhanceSpeech: Sendable { case off, light, strong }
public struct ResolvedAudio: Equatable, Sendable {
    public let trimSilence: TrimSilence, normalizeVolume: Bool, enhanceSpeech: EnhanceSpeech
    public let monoAudio: Bool, volumeBoost: Bool
}
"""
README = """Compare the two files in each trial at one fixed volume. Turn off EQ,
loudness correction and crossfade. Each trial is the same speech at the same speed
from two engines in a random order, matched for loudness and length.

Fill in ratings.csv, then open ../key/reveal.json. The originals folder has each
excerpt at normal speed. ../raw names its engines, so leave it until you finish.
"""


def build():
    """Compile once for each state of the sources."""
    header = APPLE / "PodListAudio/include/PodListAudio.h"
    inputs = [
        *(APPLE / f"PodListUI/{name}.swift" for name in SOURCES),
        *[base.ENGINES / "apple-live.swift", header, Path(__file__)],
        *sorted((base.ROOT / "packages/audio/src").glob("*.rs")),
        *sorted((base.ROOT / "packages/audio/include").glob("*.h")),
    ]
    state = hashlib.sha256(b"".join(p.read_bytes() for p in inputs)).hexdigest()[:12]
    tmp = RESULTS / f"apple-tool-{state}"
    if (tmp / "live").exists():
        return tmp / "live"
    tmp.mkdir(exist_ok=True)
    target = ["-j1", "-target", f"{os.uname().machine}-apple-macos26.0"]
    swift = ["xcrun", "swiftc", *target, "-O", "-swift-version", "6"]
    (tmp / "Domain.swift").write_text(DOMAIN)
    base.run(
        *[*swift, "-parse-as-library", "-emit-module", "-emit-library", "-static"],
        *["-module-name", "PodListDomain", tmp / "Domain.swift"],
        *["-emit-module-path", tmp / "PodListDomain.swiftmodule"],
        *["-o", tmp / "libPodListDomain.a"],
    )
    (tmp / "module.modulemap").write_text(
        f'module PodListAudio {{ header "{header}" export * }}\n'
    )
    base.run(
        *["rustc", "+stable", "--edition=2021", "--crate-type", "staticlib"],
        *["-C", "panic=abort", "-C", "opt-level=3", "--crate-name", "podlist_audio"],
        *[base.ROOT / "packages/audio/src/lib.rs", "-o", tmp / "libpodlist_audio.a"],
    )
    # Swift takes top-level code only from a file called main.swift.
    main = tmp / "main.swift"
    main.write_text((base.ENGINES / "apple-live.swift").read_text())
    tool = tmp / "live"
    base.run(
        *[*swift, "-I", tmp, "-L", tmp, "-lPodListDomain", "-lpodlist_audio"],
        *[APPLE / f"PodListUI/{name}.swift" for name in SOURCES],
        *[main, "-o", tool],
    )
    return tool


def captured(path, engine, source, speed):
    pcm = base.stereo(path)
    if engine == "samples":
        return pcm
    # The tap runs before the first sound arrives and after the last one.
    heard, own = (np.flatnonzero(np.abs(x).max(axis=1) > 1e-5) for x in (pcm, source))
    lead = np.zeros((round(own[0] / speed), 2))
    return np.concatenate((lead, pcm[heard[0] : heard[-1] + 1]))


def measure(job):
    source, pcm, speed = job
    return {
        **speech.measure(source, pcm, speed),
        "gaps": speech.gaps(source, pcm, speed),
    }


def row(engine, speed, found):
    passes = len({r["pass"] for r in found})
    bursts = sum(r["bursts"] for r in found)
    weak = sum(r["bursts_weak_pct"] * r["bursts"] for r in found) / bursts

    def mean(name):
        return np.mean([r[name] for r in found if r[name] is not None])

    cells = [
        engine,
        f"{speed:g}×",
        *(f"{sum(r[k] for r in found) / passes:g}" for k in ("clicks", "dropouts")),
        f"{sum(len(r['gaps']) for r in found) / passes:g}",
        f"{weak:.1f}%",
        *(f"{mean(k):.1f}" for k in ("length_error_ms", "offset_ms", "jitter_p95_ms")),
        f"{mean('similarity'):.2f}",
        f"{mean('pitch_over_50_pct'):.1f}%",
    ]
    return f"| {' | '.join(cells)} |\n"


def table(renders):
    names = "Engine, Speed, Spikes, Dropouts, Gaps, Weak bursts, Length ms, Offset ms"
    names += ", Variation p95 ms, Similarity, Pitch over 50 cents"
    names = names.split(", ")
    out = f"| {' | '.join(names)} |\n" + "| --- " * len(names) + "|\n"
    for engine in ENGINES.values():
        for speed in base.SPEEDS:
            found = [r for r in renders if (r["engine"], r["speed"]) == (engine, speed)]
            if found:
                out += row(engine, speed, found)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="a finished speech.py run")
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--drift", type=int, default=40, help="seconds")
    args = parser.parse_args()
    files = sorted(args.folder.glob("recording-*.wav"))
    if not files:
        parser.error("No recording-*.wav in that folder")
    sources = {f.stem: speech.stereo_wav(f) for f in files}
    folder = Path(tempfile.mkdtemp(prefix="apple-", dir=RESULTS))
    raw = folder / "raw"
    raw.mkdir()
    problems = []

    with tempfile.TemporaryDirectory() as directory:
        tmp = Path(directory)
        tool = build()
        t = np.arange(20 * RATE) / RATE
        tone = base.LEVEL * np.sin(2 * np.pi * 220 * t)
        speech.save(tmp / "tone.wav", np.column_stack((tone, tone / 2)))
        speech.save(tmp / "quiet.wav", np.zeros(((args.drift + 8) * RATE, 2)))

        def play(job):
            kind, engine, *rest = job
            try:
                return base.report(tool, kind, engine, *rest)
            except (RuntimeError, ValueError, IndexError) as error:
                problems.append(f"{kind} {engine}: {error}")
                return None

        # The clock runs beside the captures. Real-time playback mostly waits.
        with ThreadPoolExecutor(2) as clock:
            drift = clock.map(
                play, [("drift", e, tmp / "quiet.wav", args.drift) for e in ENGINES]
            )
            jobs = [
                (n, s, e, i)
                for i in range(args.repeat)
                for s in base.SPEEDS
                for n in sources
                for e in ENGINES
            ]

            def path(n, s, e, i):
                return tmp / f"{n}-{s}-{e}-{i}.f32"

            with ThreadPoolExecutor(2 * len(sources)) as pool:
                details = list(
                    pool.map(
                        play,
                        [
                            (
                                "capture",
                                e,
                                args.folder / f"{n}.wav",
                                path(n, s, e, i),
                                s,
                            )
                            for n, s, e, i in jobs
                        ],
                    )
                )
            drift = dict(zip(ENGINES.values(), drift, strict=True))
        # Response times come from a quieter machine: these two only.
        with ThreadPoolExecutor(2) as pool:
            control = dict(
                zip(
                    ENGINES.values(),
                    pool.map(
                        play,
                        [
                            ("control", e, tmp / "tone.wav", tmp / f"control-{e}.f32")
                            for e in ENGINES
                        ],
                    ),
                    strict=True,
                )
            )
        done = [(j, d) for j, d in zip(jobs, details, strict=True) if d]
        pcms = [captured(path(*j), j[2], sources[j[0]], j[1]) for j, _ in done]
        # Every packet as queued, so this covers the joins at each speed change.
        joins = base.continuity(
            base.stereo(tmp / "control-samples.f32")[RATE // 10 :], 220
        )

    with ProcessPoolExecutor(3) as pool:
        metrics = pool.map(
            measure,
            [(sources[j[0]], p, j[1]) for (j, _), p in zip(done, pcms, strict=True)],
        )
        renders = [
            {"engine": ENGINES[e], "clip": n, "speed": s, "pass": i, **d, **m}
            for ((n, s, e, i), d), m in zip(done, metrics, strict=True)
        ]
    heard = {label: {} for label in ENGINES.values()}
    for ((n, s, e, i), _), pcm in zip(done, pcms, strict=True):
        speech.save(raw / speech.raw_name(n, s, ENGINES[e], i, args.repeat), pcm)
        if i == 0:
            # listening() takes a list of passes for each recording and speed.
            heard[ENGINES[e]][n, s] = [pcm]
    for r in renders:
        if r["speed"] == 1 and (r["similarity"] < 0.999 or r["clicks"] or r["gaps"]):
            problems.append(f"{r['engine']} is not clean at 1x on {r['clip']}")
        if r["active_pct"] < 40:
            problems.append(f"{r['engine']} went quiet on {r['clip']} at {r['speed']}x")
    pairs = None
    if len(done) == len(jobs):
        speech.README = README
        pairs = speech.listening(folder, heard, sources)
    data = {
        "macOS": subprocess.check_output(
            ["sw_vers", "-productVersion"], text=True
        ).strip(),
        "load": os.getloadavg(),
        "renders": renders,
        "control": control,
        "joins": joins,
        "drift": drift,
        "blind": pairs,
        "problems": problems,
    }
    (folder / "report.json").write_text(json.dumps(data, indent=2) + "\n")
    text = table(renders)
    (folder / "report.md").write_text(text)
    print(text)
    print(
        json.dumps(
            {k: data[k] for k in ("control", "joins", "drift", "blind", "load")},
            indent=1,
        )
    )
    cpu = {
        e: [round(r["cpu_ms_per_s"], 1) for r in renders if r["engine"] == e]
        for e in ENGINES.values()
    }
    late = [r["health"] for r in renders if "health" in r]
    print("cpu ms per s", cpu)
    print(
        "late",
        sum(h["late"] for h in late),
        "least notice",
        min(h["lead"] for h in late),
    )
    print(folder)
    if problems:
        raise SystemExit("\n".join(problems))


if __name__ == "__main__":
    main()
