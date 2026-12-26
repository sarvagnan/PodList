import { ContextReplay } from "./ContextReplay.ts"
import { describe, expect, it } from "@effect/vitest"
import { vi } from "vitest"
import { playChoices } from "../lib/playChoices.ts"
import { audioModule, effectsNode } from "./Effects.ts"
import { Effect, Stream } from "effect"
import { Player, type PlayerEvent, type Track } from "./Player.ts"
import { silentWav } from "./testAudio.ts"

const track: Track = {
  url: "https://host.test/audio.mp3",
  proxyUrl: "/proxy",
  title: "Episode",
  podcast: "Podcast",
  artworkUrl: null,
  startAt: 24
}
/** Notes every source an element is given: one element can have several, one after another. */
const recordSources = (audio: HTMLAudioElement, sources: string[]) => {
  let src = ""
  Object.defineProperty(audio, "src", {
    get: () => src,
    set: (url: string) => {
      src = url
      sources.push(url)
    }
  })
}
const fixture = (fails: (url: string) => boolean) => {
  const elements: HTMLAudioElement[] = []
  const sources: string[] = []
  const create = () => {
    const audio = document.createElement("audio")
    recordSources(audio, sources)
    audio.load = () => {}
    audio.pause = () => {}
    audio.play = async () => {
      if (fails(audio.src)) throw new Error("Host failed")
      audio.dispatchEvent(new Event("playing"))
    }
    elements.push(audio)
    return audio
  }
  return { elements, sources, layer: Player.layerBrowser(create) }
}

it("renders the shared processor in a real browser audio worklet", async () => {
  const ctx = new OfflineAudioContext(2, 48000, 48000)
  const data = ctx.createBuffer(2, 48000, 48000)
  data.getChannelData(1).fill(0.2)
  const source = ctx.createBufferSource()
  source.buffer = data
  const node = await effectsNode(ctx, {
    trimSilence: "off",
    monoAudio: true,
    normalizeVolume: false,
    enhanceSpeech: "off",
    volumeBoost: false
  })
  source.connect(node).connect(ctx.destination)
  source.start(0)
  const rendered = await ctx.startRendering()
  for (const c of [0, 1]) expect(rendered.getChannelData(c)[24000]).toBeCloseTo(0.1, 4)
})

