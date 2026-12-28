# Testing seeks and fast speech

These experiments run in PodList’s Rust desktop player and shared audio library. Apple’s AVPlayer, Android’s Media3 and the browser’s built-in player keep their existing behavior.

## How long until the right audio plays?

Launch the Rust desktop player with `PODLIST_SEEK_TRACE=1` and seek during playback. Each `podlist-seek` line on stderr contains JSON. Group lines by process and command number. Times in milliseconds start when the caller submits a seek, skip or chapter command. They include command queueing and settling. They exclude any earlier gesture handling in the UI.

| Field | Meaning |
| --- | --- |
| `accepted_ms` | The engine starts handling the command. |
| `landed_ms` | The decoder reports its position and the engine prepares the new queue. |
| `first_pcm_ms` | The engine receives the first decoded audio for this seek. |
| `callback_ms` | The first output callback that consumes new audio, or the first virtual drain when muted. Empty callbacks do not count. |
| `predicted_output_ms` | Predicted presentation time of that buffer, using CPAL’s device and callback timestamps. Null for the virtual sink or unavailable device timing. |
| `timeline_error_ms` | First source timestamp minus requested target. Positive means late in the recording. |
| `status` | Approximate if the source clock is uncertain, offset if the difference exceeds 1 ms, aligned otherwise. Trimming silence can legitimately produce an offset. |

A separate `podlist-signal` line gives `predicted_signal_ms` for the first sample reaching −60 dBFS on any output channel, including its offset within the buffer. A silent passage can take seconds to reach that threshold. A pause, replacement seek or stop can cancel an outstanding measurement. Paused seeks, failures and superseded requests without output do not produce successful output samples. Keep a separate count of requests when evaluating completion rates.

The device time is an estimate. A matching timestamp alone cannot prove that a variable-bitrate file played the right words. Compare the audio against a continuous decode, and use a synchronized external recording to measure a physical speaker or Bluetooth route.

From the repository root, these tests use synthetic audio, a simulated callback and local HTTP fixtures. They never need an audio device.

```sh
PODLIST_SEEK_TRACE=1 cargo +stable test --manifest-path packages/core/Cargo.toml --lib playback::engine::tests::sent_seek -- --nocapture
PODLIST_SEEK_TRACE=1 cargo +stable test --manifest-path packages/core/Cargo.toml --test playback_seek -- --nocapture --test-threads=1
cargo +stable test --manifest-path packages/core/Cargo.toml --lib playback::demux::stream_tests::reopening_a_cached
```

The first test verifies 256 stereo frames from the output callback against a continuous decode. The second reports time to the first decoded block only after checking at least 16,000 frames and the target position. These are separate measurements. The third checks numbered frames in mixed-bitrate MP3 and ADTS streams after reopening with a fresh byte cache.

## What the player remembers

For bare MPEG audio and single-block ADTS, the reader follows consecutive frame headers from the first playable frame. It remembers roughly one frame number and byte offset per 64 KiB. A saved prefix can grow as playback continues. For cached streams, a jump past the verified prefix can extend it using bounded read-ahead. An approximate landing cannot establish a new absolute anchor. Downloaded files without duration tags reuse a complete count when available. Other containers keep their existing seeking behavior.

The decoder writes metadata when the reader closes. Under the OS cache directory, `podlist/seek-v1` holds at most 256 indexes after pruning, with up to 8,192 entries each. Keys include a digest of the opening audio, offset and length. Downloads also use file identity and timestamps. Cached streams require a confirmed strong ETag and length and include the Library cache location, URL, enclosure update and authorization context in the digest. Index files contain only a checksum and frame/offset pairs. A missing or corrupt index falls back to normal reading. Sequential playback adds no indexing traffic. A far seek can request additional ranges as described below.

## Compare speech at the same speed

Set `PODLIST_EXPERIMENTAL_HYBRID_SPEECH=1` before starting the Rust desktop player or the offline stream example. Unset it for the control. The shared Rust API is `Renderer::set_experimental_hybrid(true)`. Playback uses the existing WSOLA path by default.

At 1.5× and above, the experiment looks for a strong, unambiguous period in adjacent windows with stable energy. It chooses a whole-period jump only if the periods agree and the waveforms match, then refines the splice to correct for accumulated rounding. It then crossfades across one period using the same boundary for both channels. A lower threshold maintains a confident run. Uncertain material and abrupt energy changes keep the existing join. Seek resets pitch history. Both modes protect short attacks and shorten the step above 2×. Normal speed still bypasses the scaler.

These commands take raw stereo Float32 little-endian PCM at 48 kHz and write two files at 2.5× with trimming disabled.

```sh
cargo +stable test --manifest-path packages/audio/Cargo.toml
PODLIST_EXPERIMENTAL_HYBRID_SPEECH=0 cargo +stable run --release --manifest-path packages/audio/Cargo.toml --example stream -- input.f32 control.f32 48000 2.5 0 > control.times
PODLIST_EXPERIMENTAL_HYBRID_SPEECH=1 cargo +stable run --release --manifest-path packages/audio/Cargo.toml --example stream -- input.f32 hybrid.f32 48000 2.5 0 > hybrid.times
```

