# How soon does the right audio play after a seek?

28 December 2026 · PodList · pod-mt9p and pod-5dio.54. Review of existing measurements and code. No new timings or changes to playback defaults.

**First test a reusable frame index on downloads and bytes already cached by the desktop player.** A cache hit can repeat the same wrong passage instantly. Keep the first remote jump bounded and marked approximate until the player can establish the source time independently.

See the [implementation and measurement guide](audio-experiments.md) for the subsequent Rust desktop experiment.

## What PodList has measured

| Test | Result | What it measures |
| --- | --- | --- |
| [Throttled MP3 streams](playback-effects.md#streaming-and-seeking), buffered 3 s / unbuffered 20 s | Mac AVPlayer 314 / 946 ms, Android emulators 407 / 905 and 409 / 825 ms, Chromium 56 / 567 ms | Median of four clips per setup, muted, 1×, request until clock passed target by 50 ms. Includes polling. |
| [Mac downloads](apple-sample-buffer.md) | AVPlayer 145–154 ms until movement resumed in one busy run. A headerless MP3 landed 0.9 s early in both players. | Clock motion and source alignment were separate checks. These runs cannot isolate the network penalty or speaker delay. |
| [Desktop numbered frames](../../packages/core/src/playback/demux/stream_tests.rs), pod-5dio.43, .53, .54 | Worst absolute clock error on synthetic mixed passages was **383.7 s for untagged MP3 and 319 s for ADTS**. A 60 s ad between probes caused 60.3 s error. | Packet numbers against the demuxer clock. These are stress cases, with no physical output measurement. |

On those range trials, ADTS took 256 KiB to open and 0–128 KiB per far jump. A steady-looking untagged MP3 took 64 KiB to open, up to 320 KiB through the first far jump and 0–128 KiB per later jump (pod-5dio.43, .53). These are observations. The [test ceilings](../../packages/core/src/playback/demux/stream_tests.rs) allow 256 KiB at open, 384 KiB more on the first jump and 256 KiB per later jump. By comparison, lifting the [experimental web renderer's fallback](browser-renderer.md) cost 48 MB and 22–24 s to start at 40:00. The browser remains the default.

## Why the paths differ today

- **Desktop.** The [demuxer](../../packages/core/src/playback/demux.rs) counts local MP3 and raw AAC (ADTS) frames when duration is unknown, seeks accurately and decodes a discarded lead-in. A backward jump can restart at the beginning. Sequential hosts must deliver intervening bytes. With ranges, [Xing/VBRI tables](../../packages/core/src/playback/seek_table.rs) or four sampled regions guide far jumps. A valid frame header establishes a boundary, but cannot tell how many samples preceded it. See [FFmpeg's MP3 seek logic](https://ffmpeg.org/doxygen/trunk/mp3dec_8c_source.html#l00720) and [ADTS parser](https://ffmpeg.org/doxygen/trunk/adts__header_8c_source.html#l00056).
- **Partial cache.** [Trail](../../packages/core/src/playback/trail.rs) already separates points counted from the start from those relative to a guess, roughly every 64 KiB. Counting across held bytes can establish exact time. Replaying an isolated span preserves its offset. Counting a fully held tail of at most 4 MiB can establish remaining time alone, enabling [Played and outro decisions](../../packages/core/tests/playback_approximate.rs). Reopening can recount [cached chunks](../../packages/core/src/playback/stream/cache.rs) within a Library session. The trail itself is transient.
- **Apple.** [AVPlayerAudio](../../apps/apple/Sources/PodListUI/PlayerAudio.swift) requests [zero tolerance](https://developer.apple.com/documentation/avfoundation/avplayer/seek%28to%3Atolerancebefore%3Atoleranceafter%3A%29), which can add decoding time. It leaves [precise asset timing](https://developer.apple.com/documentation/avfoundation/avurlassetpreferprecisedurationandtimingkey) at its default. The asset's time map can still be approximate. The [controller](../../apps/apple/Sources/PodListUI/PlaybackController.swift) already tracks superseding targets and can publish before landing.
- **Android.** [PlaybackService](../../apps/android/app/src/main/kotlin/app/podlist/PlaybackService.kt) requests a 60 s back buffer, a [service-lifetime byte cache](../../apps/android/app/src/main/kotlin/app/podlist/StreamCache.kt) and MP3 index seeking. In [Media3 1.11.2](https://raw.githubusercontent.com/androidx/media/1.11.2/libraries/extractor/src/main/java/androidx/media3/extractor/mp3/Mp3Extractor.java) the index is a fallback. A known-length untagged MP3 can use a constant-bitrate assumption even locally. Building the fallback index can require a long scan. [Progressive ADTS](https://developer.android.com/media/media3/exoplayer/supported-formats) needs an approximate constant-bitrate option that PodList leaves off.

## Experiments, in order

1. **Reuse verified anchors.** Retain byte offsets and cumulative samples during the existing local count. In the background, parse cached spans without fetching. Keep disconnected spans relative until an uninterrupted count from a verified point joins them. Seek from the nearest verified predecessor with room for decoder priming. Validate frame continuity and encoder delay. Reject unsupported layouts such as multi-block ADTS before trusting the [current 1,024-sample assumption](../../packages/core/src/playback/frames.rs).
2. **Bridge small gaps only.** Compare cache-only indexing with filling one missing 64 KiB piece inside the existing seek budget. Leave larger gaps approximate. Correct the next seek once verified. Discard stale results by source version and seek generation, including after relaunch. Scope anchors to the Library and representation. For separate HTTP responses require a [shared strong validator](https://www.rfc-editor.org/rfc/rfc9111.html#section-3.4), stricter than [length alone](../../packages/core/src/domain/stream_policy.rs). Check 206 offsets and totals, and treat a [200 after If-Range](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.5) as a fresh body.
3. **Test native choices independently.** On Apple compare precise timing on downloads first, recording open cost. Separately compare zero versus ±100 ms for scrub previews only, keeping final and chapter seeks exact requests. For bursts compare current cancellation with [Apple's latest-target pattern](https://developer.apple.com/library/archive/qa/qa1820/_index.html). On Android log seekability and compare back-buffer hits, disk hits and misses. Test ADTS approximation only as a separate arm.

## Reproduction and decision

From the repository root, start with the existing desktop checks.

```sh
cargo test --manifest-path packages/core/Cargo.toml --lib demux::stream_tests -- --nocapture --test-threads=1
cargo test --manifest-path packages/core/Cargo.toml --test playback_seek --test playback_approximate -- --test-threads=1
```

1. Pair the [30-minute mixed and hidden-ad fixtures](../../packages/core/tests/audio_fixtures/vbr.rs) with a full sequential count. For output tests use playable, uniquely marked audio and [continuous decoded PCM](../../packages/core/tests/playback_seek.rs) as truth. Include constant, Xing, VBRI and untagged MP3, ADTS, M4A and WAV controls.
2. Run identical targets locally, on [throttled loopback](../../scripts/audio/transport/stream.py) (50 ms/request, 64,000 B/s), and without ranges. Separate cold open, contiguous prefix, isolated target, one missing chunk, fully cached, reopened and relaunched. Seek to 600 s, repeat, skip −15/+30 s, cross the ad and chapter edges, scrub rapidly and seek near EOF. Replace the file with equal-length different content and a new ETag.
3. At 1× with effects off, repeat each timing condition at least 30 times on the same device and route. Timestamp input, acknowledgement, first new PCM and first correct output via synchronized loopback. Match the first new passage to the reference and subtract the target time. Report median and p95 latency, signed and worst absolute error, stale audio, stalls and failures. Count requests and bytes separately for open, first jump, repeats and background work. Count wrong or missing landings explicitly.
4. Advance only if indexed seeks match continuous decode, mixed-content worst error improves and cold startup and transfer budgets hold. Check [session state](../../packages/core/src/session/runtime/playback_tests.rs) for stale estimate overwrites, premature completion, skipped outros and real end-of-file handling.
