#!/usr/bin/env python3
"""Runs a phase of the library_speed example and prints what each step cost. macOS only.

    scripts/core/library-speed.py <binary> <edits|busy|open|search> <arguments>

For each step: seconds, billions of instructions, MB written to and read from the disk, and the
peak memory so far. The process waits at the end of a step until its counters are read.
"""
import ctypes, json, subprocess, sys, time

lib = ctypes.CDLL("/usr/lib/libproc.dylib")
FIELDS = """user system pkg_wakeups intr_wakeups pageins wired resident footprint start exit child_user child_system
child_pkg child_intr child_pageins child_elapsed bytes_read bytes_written qos_default qos_maint qos_bg qos_util qos_legacy
qos_ui qos_inter billed serviced logical_writes max_footprint instructions cycles billed_energy serviced_energy
interval_max_footprint runnable""".split()


class Usage(ctypes.Structure):
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(f, ctypes.c_uint64) for f in FIELDS]


def usage(pid):
    out = Usage()
    if lib.proc_pid_rusage(pid, 4, ctypes.byref(out)):
        raise OSError("proc_pid_rusage failed")
    return out


child = subprocess.Popen(sys.argv[1:], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
before, clock = usage(child.pid), time.monotonic()
for line in child.stdout:
    after, now = usage(child.pid), time.monotonic()
    step = json.loads(line)
    more = step["more"] if isinstance(step["more"], dict) else {}
    times = more.pop("times", 1)
    ms = more.pop("ms", (now - clock) * 1e3)
    print(json.dumps({
        "step": step["step"], "ms": round(ms / times, 2),
        "Minstr": round((after.instructions - before.instructions) / 1e6 / times, 2),
        "writtenKB": round((after.logical_writes - before.logical_writes) / 1024 / times, 1),
        "readMB": round((after.bytes_read - before.bytes_read) / 1048576, 1),
        "peakMB": round(after.max_footprint / 1048576), **more}), flush=True)
    child.stdin.write("\n")
    child.stdin.flush()
    before, clock = usage(child.pid), time.monotonic()
sys.exit(child.wait())
