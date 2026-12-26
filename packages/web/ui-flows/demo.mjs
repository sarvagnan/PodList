// Fixed demo data for UI flow runs: a local fixture host serves three made-up podcasts
// (feeds, artwork and a short silent audio file), and a PodList server with a fresh
// database subscribes to them and receives a fixed set of Playlists, Views and
// Positions. Nothing here reaches the internet.

import { spawn } from "node:child_process"
import { mkdtempSync, rmSync } from "node:fs"
import { createServer } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

const repo = fileURLToPath(new URL("../../..", import.meta.url))

const podcasts = [
  {
    slug: "deep-field",
    title: "Deep Field",
    author: "Ines Okafor",
    color: "#2b50c8",
    chapters: ["Cold open", "The question", "Field notes", "What we still don't know"],
    episodes: [
      ["The quiet edge of the solar system", 2712],
      ["Counting galaxies by hand", 3125],
      ["What the Voyager records were for", 2240],
      ["A telescope made of ice", 2954],
      ["Why the night sky is dark", 1860]
    ]
  },
  {
    slug: "slow-build",
    title: "Slow Build",
    author: "Marta Lindqvist",
    color: "#1d6b45",
    episodes: [
      ["Joinery without screws", 1985],
      ["The workshop as a notebook", 2410],
      ["Repairing a chair, twice", 1702],
      ["Tools that outlive us", 2633]
    ]
  },
  {
    slug: "market-hours",
    title: "Market Hours",
    author: "Dev Raman",
    // Exercise real truncation and an expansion beyond the former eight-line cap.
    description:
      "Market Hours follows the everyday choices behind the economy. Dev Raman visits markets, workshops, ports and kitchens to ask how prices take shape and what they mean for the people paying them. Each conversation starts with something familiar: a sack of rice, a shipping container, a sandwich or a queue outside a shop. From there we follow the decisions, habits and trade routes that connect one neighbourhood to the wider world. We hear from growers, shopkeepers, researchers and customers, leaving room for questions that do not have a simple answer. New conversations arrive each week, with field recordings and practical examples that make the numbers easier to understand. You do not need a background in economics to join us. Bring your curiosity and a question about the things you buy, sell, share or repair. At the end of every visit, we return to the people who helped us understand the story and ask what has changed for them. There is always another connection to explore. Thanks for listening to Market Hours.",
    color: "#8a5a10",
    episodes: [
      ["Who sets the price of rice?", 1534],
      ["The long life of a shipping container", 1748],
      ["Inflation, explained with sandwiches", 1322],
      ["When a currency disappears", 1911],
      ["The economics of queues", 1455],
      ["Lighthouses and public goods", 1609]
    ]
  }
]

const largePodcast = {
  slug: "long-list",
  title: "Long listening",
  author: "Fixture",
  color: "#2b50c8",
  episodes: Array.from({ length: 500 }, (_, i) => [
    `Long Episode ${String(i + 1).padStart(3, "0")}`,
    120
  ])
}

const artwork = (title, color) => {
  const initials = title
    .split(" ")
    .map((w) => w[0])
    .join("")
  return `<svg xmlns="http://www.w3.org/2000/svg" width="600" height="600" viewBox="0 0 600 600"><rect width="600" height="600" fill="${color}"/><text x="300" y="340" font-family="Helvetica, Arial, sans-serif" font-size="200" font-weight="700" fill="#fff" text-anchor="middle">${initials}</text></svg>`
}

/**
 * Silent MP3 as long as the Episode claims to be: MPEG-2 Layer III frames at 8 kbps,
 * 16 kHz mono, each 36 bytes for 36 ms, with zeroed side info (silence). Positions and
 * seeking then behave as they would with the real audio.
 */
export const silentMp3 = (seconds) => {
  const frame = Buffer.alloc(36)
  frame.set([0xff, 0xf3, 0x18, 0xc0])
  const count = Math.ceil(seconds / 0.036)
  const buffer = Buffer.alloc(count * 36)
  for (let i = 0; i < count; i++) frame.copy(buffer, i * 36)
  return buffer
}
const audioCache = new Map()
const audioFor = (seconds) => {
  if (!audioCache.has(seconds)) audioCache.set(seconds, silentMp3(seconds))
  return audioCache.get(seconds)
}

const day = 86_400_000
/** Visual demos keep a fixed date; e2e uses its run date so relative Views keep matching. */
export const demoNow = Number(process.env.PODLIST_TEST_DEMO_NOW) || Date.UTC(2026, 10, 6, 9, 0)

