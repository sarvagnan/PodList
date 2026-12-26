# Playback Settings and audio verification

23 December 2026, development builds. All new effects start off. Connected Libraries need a [protocol 12](../protocol/README.md#version-negotiation) server to save them. An older reader that encounters a new audio edit must update to continue sync. Upgrade the server and participating clients before enabling effects in a shared Library.

| Setting | Android | Mac | Web and Electron | GPUI |
| --- | --- | --- | --- | --- |
| Normalize Volume | PCM16 | Float32 audio tap | Web Audio worklet | Rust Float32 processor |
| Enhance Speech | Off, Light, Strong | Same | Same | Same |
| Mono Audio | Yes | Yes | Yes | Yes |
| Trim Silence | Off, Gentle, Balanced, Aggressive | Same strengths | Same strengths | Same strengths |
| Resume with context | Shared since protocol 13 | Shared since protocol 13 | Shared since protocol 13 | Shared since protocol 13 |

Set Library defaults in Playback Settings. In a podcast’s Subscription settings, choose Default to follow later changes or explicitly turn an effect off. A client preserves saved fields it does not play. The Mono Audio setting mixes both channels at equal weights. Normalize Volume takes precedence over the saved Volume Boost choice. Speed and skip intervals are independent.

## Timing

GPUI removes quiet frames from decoded audio before resampling, effects and speed adjustment. It uses the same detector as Android. In the [two-second pause test](../../packages/core/tests/trim_silence.rs), Gentle removes 0.48 seconds, Balanced removes 0.82 and Aggressive removes 1.18. All three preserve at least 60 ms before speech. Seeking clears the held frames. The player tracks the source position of the frames reaching the output, so skipping a pause keeps chapter boundaries and saved positions on the original timeline. These tests use a muted output clock. The [speed comparison](playback-speed.md) covers speed changes separately.

Android analyzes the decoded stream in 10 ms blocks before changing its speed. The detector adapts to quiet background noise, checks both channels, and holds about 60 ms of trailing audio to protect the next onset. After 550, 360 or 240 ms of quiet it removes respectively one third, half or two thirds of subsequent quiet blocks. The final partial block drains at end of stream. Media3 adds skipped frames to the reported source Position. The Episode speed sheet reports trimmed source seconds for the loaded Entry, independently of playback speed. The counter measures decoder work and can include audio buffered ahead of playback. It is local and resets on a new Entry.

Mac, web and Electron use fixed-length audio callbacks. They shorten long pauses by temporarily advancing the original transport at up to 1.5, 2 or 3 times the preferred speed, capped at 3× total. At 3× there is no extra acceleration. The user’s speed and the duration of the file stay unchanged. The extra source seconds traversed during accelerated playback appear in the Mac speed control’s tooltip and the web and Electron speed menus. These totals are estimates for the current playback source and are independent of listening history.

On Mac the tap publishes time ranges into a bounded atomic buffer. The player accelerates only when its playhead enters confirmed quiet audio with at least 60 ms of headroom. On web the worklet hears the media element after speed adjustment, so the threshold is in audible time. It asks the element to accelerate for short renewable intervals and restores speed on the first non-quiet window, a seek, pause, stall or when disabled. Browser scheduling and decoder latency can affect the leading edge of speech. There is no second download or speculative seek. The three transports can save different amounts of time on the same recording.

Resume with context remembers pauses in the current playback session on this device. After 10 seconds, one minute and ten minutes away, the fallback replay is 2, 5 or 10 seconds respectively. It prefers a detected pause near that point, caps replay at 12 seconds and respects the current Chapter and skip-intro boundaries. Changing Position, selecting another Entry or disabling the preference clears the pending replay. The normal listening reports handle subsequent progress. A process restart resumes the saved Position. The preference stays local. In browsers the speech detector needs a usable worklet and an audio source accessible to Web Audio. Without recent boundaries, the Rust resume policy uses elapsed time. If the WebAssembly module itself is unavailable, playback continues from the original Position.

GPUI listens for speech in the decoded audio before effects, with Trim Silence on or off. It counts time away by the system clock, so it includes time the computer slept. A stop by the sleep timer counts as a pause. The replay doesn't change the saved Position. The next report does, normally 15 seconds after resuming or at the next pause.

## Signal processing

The [Rust engine](../../packages/audio/src/lib.rs) runs on one or two channels. It owns the [signal processing](../../packages/audio/src/dsp.rs), [quiet-window classification and replay rules](../../packages/audio/src/timing.rs). The Android adapter holds the final six windows and reports skipped frames to Media3. The Mac app links a native static library and installs an AVFoundation tap. Web and Electron load a compact WebAssembly build in an AudioWorklet. Direct browser playback remains available when worklet support or the proxy is missing. The [original C implementation](../../scripts/audio/reference/PodListAudio.c) is compiled only for regression comparisons. The production JNI adapter and Swift header provide the native calling interface.

The development loudness target is −16 LUFS. A causal estimate uses K weighting and 100 ms active windows, with up to 30 retained windows. Quiet passages hold the gain. Correction is limited to +12 or −18 dB with a 320 ms smoothing constant. A linked limiter examines up to 256 frames already available in the render buffer and uses fourfold interpolated peaks. The internal ceiling is 0.80 and the fixture acceptance ceiling is −1 dBTP. This is an online estimate. Final integrated loudness and true peaks are measured independently with FFmpeg. The first 100 ms play before a loudness estimate is available.

Enhance Speech emphasizes the voice band, reduces low frequencies and uses a short attack and longer release to reduce level differences. It does not depend on normalization. The settings are provisional pending listening comparisons.

## Recorded checks

The [Android instrumentation test](../../apps/android/app/src/androidTest/kotlin/app/podlist/AudioEffectsDeviceTest.kt) ran on a disposable Boat API 36 phone emulator. A four-second stereo WAV had two seconds of silence and signal in the right channel. With Balanced, normalization, Light and mono enabled, the downloaded file at 1× and loopback HTTP stream at 1.5× each removed 0.82 s. The reported Positions ended at 4008 and 4019 ms respectively. Pausing, seeking to 3000 ms and resuming at 1.25× left no skipped frames in the new segment and ended at 4018 ms. These checks use a muted player. They verify decoding and timing, not listening quality.

The local [measurement script](../../scripts/audio/verify.py) checked 12-second 48 kHz stereo signals and silence. Quiet, balanced and loud tones at −26, −16 and −8 LUFS produced −16.1, −16.0 and −15.6 LUFS. A transient peaked at −1.9 dBTP. Digital silence stayed silent. The render loop used roughly 1.5–1.7 ms of Mac CPU per second of audio in these runs. This excludes the decoder, application and device output.

A separate synthesized spoken passage produced these measurements. The comparison gain is a fixed +6 dB with sample clipping. Android’s system enhancer can behave differently.

| Input LUFS | Fixed boost LUFS | Normalized LUFS | Normalized dBTP |
| ---: | ---: | ---: | ---: |
| −26.0 | −20.0 | −16.9 | −3.1 |
| −16.0 | −10.2 | −16.5 | −2.7 |
| −14.5 | −9.0 | −16.7 | −3.0 |

On the same four-second stereo fixture, Rust matched the original processor within 0.000001 for Float32 and one quantization step for PCM16. The native and browser engines returned identical samples for the combined Strong, normalization and mono case in 128-frame blocks.

The Mac test renders a one-sided stereo file through AVFoundation’s audio mix. It checks that the tap outputs both channels at half the original amplitude and retains all 48,000 frames. A controller test also changes overrides while playing and checks that the audio source and Position stay intact.

A muted AVPlayer run with 2 seconds of quiet between right-channel signals confirmed faster playback inside the pause, restoration to 1× during speech and progression to the original end. A separate controller test checks that context replay leaves the shared Position intact until normal playback reporting, prevents a second rewind, and respects explicit seeks.

The browser suite renders a one-sided signal through Chromium’s offline audio context and checks both output channels. It checks the detector at the first speech window, exercises a real media element switching from 1.25× to 2.5× and back, checks context recovery against a Chapter and simulates an unsupported browser. A separate worklet test covers a live mono change, seek reset, speech processing, normalization and transient control.

## Waveform and listening checks

Run `python3 -B scripts/audio/quality.py` from the project root with the same tools as the measurement script. CI uses synthetic signals only. The tests compare decoded samples, independently meter loudness and true peaks with FFmpeg, and save before/after waveforms, spectrograms and failure details under `test-results/audio/failures/` when a numerical comparison fails. For timing failures the plot shows the expected and observed playback rate, with native on the left channel and web on the right.

- The speech test measures 80 Hz, 1 kHz, 3 kHz and 10 kHz after settling. It removes the fundamental in both phases and limits the remaining RMS signal to 0.5%. The 1 kHz advantage over 80 Hz must increase by at least 1 dB per strength. Seeded noise gain must stay below 3 dB for Light and 5 dB for Strong. These are regression budgets for this processor.
- A quiet / loud / quiet sequence runs without a reset. The last two seconds of each ten-second segment must reach −16 ± 1.5 LUFS, and the whole signal must stay at or below −1 dBTP.
- One-sided bursts around quiet room tone exercise all three trim strengths. The worklet and native rate changes must agree to the render block. Replay checks use the original media clock, including short pauses, seeks, Chapter floors and clearing a stale onset. The Android JVM tests check the removed frame counts, exact edges, splice amplitude and resumed marker in the original PCM.

### Local recordings

Pass local audio files with at least 24 seconds available at the requested offset. Each run creates a new directory under the ignored `test-results/audio/`. The clips, answer key and comparison files can contain private audio. Keep them local.

~~~sh
python3 -B scripts/audio/quality.py --offset 48 /path/to/interview.mp3 /path/to/music-bed.m4a
# Set the directory printed by the command, with /adapters appended.
export PODLIST_AUDIO_FIXTURES="$PWD/test-results/audio/listening-EXAMPLE/adapters"
sh scripts/audio/build-apple.sh
(cd apps/apple && swift test --filter recordingsMatchWebWorkletThroughAppleTap)
(cd apps/android && ./gradlew :app:testDebugUnitTest --rerun \
  --tests 'app.podlist.AudioBridgeTest' --tests 'app.podlist.PauseTrimmerTest' \
  --tests 'app.podlist.ResumeContextTest')
unset PODLIST_AUDIO_FIXTURES
~~~

The script meters the original excerpt and its normalized output. A separate stress test attenuates the first and last eight seconds by about 14 dB with short fades. Compare the last two seconds of each segment. Very quiet sources may reach the +12 dB gain limit. A recording can also contain an intentional pause, so the script reports real segment levels without imposing the synthetic steady-tone target.

When enabling both the local PCM fixtures and the time-sensitive AVPlayer transport test, use `swift test --no-parallel` so the main-thread checks can sample playback throughout the test.

For the same-input comparison, the script leaves headroom to avoid block-dependent peak limiting and uses the same stereo PCM16 input for all engines. The Mac AVFoundation tap and Android host JNI tests compare their output with the actual WebAssembly worklet run in Node, with normalization, Strong and mono enabled. The tolerances are 0.00001 for Float32 and one sample step for PCM16. Android also tests trimming on the original-level PCM and compares every 10 ms block with a peak above the detector's maximum quiet threshold, in order. Quiet sounds below that threshold still need listening checks.

For a blind comparison, open `listen.m3u8` or play the numbered A/B files in order. Disable player EQ, loudness correction and crossfade. Keep the volume fixed and alternate which letter you hear first. Each recording has three independently randomized pairs comparing original with Light, Light with Strong, and uneven levels with normalization. The two sides are matched within 0.2 LU. Record clarity, fatigue, preference and timestamps for pumping, background hiss or harsh consonants in `ratings.csv` before opening `reveal.json`. Repeat on headphones and a small speaker. This is an informal listening check with no claimed standards certification.

## Background analysis for downloads

Completed downloads are analyzed locally on Android, Mac, GPUI and web, including the shared Electron player. The clients also check existing downloads when opening a library. The scan runs independently of the Normalize Volume setting so that a later change of Library or podcast preferences can use the same data. Only playback with Normalize Volume enabled uses the result. The audio file, synchronized settings, playback position and listening history stay unchanged.

The [shared Rust scanner](../../packages/audio/src/map.rs) reads at most 4,096 Float32 samples per call and computes K-weighted energy and peak over 100 ms source intervals. Version 2 follows speech over roughly two seconds using overlapping 400 ms loudness windows. During a drop in level it considers the loudest 400 ms in the next 1.2 seconds, so a quieter speaker can recover sooner. Ordinary adjustments are limited to 0.5 dB per 100 ms, with up to 1 dB of recovery after a large drop. For an upcoming peak the planner ramps down as late as possible at 2.5 dB per 100 ms, reserving 20% sample headroom at both ends of the interval. The playback limiter remains active. All smoothing happens during analysis. Starting mid-episode reads the precomputed curve at that instant. The versioned local `.audio.gain` file contains ten Float32 gain values per second, roughly 144 kB per hour plus a small header and a client-specific checksum. The scanner handles mono and stereo at 8–192 kHz up to 24 hours. Each GPUI Library runs one background scan at a time. Other clients run one scan per process or browser page. It retains the small analysis records while decoding and discards them after constructing the gain table.

- [Android](../../apps/android/app/src/main/kotlin/app/podlist/DownloadAnalysis.kt) uses MediaExtractor and MediaCodec with PCM16 output on an IO dispatcher. Media3's source offset and the counts of rendered and skipped frames determine the lookup position.
- [Mac](../../apps/apple/Sources/PodListUI/DownloadAnalysis.swift) reads AVAudioFile on a utility queue. The audio tap reads an immutable table published to its item and indexes it by source timestamps.
- [Web and Electron](../../packages/web/src/platform/analysis.worker.ts) use a worker with Mediabunny and the available browser decoders on the completed OPFS file. Media-element clock samples anchor the worklet on seek, rate change, play, pause and time updates. This estimate can differ from exact source timestamps.
- [GPUI](../../packages/core/src/playback/gain_scan.rs) uses Symphonia on a background thread. It prioritizes the playing download and pauses between roughly 20 ms work intervals. The [local cache](../../packages/core/src/playback/gain_map.rs) uses a file identity, size, modification time and a 64-bit checksum to reject stale or damaged tables. The playback worker reads a stored table when opening a normalized file or first enabling normalization. Lookup follows source time through seeks and trimmed pauses.

Clients discard version 1 gain maps and rebuild them from local audio on the next analysis request. The native caches check file identity, length and modification time. The browser checks length and modification time and invalidates on replacement through DownloadStore. Deleting or replacing an episode discards the cache. Interrupted work can restart on the next library load. There is no persistent system service for analysis after the app quits. A corrupt, missing or unsupported map leaves ordinary processing available. Playback never waits for analysis. A table arriving during playback fades in over 50 ms. A seek with a ready table can use the gain at the new position immediately. Speech enhancement, mono, silence trimming and context replay retain their existing paths.

### Download verification

For GPUI, run `cargo test --manifest-path packages/core/Cargo.toml --test download_gains -- --test-threads=1`. The [tests](../../packages/core/tests/download_gains.rs) cover playback during analysis, source-time gain after seeking and trimming, replacement, relaunch, interrupted scans and changing settings. In a separate development check with 40 seeks each on MP3 and AAC, levels matched uninterrupted playback within 0.003 dB from 80 ms after the seek. The first 26–52 ms were silent or quieter even with normalization off. These measurements do not include the output device.

Run the native scanner and renderer on the same 24-second clips as the listening test. The [comparison](../../scripts/audio/downloaded.py) makes 12 seeks per clip and repeats them after introducing artificial level changes. It compares RMS level in the same 400 ms source window after a seek and during uninterrupted playback. This checks volume consistency. It does not time a seek or measure listener preference.

~~~sh
python3 -B scripts/audio/downloaded.py /path/to/listening-run/adapters/originals/*.wav
~~~

In the first version on 18 December the largest absolute cached level difference across 96 seeks on four recordings and their altered versions was 0.011 dB. All measured true peaks stayed at or below −1.9 dBTP. These are native Float32 results with 1,024-frame render packets. The Mac tap test verifies applied gain at two positions. The Android API 36 Boat test exercises local WAV and MP3 analysis, cache damage and replacement, trimmed playback and seeking. Chromium tests cover OPFS storage, the worker, replacement, damage recovery and deletion. Electron produced a local gain table for a 1,985-second synthetic MP3 while the demo server API was blocked. Sustained real-world playback and physical battery cost still need verification.

### Comparing normalization quality

Use the [offline comparison](../../scripts/audio/compare.py) to check whether better seek consistency comes at an audible cost. It uses the current native Rust engine with only Normalize Volume enabled. The app has no dependency on the quality models. Install uv, FFmpeg, a C compiler and stable Rust. The first run downloads Python packages including PyTorch and model data. The audio stays local.

~~~sh
PYTHONDONTWRITEBYTECODE=1 uv run --script scripts/audio/compare.py /path/to/listening-run/adapters/originals/*.wav
python3 -B scripts/audio/summary.py test-results/audio/comparison-EXAMPLE
~~~

For longer local files use `--offset 48` to start 48 seconds in. Use offset zero on the previously extracted clips. The script prints a new private directory under `test-results/audio`. Wait for `Complete` before scoring. Each clip contributes one original and one artificially uneven trial. The summary gives each clip equal weight within its group. A missing sub-band has no eligible signal and is excluded from that mean.

- **Playback levels.** The 24-second renders preserve their original output levels. For each engine the script meters integrated loudness and true peak, checks 12 fresh seeks against continuous playback and measures changes in applied gain between adjacent active 100 ms windows above −60 dBFS. The pre-break measure compares mean gain at 7–8 s against 6–7 s. A negative change on the uneven test can indicate early attenuation. Listen for changes in room noise or the ends of words.
- **Waveform differences.** The [reference metrics](../../scripts/audio/perceptual.py) follow [FLAME’s comparison methodology](https://github.com/marcoarment/flame/blob/28370fe33d6177208f731a3ef1f290605d117a04/benchmarks/comparison/README.md#measurement) with adaptations for changing playback gain. The reference is the same decoded input for both outputs, including any injected level changes. Use its central 16 seconds, estimate one stereo lag within ±4,500 samples and apply one least-squares stereo gain per output. Both inputs to each model share any necessary attenuation before PCM16 conversion. ViSQOL uses the Python audio-mode port at 48 kHz, averaged across active channels. CDPAM uses four-second windows at 22.05 kHz, with distance multiplied by 1,000. The benchmark uses Metal where available and otherwise runs on CPU. The custom Bark diagnostics use 2,048-sample Hann windows with 50% overlap. The 10 ms residual removes a new common gain in each short interval to expose waveform changes. The harness must recover a delayed half-level signal and both models must rank it above a hard-clipped control.
- **Interpretation.** Higher ViSQOL and lower CDPAM distance, spectral distance and masking ratios indicate greater similarity to the input. A deliberate change in dynamics can move every score. The models cannot establish listener preference or prove audible distortion. No bitrate equivalence is inferred.
- **Listening.** Play `natural/listen.m3u8` at fixed device volume to judge real level changes. Use `matched/listen.m3u8` for a separate pass matched within 0.2 LU. Turn off loudness correction, EQ and crossfade. Each pass has independently shuffled pairs and balanced A/B assignments. Record A, B or tie and timestamps for artifacts in `ratings.csv`. Run the summary again after rating a full pass to see preference counts. Keep `reveal.json` closed until finished. It contains assignments, measured levels, source PCM hashes, control results and per-seek errors.

#### Initial gain map, 18 December

Four local 24-second excerpts (48–72 s) supplied 48 seek positions per condition. Both processors used 1,024-frame packets. The table gives means across the four clips, including the mean of their individual 95th percentiles. The model input was the central 16 seconds of each clip. All 16 outputs were aligned at zero lag.

| Signal and processing | Mean absolute seek error, dB | 95th percentile gain step, dB | ViSQOL audio ↑ | CDPAM × 1,000 ↓ | Spectral distance, dB ↓ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original, online | 2.4974 | 0.50 | 4.55 | 43.1 | 1.83 |
| Original, downloaded | 0.0008 | 1.62 | 4.43 | 65.1 | 3.31 |
| Uneven, online | 5.3833 | 1.00 | 3.95 | 115.1 | 5.45 |
| Uneven, downloaded | 0.0007 | 1.28 | 3.74 | 124.4 | 6.35 |

The downloaded map made seek levels repeatable. Its upper-end gain steps were larger on every clip, including all four originals. On the uneven versions, gain fell by an average of 2.75 dB in the second before the louder passage, versus a 0.04 dB rise online. The short-window residual was smaller with the map on uneven material (−55.6 versus −36.6 dB). The full-window scores include intentional gain changes. Listen around 7–9 and 15–17 seconds before attributing a score change to distortion. The matched pairs agreed at the meter's 0.1 LU resolution. No human preference has been recorded.

#### Smoothed gain map, 18 December

The repeat used the same eight input PCM hashes, 1,024-frame render packets, model settings and seek positions. Online results were unchanged to the reported precision. The rows below cover downloaded playback only.

| Input | Mean absolute seek error, dB | 95th percentile gain step, dB | ViSQOL audio ↑ | CDPAM × 1,000 ↓ | Spectral distance, dB ↓ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original | 0.0005 | 0.61 | 4.54 | 49.6 | 2.34 |
| Uneven | 0.0006 | 0.73 | 3.86 | 115.4 | 5.69 |

Both perceptual models moved closer to the input on all eight trials. The mean gain drop immediately before the synthetic break fell from 2.75 to 0.88 dB. The largest absolute mismatch across 96 seeks fell from 0.0111 to 0.0083 dB. True peaks stayed at or below −1.9 dBTP. Average integrated loudness rose by 0.43 LU on originals and 0.85 LU on uneven trials, so level-match the two renders before judging artifacts.

All eight 95th-percentile steps decreased. The largest individual step measured in adjacent 100 ms audio windows increased on three trials, including a rise from 1.99 to 3.50 dB on the third uneven clip. These measurements depend on where the speech falls inside each window. They differ from the planner's limits at the interval boundaries. Include these passages when listening for pumping. Four short source excerpts and their artificial variants cannot establish a general listening preference.

## Buffered analysis prototype

18 December 2026. The [analysis and renderer](../../packages/audio/src/buffered_prototype.rs) and [host driver](../../packages/audio/examples/buffered.rs) require the opt-in Cargo feature `buffered-prototype`. The host experiment retains per-window timing flags and simulates progressive delivery. The download implementation above persists only normalization gain. Run the [comparison](../../scripts/audio/buffered.py) on local recordings from the repository root.

~~~sh
cargo +stable test --manifest-path packages/audio/Cargo.toml --locked --features buffered-prototype
python3 -B scripts/audio/buffered.py --listen --offset 48 /path/to/*.mp3
~~~

The worker accepts 48 kHz stereo Float32 PCM in packets of 983 frames. Every 100 ms it publishes one 12-byte record containing K-weighted energy, sample peak, ten quiet flags and onset flags. This costs 432 kB per hour on disk before file overhead. The source-frame index stays fixed while the renderer applies gain or selects quiet frames to skip. The driver also checks the map against a single-pass analysis with different packet boundaries.

The prototype uses the same planner as downloaded audio and publishes only stable gain values. The original experiment below used a centered 2.5 s estimate with a shorter correction window. Subsequent builds use the version 2 curve described above. One simulation starts with 1.6 s of decoded audio available. A second starts immediately using the online processor and blends into mapped gain over 50 ms after a simulated burst of buffered audio at 1 s. The first second must match online playback exactly. A separate process reloads the map using the same decoded source. Its uninterrupted output must match the first simulation sample for sample. The limiter uses a common block schedule in both paths.

### Original prototype measurements

The local trial used seconds 48–72 of four episodes, then repeated the experiment with the same simulated level changes as the listening checks. Each clip had 12 seeks, including positions near both transitions. For each processor, the seek error is the absolute RMS level difference in dB between the first 400 ms after a fresh seek and the corresponding 400 ms of uninterrupted playback with that processor. This measures level consistency, not elapsed seek time.

- The 48 original seeks averaged 2.50 dB online and below 0.01 dB with the map. The 48 uneven seeks averaged 5.39 dB online and below 0.01 dB with the map. The largest mapped difference across both sets was 0.0062 dB.
- The mapped originals measured −16.6 to −16.0 LUFS. Their true peaks stayed at or below −1.9 dBTP. Balanced trim removed 220, 0, 60 and 200 ms, matching the earlier Android checks. The detector finds sound after quiet, which may also be music or noise.
- During the artificial break, the first second of one louder segment went from −9.9 to −15.1 LUFS. In another recording the quiet second immediately before the break fell from −17.6 to −21.3 LUFS. Listen for early attenuation and pumping. The +12 dB limit still applies.
- On this Mac the timed analysis pass took roughly 11–18 ms per 24 s of PCM. This excludes decoding, scheduling, storage and network costs. The driver holds decoded clips in memory for comparison. Only the analysis queue and render scratch space are bounded independently of clip length.

The prototype models decoded buffer availability. It has no platform decoder integration, sparse HTTP range cache or device battery measurements. The harness uses a digest of decoded samples for test identity. A persistent map for streaming would require a stable media identity that detects inserted ads and changes across range requests. The experiment exercises normalization, pause decisions and replay boundaries. Speech enhancement and mono remain on the existing path. A listening comparison is still needed before shipping.

### Streaming and seeking

On 18 December 2026 we streamed the same four 24 s excerpts as 48 kHz stereo, 128 kb/s MP3s. The [loopback origin](../../scripts/audio/transport/stream.py) waits 50 ms per media request, then sends 4 KiB chunks at 64,000 bytes/s with byte ranges enabled. The players ran muted at 1× with normalization enabled. The Boat repeat used four synthetic tones with gaps and matching encoding. No private recordings left the Mac for that run.

| Player | Start | Seek to 3 s, buffered | Seek to 20 s, outside buffer | Largest observed decoded lead |
| --- | ---: | ---: | ---: | ---: |
| Android 15 emulator on Mac | 964 ms | 407 ms | 905 ms | 602 ms |
| Android 16 emulator on Boat | 684 ms | 409 ms | 825 ms | 605 ms |
| AVPlayer on Mac | 901 ms | 314 ms | 946 ms | 241 ms |
| Chromium on Mac | 569 ms | 56 ms | 567 ms | ≤519 ms, clock estimate |

The first three columns are medians across four clips per row. We timed from the play or seek request until the player clock passed the target by 50 ms, including polling. These are transport checks. They cannot establish speaker latency or compare physical devices. At the first seek the players reported loading through roughly 8–10 s. Between 0.3 and 1.5 s of playback we sampled the end of consumed PCM on Media3 and the audio tap's end timestamp on AVPlayer relative to playback. Web Audio provides no equivalent media timestamp. Its estimate counts all graph time since start, including silence, and verifies nonzero worklet output.

The prototype needs 1.6 s of future PCM. None of the existing callbacks supplied that lead here. In separate Mac and Chromium runs an extra FFmpeg decoder at the origin took only the first contiguous 32 KiB already sent to each player. All eight trials produced 16 usable 100 ms records without a second request for analysis. Time from the first request through decoding and analysis varied from 0.79 to 2.04 s including process startup. The experiment proves that the bytes suffice for these MP3s. It does not establish client access to the compressed cache or uninterrupted analysis after a seek.

Separately, the live PodList server returned the requested 64 KiB with HTTP 206 for all four episodes at both offset zero and 10 MiB. Median time to first byte on fresh connections was 2.02 s and 1.26 s respectively, including connection setup. These are network observations only.

Keep streaming on the online processor at startup and on range misses. Completed downloads can supply a verified map once the background scan finishes. Never delay a seek to fetch analysis data.

### Process cost and reproduction

The [macOS benchmark](../../scripts/audio/transport/energy.py) rotates three paths after warmup. Each of six samples per path processes 384 s of already decoded audio at full speed. Median CPU time and estimated process energy per second of audio on an Apple silicon MacBook Air on AC power were 1.31 ms and 5.50 mJ online, 2.01 ms and 8.23 mJ for analysis plus rendering, and 1.52 ms and 6.44 mJ with a cached map. The kernel counters exclude the external decoder, network, playback hardware and real-time scheduling. Physical battery drain remains unmeasured.

Run from the repository root with four clips from the local recording checks and the web effects Wasm built. The energy command builds the release example required by the optional `--prefix` check. Omit that flag for baseline latency.

~~~sh
clips=/path/to/listening-run/adapters/originals
python3 -B scripts/audio/transport/energy.py "$clips"
python3 -B scripts/audio/transport/stream.py "$clips" node scripts/audio/transport/web.mjs
python3 -B scripts/audio/transport/stream.py --prefix "$clips" swift test --package-path apps/apple --filter streamingBufferProbe
~~~

For a disposable Android emulator, build and install the debug and instrumentation APKs with `-PpodlistCrossClientSync=true` to use AndroidJUnitRunner. On the emulator host run the following with synthetic MP3s named `1.mp3` through `4.mp3`. The [test](../../apps/android/app/src/androidTest/kotlin/app/podlist/StreamingBufferTest.kt) requires stereo 48 kHz audio with more than 20.5 s available. The script routes the emulator to its host loopback.

~~~sh
python3 -B scripts/audio/transport/stream.py --encoded /path/to/synthetic sh scripts/audio/transport/android.sh emulator-5554
~~~

## Rust safety checks

The production crate uses the standard library only. [Cargo lint rules](../../packages/audio/Cargo.toml) reject unchecked indexing, undocumented unsafe blocks, implicit unsafe operations, ignored results and explicit panic shortcuts. Signal processing and timing forbid unsafe code. Raw pointer conversion is isolated in the [native interface](../../packages/audio/src/lib.rs). Android checks byte capacity and alignment. Mac checks the number of channels, available bytes, alignment and separation of stereo planes. The caller still owns the lifetime of each native handle.

The [CI workflow](../../.github/workflows/ci.yml) runs the following checks on pushes to main and on pull requests.

- [Formatting, Clippy and tests](../../scripts/audio/check-rust.sh) cover the host build, with library lint checks for WebAssembly and all four Android targets. Both debug and release runs include [generated cases](../../packages/audio/src/properties.rs) for gain bounds, channel layouts, room tone, speech transitions and resume decisions.
- Miri exercises the [native buffer tests](../../packages/audio/src/boundary_check.rs) and deterministic timing tests. They include mono, stereo, reset, destruction, empty inputs and packets of 255, 256 and 257 frames. Miri checks the Rust paths actually executed. JNI, Swift and browser behavior require separate platform tests.
- [Kani](../../packages/audio/src/proofs.rs) checks four bounded properties. Silence checks cover all byte-sized prior window counts and strength codes on quiet and speech fixtures. Replay checks use whole-second elapsed times up to 65,535 seconds, quarter-second positions, floors and one candidate onset up to 63.75 seconds. Seek checks use eighth-second increments up to 31.875 seconds. The proofs cover those decisions within these bounds. Generated tests exercise longer episodes and lists of up to 64 onsets.
- [cargo-deny](../../packages/audio/deny.toml) includes test dependencies in advisory, license, duplicate-version and source checks. The workflow also exercises both the stored and freshly rebuilt WebAssembly modules.

## Reproduction

From the repository root, use the following commands. Supply an optional local speech file to the measurement script to compare gain and speech settings. Use stable Rust via rustup. Rebuild the checked-in web asset whenever the processor changes. The native verification script needs a C compiler, Python 3, Node and FFmpeg. For Android, install the [build prerequisites](../../apps/android/README.md#toolchain).

```sh
rustup component add --toolchain stable clippy rustfmt
rustup target add --toolchain stable wasm32-unknown-unknown aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android
sh scripts/audio/check-rust.sh
sh scripts/audio/build-apple.sh
sh scripts/audio/build-wasm.sh
python3 scripts/audio/verify.py
node scripts/audio/verify-worklet.mjs
pnpm check
(cd apps/apple && PODLIST_TEST_TRANSPORT=1 swift test)
(cd apps/android && ./gradlew :domain:test :data:test :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest)
```

The optional muted AVPlayer test needs a working audio output device. Omit `PODLIST_TEST_TRANSPORT=1` for a headless run. Use a disposable emulator for the Android instrumentation class. The project's test runner clears its app storage at startup. Keep personal installations separate.

To reproduce the additional safety checks, install the pinned tools once and run the following commands from the repository root.

```sh
rustup toolchain install nightly-2026-11-28 --profile minimal --component miri,rust-src
cargo +stable install --locked cargo-deny --version 0.22.3
cargo +stable install --locked kani-verifier --version 0.68.0
cargo +stable kani setup
cd packages/audio
cargo +stable deny --locked check -D warnings
cargo +nightly-2026-11-28 miri test --lib --locked
cargo +stable kani --output-format terse
```

## Limits

Physical headphones, Bluetooth, battery and sustained device CPU costs, hardware output latency, crosstalk, music beds, sibilance and background noise still need listening checks. Sample agreement does not establish perceptual quality. Live Apple network streams and production Electron playback with real recordings require further verification. No server rollout or changes to iPhone controls are included.
