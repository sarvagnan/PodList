# Playback speed comparison

23 December 2026, development builds on an Apple M2 with macOS 27.3. The [comparison](../../scripts/audio/speed.py) sends the same synthetic 48 kHz stereo PCM16 through four pitch-preserving speed paths at 1x, 1.5x, 2x and 2.5x. It extends the [audio quality tests](playback-effects.md#waveform-and-listening-checks) and changes no app code.

| Path | What ran | What did not |
| --- | --- | --- |
| Rust WSOLA | The [production scaler](../../packages/core/src/playback/time_scale.rs), file decoder and playback worker | cpal and a sound device. The worker used its muted virtual clock |
| Android Sonic | `SonicAudioProcessor` from the Media3 1.11.2 package the app ships, on the host JVM | `DefaultAudioSink`, `AudioTrack`, a device or an emulator |
| Apple time-domain | AVFoundation's `.timeDomain` algorithm through `AVAssetReader` | `AVPlayer`, which the app uses |
| Browser | A media element in headless Chromium 158 with audio output disabled, captured in an AudioWorklet in real time | Safari, Firefox and the Electron build |

## GPUI speed fix and remaining limits

The Rust rerun (`speed-zwid_ep6`, scaler `483fa04676dc`) used the same nine-second source as the baseline. The file decoder now produced exactly 3.6 seconds at 2.5× and 3 seconds at 3×. The previous build ran 140 ms and 740 ms long respectively. The scaler now accounts for frames it must skip in the next input packet.

All five speed changes measured a step ratio of 1.00 on the steady tone. A change back to 1× now uses a short crossfade. Leaving 1× continues from the current audio. The processor took 18–22 ms to change speed, but the muted worker's output clock still took 469–521 ms because of queued audio.

That run still ended 20 ms early at 1.5× and 2× with Trim Silence off. At 2.5× the corrected renderer lost 16 of 30 isolated test clicks, up from 11. Median synthetic voice pitch error fell from 3.9 to 1.4 cents, though the fraction above 50 cents rose from 0.79% to 1.59%. Check short speech sounds with recordings before adopting this renderer on other platforms.

### End of file

The decoder now keeps enough input to crossfade into the actual last samples. In `speed-xmurdrjo` the decoder played the full ending, but the standalone comparison still skipped the final flush. With both paths flushing, `speed-pzldagyr` measured zero length error on the same nine-second sweep at 1×, 1.5×, 2× and 2.5×. The decoder also passed at 3×. All 23 renders repeated exactly. [Regression tests](../../packages/core/tests/playback_tail.rs) compare the final samples and source clock with Trim Silence on and off, including seeks and short files.

These are fixed-speed measurements. Switching back to 1× can shift the join by up to 6.7 ms for waveform alignment. Below 1×, a final fragment under 30 ms can play at normal speed. The muted worker still took 481–509 ms to reflect a speed change on its output clock, compared with 17–21 ms in the processor alone. This run used synthetic audio and no sound device.

### Adaptive output queue

The GPUI worker used to keep a half second of audio queued at the old speed. It now aims for 80 ms plus the largest device request, increasing the target after a slow refill. Already queued samples play through. The table compares the same local fixture on the muted output clock before (`speed-pzldagyr`) and after (`speed-p3yb2lgz`) this change.

| Speed change | Before | After |
| --- | ---: | ---: |
| 1× to 2× | 509 ms | 119 ms |
| 1.5× to 2.5× | 497 ms | 125 ms |
| 2× to 1× | 503 ms | 97 ms |
| 2.5× to 1.5× | 481 ms | 85 ms |

All 23 renders repeated exactly. The file length, speed-change waveform and steady-speed quality metrics matched the earlier run. The device and Bluetooth paths remain unmeasured.

The shorter queue can run dry on the first unexpected stall. Slow refills raise the target for up to 30 seconds. Direct network sources, waiting streams and streams with less than 128 KiB ahead retain the 500 ms target. The local timings have yet to be confirmed on live streams.

## Original four-engine comparison

The tables and findings below describe the baseline before the GPUI fix. The listening pairs also use the earlier Rust output.

1. **Rust played too slowly above about 2.33x.** The scaler started a step once it held 2,241 frames, but a 2.5x step consumed 2,400. The shortfall depended on packet length. A separate check at 2.5x gave a 140 ms error with MP3 and 20 ms with AAC.
2. **Rust produced discontinuities when switching to or from 1x.** The largest sample jump was 18 to 67 times the tone's own maximum. The first change started from an empty overlap, a later one blended in stale audio, and returning to 1x had no crossfade. Changes between two speeds above 1x were clean.
3. **Rust speed changes take about half a second to hear.** Queued audio keeps the old speed. The Position clock bent 360 to 570 ms after the command, before any device latency.
4. **Sonic also jumps at some changes.** Three of five changes had a jump of 16 to 27 times normal. The harness drains and flushes in the order `DefaultAudioSink` uses, so confirm this on a device.
5. **AVAssetReader did not repeat itself.** Only the 1x renders matched across three runs. Some tone renders contained up to 11.7 ms of digital silence. Check whether AVPlayer does the same before treating this as an app defect.

These results do not support switching a native app to the Rust renderer yet.

## Baseline measurements

Signed length errors are output minus ideal length for nine seconds of source. Apple and Chromium ran three times. Tables show their median, or the worst value for faults. Every Rust and Sonic render repeated exactly. All paths were clean at 1x.

### Length, pitch and position

| Path | Speed | Length error, ms | Voice pitch error, median / p95 cents | Source offset, ms | Position jitter p95, ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rust WSOLA | 1.5x | −20.0 | 0.9 / 7.6 | −9.2 | 1.8 |
| Android Sonic | 1.5x | 0.0 | 0.7 / 4.1 | 2.8 | 28.9 |
| Apple time-domain | 1.5x | 55.3 | 5.2 / 16.5 | −14.4 | 7.0 |
| Chromium | 1.5x | −10.1 | 1.5 / 6.3 | −30.9 | 3.9 |
| Rust WSOLA | 2x | −20.0 | 1.3 / 9.7 | −19.3 | 1.8 |
| Android Sonic | 2x | 0.0 | 1.2 / 4.1 | 2.0 | 46.1 |
| Apple time-domain | 2x | 22.3 | 4.9 / 53.6 | −45.4 | 23.9 |
| Chromium | 2x | −10.1 | 1.5 / 9.2 | −38.6 | 4.6 |
| Rust WSOLA | 2.5x | 0.0 (140 in the app's decoder) | 3.9 / 25.5 | −48.8 | 18.0 |
| Android Sonic | 2.5x | 0.0 | 2.1 / 9.5 | 1.0 | 56.8 |
| Apple time-domain | 2.5x | 12.6 | 3.4 / 28.2 | −57.0 | 23.6 |
| Chromium | 2.5x | −0.1 | 1.4 / 12.6 | −46.1 | 4.2 |

Rust's 20 ms shortfall is the last audio left in the scaler at the end of the file. Its 0.0 at 2.5x is two errors cancelling with 1,024-frame blocks.

On steady tones the largest pitch error was 7.5 cents, for Rust at 100 Hz and 2.5x. The other Rust, Sonic and Chromium tones stayed within 2.2 cents, and Apple within 3.9. Apple's length varied by up to 36 ms between identical runs.

### Discontinuities at a constant speed

The step ratio compares the largest sample-to-sample jump with the tone's own maximum, so 1.0 is clean. Sidebands are energy away from the tone. Values are the worst of 100, 220 and 1,000 Hz. A lost click is missing or more than 12 dB down.

| Path | Speed | Step ratio | Sidebands, dB | Level dip, dB | Digital silence, ms | Lost clicks of 30 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rust WSOLA | 1.5x | 1.00 | −51.3 | −0.1 | 0 | 1 |
| Android Sonic | 1.5x | 1.00 | −62.4 | −0.1 | 0 | 2 |
| Apple time-domain | 1.5x | 2.44 | −24.4 | −6.0 | 7.7 | 4 |
| Chromium | 1.5x | 1.00 | −54.4 | −0.1 | 0 | 5 |
| Rust WSOLA | 2x | 1.00 | −59.7 | −0.1 | 0 | 8 |
| Android Sonic | 2x | 1.00 | −83.2 | −0.1 | 0 | 5 |
| Apple time-domain | 2x | 2.85 | −23.1 | −5.1 | 11.7 | 9 |
| Chromium | 2x | 1.00 | −56.5 | −0.1 | 0 | 12 |
| Rust WSOLA | 2.5x | 1.00 | −26.0 | −0.2 | 0 | 11 |
| Android Sonic | 2.5x | 1.00 | −83.9 | −0.1 | 0 | 19 |
| Apple time-domain | 2.5x | 1.03 | −22.6 | −3.8 | 5.9 | 11 |
| Chromium | 2.5x | 1.00 | −49.6 | −0.1 | 0 | 16 |

Rust searches 6.7 ms for a match, less than one period of a 100 Hz voice, which may explain its sidebands there. The clicks are isolated 8 ms bursts in near silence. They are a stress test, not a measure of lost consonants.

### Changing speed

Delay is output time from the change to the new speed, inside the processor or browser graph. The Rust figures exclude the half-second queue above.

| Change | Rust delay, ms / step | Sonic delay, ms / step | Chromium delay, ms / step |
| --- | ---: | ---: | ---: |
| 1 to 1.5x | 18 / 17.6 | −4 / 1.0 | 62 / 33.7 |
| 1.5 to 2x | 22 / 1.0 | 13 / 16.2 | 1 / 1.0 |
| 2 to 2.5x | 89 / 1.0 | 15 / 26.4 | 6 / 1.0 |
| 2.5 to 1x | 0 / 24.9 | 10 / 27.0 | 17 / 55.6 |
| 1 to 1.5x again | 19 / 66.5 | −4 / 1.0 | 60 / 32.2 |

A jump depends on where the change falls in the waveform. Chromium's varied by up to 30 between runs. A small negative delay is within the measurement's resolution.

### Seeking at 1.5x

| Path | Call, ms | Target heard after, ms | Quiet at the start, ms |
| --- | ---: | ---: | ---: |
| Rust file decoder | 0.3 to 0.5 | 6 to 19 | 7 |
| Android Sonic flush | 0.2 to 0.4 | −3 to −1 | 0 to 3 |
| Chromium media element | 0.4 | 20 | 2 |

All three read a local WAV, with no network. Rust landed up to 20 ms early on a packet boundary and faded in from silence. Its worker acknowledged a seek in 14 to 22 ms. Sonic's figures cover the processor only, not an Android seek.

### Transport and processing cost

Playback without a device ended within 27 ms of the ideal time in the Rust worker at 1x to 2x, and 152 ms late at 2.5x. Chromium ended within 9 ms at every speed, with no lost render quanta.

At the changed speeds, the quickest pass per second of source took 5.6 to 8.3 ms for Rust, 6.4 to 12.2 ms for Sonic and 1.8 to 3.0 ms for Apple. The Mac was busy with other builds, and the Sonic figure is a desktop JVM. Do not rank engines or estimate battery use from these.

## Checking the metrics

Two simulated controls run through the same metrics. They are not PodList engines. Plain resampling must read as the full pitch shift, 702, 1,200 and 1,586 cents. Hard cuts every 31 ms must show large sample jumps. The run fails if either control passes as clean, if any engine is not clean at 1x, or if Rust or Sonic does not repeat exactly. Quality findings do not fail the run.

Source position comes from a rising tone. Its pitch at each moment shows which part of the source is playing. Voice pitch errors are corrected for the constant source offset.

## Running it

Install uv, FFmpeg, Node, Rust and Xcode. Build the Android app once so Gradle has Media3, and install the web workspace's Playwright Chromium. A path that cannot run is listed as unverified and the others continue.

```sh
export PYTHONDONTWRITEBYTECODE=1
uv run --script scripts/audio/speed.py --repeat 3
uv run --script scripts/audio/speed.py --engine rust --engine sonic
cd scripts/audio && uv run --no-project --python 3.11 --with numpy==2.4.6 python -m unittest test_speed
```

The first command took three minutes. Each run saves its report, fixtures and spoken renders under the ignored `test-results/audio/`. The measurements here are in `speed-pbtp8dcn`. The Rust build uses two jobs.

For a blind comparison, play `listening/listen.m3u8` in that folder at a fixed volume and fill in `ratings.csv` before opening `reveal.json`. The 18 pairs cover every engine pair at 1.5x, 2x and 2.5x, matched within 0.2 LU. The speech comes from the macOS Samantha voice.

## Unverified

- Physical output everywhere, including device latency, Bluetooth, dropouts and power.
- Rust through cpal.
- AVPlayer speed changes, seeks and buffering, and whether its output matches `AVAssetReader`.
- Android sink and `AudioTrack` buffering, on-device speed changes and seeks, and manufacturer audio processing.
- Safari, Firefox and Electron.
- Network streaming with any of these speed paths.
- Real speech recordings, music and listener preference. The blind pairs are unrated.

The Rust-only repeat with Trim Silence integrated (`speed-ceg045rb`) recorded the same scaler, decoder and worker hashes as the four-engine run. All 23 renders repeated exactly within the rerun. The file decoder again ran 140 ms long at 2.5x and 740 ms long at 3x. Changes through 1x reproduced the same sample jumps. The muted worker took 395–572 ms to reflect a speed change in the output clock.
