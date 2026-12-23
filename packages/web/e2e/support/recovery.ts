import { cpSync, mkdtempSync, readdirSync, realpathSync, renameSync, rmSync } from "node:fs"
import { createServer, type ServerResponse } from "node:http"
import type { AddressInfo } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { Protocol } from "@podlist/domain"
import { expect, type Page } from "@playwright/test"
// @ts-expect-error: shared fixture helper
import { startDemo } from "../../ui-flows/demo.mjs"

// A podcast host whose audio can stall, drop or disappear, and a PodList server that is
// subscribed to it. Shared by the browser and Electron recovery tests. All of it is local.

export const seconds = 120
const frame = Buffer.alloc(288)
frame.set([0xff, 0xf3, 0x88, 0xc0])
/** Silent MP3 at 64 kbps (MPEG-2 Layer III, 16 kHz mono): 8,000 bytes a second. */
const frames = Math.ceil(seconds / 0.036)
const audio = Buffer.concat(Array.from({ length: frames }, () => frame))
/** Half of that, behind a header that still claims all of it. */
const misdeclared = (() => {
  const header = Buffer.from(frame)
  // MPEG-2 mono keeps this 13 bytes after the frame header's start: frames and bytes follow.
  header.write("Info", 13)
  header.writeUInt32BE(3, 17)
  header.writeUInt32BE(frames, 21)
  header.writeUInt32BE(audio.length, 25)
  return Buffer.concat([header, audio.subarray(0, audio.length / 2)])
})()
/** Bytes from here on are held back by a fault: six seconds in. */
const cut = 48_000

export const titles = ["First signal", "Second signal"] as const

/** `stall` keeps connections open but silent after the cut; `offline` closes every one, and
 * `mute` never answers the browser, only the PodList server. */
export type Fault = "ok" | "stall" | "offline" | "mute"

