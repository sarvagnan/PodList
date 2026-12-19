#!/usr/bin/env python3
"""Serve a deterministic, seekable, 500-Episode RSS fixture over USB."""
import io
import math
import re
import sys
import wave
from email.utils import formatdate
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from test_drive import Device, checksum

PORT = 18765
BASE = f"http://127.0.0.1:{PORT}"


def audio():
    # Original low-volume notes, one change per second. PCM needs no external codec.
    buf = io.BytesIO()
    rate = 16000
    with wave.open(buf, "wb") as stream:
        stream.setparams((1, 2, rate, 0, "NONE", "NONE"))
        motif = bytearray()
        for hz in (262, 330, 392, 330):
            for i in range(rate):
                level = 1300 * min(i / 320, 1) * math.exp(-5 * i / rate)
                value = int(level * math.sin(2 * math.pi * hz * i / rate))
                motif.extend(value.to_bytes(2, "little", signed=True))
        stream.writeframes(bytes(motif) * 24)
    return buf.getvalue()


def rss(size):
    items = []
    for n in range(1, 501):
        title = "A long title for checking how text wraps on a narrow display" if n % 7 == 0 else "Listening test"
        date = formatdate(1735689600 - n * 86400, usegmt=True)
        items.append(f"""<item><title>{n:03} · {title}</title><pubDate>{date}</pubDate>
<guid isPermaLink="false">podlist-usb-{n}</guid><itunes:duration>96</itunes:duration>
<description>Test recording {n} of 500. Four quiet notes repeat every four seconds.</description>
<enclosure url="{BASE}/{n}.wav" length="{size}" type="audio/wav"/></item>""")
    return f"""<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
<channel><title>PodList USB · 500 Episodes</title><link>{BASE}/feed</link>
<description>Local test feed</description>{"".join(items)}</channel></rss>""".encode()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_HEAD(self):
        self.serve(False)

    def do_GET(self):
        self.serve(True)

    def serve(self, body):
        match = re.fullmatch(r"/([1-9]\d{0,2})\.wav", self.path)
        if self.path == "/feed":
            data, mime = self.server.feed, "application/rss+xml"
        elif match and int(match[1]) <= 500:
            data, mime = self.server.audio, "audio/wav"
        else:
            return self.send_error(404)
        start, end = 0, len(data) - 1
        request = self.headers.get("Range")
        if request:
            span = re.fullmatch(r"bytes=(\d*)-(\d*)", request)
            if not span or not any(span.groups()):
                return self.send_error(416)
            if span[1]:
                start = int(span[1])
                if span[2]:
                    end = min(end, int(span[2]))
            else:
                start = max(0, len(data) - int(span[2]))
            if start > end:
                self.send_response(416)
                self.send_header("Content-Range", f"bytes */{len(data)}")
                self.end_headers()
                return
        self.send_response(206 if request else 200)
        if request:
            self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(end - start + 1))
        self.send_header("Accept-Ranges", "bytes")
        self.end_headers()
        if body:
            try:
                self.wfile.write(memoryview(data)[start:end + 1])
            except (BrokenPipeError, ConnectionResetError):
                pass  # Player sought or cancelled.


def main():
    device = Device()
    device.verify(checksum())
    port = f"tcp:{PORT}"
    with ThreadingHTTPServer(("127.0.0.1", PORT), Handler) as server:
        server.audio = audio()
        server.feed = rss(len(server.audio))
        device.adb("reverse", "--no-rebind", port, port)
        try:
            print(f"Library → + → {BASE}/feed → Subscribe\nLeave USB connected. Ctrl+C to stop.")
            server.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            device.adb("reverse", "--remove", port)


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, ValueError) as error:
        sys.exit(str(error))