const feed = (origin, podcast) => {
  const items = podcast.episodes
    .map(([title, duration], i) => {
      const published = new Date(demoNow - (i * 3 + (podcast.slug.length % 3)) * day).toUTCString()
      return `<item><title>${title}</title><guid>${podcast.slug}-${i}</guid><pubDate>${published}</pubDate><description>${title}. An episode of ${podcast.title}.</description><enclosure url="${origin}/audio/${podcast.slug}/${i}.mp3" type="audio/mpeg" length="${audioFor(duration).length}"/><itunes:duration>${duration}</itunes:duration>${podcast.chapters ? `<podcast:chapters url="${origin}/chapters/${podcast.slug}/${i}.json" type="application/json+chapters"/>` : ""}</item>`
    })
    .join("")
  return `<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd" xmlns:podcast="https://podcastindex.org/namespace/1.0"><channel><title>${podcast.title}</title><itunes:author>${podcast.author}</itunes:author><description>${podcast.description ?? `${podcast.title} by ${podcast.author}.`}</description><itunes:image href="${origin}/art/${podcast.slug}.svg"/>${items}</channel></rss>`
}

const listen = (server) =>
  new Promise((resolve) => server.listen(0, "127.0.0.1", () => resolve(server.address().port)))

// One short ID3v2.4 CHAP frame with a UTF-8 title and a zero start.
const fixtureId3 = () => {
  const frame = (id, body) =>
    Buffer.concat([Buffer.from(id), Buffer.from([0, 0, 0, body.length, 0, 0]), body])
  const title = frame(
    "TIT2",
    Buffer.concat([Buffer.from([3]), Buffer.from("From downloaded audio")])
  )
  const chapter = frame("CHAP", Buffer.concat([Buffer.from("intro\0"), Buffer.alloc(16), title]))
  return Buffer.concat([
    Buffer.from("ID3"),
    Buffer.from([4, 0, 0, 0, 0, 0, chapter.length]),
    chapter
  ])
}

export const startFixtures = async (id3) => {
  const server = createServer((req, res) => {
    const path = new URL(req.url, "http://x").pathname
    const podcast = [...podcasts, largePodcast].find((p) => path === `/feeds/${p.slug}.xml`)
    if (podcast) {
      res.writeHead(200, { "content-type": "application/rss+xml" })
      return res.end(feed(origin, podcast))
    }
    // Search stands in for the iTunes Search API, so Add podcasts finds the fixture feeds.
    if (path === "/search") {
      const term = (new URL(req.url, "http://x").searchParams.get("term") ?? "").toLowerCase()
      const results = podcasts
        .filter((p) => `${p.title} ${p.author}`.toLowerCase().includes(term))
        .map((p) => ({
          collectionName: p.title,
          artistName: p.author,
          feedUrl: `${origin}/feeds/${p.slug}.xml`,
          artworkUrl600: `${origin}/art/${p.slug}.svg`
        }))
      res.writeHead(200, { "content-type": "application/json" })
      return res.end(JSON.stringify({ resultCount: results.length, results }))
    }
    const art = [...podcasts, largePodcast].find((p) => path === `/art/${p.slug}.svg`)
    if (art) {
      res.writeHead(200, { "content-type": "image/svg+xml", "cache-control": "max-age=3600" })
      return res.end(artwork(art.title, art.color))
    }
    const chapterFile = path.match(/^\/chapters\/([a-z-]+)\/(\d+)\.json$/)
    const chaptered =
      chapterFile && [...podcasts, largePodcast].find((p) => p.slug === chapterFile[1])
    const chapteredEpisode = chaptered?.episodes[Number(chapterFile?.[2])]
    if (chaptered?.chapters && chapteredEpisode) {
      // Chapters spread evenly over the Episode (Podcasting 2.0 JSON chapters).
      const step = chapteredEpisode[1] / chaptered.chapters.length
      res.writeHead(200, { "content-type": "application/json+chapters" })
      return res.end(
        JSON.stringify({
          version: "1.2.0",
          chapters: chaptered.chapters.map((title, i) => ({
            startTime: Math.round(i * step),
            title
          }))
        })
      )
    }
    const audio = path.match(/^\/audio\/([a-z-]+)\/(\d+)\.mp3$/)
    const episode =
      audio &&
      [...podcasts, largePodcast].find((p) => p.slug === audio[1])?.episodes[Number(audio[2])]
    if (episode) {
      const audioBytes = audioFor(episode[1])
      const bytes =
        id3 && audio[1] === "slow-build" && audio[2] === "0"
          ? Buffer.concat([fixtureId3(), audioBytes])
          : audioBytes
      const range = req.headers.range?.match(/^bytes=(\d+)-(\d*)$/)
      const start = range ? Number(range[1]) : 0
      const end = range?.[2] ? Math.min(Number(range[2]), bytes.length - 1) : bytes.length - 1
      res.writeHead(range ? 206 : 200, {
        "content-type": "audio/mpeg",
        "content-length": end - start + 1,
        "accept-ranges": "bytes",
        ...(range ? { "content-range": `bytes ${start}-${end}/${bytes.length}` } : {})
      })
      return res.end(bytes.subarray(start, end + 1))
    }
    res.writeHead(404).end()
  })
  const port = await listen(server)
  const origin = `http://127.0.0.1:${port}`
  return {
    origin,
    close: () =>
      new Promise((resolve) => {
        server.close(resolve)
        server.closeAllConnections()
      })
  }
}

