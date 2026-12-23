import { afterEach, beforeEach, describe, expect, it } from "@effect/vitest"
import { Effect, Stream } from "effect"
import { vi } from "vitest"
import { Player, type PlayerEvent, type Track } from "./Player.ts"

// When the player asks for lost audio again, on elements whose state the test sets. What real
// browsers do is in `e2e/support/recoveryScenarios.ts`.

const track: Track = {
  url: "https://host.test/audio.mp3",
  proxyUrl: "/proxy",
  title: "Episode",
  podcast: "Podcast",
  artworkUrl: null,
  startAt: 0
}

interface Facts {
  currentTime: number
  duration: number
  readyState: number
  paused: boolean
  ended: boolean
  error: { code: number; message: string } | null
}

const rig = () => {
  const made: Array<{ element: HTMLAudioElement; facts: Facts }> = []
  const sources: string[] = []
  /** Whether new elements get audio, or are refused like by a host that can't be reached. */
  const host = { reachable: true }
  const layer = Player.layerBrowser(() => {
    const element = document.createElement("audio")
    const closed: Facts = {
      currentTime: 0,
      duration: 3600,
      readyState: 4,
      paused: true,
      ended: false,
      error: null
    }
    const facts = { ...closed }
    for (const key of Object.keys(facts) as Array<keyof Facts>)
      Object.defineProperty(element, key, {
        get: () => facts[key],
        set: (value: never) => {
          facts[key] = value
        }
      })
    Object.defineProperty(element, "src", {
      set: (url: string) => {
        sources.push(url)
      }
    })
    element.load = () => void Object.assign(facts, closed)
    element.pause = () => void (facts.paused = true)
    element.play = async () => {
      if (!host.reachable) throw new DOMException("No supported source", "NotSupportedError")
      facts.paused = false
      element.dispatchEvent(new Event("playing"))
    }
    made.push({ element, facts })
    return element
  })
  const current = () => {
    const last = made.at(-1)
    if (!last) throw new Error("No element")
    return last
  }
  return {
    layer,
    host,
    current,
    sources: () => sources,
    tell: (event: string, facts: Partial<Facts> = {}) => {
      const { element, facts: now } = current()
      Object.assign(now, facts)
      element.dispatchEvent(new Event(event))
    }
  }
}

const listen = (player: Player["Service"]) =>
  Effect.gen(function* () {
    const events: PlayerEvent[] = []
    yield* player.events.pipe(
      Stream.runForEach((event) => Effect.sync(() => void events.push(event))),
      Effect.forkScoped
    )
    const of = (tag: PlayerEvent["_tag"]) => events.filter((event) => event._tag === tag)
    return { of }
  })
/** Lets time pass, and what was waiting for it finish. */
const pass = (millis: number) =>
  Effect.promise(async () => {
    await vi.advanceTimersByTimeAsync(millis)
    await new Promise<void>((resolve) => {
      const channel = new MessageChannel()
      channel.port1.addEventListener("message", () => resolve())
      channel.port1.start()
      channel.port2.postMessage(null)
    })
  })

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] })
})
afterEach(() => {
  vi.useRealTimers()
})