The synthetic checks cover alignment, fallback, timing and block boundaries. They cannot establish listener preference or comprehension. Include overlapping voices and laughter in a blinded comparison before considering any default change.

See [seek research](seek-latency-research.md) and [speech research](fast-speech-research.md) for the prior measurements and limitations.

## Independent validation on 28 December 2026

The second pass used synthetic signals, numbered variable-bitrate frames, new stereo encodes and a simulated output sink. After the fixes, 150 focused Rust tests passed. Another run with hybrid speech enabled passed all ten desktop end-of-file and speed-transition tests. Normal playback settings stayed unchanged.

**Seek diagnostics.** Two timing defects were corrected. The player excludes requests made while paused and clears a pending measurement if playback pauses before landing. It also flushes completed records on shutdown. In ten simulated callback runs, all ten now produced both the seek and signal records. The median time to a verified 256-frame output buffer was 8.723 ms. This includes the synthetic sink’s polling cadence. It cannot predict physical device or Bluetooth latency.

**Index coverage.** Across 512,000 stereo frames, reopened downloads and cached streams matched continuous decoding exactly for MP3 and raw AAC. Changing the local file at the same path and length, ETag, credentials or enclosure revision invalidated old anchors. A weak ETag did not qualify. In separate mixed-bitrate tests the indexed 60-second seeks landed exactly. At 760 seconds, beyond the indexed region, the clock and the numbered audio differed by 27.115 seconds for MP3 and 24.102 seconds for ADTS. Both positions were marked approximate. The follow-up below addresses those misses.

**Speech timing.** On a 48 kHz stereo tone with a source-time ramp, the shared renderer previously interpolated across the entire output step. Recording the two boundaries of each short splice brought the worst measured clock error from 12.455 to 3.377 ms at 2.5× and from 16.014 to 4.342 ms at 3×. The renderer tests exercise the 6 ms limit at 8, 44.1 and 48 kHz. These measurements concern the shared renderer. The desktop decoder keeps its separate packet-level timing policy.

**Speech quality.** The period matcher now rejects a 38 dB jump in either direction, even when the pitch matches. Duration and block independence held across 25 rate and speed combinations. At that point both modes lost 13 of 30 isolated synthetic bursts at 2.5×. The following measurements use the revised scaler.

## Seeking past the verified prefix

For a cached stream with confirmed length and strong ETag, the Rust desktop player can follow consecutive MPEG or ADTS headers toward the target. The scan stops at 128 chunks of 64 KiB or a 150 ms deadline. This limits time waiting for the index. Fetching the landing range and starting the decoder can take longer. The existing loader also reads ahead, so total network traffic can exceed the 8 MiB scan limit. Opening the episode does not start a scan.

After a partial scan, only the remaining gap is estimated. The preceding MiB can refine the estimate when both halves agree on the bitrate and the sampled file map is consistent with it. That result always stays approximate. A later seek can extend the verified prefix through that guess. The player never saves inferred times as exact positions.

The [numbered-frame tests](../../packages/core/src/playback/demux/stream_tests.rs) compare the clock with the frame actually delivered. Values below are from one local HTTP run. Bytes include any concurrent read-ahead while seeking and playing half a second of packets, so they vary between runs.

| Cached fixture | First absolute error | First bytes | Repeat absolute error | Repeat bytes | Reopened error and bytes |
| --- | ---: | ---: | ---: | ---: | --- |
| MP3, 90 s played then seek to 760 s | 0 s | 6,002,688 | 0 s | 0 | 0 s, 591,872 |
| ADTS, 90 s played then seek to 760 s | 0 s | 5,648,384 | 0 s | 10,240 | 0 s, 159,744 |
| MP3, 60 s bitrate change between probes, seek to 900 s | 0 s | 7,669,760 | 0 s | 0 | — |
| MP3, larger gap to 1,100 s | 5.486 s | 8,931,328 | 0 s | 4,755,456 | — |
| ADTS, larger gap to 1,100 s | 0.232 s | 8,898,560 | 0 s | 4,110,336 | — |

The two 760 s checks took 75 ms and 71 ms on loopback. Neither predicts internet or speaker latency. Slow links can exhaust the time budget first. Unbuffered requests and streams without a suitable validator retain the existing fallback. In the unbuffered mixed-content stress tests, the worst misses were still 383.69 s for MP3 and 319.44 s for ADTS.

### Additional traffic compared with passive indexing

The numbers above include audio the player would have requested anyway. A separate paired test measured the difference. It used an isolated build of the same Rust code, disabling the active scan and local bitrate projection for the control. Both versions kept passive indexing, the same cache policy and ordinary read-ahead. Each run used a fresh cache and a local HTTP range server with a strong ETag. The server counted audio payload bytes from the seek through half a second of packets and until read-ahead settled. Headers, retransmissions and earlier buffering are excluded.

