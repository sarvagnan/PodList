"""macOS CPU and estimated process energy per second of decoded audio."""

import array
import ctypes as c
import json
import statistics
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parents[2] / "packages/audio"
DRIVER = CRATE / "target/release/examples/buffered"


def benchmark(folder):
    subprocess.run(
        [
            "cargo",
            "+stable",
            "build",
            "--locked",
            "--release",
            "--features",
            "buffered-prototype",
            "--example",
            "buffered",
        ],
        cwd=CRATE,
        check=True,
    )
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        with (tmp / "clips.f32").open("wb") as out:
            for i in range(1, 5):
                with wave.open(str(folder / f"recording-{i}.wav")) as wav:
                    assert (
                        wav.getframerate(),
                        wav.getnchannels(),
                        wav.getsampwidth(),
                    ) == (48000, 2, 2)
                    assert wav.getnframes() == 24 * 48000
                    samples = array.array("h", wav.readframes(wav.getnframes()))
                    array.array("f", (x / 32768 for x in samples)).tofile(out)
        lib = tmp / "usage.dylib"
        subprocess.run(
            ["cc", "-Wall", "-Werror", "-dynamiclib", HERE / "counters.c", "-o", lib],
            check=True,
        )
        snapshot = c.CDLL(str(lib)).snapshot
        snapshot.argtypes = [c.c_int, c.POINTER(c.c_double), c.POINTER(c.c_double)]
        with subprocess.Popen(
            [DRIVER, "energy"],
            cwd=tmp,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        ) as process:

            def read():
                cpu, energy = c.c_double(), c.c_double()
                if snapshot(process.pid, c.byref(cpu), c.byref(energy)):
                    raise RuntimeError("Per-process energy unavailable")
                return cpu.value, energy.value

            assert process.stdout.readline().strip() == "ready"
            modes = ["online", "first", "cached"]
            results = {name: [] for name in modes}
            # Warm every path, then rotate first position. Each batch processes
            # the four contiguous clips four times (384 seconds).
            for i in range(7):
                for name in modes:
                    before = read()
                    print(name, file=process.stdin, flush=True)
                    assert process.stdout.readline().strip() == "done"
                    cpu, energy = read()
                    if i:
                        results[name].append(
                            [(cpu - before[0]) / 384, (energy - before[1]) * 1000 / 384]
                        )
                modes = modes[1:] + modes[:1]
            process.stdin.close()
            assert process.wait(timeout=10) == 0
        for name, rows in results.items():
            assert all(cpu > 0 and energy > 0 for cpu, energy in rows)
            print(
                json.dumps(
                    {
                        "mode": name,
                        "median_cpu_ms_s": statistics.median(r[0] for r in rows),
                        "median_mJ_s": statistics.median(r[1] for r in rows),
                        "samples": rows,
                    }
                )
            )


if __name__ == "__main__":
    benchmark(Path(sys.argv[1]))
