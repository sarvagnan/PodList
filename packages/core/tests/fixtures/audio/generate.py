#!/usr/bin/env python3
"""Makes the compressed audio in this folder. Needs FFmpeg with LAME, and a Mac for
the audio from Apple's encoder.

The tests read the committed files. Encoders differ between versions, so making them
again changes their bytes, but no test depends on those.
"""

import array
import math
import pathlib
import random
import subprocess
import sys
import tempfile
import wave

SECONDS = 8
FOLDER = pathlib.Path(__file__).parent


def voice(rate):
    """Gliding harmonics and noise that never repeat and are never quiet."""
    noise = random.Random(5)
    phase = 0.0
    out = array.array("h")
    for i in range(SECONDS * rate):
        t = i / rate
        pitch = 130 + 45 * math.sin(1.7 * t) + 20 * math.sin(7.3 * t + 1) + 4 * t
        phase += math.tau * pitch / rate
        tone = sum(math.sin(n * phase + n * n) / n for n in range(1, 13))
        level = 0.6 + 0.35 * math.sin(math.tau * 3.1 * t + math.sin(t))
        out.append(round(level * (5_000 * tone + noise.uniform(-1_500, 1_500))))
    if sys.byteorder == "big":
        out.byteswap()
    return out


def tones(rate):
    """Three seconds of the harmonics alone, which the tests make again to compare."""
    phase = 0.0
    out = array.array("h")
    for i in range(3 * rate):
        t = i / rate
        pitch = 130 + 45 * math.sin(1.7 * t) + 20 * math.sin(7.3 * t + 1) + 4 * t
        phase += math.tau * pitch / rate
        tone = sum(math.sin(n * phase + n * n) / n for n in range(1, 13))
        level = 0.6 + 0.35 * math.sin(math.tau * 3.1 * t + math.sin(t))
        out.append(round(level * 6_000 * tone))
    if sys.byteorder == "big":
        out.byteswap()
    return out


def encode(source, name, *options):
    exact = ["-map_metadata", "-1", "-fflags", "+bitexact", "-flags:a", "+bitexact"]
    command = ["ffmpeg", "-v", "error", "-y", "-i", source, *options, *exact]
    subprocess.run([*command, FOLDER / name], check=True)


with tempfile.TemporaryDirectory() as folder:
    for name, rate, make in (
        ("44100", 44_100, voice),
        ("22050", 22_050, voice),
        ("tones", 44_100, tones),
    ):
        with wave.open(f"{folder}/{name}.wav", "wb") as out:
            out.setparams((1, 2, rate, 0, "NONE", ""))
            out.writeframes(make(rate).tobytes())
    full, low = f"{folder}/44100.wav", f"{folder}/22050.wav"
    encode(full, "mpeg1.mp3", "-c:a", "libmp3lame", "-b:a", "64k")
    # Frames so small that one can need the bits of many before it.
    encode(low, "mpeg2.mp3", "-c:a", "libmp3lame", "-b:a", "16k")
    encode(full, "vbr.mp3", "-c:a", "libmp3lame", "-q:a", "7")
    encode(full, "lc.aac", "-c:a", "aac", "-b:a", "64k")
    encode(full, "vorbis.ogg", "-c:a", "vorbis", "-strict", "-2", "-ac", "2", "-q:a", "2")
    encode(f"{folder}/tones.wav", "ffmpeg.m4a", "-c:a", "aac", "-b:a", "96k")
    fragments = ["-movflags", "frag_keyframe+empty_moov+delay_moov", "-frag_duration", "500000"]
    encode(f"{folder}/tones.wav", "fragments.m4a", "-c:a", "aac", "-b:a", "96k", *fragments)
    apple = ["afconvert", "-f", "m4af", "-d", "aac", "-b", "96000"]
    subprocess.run([*apple, f"{folder}/tones.wav", FOLDER / "apple.m4a"], check=True)
