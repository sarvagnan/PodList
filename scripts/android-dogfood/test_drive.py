#!/usr/bin/env python3
"""Interactive physical-device checks. No adb needed unless explicitly selected."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PACKAGE = "app.podlist.dogfood"
APK = HERE / "PodList-Test.apk"


def suites():
    parts = re.split(r"^## ", (HERE / "TESTS.md").read_text(encoding="utf-8"), flags=re.M)
    return {s.split()[0]: s.strip() for s in parts[1:]}


def checksum():
    digest = hashlib.sha256(APK.read_bytes()).hexdigest()
    expected = (HERE / "SHA256SUMS").read_text().splitlines()
    if f"{digest}  {APK.name}" not in expected:
        raise ValueError("APK checksum mismatch. Extract a fresh copy of the kit.")
    return digest


def command(*args):
    p = subprocess.run(args, capture_output=True, text=True, timeout=180)
    if p.returncode:
        raise RuntimeError((p.stderr or p.stdout).strip() or "ADB command failed")
    return p.stdout.strip()


class Device:
    def __init__(self):
        paths = [os.environ.get(k) for k in ("ANDROID_HOME", "ANDROID_SDK_ROOT")]
        paths += [Path.home() / "Library/Android/sdk", Path.home() / "Android/Sdk"]
        adb = shutil.which("adb") or next((str(Path(p) / "platform-tools/adb")
            for p in paths if p and (Path(p) / "platform-tools/adb").is_file()), None)
        if not adb:
            raise RuntimeError("Install Android SDK Platform-Tools or omit --usb.")
        devices = [line.split() for line in command(adb, "devices").splitlines()[1:] if line.strip()]
        serial = os.environ.get("ANDROID_SERIAL")
        if serial:
            devices = [d for d in devices if d[0] == serial]
        if len(devices) != 1 or devices[0][1:] != ["device"]:
            raise RuntimeError("Connect and authorize one device, or set ANDROID_SERIAL to its adb serial.")
        self.prefix = (adb, "-s", devices[0][0])
        if devices[0][0].startswith("emulator-") or self.adb("shell", "getprop", "ro.kernel.qemu") == "1":
            raise RuntimeError("Choose physical hardware for this run.")
        api = int(self.adb("shell", "getprop", "ro.build.version.sdk"))
        if api < 34:
            raise RuntimeError("PodList Test requires Android 14 (API 34) or newer.")
        self.info = {"model": self.adb("shell", "getprop", "ro.product.model"), "api": api}
        print(f"Device  {self.info['model']} · API {api}")

    def adb(self, *args):
        return command(*self.prefix, *args)

    def verify(self, digest):
        path = self.adb("shell", "pm", "path", PACKAGE).splitlines()
        if not path or not re.fullmatch(r"package:/[\w./+=~-]+/base\.apk", path[0]):
            raise RuntimeError("Install the test APK first with python3 test_drive.py install.")
        if self.adb("shell", "sha256sum", path[0][8:]).split()[0] != digest:
            raise RuntimeError("Installed build differs from this kit. Check the version before updating.")
        print("Installed test package and SHA-256 verified.")

    def stats(self):
        # Record only per-process aggregate counters. Never save system dumps or media metadata.
        graphics = self.adb("shell", "dumpsys", "gfxinfo", PACKAGE)
        memory = self.adb("shell", "dumpsys", "meminfo", PACKAGE)
        out = {}
        for key, pattern, source in [
            ("pid", r"Graphics info for pid (\d+)", graphics),
            ("frames", r"Total frames rendered:\s*(\d+)", graphics),
            ("janky", r"Janky frames:\s*(\d+)", graphics),
            ("pss_kib", r"TOTAL PSS:\s*(\d+)", memory),
        ]:
            match = re.search(pattern, source)
            if match:
                out[key] = int(match[1])
        return out


def record(path, data):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def run(selected, device, digest):
    now = datetime.now(timezone.utc)
    path = Path.cwd() / "results" / now.strftime("drive-%Y%m%dT%H%M%S-%fZ.json")
    path.parent.mkdir(exist_ok=True)
    data = {"started": now.isoformat(), "kit_sha256": digest, "installed_verified": bool(device),
            "device": device.info if device else {"model": input("Device model and Android version (optional) > ").strip()},
            "suites": list(selected), "complete": False, "checks": [], "samples": {}}
    record(path, data)
    print(f"Saving locally to {path}\nUse only test data. Leave private details out of notes.")
    for name, body in selected.items():
        intro, *steps = re.split(r"^\d+\. ", body, flags=re.M)
        print("\n" + intro.strip())
        if device:
            data["samples"][name] = {"start": device.stats()}
        for n, step in enumerate(steps, 1):
            print(f"\n{name}.{n}  {step.strip()}")
            while True:
                result = input("[p]ass / [f]ail / [s]kip / [q]uit, then optional note > ").strip().split(maxsplit=1)
                if result and result[0].lower() in ("p", "f", "s", "q"):
                    break
            key = result[0].lower()
            if key == "q":
                return 2
            note = result[1] if len(result) > 1 else ""
            if key == "f" and not note:
                note = input("What happened? > ").strip()
            data["checks"].append({"id": f"{name}.{n}", "step": step.strip(),
                                   "result": {"p": "pass", "f": "fail", "s": "skip"}[key],
                                   "note": note, "time": datetime.now(timezone.utc).isoformat()})
            record(path, data)
        if device:
            data["samples"][name]["end"] = device.stats()
            record(path, data)
    data["complete"] = True
    totals = Counter(c["result"] for c in data["checks"])
    data["totals"] = dict(totals)
    record(path, data)
    print(f"\n{totals['pass']} passed · {totals['fail']} failed · {totals['skip']} skipped\n{path}")
    return 1 if totals["fail"] else 0


def main():
    plans = suites()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suite", nargs="?", default="smoke", choices=["install", "check", "all", *plans])
    parser.add_argument("--usb", action="store_true", help="verify the APK and sample app frame and memory counters")
    args = parser.parse_args()
    usb = args.usb or args.suite in ("install", "check")
    digest = checksum() if usb or APK.exists() else None
    device = Device() if usb else None
    if args.suite == "install":
        print("Installing PodList Test. If Android rejects the signing key, keep the existing install.")
        result = device.adb("install", "-r", str(APK))
        if "Success" not in result:
            raise RuntimeError(result)
    if usb:
        device.verify(digest)
    if args.suite in ("install", "check"):
        return 0
    return run(plans if args.suite == "all" else {args.suite: plans[args.suite]}, device, digest)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyboardInterrupt, EOFError):
        sys.exit("Stopped. Earlier answers are saved.")
    except (RuntimeError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
