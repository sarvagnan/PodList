# Streaming renderer

One pipeline for decoded PCM: **Trim Silence → effects → speed**, with the source time of every output frame. It has no audio device, clock, thread or file access. The Rust type is `podlist_audio::Renderer`. C, JNI and WebAssembly callers use the same renderer through `pl_stream_*`.

No client uses it by default. The existing `pl_render`, `pl_window` and `effects-worklet.js` paths are unchanged. The desktop decoder still drives the same scaler and trimmer directly.

The [Apple sample-buffer](../../docs/performance/apple-sample-buffer.md), [Android Media3](../../docs/performance/android-shared-renderer.md) and [browser worklet](../../docs/performance/browser-renderer.md) reports describe how to enable each prototype and where it still differs from normal playback.

## Each stage runs once

The renderer applies speed and removes pauses itself. Anything else in the chain that does the same must be off, or the listener hears it twice.

| When the renderer has | Turn off in the host |
| --- | --- |
| Speed | `AVSampleBufferRenderSynchronizer.rate` stays 1 while playing, Media3's Sonic and `AudioTrack` stay at 1×, a media element keeps `playbackRate` at 1 |
| Trim, strength 1 to 3 | Android's `PauseTrimmer`, Media3 silence skipping, and faster playback driven by `pl_analyze` or `pl_since` |
| Any effect | `pl_render`, `pl_render_i16` or the effects worklet on the same audio |

A host that keeps its own trimmer or effects leaves that stage off here. Trim strength starts at 0 and effects start off. Speed starts at 1.

## Loop

```text
create(rate, channels)            once, off the audio thread
reset(source_seconds)             start, seek, flush
loop:
    read until it returns 0       before writing more
    write(decoded)                may accept fewer frames than offered
finish()                          after the last decoded frame
read until it returns 0           ended() is now true
reset(source_seconds)             before another stream or seek
destroy()                         once, after the last call
```

- **`write` returns the frames it took.** It stops once about 100 ms of output waits. Keep the rest and offer it again after reading. Any frame count works, including 1 and 0. It takes nothing after `finish` until a `reset`.
- **`read` returns one linear piece.** It never spans a removed pause or a change of pace. At 48 kHz the scaler uses 20 ms steps through 2×, 16 ms through 2.5× and 12 ms above 2.5×. Pitch-aligned joins may split a step into several pieces. Call it until it returns 0. 0 means "needs input", or the end if `ended()`.
- **`source` holds the piece's start and end time**, in the seconds passed to `reset`. Frame `i` of `n` plays `start + (end - start) * i / n`. A gap between one piece's end and the next piece's start is a removed pause. Times never go backwards.
- **`finish` plays everything held.** Skipping it loses the last tenth of a second or more.
- **`reset` discards everything held** and keeps speed, trim and effects. Do not call it for a speed change.
- **`position` is the source time of the next frame `read` returns**, not of the frame being heard. Audio already handed to the device is the host's to subtract. Keep a queue of `(frames, start, end)` pieces and look up the heard frame.