Each row reports medians in decimal MB. The extra columns use paired differences before rounding. A retry is a second seek to the same target in the same player, after the first request's read-ahead finished. Each fast local case used five pairs in alternating order.

| Jump | Control MB | Active MB | Extra MB | Extra MB on retry |
| --- | ---: | ---: | ---: | ---: |
| 15 s back from 1:30, ADTS | 0 | 0 | 0 | 0 |
| 30 s forward from 1:30, MP3 | 0.46 | 0.46 | 0 | 0 |
| 1:30 to 12:40, MP3 | 1.97 | 5.70 | 3.74 | 0 |
| 1:30 to 12:40, ADTS | 1.84 | 5.70 | 3.87 | 0 |
| Start to 15:00, MP3 with higher-bitrate ad | 2.11 | 7.34 | 5.23 | 0 |
| Start to 18:20, MP3 | 1.25 | 8.86 | 7.61 | 4.39 |
| Start to 18:20, ADTS | 2.10 | 8.76 | 6.66 | 3.74 |

Across the five pairs, the 12:40 jump cost an extra 3.67–3.93 MB for MP3 and 3.87–3.93 MB for ADTS. Both reached the correct numbered frames. The 18:20 cases needed two seeks to count through the gap. The median total increase for both attempts was 12.01 MB for MP3 and 10.40 MB for ADTS.

Three additional pairs per case limited each HTTP response to 10 Mbps with a 20 ms delay after warming the initial cache. The scan hit its time budget. A small net difference can include both additional scan bytes and fewer bytes fetched around a different landing position. The MP3 result at 12:40 varied from −0.05 to +0.01 MB. Timings measure the extra wait to obtain packets, excluding subsequent read-ahead and physical output.

| Throttled jump | Extra MB | Extra MB on retry | Extra wait | First absolute error with active scan |
| --- | ---: | ---: | ---: | ---: |
| 1:30 to 12:40, MP3 | 0.01 | 0.33 | 155 ms | 14.92 s |
| 1:30 to 12:40, ADTS | 0.49 | 0.66 | 152 ms | 0.70 s |
| Start to 18:20, MP3 | 0.29 | 0.52 | 156 ms | 313.26 s |

The last case still missed by more than five minutes. The traffic and accuracy figures depend on the bitrate pattern and existing cache coverage. The scan limit is per attempt. It does not impose a cap on cumulative data use.

## Speech check

At 1.5× and above both Rust modes inspect the source between ordinary windows. A high isolated peak can move the overlap to preserve it. The detector checks both channels and their difference, so it can preserve a short stereo attack over a centered voice. A strong periodic match at the edge of the normal pitch search can extend the search to about 13 ms.

At 48 kHz the output step lasts 20 ms through 2×, 16 ms through 2.5× and 12 ms above 2.5×. The scaler completes a late overlap from the next packet when necessary. This keeps its own buffered input under 50 ms and combined lookahead including the ending reserve at 120 ms. The desktop decoder and streaming renderer both follow the source times of individual joins. See the [timing, pitch and attack checks](hybrid-speech-validation.md#verification-after-fixes).

The [local recognition script](../../scripts/audio/synthetic_speech.py) uses four macOS voices at 165 words per minute, 48 kHz stereo rendering, no trimming and local whisper.cpp small.en on 16 kHz mono. Counts are word substitutions, insertions and deletions against the supplied text. The post-fix run reused the same synthetic PCM files as the earlier comparison. Both sets informed development.

| Sentence set | Speed | Original WSOLA | Before fixes WSOLA / hybrid | After fixes WSOLA / hybrid |
| --- | ---: | ---: | ---: | ---: |
| Initial, 268 words | 2.5× | 11 | 11 / 11 | 12 / 13 |
| Initial, 268 words | 3× | 51 | 40 / 40 | 38 / 39 |
| Second, 364 words | 2.5× | 15 | 15 / 16 | 15 / 15 |
| Second, 364 words | 3× | 105 | 81 / 67 | 79 / 64 |

Across the 632 words, recognition errors at 3× fell by four in each mode after the fixes. At 2.5× both modes had one more error overall. These results cannot establish human comprehension or comfort. Pitch-aligned joins stay opt-in pending human listening and real output checks.

Run from the repository root with the four named voices, ffmpeg, whisper-cli and a local English model installed. The script creates temporary speech only and deletes it on exit.

```sh
cargo test --manifest-path packages/core/Cargo.toml --lib playback::demux::stream_tests -- --nocapture --test-threads=1
cargo test --manifest-path packages/audio/Cargo.toml --test render
cargo build --release --manifest-path packages/audio/Cargo.toml --example stream
python3 scripts/audio/synthetic_speech.py /path/to/ggml-small.en.bin
```
