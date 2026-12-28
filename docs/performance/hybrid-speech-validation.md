# Independent Rust hybrid speech check · 28 December 2026

**Keep hybrid opt-in.** The published 3× recognition gain reproduced on the second sentence set, but amounted to a single word on fresh material. Blind agent listening found no clear preference. The [follow-up verification](#verification-after-fixes) covers the subsequent fixes. The independent measurements below describe the earlier build.

On an arm64 Mac, I switched `PODLIST_EXPERIMENTAL_HYBRID_SPEECH` between 0 and 1 on the same uncommitted build over `b6a7366f`. Both modes protect attacks and shorten steps above 2.5×. All samples were synthesized locally.

## Recognition

The [published procedure](audio-experiments.md#speech-check) reproduced all eight counts. All pairs below are **current WSOLA / hybrid**. Recognition counts substitutions, insertions and deletions against the primary voice, including words picked up from competing speech.

| Material | Words | 2× | 2.5× | 3× |
| --- | ---: | ---: | ---: | ---: |
| Published initial | 268 | — | 11 / 11 | 40 / 40 |
| Published second | 364 | — | 15 / 16 | 81 / 67 |
| New clean | 69 | 1 / 1 | 9 / 9 | 31 / 31 |
| New fast | 68 | 2 / 2 | 15 / 15 | 54 / 54 |
| New lowered | 67 | 1 / 1 | 1 / 1 | 0 / 0 |
| New noisy | 63 | 5 / 5 | 27 / 26 | 40 / 40 |
| New overlap | 62 | 2 / 2 | 19 / 19 | 38 / 37 |
| **All new** | **329** | **11 / 11** | **71 / 70** | **163 / 162** |

Each new condition used four different sentences, one per voice (Daniel, Moira, Samantha, Alex). Compare within rows. Speech ran at 165 words per minute or 225 for fast speech. Resampling lowered pitch by 20% and slowed that group. Noise was filtered independently per channel at 10 dB SNR. Karen entered 0.5 seconds into overlap clips about 6 dB below the main voice.

After removing trailing padding, I rendered PCM16-derived Float32 stereo at 48 kHz without trimming, then used [the local Whisper small.en procedure](../../scripts/audio/synthetic_speech.py) at 16 kHz mono. The 1× reference scored 3/329. Output differed on 17, 13 and 12 of 20 clips at 2×, 2.5× and 3×. At 2.5× the sole gain corrected “kitchen well” to “kitchen wall.” At 3× both transcripts of the deciding clip got the ending wrong.

## Blinded listening

One agent familiar with the scripts rated randomized, RMS-matched mono pairs at 2.5× and 3× before opening the key. All ten comparisons tied, including three where output was identical. Three reversed repeats and two same-file controls also tied. Both controls with periodic 69 ms gaps lost to the undamaged clip.

Both modes blurred “ticket safe” and “driver” at 3×. Background speech partly masked “village” at 2.5×. The lowered voice sounded buzzy but ended clearly. Human preference, fatigue, real laughter, conversation and device output remain untested.

## Timing and signal checks

Debug and release each passed all 38 audio tests. A temporary copy explicitly enabling hybrid also passed all 18 renderer tests, including 45 speed changes, reset, mono/stereo parity, trimming, allocation checks and 30 isolated bursts across seven speeds and three rates. Both flag settings passed 29 desktop engine, tail, trim and onset checks per profile.

All 160 streaming renders had finite samples, contiguous monotone timestamps, correct endpoints, length within one frame and the last 5 ms intact. 1× was bit-exact. Release desktop WAV decoding matched every render sample for sample. Three clips per mode retained their endings through seven speed changes and reproduced the same second after seeking to 0.25 s, 1 s and back to 0.25 s at 3×.

**Three direct scaler tests failed** (pod-mcnc). [time_scale](../../packages/core/tests/time_scale.rs) passed 7/7 on the previous scaler and 4/7 on the current one in debug and release. Direct constructors ignore the flag. A temporary copy using the hybrid setter reproduced all three failures.

- At 8 kHz, 2× held 400 frames and 2.5× was 400 frames short before flushing. Both hit the strict 50 ms limit.
- At 2.35×, 30 seconds left output 25.957 ms short before flushing, beyond the 21 ms assertion.
- Across eight rates and nine speeds, the scaler alone held up to 69.99 ms. Including the ending reserve, first output still arrived within 120 ms of input. Flushing finished within one frame. Check whether standalone clients require the old bound before changing the assertions.

**Source clock** (pod-ll5d). For each frame, compare reported time against the quiet right-channel ramp (frame number ÷ 2²⁶), excluding 20 ms at each end. A tone on the left drove the matcher. In 630 cases per mode (nine rates from 8 to 192 kHz, seven pitches from 82 to 330 Hz, ten speeds from 1× to 3×, two seconds plus 37 frames), changing block sizes after reset gave identical PCM and duration stayed within half a frame. At 48 kHz the worst error was 3.86 ms. At 8 and 11.025 kHz some endings exceeded 6 ms. A separate four-second plus 37-frame, 8 kHz, 147 Hz case reached 8.63 ms at 3×.

Desktop packet timestamps were less accurate. With six seconds of 48 kHz Float32 WAV and a 220 Hz tone, maximum error was 32.96 / 41.75 ms at 2.5× and 25.82 / 31.77 ms at 3× (WSOLA / hybrid). Across 72 cases per mode including resampling and repeated speed changes, spans stayed contiguous and ended at six seconds. Peak hybrid error was 42.35 ms. These are local offsets between audio and timestamps, independent of device latency.

**Pitch and attacks** (pod-80wj). A Hann-windowed spectrum at 3× and 48 kHz located the 220 Hz peak at 220.02 / 219.63 Hz and 330 Hz at 329.92 / 327.93 Hz. At 8 kHz, 147 Hz became 147.02 / 144.70 Hz. Both modes shifted low tones in some cases, including 82 Hz to 73 Hz at 48 kHz and 1.5×, and to 49.75 Hz at 192 kHz and 1.75×. These are pure-tone stress cases.

Both kept all 51 opposite-polarity single-frame pulses on silence and on a quiet 220 Hz tone. With the tone raised to 0.12 peak, 27 / 22 survived at 2.5× and 25 / 20 at 3×. Pulses were ±0.6, spaced 9,571 frames apart at 48 kHz. A surviving pulse exceeded one quarter of its original channel difference within 60 ms. This exposes a limit of isolated-attack protection. It does not measure lost consonants.

## Processing cost

Median elapsed milliseconds for 86.87 seconds of concatenated speech, one warm-up omitted, alternating order. In-memory rendering used 1,024-frame blocks and seven measured passes. Desktop WAV decoding used five and excluded saving output. Each cell is WSOLA / hybrid.

| Stage | 1× | 2.5× | 3× |
| --- | ---: | ---: | ---: |
| Optimized renderer | 10.46 / 10.46 | 127 / 211 | 104 / 123 |
| Release desktop decode | 138 / 137 | 262 / 341 | 237 / 257 |

The renderer allocated nothing during measured processing. Hybrid increased desktop decode time about 30% at 2.5× and 8% at 3× on this Mac. These offline measurements do not establish battery cost or real-time callback reliability.


## Verification after fixes

The following checks were run separately on the revised build. Hybrid remains opt-in.

**Lookahead and endings (pod-mcnc).** All seven original [direct scaler tests](../../packages/core/tests/time_scale.rs) passed without changing their limits. The new checks exercise both modes at 8, 11.025, 48 and 192 kHz, with less than 50 ms held in the scaler, at most 120 ms including the ending reserve, and exact rounded length after flushing. Another regression test switches a low tone through 1× at 192 kHz while the next overlap is only partly available. A split packet and a whole packet now give identical output.

**Source clock (pod-ll5d).** The [desktop decoder](../../packages/core/src/playback/decoder.rs) now follows individual scaler marks through resampling and trimmed gaps. In the [six-second ramp test](../../packages/core/tests/playback_tail.rs), both modes stayed within 2.90 ms at 48 kHz at both 2.5× and 3×. The 44.1 and 8 kHz output cases stayed within 3 ms through 24 speed changes. These are local timestamp errors, independent of device latency.

A streaming sweep used two seconds plus 37 frames, nine sample rates from 8 to 192 kHz, seven tones from 82 to 330 Hz and ten speeds from 1× to 3× in each mode. Excluding 20 ms at each end, all 1,260 cases stayed below 6 ms of error. The maximum was 5.59 ms at 11.025 kHz. Each render had contiguous timestamps and the expected rounded length. The [renderer regressions](../../packages/audio/tests/render.rs) include the separate four-second 147 Hz case and check that rounding a cut to a whole frame leaves the correct gap.

**Pitch and attacks (pod-80wj).** A Hann-windowed spectrum of six-second source tones gave the following peaks after rendering. The regression tests also measure the period between zero crossings.

| Input | Sample rate | Speed | WSOLA | Hybrid |
| --- | ---: | ---: | ---: | ---: |
| 330 Hz | 48 kHz | 3× | 329.92 Hz | 330.18 Hz |
| 220 Hz | 48 kHz | 3× | 220.02 Hz | 220.02 Hz |
| 147 Hz | 8 kHz | 3× | 147.06 Hz | 147.06 Hz |
| 82 Hz | 48 kHz | 1.5× | 81.97 Hz | 81.97 Hz |
| 82 Hz | 192 kHz | 1.75× | 82.00 Hz | 82.00 Hz |

Both modes kept all 51 opposite-polarity pulses over the 0.12 peak tone at 2.5× and 3×. They also kept the 30 isolated bursts at every tested rate and speed. The [recognition rerun](audio-experiments.md#speech-check) covers the two published sets. The held-out set, listening comparisons and processing cost measurements above apply to the earlier build. Human preference and physical output remain untested.
