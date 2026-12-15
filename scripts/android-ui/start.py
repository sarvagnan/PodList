"""Start three isolated APKsim instances on a fresh Linux capture host."""

import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

# Round 20 emulator geometry. Bar heights (dp) approximate reserved space only.
PROFILES = {
    "phone": ("phone", 1080, 2400, 420, 52, 24),
    "tablet": ("tablet", 2560, 1600, 320, 24, 32),
    "fold": ("foldable", 2076, 2152, 390, 56, 32),
}
CLI = ["./android", "--no-metrics", "apksim", "--"]
os.environ["ANDROID_CLI_APKSIM"] = "1"


def start(args, log):
    with open(log, "xb") as output:
        subprocess.Popen(
            args,
            stdin=subprocess.DEVNULL,
            stdout=output,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )


if __name__ == "__main__":
    root = Path("sim")
    root.mkdir()
    version = subprocess.check_output(CLI + ["--version"], text=True)
    (root / "version.txt").write_text(version)
    config = Path(version.strip().removesuffix(")").split(", ")[-1]) / "config/profiles"
    inputs = [Path("app.apk"), Path("fixture.py"), *sorted(Path("seed").glob("*"))]
    (root / "inputs.sha256").write_text(
        "".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f}\n" for f in inputs)
    )
    # The replay server stores sync operations in memory. Give each profile its own process.
    fixture = Path("fixture.py").read_text()
    address = "('127.0.0.1',8765)"
    if fixture.count(address) != 1:
        raise ValueError("Expected the round 20 replay server binding")
    for index, (target, spec) in enumerate(PROFILES.items()):
        preset, width, height, dpi, top, bottom = spec
        dest = root / target
        dest.mkdir()
        port = 8765 + index
        server = fixture.replace(address, repr(("10.0.2.2", port)))
        start([sys.executable, "-c", server], f"{target}-fixture.log")
        profile = json.loads((config / f"{preset}.json").read_text())
        profile.update(
            width=width,
            height=height,
            densityDpi=dpi,
            statusBarHeight=top,
            navigationBarHeight=bottom,
            systemBars=True,
        )
        path = dest / "profile.json"
        path.write_text(json.dumps(profile, indent=2))
        (dest / "origin.txt").write_text(f"http://10.0.2.2:{port}")
        start(
            CLI
            + [
                "app.apk",
                "--instance",
                target,
                "--profile",
                str(path.resolve()),
                "--headless",
                "--system-bars",
                "--renderer",
                "software",
                "--audio",
                "null",
            ],
            f"{target}.log",
        )
