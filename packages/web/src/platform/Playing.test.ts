import type { Playing } from "@podlist/domain"
import { afterEach, describe, expect, it, vi } from "vitest"
import fixture from "../../../domain/protocol/playing-device.json" with { type: "json" }
import { LiveConnection } from "../data/LiveConnection.ts"
import { initCoreWasm } from "./CoreWasm.ts"
import {
  createPlayingRules,
  PlayingClient,
  type PlayingEffect,
  type PlayingEvent,
  type PlayingNews,
  type PlayingView
} from "./Playing.ts"

const cases = fixture.cases as unknown as ReadonlyArray<{
  readonly name: string
  readonly steps: ReadonlyArray<{
    readonly at: number
    readonly event?: PlayingEvent
    readonly news?: PlayingNews
    readonly effects: ReadonlyArray<PlayingEffect>
    readonly requests: ReadonlyArray<unknown>
    /** Only the fields that matter here. */
    readonly view?: Partial<PlayingView>
  }>
}>

// Also run by `packages/core/tests/playing_device.rs`, Swift and Kotlin.
describe("the rules of the Playing Device in core.wasm", () => {
  it.each(cases)("$name", async ({ steps }) => {
    const { deviceId, instance } = fixture.device
    const rules = createPlayingRules(await initCoreWasm(), deviceId, instance)
    for (const [index, { at, event, news, effects, requests, view }] of steps.entries()) {
      const input = event ? { event } : news ? { news } : undefined
      if (!input) throw new Error(`step ${index} is neither an event nor news`)
      const actual = rules.step(at, input)
      expect(actual.effects, `step ${index}`).toEqual(effects)
      expect(actual.requests, `step ${index}`).toEqual(requests)
      for (const [key, expected] of Object.entries(view ?? {}))
        expect(actual.view[key as keyof PlayingView], `step ${index}: ${key}`).toEqual(expected)
    }
    rules.dispose()
  })
})

const item: Playing.Item = {
  episodeId: "e",
  playlistId: "default",
  position: 100,
  duration: 3600,
  speed: 1,
  sleep: null
} as Playing.Item

const nobody = { revision: 1, device: null, offer: null, recent: null, commands: 0 }
const mac = {
  id: "mac",
  name: "Mac",
  kind: "desktop",
  here: false,
  takeover: 5,
  state: "playing",
  reachable: true,
  item: { ...item, position: 500 },
  itemAgoMillis: 0,
  heardAgoMillis: 0,
  problem: null,
  handled: []
}

class Socket {
  static opened: Array<Socket> = []
  readonly url: URL
  onmessage: ((event: { data: string }) => void) | null = null
  onclose: (() => void) | null = null
  onerror: (() => void) | null = null
  constructor(url: URL) {
    this.url = url
    Socket.opened.push(this)
  }
  close() {
    this.onclose?.()
  }
  say(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) })
  }
}

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  Socket.opened = []
})

const connect = async (ask: (body: string) => Promise<Response>) => {
  vi.stubGlobal("WebSocket", Socket)
  const effects: Array<PlayingEffect> = []
  let view: PlayingView | undefined
  const client: PlayingClient = new PlayingClient({
    core: await initCoreWasm(),
    deviceId: "web",
    ask,
    host: {
      perform: (effect) => {
        effects.push(effect)
        if (effect._tag === "Prepare") client.send({ _tag: "Prepared", id: effect.id })
      },
      show: (next) => {
        view = next
      }
    }
  })
  const live = new LiveConnection(
    "https://pod.test",
    () => ({ state: 0, library: 0 }),
    vi.fn(),
    async () => ({ state: 0, library: 0 }),
    vi.fn(),
    client
  )
  live.start()
  const open = (status: unknown) => {
    Socket.opened.at(-1)?.say({ state: 1, library: 1, reset: false })
    Socket.opened.at(-1)?.say(status)
  }
  return { client, effects, live, open, shown: () => view }
}

describe("the playing client of a tab", () => {
  it("starts sound inside the click, then tells the server", async () => {
    const asked: Array<Playing.Request> = []
    const { client, effects, live, open } = await connect(async (body) => {
      asked.push(JSON.parse(body))
      return Response.json({
        _tag: "Taken",
        takeover: 7,
        item,
        exact: true,
        status: { ...nobody, revision: 2, device: { ...mac, id: "web", here: true, takeover: 7 } }
      })
    })
    const query = Socket.opened[0]?.url.searchParams
    expect(query?.get("protocol")).toBe("13")
    expect(query?.get("deviceId")).toBe("web")
    open({ _tag: "Playing", ...nobody })
    client.send({
      _tag: "Press",
      button: { _tag: "PlayEntry", item },
      canAsk: true,
      exact: false
    })
    expect(effects).toEqual([{ _tag: "Start", item, picked: true }])
    await vi.waitFor(() => {
      expect(asked).toHaveLength(1)
    })
    expect(asked[0]).toMatchObject({
      _tag: "Take",
      deviceId: "web",
      instance: query?.get("instance"),
      playing: true
    })
    live.stop()
    client.stop()
  })

  it("shows the other Device, and moves playback here from its exact place", async () => {
    const there = { ...item, position: 512.5 }
    const { client, effects, live, open, shown } = await connect(async () =>
      Response.json({
        _tag: "Taken",
        takeover: 7,
        item: there,
        exact: true,
        status: { ...nobody, revision: 3, device: { ...mac, id: "web", here: true, takeover: 7 } }
      })
    )
    const before = Date.now()
    open({ _tag: "Playing", ...nobody, revision: 2, device: mac })
    const bar = shown()?.bar
    if (bar?._tag !== "PlayingOn") throw new Error("nothing shown")
    expect(bar.device.name).toBe("Mac")
    // Milliseconds since the epoch, as a page needs it.
    expect(Math.abs(bar.device.asOf - before)).toBeLessThan(1_000)
    client.send({ _tag: "Choose", choice: "moveHere" })
    await vi.waitFor(() => {
      expect(effects.map((effect) => effect._tag)).toEqual(["Prepare", "Start"])
    })
    expect(effects[1]).toEqual({ _tag: "Start", item: there, picked: false })
    live.stop()
    client.stop()
  })

  it("hides everything on the rollback server", async () => {
    const { client, live, open, shown } = await connect(
      async () => new Response(JSON.stringify({ _tag: "PlayingNotAvailable" }), { status: 501 })
    )
    open({ _tag: "Playing", ...nobody, revision: 2, device: mac })
    expect(shown()?.available).toBe(true)
    client.send({ _tag: "Player", item, playing: true })
    await vi.waitFor(() => {
      expect(shown()?.available).toBe(false)
    })
    live.stop()
    client.stop()
  })

  it("comes back quickly, and at once when Play is pressed on a silent connection", async () => {
    vi.useFakeTimers()
    const { client, live, open } = await connect(async () => new Response(null, { status: 503 }))
    open({ _tag: "Playing", ...nobody })
    Socket.opened[0]?.close()
    await vi.advanceTimersByTimeAsync(1_000)
    expect(Socket.opened).toHaveLength(2)
    open({ _tag: "Playing", ...nobody })
    // Messages of a later version are no reason to hang up.
    Socket.opened[1]?.say({ _tag: "Later" })
    client.send({ _tag: "OnScreen", visible: true })
    expect(Socket.opened).toHaveLength(2)
    await vi.advanceTimersByTimeAsync(21_000)
    client.send({ _tag: "OnScreen", visible: true })
    expect(Socket.opened).toHaveLength(3)
    live.stop()
    client.stop()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(Socket.opened).toHaveLength(3)
  })
})