describe("Player recovery", () => {
  it.live("asks the other source for audio that stopped arriving, where it stopped", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      fake.tell("waiting", { readyState: 2 })
      yield* pass(9_000)
      expect(fake.sources()).toHaveLength(1)
      yield* pass(1_500)
      expect(fake.sources()).toEqual([track.url, "/proxy"])
      expect(fake.current().facts.currentTime).toBe(100)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("isn't fooled by audio that says it plays but doesn't move", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      yield* player.seek(500)
      fake.tell("seeking")
      yield* pass(3_000)
      fake.tell("playing")
      fake.tell("timeupdate")
      yield* pass(11_000)
      expect(fake.sources()).toHaveLength(2)
      expect(fake.current().facts.currentTime).toBe(500)
      fake.tell("timeupdate", { currentTime: 500.3 })
      yield* pass(60_000)
      expect(fake.sources()).toHaveLength(2)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("leaves slow audio alone while it still arrives", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      fake.tell("waiting", { readyState: 2, currentTime: 100 })
      for (let i = 0; i < 8; i++) {
        yield* pass(6_000)
        fake.tell("progress")
      }
      expect(fake.sources()).toHaveLength(1)
      yield* pass(10_500)
      expect(fake.sources()).toHaveLength(2)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("gives up after half a minute, once, where it was", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      const { of } = yield* listen(player)
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      fake.host.reachable = false
      fake.tell("error", { error: { code: 2, message: "Network" } })
      yield* pass(20_000)
      expect(of("Failed")).toEqual([])
      yield* pass(20_000)
      expect(of("Failed")).toMatchObject([{ reason: "network" }])
      const tried = fake.sources().length
      yield* pass(60_000)
      expect(of("Failed")).toHaveLength(1)
      expect(fake.sources()).toHaveLength(tried)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("stops asking when paused, and starts afresh where it was on Play", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      const { of } = yield* listen(player)
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      fake.host.reachable = false
      fake.tell("error", { error: { code: 2, message: "Network" } })
      yield* pass(3_000)
      yield* player.pause
      const tried = fake.sources().length
      yield* pass(60_000)
      expect(fake.sources()).toHaveLength(tried)
      expect(of("Failed")).toEqual([])
      fake.host.reachable = true
      yield* player.play
      yield* pass(100)
      expect(fake.current().facts).toMatchObject({ currentTime: 100, paused: false })
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("goes to a Position asked for while it recovers", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      fake.tell("error", { error: { code: 2, message: "Network" } })
      yield* player.seek(500)
      yield* pass(100)
      expect(fake.current().facts).toMatchObject({ currentTime: 500, paused: false })
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("doesn't report audio lost while paused, and opens it again on Play", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      const { of } = yield* listen(player)
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      yield* player.pause
      fake.tell("error", { error: { code: 2, message: "Network" } })
      yield* pass(30_000)
      expect(of("Failed")).toEqual([])
      expect(fake.sources()).toHaveLength(1)
      yield* player.play
      expect(fake.sources()).toHaveLength(2)
      expect(fake.current().facts.currentTime).toBe(100)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("asks for the rest after an early end, and believes the second one there", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      const { of } = yield* listen(player)
      yield* player.load(track)
      yield* player.play
      fake.tell("timeupdate", { currentTime: 100 })
      // WebKit's version of a lost connection.
      fake.tell("timeupdate", { currentTime: 104, duration: 104.03 })
      fake.tell("ended", { ended: true, paused: true })
      yield* pass(100)
      expect(of("Ended")).toEqual([])
      expect(of("State").at(-1)).toMatchObject({ duration: 3600 })
      expect(fake.sources()).toHaveLength(2)
      fake.tell("timeupdate", { currentTime: 104, duration: 3600 })
      fake.tell("ended", { ended: true, paused: true })
      yield* pass(100)
      expect(of("Ended")).toHaveLength(1)
      expect(fake.sources()).toHaveLength(2)
    }).pipe(Effect.provide(fake.layer))
  })

  it.live("ends at once at its duration, or when that was never known", () => {
    const fake = rig()
    return Effect.gen(function* () {
      const player = yield* Player
      const { of } = yield* listen(player)
      for (const duration of [3600, Infinity]) {
        yield* player.load(track)
        yield* player.play
        fake.tell("timeupdate", { currentTime: 3000, duration })
        fake.tell("ended", { currentTime: 3600, duration: 3600, ended: true, paused: true })
        yield* pass(100)
      }
      expect(of("Ended")).toHaveLength(2)
      expect(fake.sources()).toHaveLength(2)
    }).pipe(Effect.provide(fake.layer))
  })
})
