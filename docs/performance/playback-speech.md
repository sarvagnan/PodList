# Matched speech comparison

23 December 2026, Apple M2, macOS 27.3. Four recorded conversations went through the four playback speed engines at 1×, 1.5×, 2× and 2.5×. This follows the [synthetic speed comparison](playback-speed.md), which describes the engines and seeking. No app code changed.

> Rate the blind set before reading the results below. One finding can identify an engine by ear.

The listening set below uses real-time AVPlayer. The tables in this report describe the original offline experiment. The separate [Mac trials](apple-sample-buffer.md) compare AVPlayer with the Apple sample-buffer prototype. The [Android Media3](android-shared-renderer.md) and [browser](browser-renderer.md) experiments also checked the shared renderer inside each playback path.

## Listen

**Start with the four-way set using real-time AVPlayer.** On the test Mac, open `test-results/audio/four-players-haa4n1c8/blind/trial-01.wav` for the first 2× trial. Each trial plays A, B, C and D, separated by half a second. Trials 1–4 are at 2×, 5–8 at 2.5×, 9–12 at 1.5× and 13–16 at 1×. Use the ratings sheet and reveal key in this set's own folder. Its order differs from the offline comparison.

The four recordings were byte-identical across the two experiments. The new set pairs the real-time Mac clips with the existing Rust, Sonic and Chromium clips for the same recording and speed. All 64 excerpts matched their source files by SHA-256, with equal lengths and equal integrated loudness within each trial to 0.1 LU. Keep these private files local.

### Original offline comparison

The files are on the Mac that ran the test, under the ignored `test-results/audio/speech-gqh6r165/`. They contain private recordings, so keep them local.

| Path | Contents |
| --- | --- |
| `blind/listen.m3u8` | 16 trials with four versions each, `01-A.wav` to `16-D.wav` |
| `blind/ratings.csv` | Your scores |
| `blind/originals/` | Each excerpt at normal speed |
| `key/reveal.json` | Which engine is which. Open it last |
| `raw/` | All 112 full renders, named by engine |
| `report.md`, `report.json` | Measurements by clip and pass |

Trials 1 to 12 cover each recording at 1.5×, 2× and 2.5× in random order. Trials 13 to 16 are at 1×, where the engines should sound identical. Each clip lasts 7 to 18 seconds. Within a trial, length is equal and loudness matches within 0.2 LU, confirmed with a second meter. Play at a fixed volume with EQ, loudness correction and crossfade off.

## What ran

| Engine | Exercised | Not exercised |
| --- | --- | --- |
| Rust WSOLA | The app's file decoder and scaler from commit `649639dd` | cpal, a sound device |
| Android Sonic | Media3 1.11.2's `SonicAudioProcessor` on a desktop JVM | An Android device or emulator, `AudioTrack` |
| Apple time-domain | AVFoundation's `.timeDomain` through `AVAssetReader` | `AVPlayer`, which the app uses, and any iPhone |
| Browser | A media element in headless Chromium 158, captured in real time | Safari, Firefox, Electron |

The M2 Mac was the only device used. No engine opened an audio output.

Each source is 18 seconds of 48 kHz stereo PCM16 with a 0.5 peak. The Rust code came from an export of the commit because the shared checkout was changing. Its file decoder and bare scaler gave identical samples.

## Results

**Nobody has rated the audio yet, so this does not pick a winner.** At 1× all engines were clean. Rust, Sonic and Chromium added no spikes, dropouts or gaps inside speech at any speed.

1. **Apple's offline renders had short gaps.** Silences of up to 12 ms fell about every two seconds of source, at 6 to 15 places per pass over the four clips. Only some boundaries had one, and that changed between passes. The [Mac follow-up](apple-sample-buffer.md#findings) found no gaps, spikes or dropouts in 60 real-time AVPlayer captures of the same material. The gap counts below apply only to `AVAssetReader`. iPhone output remains untested.
2. **Rust and Chromium softened more consonants at 2.5×.** Of 178 short bursts, 10.5% in Rust and 13.7% in Chromium came out more than 6 dB weaker, against 2.7% for Sonic and 4.7% for Apple. Most were in recordings 2 and 3. Listen for soft *t*, *k* and *p* sounds.
3. **Sonic had the least steady pitch at 2.5×.** Its pitch differed from the source by over 50 cents in 19% of voiced frames. Chromium had the lowest figure at every changed speed.
4. **Rust kept exact length.** So did Sonic. Chromium ran up to 12 ms short and Apple 9 to 92 ms long.

### Glitches and consonants

Counts are per pass over all four clips.