const freePort = async () => {
  const probe = createServer()
  const port = await listen(probe)
  await new Promise((resolve) => probe.close(resolve))
  return port
}

const waitFor = async (url) => {
  for (let i = 0; i < 100; i++) {
    try {
      if ((await fetch(url)).ok) return
    } catch {}
    await new Promise((r) => setTimeout(r, 100))
  }
  throw new Error(`Server did not start at ${url}`)
}

/** Starts the fixture host and a seeded PodList server; returns its URL and a stop function. */
/** A demo server; `{ empty: true }` skips the seed, for first-run tests. */
export const startDemo = async ({
  empty = false,
  large = false,
  largeSidebar = false,
  id3 = false,
  host,
  port: requestedPort
} = {}) => {
  const fixtures = await startFixtures(id3)
  const dir = mkdtempSync(join(tmpdir(), "podlist-demo-"))
  const port = requestedPort ?? (await freePort())
  const base = `http://${host ?? "127.0.0.1"}:${port}`
  const server = spawn(process.execPath, [join(repo, "packages/web/ui-flows/demo-server.mjs")], {
    env: {
      // No Podcast Index keys: search goes to the fixture host below.
      ...Object.fromEntries(
        Object.entries(process.env).filter(([name]) => !name.startsWith("PODCASTINDEX_"))
      ),
      NODE_COMPILE_CACHE: join(tmpdir(), "podlist-demo-compile-cache"),
      ...(host === undefined ? {} : { HOST: host }),
      PORT: String(port),
      DATABASE_PATH: join(dir, "podlist.db"),
      BACKUP_DIR: join(dir, "backups"),
      WEB_ROOT: process.env.PODLIST_TEST_WEB_ROOT ?? join(repo, "packages/web/dist"),
      // Search finds the fixture feeds, never the real directories.
      ITUNES_SEARCH_URL: `${fixtures.origin}/search`
    },
    stdio: ["ignore", "pipe", "pipe", "ipc"]
  })
  const loaded = new Promise((resolve, reject) => {
    const failed = (code, signal) => {
      reject(new Error(`Demo server exited during module loading (${code}, ${signal})`))
    }
    server.once("error", reject)
    server.once("exit", failed)
    server.once("message", (message) => {
      if (message?.type !== "podlist-demo-loaded") {
        reject(new Error("Unexpected demo server startup message"))
        return
      }
      server.removeListener("error", reject)
      server.removeListener("exit", failed)
      resolve()
    })
  })
  let startupOutput = ""
  for (const stream of [server.stdout, server.stderr]) {
    stream.on("data", (data) => {
      startupOutput = (startupOutput + data.toString()).slice(-8000)
    })
  }
  let resolveStopped
  let rejectStopped
  const stopped = new Promise((resolve, reject) => {
    resolveStopped = resolve
    rejectStopped = reject
  })
  let stopping = false
  const stop = () => {
    if (stopping) return
    stopping = true
    // Do not block browser teardown on its own live sockets, or cut in-flight
    // route.fetch handlers short. Delete fixture data only after its writer exits.
    const exited =
      server.exitCode === null && server.signalCode === null
        ? new Promise((resolve) => {
            server.once("close", resolve)
            server.kill()
          })
        : Promise.resolve()
    void exited
      .then(() => fixtures.close())
      .then(() => {
        rmSync(dir, { recursive: true, force: true })
      })
      .then(resolveStopped, rejectStopped)
  }
  try {
    await loaded
    await waitFor(`${base}/api/health`)
    if (!empty) await seed(base, fixtures.origin, large, largeSidebar)
  } catch (error) {
    const startupStatus = `exit=${server.exitCode}, signal=${server.signalCode}`
    stop()
    await stopped
    throw new Error(`${error.message} (${startupStatus})\n${startupOutput}`, { cause: error })
  }
  return { base, stop, stopped, fixtures: fixtures.origin }
}