Piece times say where the audio came from, not where the speed alone would put it. At 48 kHz regular joins search about 7 ms around the expected position. A strong periodic match at a low pitch can extend the search to about 13 ms. An isolated attack can move a join farther within the step. In the [timing sweep](../../docs/performance/hybrid-speech-validation.md#verification-after-fixes), times stayed within 6 ms of the audio at 1× to 3×. An ending below 1× can differ by 11 ms.

Away from 1× the renderer holds about 120 ms of source before the first output, and up to 70 ms more while trimming. At 1× without trim it holds nothing.

Changes to speed, trim and effects apply to audio not yet processed. Output waiting in the renderer keeps the old speed, so a short read-ahead makes changes quicker to hear.

### Normalize Volume

The effects stage measures loudness as it plays. It has no input for a download's planned gains. To use those, leave effects off here and run `pl_gain` and `pl_render` on each piece, with gains looked up from its `source` times.

## C

[`include/podlist_render.h`](include/podlist_render.h). Link the same static library as `PodListAudio.h`.

```c
double source[2];
int offered = 0;
while (offered < frames) {
    int n;
    while ((n = pl_stream_read(s, left, right, capacity, source)) > 0)
        enqueue(left, right, n, source[0], source[1]);
    offered += pl_stream_write(s, inL + offered, inR + offered, frames - offered);
}
```

A null `right` means interleaved samples. For mono, `right` is always null. Input and output use the channel count passed to `create`, 1 or 2, at one sample rate from 8 to 192 kHz. A format change needs `finish`, a full read and a new handle.

Calls on one handle must not overlap. After `create` the renderer does not allocate, lock or call the host, so one audio thread can own it. Moving a handle between threads needs a host lock or a queue handoff.

## Apple sample buffers

Write decoded PCM, then make one `CMSampleBuffer` per piece. Timestamp it in **output** time (output frames so far ÷ rate), with the synchronizer at rate 1. Position is the heard output frame looked up in the pieces. On a seek, flush the renderer, call `pl_stream_reset(target)` and drop the queued pieces.

## Media3

[`jni/render_jni.c`](jni/render_jni.c) binds the functions to `app.podlist.RenderStream`. The [Android build](../../apps/android/app/src/main/cpp/CMakeLists.txt) links the bridge and rebuilds the Rust archive when a source file in `packages/audio/src` changes. Buffers are direct, native-order PCM16, addressed by byte offset.

In an `AudioProcessor`:

- `queueInput`: write and advance the input by the accepted frames. Leaving input unconsumed is allowed.
- `queueEndOfStream`: `finish`. `isEnded`: `ended`, once the last output buffer has been taken.
- `flush`: `reset` with the stream's position offset.

`DefaultAudioSink` must then report the speed as applied without its own Sonic stage, and map playout time to media time from the pieces. Do not also count pauses in `getSkippedOutputFrameCount`, because the pieces already include them.

## WebAssembly

The experimental player loads `pl_stream_*` from `render.wasm`. Use `sh scripts/audio/build-render-wasm.sh` to rebuild it independently of the default player's `effects.wasm`. Pass planar buffers from `stream_buffer(0)` and `stream_buffer(1)`, 4,096 `f32` each, shared by every handle in that instance. Two `f64` for `source` are at `stream_source()`.

Create the handle before making typed array views. Creation can grow memory and detach older views. Nothing afterwards does.

```js
const s = x.pl_stream_create(sampleRate, 2)
const pcm = [0, 1].map((c) => new Float32Array(x.memory.buffer, x.stream_buffer(c), 4096))
const taken = x.pl_stream_write(s, x.stream_buffer(0), x.stream_buffer(1), frames)
const made = x.pl_stream_read(s, x.stream_buffer(0), x.stream_buffer(1), 128, x.stream_source())
```

Input and output share those buffers, so copy each result out before the next call. This needs decoded PCM. Audio from a `MediaElementAudioSourceNode` already plays in real time and cannot be sped up here.

## Quality

The default speed stage uses the desktop player's WSOLA scaler. The Rust API also offers [experimental pitch-aligned joins](../../docs/performance/audio-experiments.md#compare-speech-at-the-same-speed) with `Renderer::set_experimental_hybrid(true)`.

Both modes check for isolated attacks across each source step at 1.5× and above. They retained all 30 isolated bursts in the [renderer test](tests/render.rs) at 8, 44.1 and 48 kHz. The [speech comparison](../../docs/performance/audio-experiments.md#speech-check) also measures recognition at 2.5× and 3×. Listening tests remain necessary for natural speech.

## Checks

```sh
sh scripts/audio/check-rust.sh
sh scripts/audio/check-render-wasm.sh
node packages/audio/tests/wasm.mjs packages/web/src/platform/render.wasm
```

[`tests/render.rs`](tests/render.rs) covers block sizes, speed changes, trim, reset, endings, allocation and short bursts. [`examples/stream.rs`](examples/stream.rs) renders a Float32 file for comparisons.