| Engine | Speed | Spikes | Dropouts | Gaps in speech | Bursts over 6 dB weaker |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust WSOLA | 1.5× | 0 | 0 | 0 | 3.5% |
| Android Sonic | 1.5× | 0 | 0 | 0 | 1.9% |
| Apple time-domain | 1.5× | 0.7 | 8.0 | 10.7 | 4.1% |
| Chromium | 1.5× | 0 | 0 | 0 | 3.7% |
| Rust WSOLA | 2× | 0 | 0 | 0 | 5.4% |
| Android Sonic | 2× | 0 | 0 | 0 | 3.2% |
| Apple time-domain | 2× | 12.3 | 24.3 | 15.0 | 7.6% |
| Chromium | 2× | 0 | 0 | 0 | 6.5% |
| Rust WSOLA | 2.5× | 0 | 0 | 0 | 10.5% |
| Android Sonic | 2.5× | 0 | 0 | 0 | 2.7% |
| Apple time-domain | 2.5× | 2.0 | 3.3 | 6.0 | 4.7% |
| Chromium | 2.5× | 0 | 0 | 0 | 13.7% |

### Timing, pitch and similarity

Values are averages over the clips. Source offset is how far the audio sits from its ideal position. Similarity is the median correlation between 30 ms of output and the closest source audio.

| Engine | Speed | Length error, ms | Source offset, ms | Offset variation p95, ms | Similarity | Pitch off by over 50 cents |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust WSOLA | 1.5× | 0 | −7 | 9 | 0.93 | 9.5% |
| Android Sonic | 1.5× | 0 | 2 | 8 | 0.93 | 7.0% |
| Apple time-domain | 1.5× | 32 | −34 | 30 | 0.94 | 6.3% |
| Chromium | 1.5× | −11 | −26 | 16 | 0.96 | 2.8% |
| Rust WSOLA | 2× | 0 | −18 | 16 | 0.90 | 11.9% |
| Android Sonic | 2× | 0 | 0 | 14 | 0.87 | 12.2% |
| Apple time-domain | 2× | 59 | −68 | 58 | 0.87 | 16.6% |
| Chromium | 2× | −11 | −33 | 18 | 0.92 | 5.4% |
| Rust WSOLA | 2.5× | 0 | −29 | 24 | 0.88 | 14.2% |
| Android Sonic | 2.5× | 0 | −1 | 20 | 0.82 | 19.1% |
| Apple time-domain | 2.5× | 54 | −66 | 42 | 0.86 | 13.4% |
| Chromium | 2.5× | −1 | −39 | 23 | 0.89 | 8.6% |

### Speech check

Every render was mostly active, voiced speech. Local Whisper `small.en` heard exactly the same 215 words at 1× from every engine.

| Speed | Rust | Sonic | Apple | Chromium |
| ---: | ---: | ---: | ---: | ---: |
| 1.5× | 12.6% | 9.3% | 8.4% | 11.2% |
| 2× | 7.4% | 7.4% | 8.8% | 10.2% |
| 2.5× | 25.6% | 23.3% | 19.1% | 18.6% |

These are changed words relative to Whisper's own 1× text. Do not rank engines from them. One conversation caused most errors at 1.5×, and four clips are too few to separate the engines.

### Repeatability and cost

All 16 Rust and 16 Sonic renders repeated exactly. For Apple only the four 1× renders matched over three passes. Chromium's two captures measured the same, lost no audio blocks and ended within 8 ms of the ideal time.

Processing took at most 23 ms per second of source for Rust, 7 ms for Sonic and 28 ms for Apple. Other builds had the Mac heavily loaded, so these show only that each ran well ahead of real time.

## Limits

- Four English conversations, no music, and 72 seconds of source in total.
- Pitch and consonant figures come from automatic detectors. Overlapping voices and creaky speech can confuse them. Use them to choose what to listen for.
- Chromium's start is trimmed to its first sound, so its offset may be a few milliseconds out.
- Speed changes and seeking during speech were not tested. The earlier comparison covers them with test tones.
- Speakers, headphones, Bluetooth, phones and streaming remain untested.

Resampled audio, hard cuts and inserted gaps run through the same measurements. The run fails if those faults are missed, a 1× render is not clean, a clip lacks recognizable speech or the blind levels differ by over 0.2 LU.

## Run it again

Install the tools listed in the [speed comparison](playback-speed.md#running-it), plus `whisper-cli` and a local Whisper model. Give each file a start time in seconds and allow 19 seconds of speech after it.

```sh
export PYTHONDONTWRITEBYTECODE=1
uv run --script scripts/audio/speech.py /path/to/one.mp3@48 /path/to/two.m4a@30
cd scripts/audio && uv run --no-project --python 3.11 --with numpy==2.4.6 --with scipy==1.17.1 python -m unittest test_speech
```

`--base` selects the Rust commit and `--model` the Whisper model. The script exports the commit under `test-results/audio/` and builds it with one job. Set `CARGO_TARGET_DIR` to build elsewhere. This run took eight minutes on a busy Mac. Every run makes a new folder and a new key.
