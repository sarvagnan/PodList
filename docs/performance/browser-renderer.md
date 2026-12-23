# Shared renderer in the browser

23 December 2026, Apple M2, macOS 27.3. An opt-in web player decodes each Episode itself and changes its speed with the [shared Rust renderer](../../packages/audio/RENDER.md), in WebAssembly inside an AudioWorklet. This page compares it with the browser's own playback.

**Keep the browser's playback as the default.** The shared renderer worked, and it was more exact at seeks and speed changes. It did not sound measurably better at a steady speed, used 1.4 to 1.6 times the CPU, and cannot resume far into a remote MP3 without downloading everything before that point.

## Turn it on

The experiment is off by default. To try it in the hosted web app, run this in the browser console, reload the page, then play an Episode.

```js
localStorage.setItem("podlist:experimental-renderer", "on") // removeItem turns it off
```

Reload after turning it off as well. The player normally reuses the same audio element across Episodes. If the renderer falls back to browser playback, reload to try the experiment again. Electron never uses it, and its build contains none of the new files.

## How it works

1. [`RenderedAudio.ts`](../../packages/web/src/platform/RenderedAudio.ts) makes a real `<audio>` element with its playback replaced. `Player.ts` drives it like any other.
2. [`render.worker.ts`](../../packages/web/src/platform/render.worker.ts) fetches and decodes with mediabunny and WebCodecs. It keeps up to 10 decoded seconds ahead, under 4 MB.
3. [`render-worklet.js`](../../packages/web/src/platform/render-worklet.js) feeds the renderer and reports which source second each output frame plays. Position subtracts the output latency that the browser reports.

`render.wasm` is separate from `effects.wasm`, so it cannot change the audio that everyone gets. Neither it nor the worker is downloaded until the renderer is used. Together with the worklet they are 98 KB compressed.

### When the browser plays instead

The replacement comes off the element, which then plays from the same Position:

- The host does not allow CORS. The failed attempt costs one extra request.
- An effect or Volume Boost is on. These need the element's own output.
- A remote MP3 would start more than 120 seconds past what was already read.
- The browser lacks WebCodecs or AudioWorklet, or the page is not on HTTPS or localhost.
- The audio has over two channels, changes format midway, or cannot be decoded.
- The decoder, worklet or connection fails. Audio already decoded plays out first.

## Results

Headless Chromium 158 with no audio device, unless noted. Other builds kept the Mac at a load of about 100 to 170, so treat times as upper bounds.

### Sound at a steady speed

The four 18-second recordings of the [speech comparison](playback-speech.md), with its measurements. The Chromium rows are that run's captures. Values are averages over the recordings.

| Path | Speed | Length error, ms | Source offset, ms | Similarity | Pitch off by over 50 cents | Bursts over 6 dB weaker |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Shared renderer | 1.5× | −2 | −5 | 0.93 | 9.3% | 5.4% |
| Chromium | 1.5× | −11 | −26 | 0.96 | 2.8% | 3.7% |
| Shared renderer | 2× | −2 | −13 | 0.90 | 11.4% | 5.4% |
| Chromium | 2× | −11 | −33 | 0.92 | 5.4% | 6.5% |
| Shared renderer | 2.5× | −2 | −20 | 0.88 | 14.3% | 10.8% |
| Chromium | 2.5× | −1 | −39 | 0.89 | 8.6% | 13.7% |

- Chromium kept pitch steadier at every changed speed. The shared renderer kept slightly more short consonants at 2× and 2.5×, and fewer at 1.5×.
- Neither added spikes or dropouts. At 1× both matched the source.
- All 16 recordings from the worklet equalled a direct render of the same file, sample for sample. The browser path adds nothing of its own.

Nobody has listened to these renders. The numbers do not say which one people prefer.

### Position, speed changes and seeks

The test file numbers every frame, so the recording shows what was really playing. Ranges cover four runs. A bug that played a little old audio after a seek was fixed before the last one, `render-gsfcae2u`.

| | Shared renderer | Chromium |
| --- | ---: | ---: |
| Position error, 95th percentile | 4 ms | 15 to 26 ms |
| New speed heard after | 17 to 45 ms | 2 to 48 ms |
| Largest jump in a tone at a change to or from 1× | None in 12 changes | 18 to 68 times normal in 10 of 12 |
| New audio after a seek, usually | 5 to 64 ms | 8 to 16 ms |
| New audio after a seek, slowest | 159 ms and 1.17 s | 197 ms |

Output latency comes on top of these for both. The 1.17 s seek happened while other tests ran.