const post = async (base, path, body) => {
  const response = await fetch(`${base}/api${path}`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body)
  })
  if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`)
  return response.json()
}

export const seed = async (base, origin, large, largeSidebar) => {
  const subscriptions = []
  for (const podcast of large ? [...podcasts, largePodcast] : podcasts) {
    subscriptions.push(
      await post(base, "/subscriptions", { feedUrl: `${origin}/feeds/${podcast.slug}.xml` })
    )
  }
  const page = await (await fetch(`${base}/api/library/changes?since=0&limit=1000`)).json()
  const episodesOf = (podcastIndex) =>
    page.episodes
      .filter((e) => e.subscriptionId === subscriptions[podcastIndex].id)
      .sort((a, b) => b.published - a.published)
      .map((e) => e.id)
  const [field, build, market] = [episodesOf(0), episodesOf(1), episodesOf(2)]

  const device = { id: "demo-seed", name: "Demo seed", kind: "pwa", registeredAt: demoNow }
  await post(base, "/devices", device)
  const changes = [
    ...(large
      ? [
          {
            _tag: "CreatePlaylist",
            playlistId: "large",
            name: "Long listening",
            clearOnPlayed: false
          },
          ...episodesOf(3).map((episodeId) => ({
            _tag: "AddEntry",
            playlistId: "large",
            episodeId,
            placement: "last"
          }))
        ]
      : []),
    ...[field[0], market[1], build[0], field[2]].map((episodeId) => ({
      _tag: "AddEntry",
      playlistId: "default",
      episodeId,
      placement: "last"
    })),
    { _tag: "SetCursor", playlistId: "default", episodeId: market[1] },
    {
      _tag: "ReportPosition",
      playlistId: "default",
      episodeId: market[1],
      position: 754,
      listenedAt: demoNow
    },
    { _tag: "CreatePlaylist", playlistId: "commute", name: "Commute", clearOnPlayed: true },
    ...[market[0], market[2], market[3]].map((episodeId) => ({
      _tag: "AddEntry",
      playlistId: "commute",
      episodeId,
      placement: "last"
    })),
    { _tag: "SetCursor", playlistId: "commute", episodeId: market[0] },
    {
      _tag: "ReportPosition",
      playlistId: "commute",
      episodeId: market[0],
      position: 1320,
      listenedAt: demoNow
    },
    { _tag: "CreatePlaylist", playlistId: "workshop", name: "Workshop", clearOnPlayed: false },
    ...[build[1], build[2]].map((episodeId) => ({
      _tag: "AddEntry",
      playlistId: "workshop",
      episodeId,
      placement: "last"
    })),
    { _tag: "MarkPlayed", episodeId: field[1], source: { _tag: "User" } },
    { _tag: "SetStar", episodeId: field[3], starred: true },
    {
      _tag: "SaveView",
      view: {
        id: "new-this-week",
        name: "New this week",
        filter: { published: { _tag: "LastDays", days: 7 }, played: "unplayed" },
        sort: "publishedDesc",
        limit: null
      }
    },
    {
      _tag: "SaveView",
      view: {
        id: "short",
        name: "Under 30 minutes",
        filter: { maxDuration: 1800 },
        sort: "durationAsc",
        limit: null
      }
    },
    {
      _tag: "SaveView",
      view: {
        id: "starred",
        name: "Starred",
        filter: { starred: true },
        sort: "publishedDesc",
        limit: null
      }
    }
  ]
  if (largeSidebar) {
    // The baseline has three Views and three Playlists. Use a separate demo
    // instance for the Mac sidebar captures so the other tours keep their seed.
    for (let index = 4; index <= 30; index++) {
      const number = String(index).padStart(2, "0")
      changes.push(
        {
          _tag: "SaveView",
          view: {
            id: `tour-view-${number}`,
            name: `Tour View ${number}`,
            filter: { maxDuration: index * 60 },
            sort: "publishedDesc",
            limit: null
          }
        },
        {
          _tag: "CreatePlaylist",
          playlistId: `tour-playlist-${number}`,
          name: `Tour Playlist ${number}`,
          clearOnPlayed: false
        }
      )
    }
  }
  await post(base, "/sync/push", {
    operations: changes.map((change, sequence) => ({
      id: `demo-${sequence}`,
      deviceId: device.id,
      sequence,
      recordedAt: demoNow,
      change
    }))
  })
}

// `node ui-flows/demo.mjs` runs the demo server until interrupted, for manual looks.
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const demo = await startDemo()
  console.log(`PodList demo at ${demo.base}`)
  process.on("SIGINT", async () => {
    demo.stop()
    await demo.stopped
    process.exit(0)
  })
}
