"""Run a playback test against a private, throttled, range-capable loopback MP3 origin."""

import argparse
import json
import os
import re
import secrets
import subprocess
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Prefix:
    """Copy only contiguous bytes passing through this origin. No additional GET."""

    def __init__(self):
        self.buf = bytearray()
        self.lock = threading.Lock()
        self.start = None

    def observe(self, path, pos, chunk, requested):
        with self.lock:
            if len(self.buf) >= 32768 or pos > len(self.buf):
                return
            if self.start is None:
                self.start = requested
            self.buf.extend(chunk[len(self.buf) - pos :])
            if len(self.buf) >= 32768:
                task = threading.Thread(
                    target=self.decode, args=(path, bytes(self.buf[:32768]))
                )
                task.start()
                tasks.append(task)

    def decode(self, path, mp3):
        pcm = subprocess.check_output(
            [
                "ffmpeg",
                "-v",
                "error",
                "-nostdin",
                "-f",
                "mp3",
                "-i",
                "-",
                "-t",
                "1.6",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-f",
                "f32le",
                "-",
            ],
            input=mp3,
        )
        records = subprocess.check_output([driver, "prefix"], input=pcm)
        elapsed = time.monotonic() - self.start
        print(
            json.dumps({"prefix": path, "records": int(records), "elapsed": elapsed}),
            flush=True,
        )
        ready.add(path)


class Origin(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_HEAD(self):
        self.do_GET()

    def do_GET(self):
        requested = time.monotonic()
        path = self.path.removeprefix(prefix)
        if not self.path.startswith(prefix) or path not in assets:
            self.send_error(404)
            return
        data, mime = assets[path]
        media = mime == "audio/mpeg"
        match = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        start = int(match[1]) if match else 0
        end = min(len(data), int(match[2]) + 1) if match and match[2] else len(data)
        if start >= end:
            self.send_error(416)
            return
        if media:
            time.sleep(0.05)
        self.send_response(206 if match else 200)
        if match:
            self.send_header("Content-Range", f"bytes {start}-{end - 1}/{len(data)}")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(end - start))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if self.command == "HEAD":
            return
        sent = 0
        begin = time.monotonic()
        try:
            for pos in range(start, end, 4096):
                chunk = data[pos : min(end, pos + 4096)]
                self.wfile.write(chunk)
                if path in prefixes:
                    prefixes[path].observe(path, pos, chunk, requested)
                sent += len(chunk)
                if media and start + sent < end:
                    time.sleep(max(0, begin + sent / 64000 - time.monotonic()))
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            if media:
                print(
                    json.dumps(
                        {
                            "clip": path,
                            "start": start,
                            "sent": sent,
                            "size": len(data),
                            "elapsed": round(time.monotonic() - begin, 3),
                        }
                    ),
                    flush=True,
                )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--prefix",
        action="store_true",
        help="try an extra decoder on the first 32 KiB sent",
    )
    parser.add_argument(
        "--encoded", action="store_true", help="use local numbered MP3 test files"
    )
    parser.add_argument(
        "fixtures", type=Path, help="originals directory from quality.py"
    )
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    prefix = "/" + secrets.token_hex(16) + "/"
    assets = {"": (b"<!doctype html><title>Audio transport test</title>", "text/html")}
    if not args.encoded:
        packages = Path(__file__).resolve().parents[3] / "packages"
        web = packages / "web/src/platform"
        assets["effects.wasm"] = (web / "effects.wasm").read_bytes(), "application/wasm"
        assets["effects-worklet.js"] = (
            (web / "effects-worklet.js").read_bytes(),
            "text/javascript",
        )
    if args.prefix:
        driver = (
            Path(__file__).resolve().parents[3]
            / "packages/audio/target/release/examples/buffered"
        )
    prefixes, tasks, ready = {}, [], set()
    for i in range(1, 5):
        if args.prefix:
            prefixes[f"{i}.mp3"] = Prefix()
        if args.encoded:
            assets[f"{i}.mp3"] = (args.fixtures / f"{i}.mp3").read_bytes(), "audio/mpeg"
            continue
        path = args.fixtures / f"recording-{i}.wav"
        mp3 = subprocess.check_output(
            [
                "ffmpeg",
                "-nostdin",
                "-v",
                "error",
                "-i",
                path,
                "-map_metadata",
                "-1",
                "-codec:a",
                "libmp3lame",
                "-b:a",
                "128k",
                "-f",
                "mp3",
                "-",
            ]
        )
        assets[f"{i}.mp3"] = mp3, "audio/mpeg"
    with ThreadingHTTPServer(("127.0.0.1", 0), Origin) as server:
        base = f"http://127.0.0.1:{server.server_port}{prefix}"
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            result = subprocess.run(
                args.command, env=dict(os.environ, PODLIST_PROBE_URL=base), check=False
            )
        finally:
            server.shutdown()
    for task in tasks:
        task.join()
    if set(prefixes) != ready:
        raise RuntimeError("Missing decoded prefix")
    raise SystemExit(result.returncode)
