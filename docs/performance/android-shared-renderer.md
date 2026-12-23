# Android shared renderer

23 December 2026, Apple M2. Android can use the [shared Rust renderer](../../packages/audio/RENDER.md) for Trim Silence and speed instead of `PauseTrimmer` and Media3's Sonic. It is a prototype for comparison. **Builds use Sonic unless they ask for the renderer:**

```sh
cd apps/android
./gradlew :app:assembleDebug -PpodlistSharedRenderer=true
```

There is no setting in the app. Nothing here has run on a phone or emulator, so keep Sonic as the default until pod-5dio.16 covers that.

## How it fits into Media3

`SharedRendererChain` puts one processor ahead of Media3's usual chain. `DefaultAudioSink`, `AudioTrack` and the media session are unchanged.

| Stage | Default | With the switch |
| --- | --- | --- |
| Trim Silence | `PauseTrimmer` | Renderer |
| Speed | Sonic | Renderer |
| Normalize, speech and mono effects | `PcmEffects`, before speed | `PcmEffects`, after speed |
| Volume Boost | `LoudnessEnhancer` | Same |

- **Each stage runs once.** `PodcastProcessor` and Sonic are inactive while the renderer is active. `AudioTrack` stays at 1×.
- **Sonic takes over by itself** below 0.5×, above 3×, at a changed pitch, for more than two channels, or if the native library is missing. The app's slider covers 0.5× to 3×. A media controller can ask for 0.25× to 4×.
- **Effects stay outside the renderer** because it cannot take a download's measured gain. The gain is looked up by source time. Desktop applies effects before speed, so the two can sound slightly different when speed and effects are combined.
- **Position follows the audio reaching the listener.** Both chains leave removed pauses out of Media3's duration calculation and keep its skipped-frame count at zero. `HeardPauses` records where each cut falls. `PodcastSink` adds its length back to the reported position when playback reaches the cut, even if the buffer already contains audio at another speed. Seeking clears the queue.
- **The media session refreshes after a pause** with the same notification limits as `DefaultAudioSink`.
- **Resume with Context** still uses the Android detector, which reads the same input and discards its output. It costs extra work only while that preference is on.

## Results

The host tests play audio through Media3 1.11.2's own `DefaultAudioSink` into memory, with a simulated 250 ms output buffer.

### Audio

Four private 18-second conversations from the [speech comparison](playback-speech.md) ran at 1×, 1.5×, 2× and 2.5× with Trim Silence off. After Media3's 20 ms fade-in, **all 16 shared renders matched that report's Rust samples exactly, and all 16 Sonic renders matched its Sonic samples**. Its blind listening set therefore covers this path too. Nobody has rated it yet.

| Speed | Engine | Length error, ms | Similarity | Pitch off by over 50 cents | Bursts over 6 dB weaker | Spikes or dropouts |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1.5× | Sonic | 0 | 0.93 | 7.0% | 1.9% | 0 |
| 1.5× | Shared | 0 | 0.93 | 9.5% | 3.5% | 0 |
| 2× | Sonic | 0 | 0.87 | 12.2% | 3.2% | 0 |
| 2× | Shared | 0 | 0.90 | 11.9% | 5.4% | 0 |
| 2.5× | Sonic | 0 | 0.82 | 19.1% | 2.7% | 0 |
| 2.5× | Shared | 0 | 0.88 | 14.2% | 10.5% | 0 |

At 2.5× the shared renderer holds pitch better but softens about four times as many consonants. Listen for that before choosing it.

### Reported position

This compares the position Media3 reports with the source audio actually playing at that moment.

| Speed | Trim Silence | Sonic median / p95, ms | Shared median / p95, ms |
| --- | --- | ---: | ---: |
| 1× | Off | 0 / 0 | 0 / 0 |
| 1.5× | Off | 3 / 9 | 3 / 8 |
| 2× | Off | 4 / 12 | 5 / 13 |
| 2.5× | Off | 6 / 16 | 7 / 23 |
| 1× | Balanced | 0 / 0 | 0 / 0 |
| 1.5× | Balanced | 3 / 9 | 3 / 8 |
| 2× | Balanced | 4 / 9 | 5 / 14 |
| 2.5× | Balanced | 6 / 16 | 7 / 22 |
| Five changes | Balanced | 1 / 8 | 0 / 9 |