const startHost = async (bytes: Buffer) => {
  let fault: Fault = "ok"
  /** Stalled responses, with what they still owe. */
  const held = new Map<ServerResponse, Buffer>()
  const requests: Array<{ readonly direct: boolean; readonly path: string }> = []
  const server = createServer((request, response) => {
    const path = new URL(request.url ?? "/", "http://host").pathname
    if (path === "/feed.xml") {
      response.writeHead(200, { "content-type": "application/rss+xml" })
      response.end(feed())
      return
    }
    const known = /^\/(\d)(?:-new)?\.mp3$/.test(path)
    if (!known) {
      response.writeHead(404).end()
      return
    }
    // The PodList server asks too: for its proxy, Chapters and durations.
    const direct = /Mozilla/.test(request.headers["user-agent"] ?? "")
    requests.push({ direct, path })
    if (fault === "offline") {
      request.socket.destroy()
      return
    }
    if (fault === "mute" && direct) return
    sendAudio(request.headers.range, response)
  })
  const sendAudio = (range: string | undefined, response: ServerResponse) => {
    const asked = /^bytes=(\d+)-(\d*)$/.exec(range ?? "")
    const start = Number(asked?.[1] ?? 0)
    const end = asked?.[2] ? Math.min(Number(asked[2]), bytes.length - 1) : bytes.length - 1
    response.writeHead(asked ? 206 : 200, {
      "content-type": "audio/mpeg",
      "content-length": end - start + 1,
      "accept-ranges": "bytes",
      "access-control-allow-origin": "*",
      ...(asked ? { "content-range": `bytes ${start}-${end}/${bytes.length}` } : {})
    })
    if (fault !== "stall" || end < cut) {
      response.end(bytes.subarray(start, end + 1))
      return
    }
    if (start < cut) response.write(bytes.subarray(start, cut))
    else response.flushHeaders()
    held.set(response, bytes.subarray(Math.max(start, cut), end + 1))
    response.once("close", () => held.delete(response))
  }
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve))
  const origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`
  let replaced = false
  const feed = () => {
    const items = titles
      .map((title, index) => {
        const url = `${origin}/${index}${replaced && index === 0 ? "-new" : ""}.mp3`
        const date = new Date(Date.now() - (index + 1) * 86_400_000).toUTCString()
        return `<item><title>${title}</title><guid>signal-${index}</guid><pubDate>${date}</pubDate><enclosure url="${url}" type="audio/mpeg" length="${bytes.length}"/><itunes:duration>${seconds}</itunes:duration></item>`
      })
      .join("")
    return `<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>Signal Test</title><description>Local recovery fixture.</description>${items}</channel></rss>`
  }
  return {
    origin,
    requests,
    /** For new requests. Stalled ones stay so. */
    set: (next: Fault) => {
      fault = next
    },
    /** Stalled connections send the rest after all. */
    release: () => {
      fault = "ok"
      for (const [response, owed] of held) response.end(owed)
    },
    /** Stalled connections are lost. */
    drop: (next: Fault) => {
      fault = next
      for (const response of held.keys()) response.destroy()
    },
    replaceFirstAudio: () => {
      replaced = true
    },
    close: () =>
      new Promise<void>((resolve) => {
        server.close(() => resolve())
        server.closeAllConnections()
      })
  }
}

interface Operation {
  readonly change: {
    readonly _tag: string
    readonly episodeId?: string
    readonly position?: number
    readonly listening?: ReadonlyArray<{ readonly seconds: number }>
    readonly amounts?: ReadonlyArray<{ readonly seconds: number }>
  }
}

export interface RigOptions {
  /** Audio settings that need Web Audio. */
  readonly effects?: boolean
  /** Audio that is half as long as its own header says. */
  readonly misdeclared?: boolean
}

export interface Rig {
  /** This rig's copy of the built app. */
  readonly root: string
  readonly host: Awaited<ReturnType<typeof startHost>>
  readonly base: string
  readonly episodes: ReadonlyArray<string>
  /** Takes a built file away, or puts it back: how WASM or a worklet is unavailable in
   * every engine, also where Playwright can't intercept its request. */
  readonly hide: (part: "core" | "effects-worklet") => () => void
  /** What the server stored: Played marks and seconds listened. */
  readonly log: () => Promise<{ played: ReadonlyArray<string>; listened: number }>
  readonly refresh: () => Promise<void>
  readonly close: () => Promise<void>
}

/** `build` is the web app to serve; it is copied, so that a test can take files away. */
export const startRig = async (build: string, options: RigOptions = {}): Promise<Rig> => {
  const host = await startHost(options.misdeclared ? misdeclared : audio)
  const root = join(realpathSync(mkdtempSync(join(tmpdir(), "podlist-recovery-"))), "web")
  cpSync(build, root, { recursive: true })
  const before = process.env.PODLIST_TEST_WEB_ROOT
  process.env.PODLIST_TEST_WEB_ROOT = root
  const demo = (await startDemo({ empty: true })) as {
    base: string
    stop: () => void
    stopped: Promise<void>
  }
  if (before === undefined) delete process.env.PODLIST_TEST_WEB_ROOT
  else process.env.PODLIST_TEST_WEB_ROOT = before
  const api = async (path: string, body?: unknown) => {
    const response = await fetch(`${demo.base}/api${path}`, {
      headers: {
        "content-type": "application/json",
        // Older versions are told less, such as nothing about listening.
        [Protocol.versionHeader]: String(Protocol.version)
      },
      ...(body === undefined ? {} : { method: "POST", body: JSON.stringify(body) })
    }).catch((error: unknown) => {
      throw new Error(`${path} got no answer`, { cause: error })
    })
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`)
    return response.json()
  }
  const close = async () => {
    demo.stop()
    await demo.stopped
    await host.close()
    rmSync(join(root, ".."), { recursive: true, force: true })
  }
  const seed = async () => {
    const subscription = (await api("/subscriptions", { feedUrl: `${host.origin}/feed.xml` })) as {
      id: string
    }
    const page = (await api("/library/changes?since=0&limit=100")) as {
      episodes: ReadonlyArray<{ id: string; published: number }>
    }
    const episodes = page.episodes.toSorted((a, b) => b.published - a.published).map((e) => e.id)
    const now = Date.now()
    await api("/devices", { id: "seed", name: "Seed", kind: "pwa", registeredAt: now })
    const changes = [
      ...episodes.map((episodeId) => ({
        _tag: "AddEntry",
        playlistId: "default",
        episodeId,
        placement: "last"
      })),
      { _tag: "SetCursor", playlistId: "default", episodeId: episodes[0] },
      ...(options.effects
        ? [{ _tag: "SetAudioSettings", subscriptionId: null, settings: { normalizeVolume: true } }]
        : [])
    ]
    // Asked from the start of the log, the server sends a snapshot instead of operations.
    const { cursor } = (await api("/sync/push", {
      operations: changes.map((change, sequence) => ({
        id: `seed-${sequence}`,
        deviceId: "seed",
        sequence,
        recordedAt: now,
        change
      }))
    })) as { cursor: number }
    return { subscription, episodes, cursor }
  }
  const { subscription, episodes, cursor } = await seed().catch(async (error: unknown) => {
    await close()
    throw error
  })
  return {
    root,
    host,
    base: demo.base,
    episodes,
    hide: (part) => {
      const assets = join(root, "assets")
      const names = readdirSync(assets).filter((name) =>
        new RegExp(`^${part}-[\\w-]+\\.(?:wasm|js)`).test(name)
      )
      if (names.length === 0) throw new Error(`The build has no ${part}`)
      for (const name of names) renameSync(join(assets, name), join(root, name))
      return () => {
        for (const name of names) renameSync(join(root, name), join(assets, name))
      }
    },
    log: async () => {
      const { operations } = (await api(`/sync/pull?since=${cursor}`)) as {
        operations: ReadonlyArray<Operation>
      }
      const all = operations.map((operation) => operation.change)
      return {
        played: all.flatMap((c) => (c._tag === "MarkPlayed" && c.episodeId ? [c.episodeId] : [])),
        listened: all
          .flatMap((c) => c.listening ?? c.amounts ?? [])
          .reduce((total, amount) => total + amount.seconds, 0)
      }
    },
    refresh: async () => {
      await api(`/subscriptions/${subscription.id}/refresh?force=true`, {})
    },
    close
  }
}