describe("Player source fallback", () => {
  it.live("plays directly when synced effects need a worklet this browser lacks", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      vi.stubGlobal("AudioWorkletNode", undefined)
      const effects = {
        trimSilence: "off",
        normalizeVolume: true,
        monoAudio: true,
        enhanceSpeech: "light",
        volumeBoost: false
      } as const
      yield* player.load({ ...track, effects })
      yield* player.play
      const audio = fake.elements.at(-1)
      expect(audio?.src).toBe(track.url)
      expect(audio?.currentTime).toBe(track.startAt)
      expect(audio?.crossOrigin).toBeNull()
      yield* player.setEffects!({ ...effects, monoAudio: false })
      expect(fake.elements.at(-1)).toBe(audio)
    }).pipe(Effect.provide(fake.layer), Effect.ensuring(Effect.sync(() => vi.unstubAllGlobals())))
  })
  it.live(
    "defers attaching audio until play, uses preload=none, and preserves Position and speed on fallback",
    () => {
      const fake = fixture((url) => url.startsWith("https:"))
      return Effect.gen(function* () {
        const player = yield* Player
        yield* player.load(track)
        // Loading while paused must not eagerly attach a media src or download audio bytes.
        expect(fake.sources).toHaveLength(0)
        yield* player.setRate(1.5)
        yield* player.play
        yield* Effect.sleep("10 millis")
        expect(fake.sources).toEqual([track.url, "/proxy"])
        expect(fake.elements.at(-1)?.preload).toBe("none")
        expect(fake.elements.at(-1)?.crossOrigin).toBeNull()
        expect(fake.elements.at(-1)?.currentTime).toBe(24)
        expect(fake.elements.at(-1)?.playbackRate).toBe(1.5)
      }).pipe(Effect.provide(fake.layer))
    }
  )
  it.live("applies seek-before-play without eagerly fetching audio", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.seek(77)
      expect(fake.sources).toHaveLength(0)
      yield* player.play
      expect(fake.elements.at(-1)?.src).toBe(track.url)
      expect(fake.elements.at(-1)?.preload).toBe("none")
      expect(fake.elements.at(-1)?.currentTime).toBe(77)
    }).pipe(Effect.provide(fake.layer))
  })
  it.live("uses the proxy for boost, then a fresh unconnected element for direct playback", () => {
    const fake = fixture((url) => url === "/proxy")
    return Effect.gen(function* () {
      const player = yield* Player
      const events: PlayerEvent[] = []
      yield* player.events.pipe(
        Stream.runForEach((e) =>
          Effect.sync(() => {
            events.push(e)
          })
        ),
        Effect.forkScoped
      )
      yield* player.load({ ...track, volumeBoost: true })
      expect(fake.sources).toHaveLength(0)
      yield* player.play
      yield* Effect.sleep("10 millis")
      const withSrc = fake.elements.filter((e) => e.src)
      expect(withSrc).toHaveLength(2)
      expect(withSrc[0]?.src).toBe("/proxy")
      expect(withSrc[0]?.crossOrigin).toBe("anonymous")
      expect(withSrc[1]).not.toBe(withSrc[0])
      expect(withSrc[1]?.src).toBe(track.url)
      expect(withSrc[1]?.crossOrigin).toBeNull()
      expect(events).toContainEqual({
        _tag: "Notice",
        message: "Playing directly without Volume Boost."
      })
      expect(events.some((e) => e._tag === "Failed")).toBe(false)
    }).pipe(Effect.provide(fake.layer))
  })
  it.live("tries each source once and reports a terminal failure", () => {
    const fake = fixture(() => true)
    return Effect.gen(function* () {
      const player = yield* Player
      const events: PlayerEvent[] = []
      yield* player.events.pipe(
        Stream.runForEach((e) =>
          Effect.sync(() => {
            events.push(e)
          })
        ),
        Effect.forkScoped
      )
      yield* player.load(track)
      yield* player.play
      yield* Effect.sleep("10 millis")
      expect(fake.sources).toEqual([track.url, "/proxy"])
      expect(events.some((e) => e._tag === "Failed")).toBe(true)
    }).pipe(Effect.provide(fake.layer))
  })
  it.live("releases the audio on Stop and opens it again at the saved Position", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      const before = fake.elements.at(-1)
      yield* player.stop?.(45) ?? Effect.void
      yield* player.play
      // WebKit lets the element that the listener started play again, but not every new one.
      expect(fake.elements.at(-1)).toBe(before)
      expect(fake.sources).toEqual([track.url, track.url])
      expect(fake.elements.at(-1)?.currentTime).toBe(45)
    }).pipe(Effect.provide(fake.layer))
  })
  it.live("keeps a stored download first even when boost is enabled", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load({ ...track, url: "blob:download", volumeBoost: true })
      yield* player.play
      expect(fake.elements.at(-1)?.src).toBe("blob:download")
    }).pipe(Effect.provide(fake.layer))
  })
})

describe("Player (<audio> + Media Session)", () => {
  it.effect("plays a track from its start Position through to the end", () =>
    Effect.gen(function* () {
      const player = yield* Player
      yield* player.load({
        url: silentWav(1.5),
        title: "t",
        podcast: "p",
        artworkUrl: null,
        startAt: 1
      })
      yield* player.play
      const seen = yield* player.events.pipe(
        Stream.takeUntil((e) => e._tag === "Ended"),
        Stream.runCollect,
        Effect.timeout("5 seconds")
      )
      const tags = seen.map((e) => e._tag)
      expect(tags.at(-1)).toBe("Ended")
      const states = seen.filter((e) => e._tag === "State")
      expect(states.length).toBeGreaterThan(0)
      // Also while it opens: never a Position from before the start was applied.
      expect(states.every((e) => e.playing && e.seconds >= 1)).toBe(true)
      expect(navigator.mediaSession.metadata?.title).toBe("t")
    }).pipe(Effect.provide(Player.layerWeb))
  )

  it.effect("never says that another Device's Episode plays here", () =>
    Effect.gen(function* () {
      const player = yield* Player
      const mine = { title: "t", podcast: "p", artworkUrl: null }
      yield* player.load({ ...mine, url: silentWav(1), startAt: 0 })
      // As Safari leaves it when the sound ended only a moment ago.
      navigator.mediaSession.playbackState = "playing"
      yield* player.describe({ ...mine, podcast: "On Pixel", elsewhere: true })
      expect(navigator.mediaSession.metadata?.artist).toBe("On Pixel")
      expect(navigator.mediaSession.playbackState).toBe("paused")
      // With its own Episode the browser finds out by itself again.
      yield* player.describe(mine)
      expect(navigator.mediaSession.playbackState).toBe("none")
    }).pipe(Effect.provide(Player.layerWeb))
  )
})

