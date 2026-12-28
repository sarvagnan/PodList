"""Compare word errors on synthesized sentences. All processing is local to macOS."""

import argparse
import os
import re
import subprocess
import tempfile
from pathlib import Path

VOICES = ("Alex", "Daniel", "Karen", "Samantha")
SETS = {
    "initial": (
        (
            "After lunch Ben picked up his ticket at the front desk. He checked the train "
            "schedule twice and put the paper back in his pocket."
        ),
        (
            "The weather changed just past the bridge. A cold gust swept across the path "
            "and the children ran back to the bus."
        ),
        (
            "We found six empty boxes in the kitchen. Please take the cups and plates "
            "upstairs before the guests get here."
        ),
    ),
    "second": (
        (
            "Could you send the draft to Martin by Thursday morning? He needs to check "
            "the figures before the board meets next week."
        ),
        (
            "Five small boats crossed the bay just after sunrise. The crew on the last "
            "boat pulled a wooden crate out of the water."
        ),
        (
            "Last spring the school planted a garden behind the library. Each class takes "
            "a turn watering the beans and picking the ripe tomatoes."
        ),
        (
            "On the way home I stopped to buy some bread and fresh fruit. The market "
            "was packed but the shelves were nearly empty."
        ),
    ),
}


def words(text):
    return re.findall("[a-z]+", text.lower())


def errors(reference, hypothesis):
    row = list(range(len(hypothesis) + 1))
    for token in reference:
        previous, row = row, [row[0] + 1]
        for i, heard in enumerate(hypothesis):
            row.append(
                min(previous[i] + (token != heard), previous[i + 1] + 1, row[i] + 1)
            )
    return row[-1]


def run(*args, env=None):
    subprocess.run(args, check=True, stdout=subprocess.DEVNULL, env=env)


def compare(folder, sentences, args):
    sources = []
    for voice in VOICES:
        for i, sentence in enumerate(sentences):
            source = folder / f"{voice}-{i}.aiff"
            pcm = source.with_suffix(".pcm")
            run("say", "-v", voice, "-r", "165", "-o", source, sentence)
            run(
                "ffmpeg",
                "-v",
                "error",
                "-i",
                source,
                "-ar",
                "48000",
                "-ac",
                "2",
                "-f",
                "f32le",
                pcm,
            )
            sources.append((pcm, words(sentence)))

    total = sum(len(ref) for _, ref in sources)
    for hybrid in (False, True):
        env = dict(
            os.environ, PODLIST_EXPERIMENTAL_HYBRID_SPEECH="1" if hybrid else "0"
        )
        for speed in ("2.5", "3"):
            clips = []
            for pcm, _ in sources:
                raw = folder / "output.pcm"
                wav = folder / f"{pcm.stem}-{hybrid}-{speed}.wav"
                run(args.renderer, pcm, raw, "48000", speed, "0", env=env)
                run(
                    "ffmpeg",
                    "-v",
                    "error",
                    "-f",
                    "f32le",
                    "-ar",
                    "48000",
                    "-ac",
                    "2",
                    "-i",
                    raw,
                    "-ac",
                    "1",
                    "-ar",
                    "16000",
                    wav,
                )
                clips.append(wav)
            run(
                "whisper-cli",
                "-m",
                args.model,
                "-l",
                "en",
                "-t",
                "5",
                "-nt",
                "-np",
                "-otxt",
                "-nf",
                "-bs",
                "1",
                *clips,
            )
            count = sum(
                errors(ref, words(Path(f"{wav}.txt").read_text()))
                for (_, ref), wav in zip(sources, clips, strict=True)
            )
            print(f"{speed}x hybrid={hybrid} {count}/{total} word errors", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path, help="Local whisper.cpp small.en model")
    parser.add_argument(
        "--renderer",
        type=Path,
        default=Path("packages/audio/target/release/examples/stream"),
    )
    args = parser.parse_args()
    for name, sentences in SETS.items():
        print(name, flush=True)
        with tempfile.TemporaryDirectory() as directory:
            compare(Path(directory), sentences, args)
