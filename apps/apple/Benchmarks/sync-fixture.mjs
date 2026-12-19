import assert from "node:assert/strict"
import { setTimeout as delay } from "node:timers/promises"
import { once } from "node:events"
import { createServer } from "node:http"
import { startDemo } from "../../../packages/web/ui-flows/demo.mjs"

const size = Number(process.argv[2])
if (process.argv.length !== 3 || !Number.isSafeInteger(size) || size <= 0) {
  console.error("Usage: node apps/apple/Benchmarks/sync-fixture.mjs <episode-count>")
  process.exit(2)
}

const fixedDate = 1_790_000_000_000
const episodesPerFeed = 350
const feeds = Math.ceil(size / episodesPerFeed)
const subjects = [
  "The night sky",
  "Market prices",
  "River traffic",
  "Woodworking",
  "Railways",
  "Coastal weather"
]
const notes = [
  "This episode starts in the field and follows the question back to the people who work on it.",
  "The host asks how the methods changed over time, and which measurements the team still relies on.",
  "The conversation covers the tools, the records, and the details that are easy to miss on a first visit.",
  "The episode ends with a short reading list and a few questions for the next conversation."
]

function feedXML(feed, origin) {
  const first = feed * episodesPerFeed
  const end = Math.min(size, first + episodesPerFeed)
  const items = []
  for (let id = first; id < end; id++) {
    const subject = subjects[id % subjects.length]
    const published = new Date(
      fixedDate - Math.floor((id / size) * 10 * 365 * 86400) * 1000
    ).toUTCString()
    const duration = 180 + (((id % 4800) * 193) % 4800)
    const description =
      `Field notes on ${subject.toLowerCase()}, episode ${id + 1}. ` +
      (notes.join(" ") + " ").repeat(4)
    items.push(
      `<item><title>${subject} — Episode ${id + 1}</title><guid isPermaLink="false">bench-${id}</guid>` +
        `<pubDate>${published}</pubDate><description>${description}</description>` +
        `<enclosure url="${origin}/audio/${id}.mp3" length="1" type="audio/mpeg"/>` +
        `<itunes:duration>${duration}</itunes:duration></item>`
    )
  }
  return `<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>Synthetic Podcast ${feed + 1}</title>${items.join("")}</channel></rss>`
}

const feedServer = createServer((request, response) => {
  const feed = Number(request.url?.match(/^\/feed\/(\d+)\.xml$/)?.[1])
  if (!Number.isInteger(feed) || feed >= feeds) {
    response.writeHead(404).end()
    return
  }
  const etag = `"sync-fixture-${size}-${feed}"`
  if (request.headers["if-none-match"] === etag) {
    response.writeHead(304, { etag }).end()
    return
  }
  response.writeHead(200, { "content-type": "application/rss+xml", etag })
  response.end(feedXML(feed, `http://127.0.0.1:${feedServer.address().port}`))
})

const shutdown = new AbortController()
const stop = () => shutdown.abort()
process.on("SIGINT", stop)
process.on("SIGTERM", stop)
const stopping = once(shutdown.signal, "abort")

async function post(origin, path, body, attempt = 0) {
  const response = await fetch(origin + "/api" + path, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(body),
    signal: shutdown.signal
  })
  // Only retry failed local RSS fetches, never a write with unknown outcome.
  if (path === "/subscriptions" && response.status === 502 && attempt < 5) {
    const error = await response.json()
    if (error._tag !== "FeedFailed" || !/Transport error|Operation timed out/.test(error.message))
      throw new Error(JSON.stringify(error))
    await delay(500 * 2 ** attempt, undefined, { signal: shutdown.signal })
    return post(origin, path, body, attempt + 1)
  }
  if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`)
  return response.json()
}

let demo
try {
  feedServer.listen(0, "127.0.0.1")
  await once(feedServer, "listening")
  const feedOrigin = `http://127.0.0.1:${feedServer.address().port}`
  demo = await startDemo({ empty: true, host: "127.0.0.1" })
  const batchSize = 6
  for (let first = 0; first < feeds; first += batchSize) {
    await Promise.all(
      Array.from({ length: Math.min(batchSize, feeds - first) }, (_, offset) =>
        post(demo.base, "/subscriptions", { feedUrl: `${feedOrigin}/feed/${first + offset}.xml` })
      )
    )
  }

  const sort = "publishedDesc"
  const catalogue = await post(demo.base, "/reads/filter", {
    filter: {},
    sort,
    limit: null,
    pageSize: 6
  })
  assert.equal(catalogue.total, size, "Synthetic catalogue Episode count")
  const device = {
    id: "benchmark-fixture",
    name: "Benchmark fixture",
    kind: "pwa",
    registeredAt: fixedDate
  }
  await post(demo.base, "/devices", device)
  const saveView = (id, name, filter) => ({
    _tag: "SaveView",
    view: { id, name, filter, sort, limit: null }
  })
  const changes = [
    ...catalogue.items.map(({ id }) => ({ _tag: "SetStar", episodeId: id, starred: true })),
    saveView("bench-starred", "Starred", { starred: true }),
    saveView("bench-recent", "New this week", {
      published: { _tag: "Between", from: fixedDate - 604_800_000 + 1, to: null }
    }),
    saveView("bench-catalogue", "Benchmark Episodes", {})
  ]
  await post(demo.base, "/sync/push", {
    operations: changes.map((change, sequence) => ({
      id: `bench-${sequence}`,
      deviceId: device.id,
      sequence,
      recordedAt: fixedDate,
      change
    }))
  })
  console.log(demo.base)
  await stopping
} catch (error) {
  if (error !== shutdown.signal.reason) throw error
} finally {
  process.off("SIGINT", stop)
  process.off("SIGTERM", stop)
  demo?.stop()
  try {
    await demo?.stopped
  } finally {
    if (feedServer.listening) await new Promise((resolve) => feedServer.close(resolve))
  }
}
