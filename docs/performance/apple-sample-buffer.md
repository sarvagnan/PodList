# Apple sample-buffer prototype

23 December 2026, Apple M2, macOS 27.3, built-in speakers at zero volume. The Mac app can now play downloaded files through the [shared Rust renderer](../../packages/audio/RENDER.md) and `AVSampleBufferAudioRenderer`. It is off by default. This note compares it with AVPlayer and the [matched speech baseline](playback-speech.md).

**Keep AVPlayer as the default.** The prototype plays cleanly and keeps source time, but it needs over 0.4 seconds to change speed, softens more consonants at 1.5× and 2.5×, and can't use the Mac's AirPlay picker. Nobody has rated the listening set yet.

## Findings

1. **AVPlayer doesn't have the short gaps.** The baseline found up to 15 gaps per pass in Apple's offline renders. The same clips through AVPlayer had none, and no spikes or dropouts, in 60 captures. The gaps come from `AVAssetReader`, so don't judge the Mac or iPhone app by the baseline's Apple clips.
2. **The prototype queues exactly what the baseline measured.** All 16 renders match the baseline's Rust WSOLA files sample for sample as PCM16. Its quality results and blind clips apply here too.
3. **Speed changes take 0.39 to 0.47 seconds**, against 0.02 to 0.11 for AVPlayer. The system refuses to replace audio due within about 0.3 seconds. 0.4 was accepted every time. The change itself has no gap.
4. **Seeks land on the same source sample as AVPlayer** in AAC and in MP3 with constant and variable bit rates. An MP3 without a seek header lands 0.9 seconds early in both.
5. **Both follow the output device's clock**, 11 to 13 ppm from the host clock over 40 seconds.

## Speech

Four 18-second recordings, through the app's `AVPlayerAudio` class in real time. Counts are totals over the four clips.

| Engine | Speed | Spikes, dropouts, gaps | Bursts over 6 dB weaker | Length error, ms | Source offset, ms | Similarity | Pitch off by over 50 cents |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| AVPlayer | 1.5× | 0 | 1.1% | 2 | 0 | 0.94 | 5.8% |
| Prototype | 1.5× | 0 | 3.9% | 0 | −7 | 0.93 | 9.5% |
| AVPlayer | 2× | 0 | 7.3% | 0 | 5 | 0.89 | 9.6% |
| Prototype | 2× | 0 | 5.6% | 0 | −18 | 0.90 | 11.9% |
| AVPlayer | 2.5× | 0 | 5.1% | 4 | −3 | 0.86 | 13.5% |
| Prototype | 2.5× | 0 | 10.1% | 0 | −29 | 0.88 | 14.2% |

At 1× both match the source. The [baseline's limits](playback-speech.md#limits) apply: four clips and automatic detectors.

To listen, play `blind/listen.m3u8` in `test-results/audio/apple-0axl74cl/` on the Mac that ran this, and fill in `ratings.csv` before opening `key/reveal.json`. Each trial has one AVPlayer clip and one prototype clip, matched for length and loudness. They contain private recordings, so keep them local.

## Control

| | AVPlayer | Prototype |
| --- | ---: | ---: |
| Play to moving, first time | 470 ms | 470 ms |
| 1× to 2× | 101 ms | 445 ms |
| 2× to 1.5× | 27 ms | 411 ms |
| 1.5× to 2.5× | 102 ms | 461 ms |
| 2.5× to 1× | 16 ms | 432 ms |
| Seek until moving again | 145 to 154 ms | 169 to 299 ms |
| Movement after Pause | 0 | 0 |
| CPU in the app's process, per second played | 31 to 35 ms | 38 to 44 ms |

These come from one run on a busy Mac (load average above 200). Speed-change delays are where the Position changes pace. The prototype's stayed within 40 ms of each other over six runs. System audio processes are not in the CPU figure.

On a steady tone, the four speed changes stayed within 1.12 times the tone's own largest step, so none clicked. The level dipped by up to 3.6 dB for a moment, because the 5 ms crossfade doesn't align the waveforms.

The system queues at most 1.45 seconds. While playing, new audio arrived at least 0.78 seconds early, or 0.19 just after a speed change. No packet was late. A late one plays after a short gap and is counted.

## How it works

[`SampleBufferAudio.swift`](../../apps/apple/Sources/PodListUI/SampleBufferAudio.swift) decodes with `AVAssetReader` without its time-pitch stage, which caused the gaps. Rust then applies Trim Silence, effects and speed once. The synchronizer stays at rate 1.

- **Source time.** Every queued frame keeps the source time Rust gave it. The Position is the frame at the synchronizer's clock. Output time only moves forward, also across seeks, so a clock reading from before a seek can't be taken for a new place.
- **Speed and effects.** Queued audio from 0.4 seconds ahead is replaced and joined with a 5 ms crossfade. If the system refuses twice, playback restarts from the current Position with a short pause.
- **Fallback.** AVPlayer takes over at the same Position if the file can't be decoded or the system renderer fails. Streams always use AVPlayer.
- **Output changes.** When the system drops the queue or changes format, playback starts again from the current Position.

## Try it

Quit PodList, then launch it with `-sampleBufferAudio YES`. To keep it on:

```sh
defaults write app.podlist.mac sampleBufferAudio -bool YES
defaults delete app.podlist.mac sampleBufferAudio
```

It applies from the next Episode that loads. Only downloaded files use it.

## Before it can be the default

| Gate | Status |
| --- | --- |
| Captured output, buffering, seeking, clock | Passed on built-in output at zero volume |
| Speed changes as quick as AVPlayer | **Fails.** Needs a way around the 0.4 second limit |
| Listener preference | Not rated |
| AirPlay | **Not tested, with a known limit.** On macOS `AVRoutePickerView` routes an `AVPlayer` only. The prototype follows the system output. A longer AirPlay queue could make speed changes slower |
| Bluetooth, and switching outputs while playing | Not tested. Recovery passed when triggered by hand on one output |
| Sound leaving the device | Not captured. Results cover the audio queued and the system's clock, not output latency |
| Normalize Volume on downloads | **Differs.** AVPlayer uses the loudness measured at download. This renderer has no input for it |
| Streaming | Not supported |
| iPhone, iPad and Apple TV | Not built. Their builds don't link the Rust audio library |
| Sleep, long sessions and battery use | Not tested |

## Measure it again

```sh
export PYTHONDONTWRITEBYTECODE=1
uv run --script scripts/audio/apple.py test-results/audio/speech-gqh6r165
cd apps/apple && PODLIST_TEST_TRANSPORT=1 swift test --scratch-path .build --filter 'SampleBuffer|RenderedTimeline'
```

The first command needs a finished `speech.py` folder. It plays for about a minute at zero volume and takes longer to build and measure. AVPlayer's audio comes from a tap placed after its speed change.

**Use zero volume, not mute.** A muted AVPlayer sends the tap silence after about four seconds of source, which would hide any later fault.
