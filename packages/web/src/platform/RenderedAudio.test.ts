import { afterEach, describe, expect, it } from "@effect/vitest"
import { Effect, Fiber, Stream } from "effect"
import { vi } from "vitest"
import { Player, PlayerEvent } from "./Player.ts"
import { type RenderOptions, renderedAudio } from "./RenderedAudio.ts"
import wasmUrl from "./render.wasm?url&no-inline"
import { silentWav } from "./testAudio.ts"

// Plays through the real worklet and decoder in real time. The right channel is a ramp that
// says which source frame it is, so the captured output shows what was really playing.

const RATE = 48_000
const step = 2 ** -26
const signal = (seconds: number) => {
  const left = new Float32Array(seconds * RATE)
  const right = new Float32Array(seconds * RATE)
  for (let i = 0; i < left.length; i++) {
    left[i] = 0.3 * Math.sin((2 * Math.PI * 220 * i) / RATE)
    right[i] = (i + 1) * step
  }
  return { left, right }
}
const wav = ({ left, right }: ReturnType<typeof signal>) => {
  const buffer = new ArrayBuffer(44 + left.length * 8)
  const view = new DataView(buffer)
  const text = (at: number, value: string) => {
    for (let i = 0; i < value.length; i++) view.setUint8(at + i, value.charCodeAt(i))
  }
  text(0, "RIFF")
  view.setUint32(4, buffer.byteLength - 8, true)
  text(8, "WAVEfmt ")
  view.setUint32(16, 16, true)
  view.setUint16(20, 3, true)
  view.setUint16(22, 2, true)
  view.setUint32(24, RATE, true)
  view.setUint32(28, RATE * 8, true)
  view.setUint16(32, 8, true)
  view.setUint16(34, 32, true)
  text(36, "data")
  view.setUint32(40, buffer.byteLength - 44, true)
  const pcm = new Float32Array(buffer, 44)
  left.forEach((v, i) => {
    pcm[i * 2] = v
    pcm[i * 2 + 1] = right[i] ?? 0
  })
  return URL.createObjectURL(new Blob([buffer], { type: "audio/wav" }))
}

const recorder = URL.createObjectURL(
  new Blob(
    [
      `registerProcessor("record", class extends AudioWorkletProcessor {
        process([input]) {
          if (input[0]) this.port.postMessage([currentFrame, input[0].slice(), input[1].slice()])
          return true
        }
      })`
    ],
    { type: "text/javascript" }
  )
)

const rig = (options: RenderOptions = {}) => {
  const blocks: Array<[number, Float32Array, Float32Array]> = []
  const reasons: Array<string> = []
  let context: AudioContext | undefined
  const element = renderedAudio({
    ...options,
    onDirect: (reason) => reasons.push(reason),
    // Recorded, and nothing goes to the speakers.
    connect: (node, ctx) => {
      context = ctx
      void ctx.audioWorklet.addModule(recorder).then(() => {
        const record = new AudioWorkletNode(ctx, "record", { channelCount: 2 })
        record.port.onmessage = ({ data }) => blocks.push(data)
        const silence = new GainNode(ctx, { gain: 0 })
        node.connect(record).connect(silence).connect(ctx.destination)
      })
    }
  })
  const names: Array<string> = []
  for (const name of "loadedmetadata playing waiting seeking seeked pause ended".split(" "))
    element.addEventListener(name, () => names.push(name))
  return {
    element,
    blocks,
    names,
    reasons,
    context: () => {
      if (!context) throw new Error("Not playing")
      return context
    },
    /** The source second in the recording at this time of the context. */
    playedAt: (seconds: number) => {
      const frame = Math.round(seconds * RATE)
      const block = blocks.findLast(([at]) => at <= frame)
      const value = block?.[2][frame - block[0]]
      return value ? value / step / RATE : null
    }
  }
}
const until = (ready: () => boolean, timeout = 20_000) =>
  vi.waitFor(() => expect(ready()).toBe(true), { timeout, interval: 5 })
