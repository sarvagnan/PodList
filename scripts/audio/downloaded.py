"""Compare the native download scanner and renderer with ordinary playback on local clips."""

import argparse
import array
import ctypes as c
import statistics
import tempfile
from pathlib import Path

from buffered import SEEKS, seek_error
from quality import decode, uneven_levels
from verify import RATE, build, meter, render


def analyze(lib, pcm):
    lib.pl_scan_create.restype = c.c_void_p
    lib.pl_scan_input.restype = c.c_void_p
    lib.pl_scan_input.argtypes = [c.c_void_p]
    lib.pl_scan_destroy.argtypes = [c.c_void_p]
    lib.pl_scan_push.argtypes = [c.c_void_p, c.c_size_t]
    lib.pl_scan_finish.argtypes = [c.c_void_p]
    lib.pl_scan_finish.restype = c.c_size_t
    lib.pl_scan_gains.argtypes = [c.c_void_p]
    lib.pl_scan_gains.restype = c.POINTER(c.c_float)
    lib.pl_gain.argtypes = [c.c_void_p, c.c_float, c.c_float, c.c_int]
    scan = lib.pl_scan_create(RATE, 2)
    assert scan and pcm.typecode == "f"
    try:
        for pos in range(0, len(pcm), 4096):
            samples = min(4096, len(pcm) - pos)
            c.memmove(
                lib.pl_scan_input(scan), pcm.buffer_info()[0] + pos * 4, samples * 4
            )
            assert lib.pl_scan_push(scan, samples)
        n = lib.pl_scan_finish(scan)
        assert n == 240
        return lib.pl_scan_gains(scan)[:n]
    finally:
        lib.pl_scan_destroy(scan)


def mapped(lib, raw, gains, offset=0):
    def gain(frame):
        i, remainder = divmod(frame, RATE // 10)
        if i >= len(gains) - 1:
            return gains[-1]
        return gains[i] + (gains[i + 1] - gains[i]) * remainder / (RATE // 10)

    data = array.array("f", raw)
    player = lib.pl_create(RATE, 2)
    assert player
    try:
        for i in range(0, len(data), 2048):
            n = min(len(data) - i, 2048) // 2
            frame = offset + i // 2
            lib.pl_gain(player, gain(frame), gain(frame + n), n)
            lib.pl_render(player, data.buffer_info()[0] + 4 * i, None, n, 1, 0, 0, 0)
        return data
    finally:
        lib.pl_destroy(player)


def compare(lib, pcm):
    gains = analyze(lib, pcm)
    continuous = mapped(lib, pcm, gains)
    online = render(lib, pcm, frames=1024)[0]
    level, peak = meter(continuous)
    assert peak <= -1, peak
    before, after = [], []
    for frame in SEEKS:
        excerpt = pcm[2 * frame : 2 * frame + RATE]
        before.append(seek_error(render(lib, excerpt, frames=1024)[0], online, frame))
        after.append(seek_error(mapped(lib, excerpt, gains, frame), continuous, frame))
    print(
        f"{level:.1f} LUFS, {peak:.1f} dBTP, 400 ms seek error (dB) online {statistics.mean(before):.3f}, cached {statistics.mean(after):.3f} (max {max(after):.3f})"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("recordings", nargs="+", type=Path)
    parser.add_argument("--offset", type=float, default=0)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        engine, _ = build(Path(temp))
        for i, source in enumerate(args.recordings, 1):
            original = decode(source, args.offset)
            for label, data in [
                ("original", original),
                ("uneven", uneven_levels(original)),
            ]:
                print(i, label, end=" ")
                compare(engine, data)