Starting 20 seconds in, Position was off by this much:

| Format | Shared renderer | Chromium |
| --- | ---: | ---: |
| MP3 with a LAME header | 0 ms | 26 ms |
| MP3 with variable bitrate | 0 ms | 135 ms |
| MP3 without a header | 25 ms | 43 ms |
| M4A, Ogg Opus, WAV | 0 ms | 0 to 1.5 ms |

### Buffering

- When the host stopped sending for 15 seconds, playback went on for 11.9 seconds, reported `waiting`, and continued where it stopped. No audio was lost or repeated.
- One dropped connection was not audible.
- When the host disappeared, the decoded audio played out and the element took over. The player's own recovery then applies.
- One of 12 resumes after a pause had 21 ms of silence, with no audio lost. Chromium had none in 12.

### Network

One-hour files from a local host limited to 2 MB a second, playing five seconds.

| Start | Shared renderer | Chromium |
| --- | ---: | ---: |
| MP3 at 0:00 | 0.8 MB | 6.1 MB |
| M4A at 0:00 | 2.1 MB | 6.9 MB |
| M4A at 40:00 | 1.9 MB | 6.8 to 7.1 MB |
| MP3 at 40:00 | Browser plays it, 6.7 MB | 6.7 to 6.9 MB |
| MP3 at 40:00 with the 120-second limit lifted | **48 MB, 22 to 24 s to start** | |

mediabunny finds a time in an MP3 by reading every frame before it. That is why the limit exists, and why most resumed MP3 Episodes would not use the renderer at all. The smaller downloads also mean less audio in reserve: about 10 seconds decoded plus what mediabunny holds.

### CPU and memory

Whole-browser CPU time over 12 played seconds of a 128 kbps MP3, three runs each.

| Path | 1× | 2× |
| --- | ---: | ---: |
| Shared renderer | 0.54 to 0.57 s | 0.69 to 0.72 s |
| Chromium | 0.33 to 0.34 s | 0.51 to 0.52 s |

Memory rose 53 to 74 MB with the renderer and 38 to 57 MB without. The renderer alone took at most 18 ms per second of source. No battery was measured.

### WebKit

Playwright's WebKit 27.2 decoded and played a WAV at 1.5× and an MP3 from 10 seconds through the renderer. Position was within 4 ms for 95% of the WAV samples. It downloaded each file whole, without waiting for playback. This is not Safari, and autoplay rules were not tested.

## Limits

- **Lock screen and media keys may stop working.** Browsers normally tie them to a playing media element, and this one is silent. Not tested, and reason enough not to ship it as it is.
- Firefox, Safari, Electron with the renderer, phones, Bluetooth, background tabs and real speakers are untested. The matching Playwright Firefox was not installed.
- The renderer's Trim Silence and effects are not connected. Those settings use the browser's playback.
- Ogg files and MP3s without usable header information can have no known duration, so the Position slider stays disabled.
- An M4A or other file whose timestamps jump by over 50 ms goes to the browser.
- When 12 pages started at once on the busy Mac, starts took 4 to 6 seconds on both paths.

## Before adopting it

1. Find a time in a remote MP3 from its seek table or bitrate instead of reading up to it.
2. Check media keys, the lock screen and background playback on real devices.
3. Have people rate the [blind recordings](playback-speech.md#listen).
4. Measure Firefox, Safari and battery use.

## Run it again

```sh
sh scripts/audio/build-render-wasm.sh
export PYTHONDONTWRITEBYTECODE=1
uv run --script scripts/audio/render.py --only steps   # or formats, network, cost
uv run --script scripts/audio/render.py --only sound --speech test-results/audio/speech-gqh6r165
cd packages/web && pnpm exec vitest run src/platform/RenderedAudio.test.ts
pnpm exec playwright test experimental-renderer
```

Rebuild `render.wasm` after changing `packages/audio`. CI runs `sh scripts/audio/check-render-wasm.sh` to compare the shipped and freshly compiled modules on the same signal at 1×, 1.5×, 2× and 2.5×. Each part takes one to three minutes, and results go to a new ignored folder under `test-results/audio/`. The recordings there are private, so keep them local. This page uses `render-no3q3wuh` (sound), `render-dm43n3gq` (formats and network), `render-isjtooqw` (cost), and `render-gsfcae2u`, `render-3qf26v4_`, `render-ig4_jpfo` and `render-p8o2p5cy` (the rest).

The browsers are headless. Recorded audio goes through a silent gain, and Chromium also runs muted with its audio device disabled.