const sleep = (millis: number) => new Promise((resolve) => setTimeout(resolve, millis))

const made: Array<HTMLAudioElement> = []
const keep = (r: ReturnType<typeof rig>) => {
  made.push(r.element)
  return r
}
afterEach(() => {
  for (const element of made.splice(0)) {
    element.pause()
    element.removeAttribute("src")
  }
})

/** Compares `currentTime` with the recording for a while. */
const clockErrors = async (r: ReturnType<typeof rig>, millis: number) => {
  const context = r.context()
  const said: Array<[number, number]> = []
  const end = performance.now() + millis
  while (performance.now() < end) {
    const heard = context.currentTime - (context.outputLatency || context.baseLatency)
    said.push([heard, r.element.currentTime])
    await sleep(15)
  }
  await sleep(200)
  return said.flatMap(([heard, seconds]) => {
    const played = r.playedAt(heard)
    return played === null ? [] : [Math.abs(played - seconds)]
  })
}
const worst = (errors: ReadonlyArray<number>) => errors.toSorted((a, b) => b - a)[0] ?? Infinity

describe("the experimental rendered player", { timeout: 60_000 }, () => {
  it("tells the Position of the audio being heard, through seeks and speed changes", async () => {
    const r = keep(rig())
    r.element.src = wav(signal(40))
    r.element.playbackRate = 1.5
    r.element.currentTime = 5
    await r.element.play()
    expect(r.names).toEqual(["loadedmetadata", "playing"])
    expect(r.element.duration).toBeCloseTo(40, 2)
    await sleep(300)

    const steady = await clockErrors(r, 1_500)
    expect(steady.length).toBeGreaterThan(20)
    expect(worst(steady)).toBeLessThan(0.04)

    r.element.playbackRate = 2.5
    await sleep(400)
    expect(worst(await clockErrors(r, 1_000))).toBeLessThan(0.05)

    r.element.currentTime = 30
    expect(r.element.seeking).toBe(true)
    expect(r.element.currentTime).toBe(30)
    await until(() => !r.element.seeking && r.element.readyState === 4)
    await sleep(300)
    expect(r.element.currentTime).toBeGreaterThan(30)
    expect(worst(await clockErrors(r, 1_000))).toBeLessThan(0.05)
    expect(r.reasons).toEqual([])
  })

  it("leaves nothing of the old place after a seek back", async () => {
    const r = keep(rig())
    r.element.src = wav(signal(40))
    r.element.playbackRate = 1.5
    r.element.currentTime = 30
    await r.element.play()
    for (const target of [5, 20, 2]) {
      await sleep(400)
      const before = r.blocks.length
      r.element.currentTime = target
      const said: Array<number> = []
      const end = performance.now() + 700
      while (performance.now() < end) {
        said.push(r.element.currentTime)
        await sleep(5)
      }
      expect(Math.min(...said)).toBeGreaterThanOrEqual(target)
      expect(Math.max(...said)).toBeLessThan(target + 2)
      // The old audio may go on until the worklet hears of the seek, but not return later.
      const heard = r.blocks.slice(before).map(([, , right]) => (right[127] ?? 0) / step / RATE)
      const moved = heard.findIndex((at) => at > 0 && at < target + 2)
      expect(moved).toBeGreaterThanOrEqual(0)
      expect(Math.max(...heard.slice(moved))).toBeLessThan(target + 2)
    }
  })

  it("plays exactly what the renderer makes of the file, to its last frame", async () => {
    const source = signal(4)
    const r = keep(rig())
    r.element.src = wav(source)
    r.element.playbackRate = 2
    await r.element.play()
    await until(() => r.element.ended)
    expect(r.names.slice(-2)).toEqual(["pause", "ended"])
    expect(r.element.currentTime).toBeCloseTo(4, 3)
    await sleep(200)

    const x = (await WebAssembly.instantiateStreaming(fetch(wasmUrl))).instance
      .exports as unknown as Record<string, (...args: Array<number>) => number> & {
      memory: WebAssembly.Memory
    }
    const call = (name: string, ...args: Array<number>) => x[name]?.(...args) ?? 0
    const stream = call("pl_stream_create", RATE, 2)
    call("pl_stream_speed", stream, 2)
    const at = [call("stream_buffer", 0), call("stream_buffer", 1)] as const
    const planes = at.map((p) => new Float32Array(x.memory.buffer, p, 4096))
    const expected: Array<number> = []
    const drain = () => {
      let n = 0
      while ((n = call("pl_stream_read", stream, at[0], at[1], 4096, 0)))
        expected.push(...(planes[1]?.subarray(0, n) ?? []))
    }
    for (let from = 0; from < source.left.length; from += 256) {
      planes[0]?.set(source.left.subarray(from, from + 256))
      planes[1]?.set(source.right.subarray(from, from + 256))
      call("pl_stream_write", stream, at[0], at[1], 256)
      drain()
    }
    call("pl_stream_finish", stream)
    drain()

    const played = r.blocks.flatMap(([, , right]) => [...right])
    const start = played.findIndex((v) => v !== 0)
    const first = expected.findIndex((v) => v !== 0)
    expect(played.slice(start, start + expected.length - first)).toEqual(expected.slice(first))
    expect(expected.length).toBe(2 * RATE)
  })

  it("pauses in place, seeks while paused and plays again after the end", async () => {
    const r = keep(rig())
    r.element.src = wav(signal(3))
    await r.element.play()
    await sleep(400)
    r.element.pause()
    const at = r.element.currentTime
    await sleep(300)
    expect(Math.abs(r.element.currentTime - at)).toBeLessThan(0.05)
    r.element.currentTime = 2.5
    await until(() => !r.element.seeking)
    expect(r.element.paused).toBe(true)
    expect(r.element.currentTime).toBeCloseTo(2.5, 3)
    await r.element.play()
    await until(() => r.element.ended)
    await r.element.play()
    expect(r.element.currentTime).toBeLessThan(1)
    expect(r.reasons).toEqual([])
  })

  it("leaves effects to the element, and audio it can't decode", async () => {
    const effects = keep(rig())
    effects.element.crossOrigin = "anonymous"
    effects.element.src = silentWav(5)
    effects.element.currentTime = 2
    await effects.element.play()
    expect(effects.reasons).toEqual(["Effects use the element"])
    const context = new AudioContext()
    expect(() => context.createMediaElementSource(effects.element)).not.toThrow()
    await context.close()

    const broken = keep(rig())
    broken.element.src = URL.createObjectURL(new Blob(["not audio"]))
    await expect(broken.element.play()).rejects.toThrow()
    expect(broken.reasons).toHaveLength(1)
    expect(broken.element.error).not.toBeNull()
  })

  it.live("drives the Player from start to end", () =>
    Effect.gen(function* () {
      const player = yield* Player
      const seen: Array<PlayerEvent> = []
      const fiber = yield* player.events.pipe(
        Stream.tap((event) => Effect.sync(() => seen.push(event))),
        Stream.takeUntil(PlayerEvent.$is("Ended")),
        Stream.runDrain,
        Effect.forkChild({ startImmediately: true })
      )
      yield* player.setRate(2)
      yield* player.load({
        url: silentWav(20),
        title: "Episode",
        podcast: "Podcast",
        artworkUrl: null,
        startAt: 4
      })
      yield* player.play
      yield* player.seek(17)
      yield* Fiber.join(fiber)
      const states = seen.filter(PlayerEvent.$is("State"))
      expect(states[0]?.seconds).toBeGreaterThanOrEqual(4)
      expect(states.at(-1)?.seconds).toBeCloseTo(20, 1)
      expect(states.at(-1)?.duration).toBeCloseTo(20, 1)
      expect(seen.some(PlayerEvent.$is("Failed"))).toBe(false)
    }).pipe(Effect.provide(Player.layerBrowser(() => keep(rig()).element)))
  )
})