it("detects right-channel speech, restores the user's speed and leaves dry samples intact", async () => {
  const ctx = new OfflineAudioContext(2, 48000, 48000)
  const data = ctx.createBuffer(2, 48000, 48000)
  data.getChannelData(1).fill(0.02, 28800)
  const source = ctx.createBufferSource()
  source.buffer = data
  const node = await effectsNode(ctx, {
    trimSilence: "balanced",
    monoAudio: false,
    normalizeVolume: false,
    enhanceSpeech: "off",
    volumeBoost: false
  })
  const events: Array<{ factor: number; speechStart: boolean; at: number }> = []
  node.port.onmessage = ({ data }) => events.push(data)
  source.connect(node).connect(ctx.destination)
  source.start()
  const output = await ctx.startRendering()
  await vi.waitFor(() => expect(events.at(-1)?.speechStart).toBe(true))
  expect(events[0]?.factor).toBe(2)
  expect(events[0]?.at).toBeCloseTo(0.37, 2)
  expect(events.at(-1)?.factor).toBe(1)
  expect(events.at(-1)?.at).toBeCloseTo(0.61, 2)
  expect(output.getChannelData(1)[30000]).toBeCloseTo(0.02, 6)
  expect(output.getChannelData(0)[30000]).toBe(0)
})

it("uses the shared resume policy and never steps back twice", async () => {
  const replay = new ContextReplay()
  await replay.prepare()
  replay.remember(35, 0)
  expect(replay.consume(35, 0, 9999)).toBeNull()
  replay.onset(30.22)
  replay.remember(35, 10000)
  expect(replay.consume(35, 28, 70000)).toBe(30.22)
  replay.remember(31, 80000)
  expect(replay.consume(31, 28, 800000)).toBeNull()
  replay.clear()
  replay.remember(120, 0)
  expect(replay.consume(120, 115, 650000)).toBe(115)
})

it.live(
  "temporarily speeds up a real media element and restores its preferred rate on disable",
  () => {
    let element: HTMLAudioElement
    const url = silentWav(5)
    const layer = Player.layerBrowser(() => {
      element = new Audio()
      return element
    })
    const settings = {
      trimSilence: "balanced",
      monoAudio: false,
      normalizeVolume: false,
      enhanceSpeech: "off",
      volumeBoost: false
    } as const
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load({ ...track, startAt: 0, url, effects: settings })
      yield* player.setRate(1.25)
      yield* player.play
      yield* Effect.promise(() =>
        vi.waitFor(() => expect(element.playbackRate).toBe(2.5), { timeout: 3500 })
      )
      const before = element!.currentTime
      yield* player.setEffects!({ ...settings, trimSilence: "off" })
      expect(element!.playbackRate).toBe(1.25)
      yield* Effect.sleep("250 millis")
      expect(element!.currentTime).toBeGreaterThan(before)
      expect(element!.playbackRate).toBe(1.25)
    }).pipe(Effect.provide(layer), Effect.ensuring(Effect.sync(() => URL.revokeObjectURL(url))))
  }
)

it.live("applies local context once and respects a subsequent explicit seek", () => {
  const fake = fixture(() => false)
  const prior = playChoices.now().resumeContext
  const clock = vi.spyOn(performance, "now")
  return Effect.gen(function* () {
    playChoices.set({ resumeContext: true })
    const player = yield* Player
    yield* player.load(track)
    yield* player.play
    const element = fake.elements.at(-1)!
    Object.defineProperty(element, "paused", { value: false })
    Object.defineProperty(element, "seeking", { value: false })
    yield* player.setContextLimits!(0, [0, 21])
    clock.mockReturnValue(1000)
    yield* player.pause
    yield* Effect.promise(() => audioModule())
    clock.mockReturnValue(62000)
    yield* player.play
    expect(element.currentTime).toBe(21)
    yield* player.pause
    clock.mockReturnValue(130000)
    yield* player.play
    expect(element.currentTime).toBe(21)
    element.currentTime = 45
    yield* player.pause
    yield* player.seek(50)
    clock.mockReturnValue(250000)
    yield* player.play
    expect(element.currentTime).toBe(50)
  }).pipe(
    Effect.provide(fake.layer),
    Effect.ensuring(
      Effect.sync(() => {
        clock.mockRestore()
        playChoices.set({ resumeContext: prior })
      })
    )
  )
})

const collect = (player: Player["Service"]) =>
  Effect.gen(function* () {
    const events: PlayerEvent[] = []
    yield* player.events.pipe(
      Stream.runForEach((event) => Effect.sync(() => void events.push(event))),
      Effect.forkScoped
    )
    return events
  })
const settle = Effect.sleep("10 millis")

