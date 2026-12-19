"""Host-only checks. No ADB daemon, device or network required."""
import io
import json
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import wave
from xml.etree import ElementTree

import feed
import test_drive as drive


class KitTests(unittest.TestCase):
    def test_guide(self):
        plans = drive.suites()
        self.assertEqual(len(plans), 8)
        with tempfile.TemporaryDirectory() as tmp, patch.object(Path, "cwd", return_value=Path(tmp)), \
                patch("builtins.input", side_effect=["phone", "p", "s", "f audio stopped", "q"]), \
                patch("sys.stdout", new_callable=io.StringIO):
            self.assertEqual(drive.run(plans, None, None), 2)
            data = json.loads(next((Path(tmp) / "results").glob("*.json")).read_text())
            self.assertFalse(data["complete"])
            self.assertEqual([c["result"] for c in data["checks"]], ["pass", "skip", "fail"])
            self.assertEqual(data["checks"][-1]["note"], "audio stopped")

    def test_tampered_apk(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(drive, "HERE", Path(tmp)), \
                patch.object(drive, "APK", Path(tmp) / "PodList-Test.apk"):
            drive.APK.write_bytes(b"changed")
            (Path(tmp) / "SHA256SUMS").write_text("old  PodList-Test.apk\n")
            with self.assertRaisesRegex(ValueError, "checksum"):
                drive.checksum()

    @patch.dict(os.environ, {"ANDROID_SERIAL": ""})
    @patch("shutil.which", return_value="adb")
    def test_device_checks(self, _):
        for devices, props in [("", []), ("a\tunauthorized", []), ("a\tdevice\nb\tdevice", []),
                               ("emulator-5554\tdevice", []), ("a\tdevice", ["0", "33"])]:
            with patch.object(drive, "command", side_effect=["List of devices attached\n" + devices, *props]), \
                    self.assertRaises(RuntimeError):
                drive.Device()

    def test_matching_device(self):
        calls = ["List of devices attached\nabc\tdevice", "0", "34", "Phone",
                 "package:/data/app/~~a-b==/app.podlist.dogfood-x==/base.apk", "abc123  base.apk",
                 "Graphics info for pid 12\nTotal frames rendered: 351\nJanky frames: 6 (1.7%)", "TOTAL PSS: 54545"]
        with patch.dict(os.environ, {"ANDROID_SERIAL": "abc"}), patch("shutil.which", return_value="adb"), \
                patch.object(drive, "command", side_effect=calls), patch("sys.stdout", new_callable=io.StringIO):
            dev = drive.Device()
            dev.verify("abc123")
            self.assertEqual(dev.stats(), {"pid": 12, "frames": 351, "janky": 6, "pss_kib": 54545})

    def test_shortcuts(self):
        root = Path(__file__).resolve().parents[2] / "apps/android/app/src"
        original = (root / "main/res/xml/shortcuts.xml").read_text()
        self.assertEqual(original.replace('targetPackage="app.podlist"', f'targetPackage="{drive.PACKAGE}"'),
                         (root / "dogfood/res/xml/shortcuts.xml").read_text())

    def test_fixture(self):
        audio = feed.audio()
        with wave.open(io.BytesIO(audio)) as stream:
            self.assertEqual(stream.getnframes() / stream.getframerate(), 96)
        items = ElementTree.fromstring(feed.rss(len(audio))).findall("channel/item")
        self.assertEqual(len({item.findtext("guid") for item in items}), 500)
        self.assertEqual(len({item.find("enclosure").get("url") for item in items}), 500)
        self.assertTrue(all(int(item.find("enclosure").get("length")) == len(audio) for item in items))

    def test_audio_ranges(self):
        class Request:
            def __init__(self, raw):
                self.raw = io.BytesIO(raw)
                self.reply = io.BytesIO()

            def makefile(self, *args):
                return self.raw

            def sendall(self, data):
                self.reply.write(data)

        class Server:
            audio = b"abcdefgh"

        for span, code, body in [("2-4", 206, b"cde"), ("6-", 206, b"gh"), ("-3", 206, b"fgh"), ("8-", 416, b"")]:
            req = Request(f"GET /3.wav HTTP/1.0\r\nRange: bytes={span}\r\n\r\n".encode())
            feed.Handler(req, ("127.0.0.1", 0), Server())
            headers, response = req.reply.getvalue().split(b"\r\n\r\n", 1)
            self.assertIn(str(code).encode(), headers.splitlines()[0])
            self.assertEqual(response, body)


if __name__ == "__main__":
    unittest.main()
