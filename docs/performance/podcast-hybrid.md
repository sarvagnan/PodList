# Hybrid speech on 16 podcast episodes

28 December 2026 · Rust renderer on an Apple silicon Mac

**Keep standard WSOLA as the default at all three speeds.** The blind check found no reliable preference, and the apparent 2.5× recognition advantage reversed when only the recognizer settings changed. The [earlier synthetic results](audio-experiments.md#speech-check) at 3× did not carry over convincingly to this sample.

## Material and method

We chose one episode from each of 16 public English-language talk shows in the live PodList catalogue. The selection includes interviews, panel discussions, comedy, solo explanations, edited narratives, economics, history, technology and public policy. Some clips contain laughter, overlapping speech or background sound. This was a varied convenience sample. It cannot establish a result for every language, production style or episode.

The server supplied the catalogue. Range requests to the publishers retrieved 21.77 MB of compressed audio. We sampled two 28-second sections per episode, generally near 29% and 67% by byte position, allowing a second for decoding to settle. One normal-speed transcription yielded only one word and was excluded before scoring and blind presentation. A different model later recovered speech in that section. The scored material totals 14 minutes 28 seconds across 31 sections and all 16 episodes.

We decoded to 48 kHz stereo Float32 once. The same release build of the [stream driver](../../packages/audio/examples/stream.rs) rendered both modes at 2×, 2.5× and 3× with trim and effects off. Only the hybrid flag changed. Across all 192 accelerated renders, output length was within one frame, samples were finite, source times were contiguous and reached the end, and the last 5 ms matched the source exactly. On the scored clips the median share of stereo frames differing by more than 0.00001 in either channel was 18.3% at 2×, 9.4% at 2.5× and 6.2% at 3×.

## Blind listening

A separate AI agent rated randomized pairs before seeing the key or recognition results. Each show contributed a 3× trial. The other excerpt, where available, ran at 2× or 2.5×. Mono clips were matched to within 0.1 LU using FFmpeg's EBU R128 meter, with 600 ms between versions. The listener used 16 kHz mono WAV for the first five trials and 24 kHz mono 64 kbps MP3 for the rest due to audio tool limits. That compression could obscure or introduce differences.

| Speed | Distinct pairs | Standard preferred | Hybrid preferred | Ties |
| --- | ---: | ---: | ---: | ---: |
| 2× | 8 | 0 | 1 | 7 |
| 2.5× | 7 | 2 | 1 | 4 |
| 3× | 12 | 2 | 1 | 9 |
| Total | 27 | 4 | 3 | 20 |

All seven preferences were low confidence. Before excluding four 3× pairs that were identical at presentation, the totals were 6 standard, 4 hybrid and 21 ties. The agent preferred one side on three of those four identical pairs. It tied all three additional same-file controls, caught two of three deliberately damaged controls and repeated its judgment on only one of four reversed pairs. This was a check for audible problems by one model. Human comprehension and listening fatigue remain unmeasured.

## Recognition sensitivity

The [word edit calculation](../../scripts/audio/synthetic_speech.py) compares Whisper small.en at speed against its normal-speed transcript of each excerpt. We used 16 kHz mono, English, no temperature fallback and beam size 1, then repeated all scored 2.5× outputs at beam size 5 with the reference unchanged. Each row has 2,690 reference words. Lower numbers indicate closer agreement with the machine transcript. They do not measure the percentage of words a listener understood.

| Speed and search | Standard edits | Hybrid edits | Hybrid minus standard, percentage points | 95% resampling interval |
| --- | ---: | ---: | ---: | ---: |
| 2× | 587 | 586 | −0.04 | −0.45 to +0.42 |
| 2.5× | 1,161 | 1,313 | +5.65 | +0.24 to +13.28 |
| 2.5× wider search | 1,049 | 985 | −2.38 | −11.48 to +5.55 |
| 3× | 2,030 | 2,019 | −0.41 | −1.20 to +0.37 |

At 2.5×, two excerpts accounted for 130 of 152 extra edits. The recognizer produced just seven and five words for hybrid on these excerpts. Both modes produced the full output duration, and the amount of quiet audio differed by at most 20 ms. Changing the transcription search flipped the overall result to 64 fewer edits for hybrid. At 3×, hybrid had fewer edits on four episodes, tied on eleven and had more edits on one. Both versions frequently yielded very short transcripts at 3×.

The intervals resample the 16 episode pairs 20,000 times with replacement and keep the two excerpts together. They describe sample variability only. As a second reference, multilingual Whisper small at 1× disagreed with small.en by 153 edits. Using it as the reference yielded hybrid differences of −2, +152 and −13 edits at 2×, 2.5× and 3× respectively, and −64 at 2.5× with wider search.

## Renderer cost

Median process CPU seconds to render all 868 seconds of scored audio in memory, after recognition finished. One warm-up and four measured passes per configuration alternated order and used 1,024-frame blocks. The measurements exclude network, file I/O, decoding and physical playback.

| Speed | Standard | Hybrid | Additional renderer CPU |
| --- | ---: | ---: | ---: |
| 2× | 1.604 s | 2.415 s | 50.6% |
| 2.5× | 1.295 s | 1.709 s | 32.0% |
| 3× | 1.066 s | 1.241 s | 16.5% |

These results apply to the shared Rust renderer. Battery use, device latency, native AVPlayer and Media3 playback were outside the test. Episode names and individual votes are kept in a separate local report.