describe("Player commands and what it says about them", () => {
  it.live("names the newest command with each Position of real audio", () => {
    const url = silentWav(20)
    return Effect.gen(function* () {
      const player = yield* Player
      const events = yield* collect(player)
      yield* player.take(1)
      yield* player.load({ ...track, url, startAt: 1 })
      yield* player.take(2)
      yield* player.play
      yield* Effect.sleep("400 millis")
      yield* player.take(3)
      yield* player.seek(12)
      yield* Effect.sleep("400 millis")
      yield* player.take(4)
      yield* player.pause
      yield* Effect.sleep("50 millis")
      const states = events.filter((e) => e._tag === "State")
      const of = (command: number) => states.filter((e) => e.command === command)
      for (const command of [2, 3, 4]) expect(of(command).length).toBeGreaterThan(0)
      expect(of(2).every((e) => e.seconds >= 1 && e.seconds < 3 && e.playing)).toBe(true)
      expect(of(3).every((e) => e.seconds >= 12 && e.playing)).toBe(true)
      expect(of(4).every((e) => e.seconds >= 12 && !e.playing)).toBe(true)
      expect(states.at(-1)?.duration).toBeCloseTo(20, 1)
    }).pipe(
      Effect.provide(Player.layerWeb),
      Effect.ensuring(Effect.sync(() => URL.revokeObjectURL(url)))
    )
  })

  it.live("tells an end before the command that crossed it, and only once", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      const events = yield* collect(player)
      yield* player.take(1)
      yield* player.load(track)
      yield* player.play
      const element = fake.elements.at(-1)!
      let ended = true
      Object.defineProperty(element, "ended", { get: () => ended })
      yield* player.take(2)
      yield* player.seek(5)
      ended = false
      // The element's own events for that end come late.
      element.dispatchEvent(new Event("ended"))
      yield* settle
      const ends = () => events.filter((e) => e._tag === "Ended")
      expect(ends()).toEqual([{ _tag: "Ended", command: 1 }])
      yield* player.play
      ended = true
      element.dispatchEvent(new Event("ended"))
      yield* settle
      expect(ends()).toEqual([
        { _tag: "Ended", command: 1 },
        { _tag: "Ended", command: 2 }
      ])
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("tries the proxy when audio doesn't arrive, then fails and lets go of it", () => {
    const elements: HTMLAudioElement[] = []
    const sources: string[] = []
    const layer = Player.layerBrowser(() => {
      const audio = document.createElement("audio")
      recordSources(audio, sources)
      audio.play = () => new Promise(() => {})
      elements.push(audio)
      return audio
    })
    return Effect.gen(function* () {
      const player = yield* Player
      const events = yield* collect(player)
      yield* player.take(1)
      yield* player.load(track)
      const failures = () => events.filter((e) => e._tag === "Failed")
      vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
      yield* Effect.forkScoped(player.play, { startImmediately: true })
      vi.advanceTimersByTime(10_000)
      const tried = [...sources]
      vi.advanceTimersByTime(10_000)
      vi.useRealTimers()
      yield* settle
      expect(tried).toEqual([track.url, "/proxy"])
      expect(failures()).toEqual([
        {
          _tag: "Failed",
          command: 1,
          message: "The Episode’s audio didn’t load.",
          reason: "network",
          seconds: null
        }
      ])
      // Audio that comes after all must stay silent.
      elements.at(-1)?.dispatchEvent(new Event("playing"))
      yield* settle
      expect(events.some((e) => e._tag === "State")).toBe(false)
    }).pipe(Effect.provide(layer), Effect.ensuring(Effect.sync(() => vi.useRealTimers())))
  })

  it.live("reports a pause by the browser as its own, and a late one not at all", () => {
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      const events = yield* collect(player)
      yield* player.take(1)
      yield* player.load(track)
      yield* player.play
      const element = fake.elements.at(-1)!
      let paused = false
      Object.defineProperty(element, "paused", { get: () => paused })
      element.dispatchEvent(new Event("pause"))
      yield* settle
      const last = () => events.filter((e) => e._tag === "State").at(-1)
      expect(last()?.playing).toBe(true)
      paused = true
      element.dispatchEvent(new Event("pause"))
      yield* settle
      expect(last()).toMatchObject({ command: 1, playing: false })
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("passes a seek from the lock screen on as a command", () => {
    const handlers = new Map<string, MediaSessionActionHandler | null>()
    const spy = vi
      .spyOn(navigator.mediaSession, "setActionHandler")
      .mockImplementation((action, handler) => void handlers.set(action, handler))
    const fake = fixture(() => false)
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      handlers.get("seekto")?.({ action: "seekto", seekTime: 42 })
      const [command] = yield* player.remote.pipe(Stream.take(1), Stream.runCollect)
      expect(command).toEqual({ seekTo: 42 })
      expect(fake.elements.at(-1)?.currentTime).toBe(track.startAt)
    }).pipe(Effect.provide(fake.layer), Effect.ensuring(Effect.sync(() => spy.mockRestore())))
  })
})
