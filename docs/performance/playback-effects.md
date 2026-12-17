# Playback Settings and audio verification

17 December 2026, development builds. All new effects start off. Connected Libraries need a [protocol 12](../protocol/README.md#version-negotiation) server to save them. An older reader that encounters a new audio edit must update to continue sync. Upgrade the server and participating clients before enabling effects in a shared Library.

| Setting | Android | Mac | Web and Electron |
| --- | --- | --- | --- |
| Normalize Volume | PCM16 | Float32 audio tap | Web Audio worklet |
| Enhance Speech | Off, Light, Strong | Same | Same |
| Mono Audio | Yes | Yes | Yes |
| Trim Silence | Off, Gentle, Balanced, Aggressive | Same strengths | Same strengths |
| Resume with context | Device preference | Device preference | Device preference |

Set Library defaults in Playback Settings. In a podcast’s Subscription settings, choose Default to follow later changes or explicitly turn an effect off. A client preserves saved fields it does not play. The Mono Audio setting mixes both channels at equal weights. Normalize Volume takes precedence over the saved Volume Boost choice. Speed and skip intervals are independent.

## Timing

Android analyzes the decoded stream in 10 ms blocks before changing its speed. The detector adapts to quiet background noise, checks both channels, and holds about 60 ms of trailing audio to protect the next onset. After 550, 360 or 240 ms of quiet it removes respectively one third, half or two thirds of subsequent quiet blocks. The final partial block drains at end of stream. Media3 adds skipped frames to the reported source Position. The Episode speed sheet reports trimmed source seconds for the loaded Entry, independently of playback speed. The counter measures decoder work and can include audio buffered ahead of playback. It is local and resets on a new Entry.

Mac, web and Electron use fixed-length audio callbacks. They shorten long pauses by temporarily advancing the original transport at up to 1.5, 2 or 3 times the preferred speed, capped at 3× total. At 3× there is no extra acceleration. The user’s speed and the duration of the file stay unchanged. The extra source seconds traversed during accelerated playback appear in the Mac speed control’s tooltip and the web and Electron speed menus. These totals are estimates for the current playback source and are independent of listening history.

On Mac the tap publishes time ranges into a bounded atomic buffer. The player accelerates only when its playhead enters confirmed quiet audio with at least 60 ms of headroom. On web the worklet hears the media element after speed adjustment, so the threshold is in audible time. It asks the element to accelerate for short renewable intervals and restores speed on the first non-quiet window, a seek, pause, stall or when disabled. Browser scheduling and decoder latency can affect the leading edge of speech. There is no second download or speculative seek. The three transports can save different amounts of time on the same recording.

Resume with context remembers pauses in the current playback session on this device. After 10 seconds, one minute and ten minutes away, the fallback replay is 2, 5 or 10 seconds respectively. It prefers a detected pause near that point, caps replay at 12 seconds and respects the current Chapter and skip-intro boundaries. Changing Position, selecting another Entry or disabling the preference clears the pending replay. The normal listening reports handle subsequent progress. A process restart resumes the saved Position. The preference stays local. In browsers the speech detector needs a usable worklet and an audio source accessible to Web Audio. Without recent boundaries, the Rust resume policy uses elapsed time. If the WebAssembly module itself is unavailable, playback continues from the original Position.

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

Physical headphones, Bluetooth, battery and sustained device CPU costs, hardware output latency, real interviews, crosstalk, music beds, sibilance and background noise still need listening checks. The short spoken fixture does not establish perceptual quality. Live Apple network streams and production Electron playback require further verification. No server rollout or changes to iPhone controls are included.