interface Heard {
  /** The one element with audio, or null while the player has let go of it. */
  readonly at: number | null
  readonly paused: boolean
  /** Elements that would sound now: never more than one. */
  readonly sounding: number
  readonly opened: number
  /** Seconds the audio really moved, whichever element played it. */
  readonly moved: number
  readonly rate: number
}

declare global {
  interface Window {
    testAudio?: { readonly elements: Array<HTMLAudioElement>; moved: number; most: number }
  }
}

/** Keeps every `<audio>` element the app makes, before the app starts. */
export const watchAudio = () => {
  const watch = { elements: [] as Array<HTMLAudioElement>, moved: 0, most: 0 }
  const Native = window.Audio
  window.testAudio = watch
  window.Audio = function (src?: string) {
    const element = new Native(src)
    let last: number | null = null
    const jump = () => {
      last = null
    }
    for (const name of ["seeking", "emptied"]) element.addEventListener(name, jump)
    element.addEventListener("timeupdate", () => {
      if (element.seeking) return
      const now = element.currentTime
      if (last !== null && now > last && now - last < 2) watch.moved += now - last
      last = now
      const sounding = watch.elements.filter((e) => e.hasAttribute("src") && !e.paused).length
      watch.most = Math.max(watch.most, sounding)
    })
    watch.elements.push(element)
    return element
  } as unknown as typeof Audio
}

export const heard = (page: Page): Promise<Heard> =>
  page.evaluate(() => {
    const watch = window.testAudio
    if (!watch) throw new Error("watchAudio didn't run before the app")
    const open = watch.elements.filter((element) => element.hasAttribute("src"))
    const element = open.at(-1)
    return {
      at: element ? element.currentTime : null,
      paused: element?.paused ?? true,
      sounding: watch.most,
      opened: watch.elements.length,
      moved: watch.moved,
      rate: element?.playbackRate ?? 0
    }
  })

export const player = (page: Page) => page.getByRole("region", { name: "Now playing" })

export const pressPlay = (page: Page) =>
  player(page).getByRole("button", { name: "Play", exact: true }).click()

export const pressPause = (page: Page) =>
  player(page).getByRole("button", { name: "Pause", exact: true }).click()

/** Waits until the audio passes `position`. */
export const reaches = async (page: Page, position: number, timeout = 15_000) => {
  await expect
    .poll(async () => (await heard(page)).at ?? 0, { timeout, intervals: [200] })
    .toBeGreaterThan(position)
}

/** Nothing was counted, finished or sounding twice. */
export const expectNoDuplicates = async (
  page: Page,
  rig: Rig,
  played: ReadonlyArray<string> = []
) => {
  const { moved, sounding } = await heard(page)
  expect(sounding).toBeLessThanOrEqual(1)
  // The log reaches the server after the report, later on a busy machine.
  await expect
    .poll(async () => (await rig.log()).listened, { timeout: 30_000 })
    .toBeGreaterThan(moved - 2)
  const log = await rig.log()
  expect(log.listened).toBeLessThan(moved + 2)
  expect(log.played).toEqual(played)
}