After the fixes below, all 33 audio tests passed with the private recordings enabled. The rerun produced 72 renders across the two engines, including eight with five speed changes each. Each audio file and skip count matched the run before the playout timing fix byte for byte. The reported positions changed. With Balanced trim and five speed changes, 95% of the measured positions were within 8 ms for Sonic and 9 ms for the shared renderer.

Up to 1.7% of matched speech windows had errors over 50 ms. Similar vowels can match at different points in a recording, so the table reports percentiles. Synthetic tone bursts give a clearer measure of the worst errors.

| Synthetic check | Sonic, worst | Shared, worst |
| --- | ---: | ---: |
| Constant speed, 0.5× to 3×, no trim | 11 ms | 19 ms |
| Balanced trim at 2.5× | 10 ms | 22 ms |
| Aggressive trim at 2.5× | 12 ms | 15 ms |
| Five speed changes, no trim | 11 ms | 5 ms |
| Five speed changes, Balanced trim | 11 ms | 13 ms |
| Three quick changes, Balanced trim | 6 ms | 3 ms |

- **Skip counts match `PauseTrimmer` to the frame** for every strength and speed, on synthetic and recorded audio. One of the four recordings had no pause long enough to shorten.
- **Seeks** start at the target, and the audio is identical to a fresh start there. This includes seeking during a speed change and after the end.
- **Speed changes** preserve all tone bursts. The tests also changed speed at 15 different points around a pause, with one or three changes in quick succession. Across those cases the largest error was 14 ms with Sonic and 34 ms with the shared renderer. The raw Sonic position estimate can still step back by up to 35 ms. These sink tests do not measure how the player UI smooths that estimate.

### Faults found and fixed

- **pod-5dio.39:** at 1× with Trim Silence on, the end of an Entry lost 10 to 20 ms, and its last 80 ms could be garbled. The same happened when leaving 1×. `PodcastProcessor` wrote its held audio into a buffer the sink had not finished reading. It now waits until Media3 asks for more. The output matches the kept frames exactly, apart from Media3's fade-in.
- **pod-5dio.40:** after a speed change with Trim Silence on, the position was behind by all the time trimmed since the last seek or speed change, until the new audio was heard. That was 430 ms in the five-change check and grew with the time trimmed. Position now never steps back by more than 14 ms there.
- **pod-5dio.52** fixed when the position counts a removed pause. Sonic counted it as soon as it was cut and could run 155 ms ahead at 2.5× with Aggressive trim. The shared renderer could miss a cut during rapid speed changes and fall 149 ms behind. Counting at playout reduced those errors to 12 ms and 3 ms respectively.

### Processing time

Thread CPU time per second of source with Balanced trim, best of eight passes. The Mac was heavily loaded, so these only show the scale.

| Speed | Sonic, ms | Shared, ms |
| ---: | ---: | ---: |
| 1× | 0.3 | 0.9 |
| 1.5× | 1.9 | 4.8 |
| 2× | 2.9 | 3.9 |
| 2.5× | 3.3 | 3.3 |

## Not tested

- Physical output through `AudioTrack`, Bluetooth, battery, underruns and phone CPU time. The debug APK contained the audio bridge for arm64, armv7, x86 and x86_64. No APK was installed. Device testing belongs to pod-5dio.16.
- Real decoders. The tests start from PCM.
- Moving to another item or audio format without a stop. The app loads one item at a time.
- Whether listeners prefer either engine.

## Run it again

The tests need no device. The recording test skips unless both folders are set. Use absolute paths and keep both private.

```sh
cd apps/android
./gradlew :app:testDebugUnitTest --tests '*SharedRendererTest' --max-workers=1

export PODLIST_RENDER_FIXTURES=/path/to/recordings   # recording-1.wav and so on, 48 kHz stereo PCM16
export PODLIST_RENDER_OUTPUT=/path/to/empty/folder   # must exist
./gradlew :app:testDebugUnitTest --tests '*SharedRendererRecordingTest' --max-workers=1
uv run --script ../../scripts/audio/android_renderer.py "$PODLIST_RENDER_FIXTURES" "$PODLIST_RENDER_OUTPUT"
```

For the additional JNI and pause checks, set `PODLIST_AUDIO_FIXTURES` to the separate 24-second [adapter fixtures](playback-effects.md). Run the same Gradle task with `--tests '*SharedRendererTest' --tests '*SharedRendererRecordingTest' --tests '*AudioBridgeTest' --tests '*PauseTrimmerTest' --tests '*HeardPausesTest'`. The 18-second speech clips and 24-second adapter fixtures serve different tests.
