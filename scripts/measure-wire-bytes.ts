#!/usr/bin/env node
/**
 * Reproducible Wire-Byte Benchmark for PodList Server.
 *
 * Boots the real PodList HTTP server (`packages/server/src/main.ts`) on localhost with a
 * realistic seeded SQLite database and local mock upstream servers (artwork, iTunes directory,
 * ID3 MP3 audio), then measures actual TCP socket wire bytes (`bytesWritten + bytesRead`) across
 * representative workloads without automatic client decompression.
 *
 * Usage:
 *   node scripts/measure-wire-bytes.ts
 *   node scripts/measure-wire-bytes.ts --no-compression
 *   node scripts/measure-wire-bytes.ts --json
 */

import { spawn } from "node:child_process"
import { existsSync, mkdtempSync, readdirSync, rmSync, statSync } from "node:fs"
import { createServer as createHttpServer, request as httpRequest, type Server } from "node:http"
import { createServer as createNetServer } from "node:net"
import { tmpdir } from "node:os"
import { join, relative, resolve } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { deflateSync, gzipSync } from "node:zlib"

type ProfileName = "baseline" | "gzip" | "br"

interface Profile {
  readonly name: ProfileName
  readonly label: string
  readonly acceptEncoding?: string
  readonly compressRequestBody: boolean
}

interface WireMeasurement {
  readonly txBytes: number
  readonly rxBytes: number
  readonly totalBytes: number
  readonly bodyBytes: number
  readonly status: number
  readonly contentEncoding: string | undefined
  readonly contentType: string | undefined
  readonly etag: string | undefined
}

interface RowResult {
  readonly category: string
  readonly workload: string
  readonly bytes: Record<ProfileName, number>
  readonly encoding: Partial<Record<ProfileName, string>>
}

const args = new Set(process.argv.slice(2))
const noCompressionOnly = args.has("--no-compression")
const jsonOutput = args.has("--json")

const profiles: ReadonlyArray<Profile> = noCompressionOnly
  ? [{ name: "baseline", label: "Baseline (uncompressed)", compressRequestBody: false }]
  : [
      { name: "baseline", label: "Baseline", compressRequestBody: false },
      { name: "gzip", label: "gzip", acceptEncoding: "gzip", compressRequestBody: true },
      { name: "br", label: "br", acceptEncoding: "br", compressRequestBody: true }
    ]

const repoRoot = resolve(import.meta.dirname, "..")
const serverEntry = join(repoRoot, "packages/web/ui-flows/demo-server.mjs")
const webDistDir = join(repoRoot, "packages/web/dist")
const hasWebDist = existsSync(join(webDistDir, "index.html"))

// ---------------------------------------------------------------------------
// Deterministic realistic fixtures (pure Node built-ins, zero external deps)
// ---------------------------------------------------------------------------

const crcTable = (() => {
  const table = new Uint32Array(256)
  for (let i = 0; i < 256; i++) {
    let c = i
    for (let k = 0; k < 8; k++) c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
    table[i] = c >>> 0
  }
  return table
})()

const crc32 = (buf: Uint8Array): number => {
  let c = 0xffffffff
  for (let i = 0; i < buf.length; i++) {
    c = crcTable[(c ^ buf[i]!) & 0xff]! ^ (c >>> 8)
  }
  return (c ^ 0xffffffff) >>> 0
}

const pngChunk = (type: string, data: Uint8Array): Buffer => {
  const header = Buffer.alloc(8)
  header.writeUInt32BE(data.byteLength, 0)
  header.write(type, 4, 4, "ascii")
  const body = Buffer.concat([header.subarray(4), data])
  const crc = Buffer.alloc(4)
  crc.writeUInt32BE(crc32(body), 0)
  return Buffer.concat([header, data, crc])
}

/** Generates a genuine high-detail RGB PNG (like real podcast cover art) using node:zlib. */
const generateArtworkPng = (width: number, height: number, seedInit: number): Buffer => {
  const stride = width * 3 + 1
  const raw = Buffer.alloc(stride * height)
  let seed = seedInit >>> 0
  for (let y = 0; y < height; y++) {
    const rowStart = y * stride
    raw[rowStart] = 0 // filter: None
    const gy = (y / height) * 255
    for (let x = 0; x < width; x++) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
      const noise = (seed >>> 26) & 0x3f // textured detail so WebP/PNG is realistic
      const gx = (x / width) * 255
      const ring = Math.sin(Math.hypot(x - width / 2, y - height / 2) / 14) * 45 + 45
      const off = rowStart + 1 + x * 3
      raw[off] = Math.min(255, Math.floor((gx * 0.6 + ring + noise) % 256))
      raw[off + 1] = Math.min(255, Math.floor((gy * 0.6 + ring * 0.7 + noise) % 256))
      raw[off + 2] = Math.min(255, Math.floor(((gx + gy) * 0.3 + 90 + noise) % 256))
    }
  }
  const ihdr = Buffer.alloc(13)
  ihdr.writeUInt32BE(width, 0)
  ihdr.writeUInt32BE(height, 4)
  ihdr[8] = 8 // bit depth
  ihdr[9] = 2 // RGB
  const idat = deflateSync(raw, { level: 6 })
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", idat),
    pngChunk("IEND", Buffer.alloc(0))
  ])
}

const syncsafeBytes = (value: number): Buffer =>
  Buffer.from([(value >>> 21) & 0x7f, (value >>> 14) & 0x7f, (value >>> 7) & 0x7f, value & 0x7f])

const id3v23Frame = (id: string, body: Buffer): Buffer => {
  const header = Buffer.alloc(10)
  header.write(id, 0, 4, "ascii")
  header.writeUInt32BE(body.byteLength, 4)
  return Buffer.concat([header, body])
}

const id3ChapFrame = (id: string, startMs: number, endMs: number, title: string): Buffer => {
  const tit2Body = Buffer.concat([Buffer.from([3]), Buffer.from(title, "utf8")])
  const tit2 = id3v23Frame("TIT2", tit2Body)
  const meta = Buffer.alloc(id.length + 1 + 16)
  meta.write(id, 0, "ascii")
  meta[id.length] = 0
  meta.writeUInt32BE(startMs, id.length + 1)
  meta.writeUInt32BE(endMs, id.length + 5)
  meta.writeUInt32BE(0xffffffff, id.length + 9)
  meta.writeUInt32BE(0xffffffff, id.length + 13)
  return id3v23Frame("CHAP", Buffer.concat([meta, tit2]))
}

/** Generates a realistic 1 MiB MP3 starting with a ~20 KiB ID3v2.3 tag containing 4 CHAP frames. */
const generateId3Mp3 = (): Buffer => {
  const chapters = [
    id3ChapFrame("ch0", 0, 300_000, "Introduction and Weekly Roundup"),
    id3ChapFrame("ch1", 300_000, 1_200_000, "HTTP Compression and Framing Deep Dive"),
    id3ChapFrame("ch2", 1_200_000, 2_100_000, "Benchmarking Real Wire Traffic"),
    id3ChapFrame("ch3", 2_100_000, 2_700_000, "Listener Questions and Wrap-Up")
  ]
  const padding = Buffer.alloc(16 * 1024, 0)
  const tagBody = Buffer.concat([...chapters, padding])
  const id3Header = Buffer.concat([
    Buffer.from("ID3", "ascii"),
    Buffer.from([3, 0, 0]),
    syncsafeBytes(tagBody.byteLength)
  ])
  const audioFrames = Buffer.alloc(1024 * 1024, 0xff)
  return Buffer.concat([id3Header, tagBody, audioFrames])
}

const podcastNames = [
  "Distributed Systems Weekly",
  "Compilers and Runtimes",
  "Self-Hosted Radio",
  "Storage Engine Diaries",
  "Type Theory Coffee Hour",
  "Packet Capture Podcast",
  "Local-First Builders",
  "Kernel Internals Live",
  "Database Architecture Show",
  "Protocol Craft",
  "SQLite Everywhere",
  "Frontend Performance Lab",
  "Native App Workshop",
  "Observability Unpacked",
  "Audio Engineering Notes"
]

const topics = [
  "HTTP content negotiation, Brotli quality tradeoffs, and reverse-proxy buffering",
  "SQLite write-ahead logging, covering indexes, and monotonic cursor synchronization",
  "Adaptive ID3v2 chapter probing and partial-content range requests over cellular links",
  "WebP and AVIF transcoding pipelines, thumbnail bucketing, and immutable cache headers",
  "Deterministic operation logs, idempotent sync replay, and offline conflict resolution",
  "Incremental static bundle caching, service workers, and client-side delta invalidation",
  "Tailscale networking, TLS session resumption, and keep-alive connection pooling",
  "Streaming XML feed parsing, ETag revalidation, and adaptive feed polling intervals"
]

const guests = [
  "Dr. Elena Vance",
  "Marcus Lindqvist",
  "Priya Ramanathan",
  "Kenji Takahashi",
  "Sofia Alvarez",
  "Tobias Lindner",
  "Amara Okafor",
  "Hannah Lindholm"
]

/** Generates varied ~2 KB HTML show notes per episode (realistic compression ratio). */
const generateShowNotes = (podcastIdx: number, epIdx: number): string => {
  const show = podcastNames[podcastIdx % podcastNames.length]!
  const topicA = topics[(podcastIdx + epIdx) % topics.length]!
  const topicB = topics[(podcastIdx * 3 + epIdx + 2) % topics.length]!
  const guest = guests[(podcastIdx * 5 + epIdx) % guests.length]!
  const slug = `show-${podcastIdx}-ep-${epIdx}`
  const mins1 = 4 + (epIdx % 7)
  const mins2 = 18 + (epIdx % 11)
  const mins3 = 34 + (epIdx % 13)
  const mins4 = 49 + (epIdx % 9)
  return [
    `<p>In episode #${epIdx + 1} of <strong>${show}</strong>, we sit down with ${guest} to unpack ${topicA}.</p>`,
    `<p>We trace real production captures from multi-device podcast listeners and examine why transport framing, `,
    `payload structure, and conditional revalidation compound over thousands of daily sync cycles. Along the way `,
    `we also dive into ${topicB}, comparing measurements across desktop, mobile, and self-hosted Linux servers.</p>`,
    `<h3>Timestamps &amp; Highlights</h3>`,
    `<ul>`,
    `<li><strong>00:00</strong> — Opening notes, listener mailbag, and release notes for build ${2026}.${podcastIdx + 1}.${epIdx % 30}.</li>`,
    `<li><strong>${String(mins1).padStart(2, "0")}:15</strong> — Profiling wire bytes with ${guest}: measuring headers, framing, and body payloads on localhost and WAN links.</li>`,
    `<li><strong>${String(mins2).padStart(2, "0")}:42</strong> — Deep dive into ${topicA} with concrete benchmarks from commit <code>${slug}</code>.</li>`,
    `<li><strong>${String(mins3).padStart(2, "0")}:08</strong> — Tradeoffs around ${topicB}, memory limits, zip-bomb protection, and streaming backpressure.</li>`,
    `<li><strong>${String(mins4).padStart(2, "0")}:30</strong> — Audience Q&amp;A, tooling recommendations, and upcoming RFC discussions.</li>`,
    `</ul>`,
    `<h3>Links &amp; References</h3>`,
    `<ul>`,
    `<li><a href="https://notes.example.test/${slug}/rfc-9110">RFC 9110 HTTP Semantics — Content Negotiation &amp; Codings</a></li>`,
    `<li><a href="https://notes.example.test/${slug}/benchmarks">Benchmark dataset and reproduction scripts for episode ${epIdx + 1}</a></li>`,
    `<li><a href="https://notes.example.test/${slug}/guest">${guest}'s engineering blog and conference talks</a></li>`,
    `<li><a href="https://notes.example.test/${slug}/transcript">Full searchable transcript and chapter markers (ID3 &amp; JSON)</a></li>`,
    `</ul>`,
    `<p>Send feedback, corrections, or topic suggestions to <a href="mailto:hosts+${slug}@example.test">hosts+${slug}@example.test</a>. `,
    `Thanks to everyone supporting independent technical broadcasting and open podcast syndication.</p>`
  ].join("\n")
}

// ---------------------------------------------------------------------------
// Networking helpers (raw TCP socket byte accounting, no auto-decompression)
// ---------------------------------------------------------------------------

const freePort = (): Promise<number> =>
  new Promise((resolvePort, reject) => {
    const server = createNetServer()
    server.on("error", reject)
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address()
      if (addr === null || typeof addr === "string") {
        server.close(() => reject(new Error("Could not resolve ephemeral port")))
        return
      }
      const { port } = addr
      server.close((err) => (err ? reject(err) : resolvePort(port)))
    })
  })

const measureHttp = (
  origin: string,
  path: string,
  options: {
    readonly method?: string
    readonly headers?: Record<string, string>
    readonly body?: Buffer | string
  } = {}
): Promise<WireMeasurement & { readonly body: Buffer }> =>
  new Promise((resolveReq, reject) => {
    const bodyBuf =
      options.body === undefined
        ? undefined
        : Buffer.isBuffer(options.body)
          ? options.body
          : Buffer.from(options.body, "utf8")

    const headers: Record<string, string> = {
      connection: "close",
      ...options.headers
    }
    if (bodyBuf !== undefined && headers["content-length"] === undefined) {
      headers["content-length"] = String(bodyBuf.byteLength)
    }

    const req = httpRequest(
      `${origin}${path}`,
      {
        method: options.method ?? "GET",
        agent: false,
        headers
      },
      (res) => {
        const chunks: Array<Buffer> = []
        res.on("data", (chunk: Buffer) => chunks.push(chunk))
        res.on("end", () => {
          const sock = res.socket
          const txBytes = sock?.bytesWritten ?? 0
          const rxBytes = sock?.bytesRead ?? 0
          const body = Buffer.concat(chunks)
          resolveReq({
            txBytes,
            rxBytes,
            totalBytes: txBytes + rxBytes,
            bodyBytes: body.byteLength,
            status: res.statusCode ?? 0,
            contentEncoding:
              typeof res.headers["content-encoding"] === "string"
                ? res.headers["content-encoding"]
                : undefined,
            contentType:
              typeof res.headers["content-type"] === "string"
                ? res.headers["content-type"]
                : undefined,
            etag: typeof res.headers.etag === "string" ? res.headers.etag : undefined,
            body
          })
        })
        res.on("error", reject)
      }
    )
    req.on("error", reject)
    if (bodyBuf !== undefined) req.write(bodyBuf)
    req.end()
  })

const measureProfileRequest = async (
  origin: string,
  profile: Profile,
  path: string,
  options: {
    readonly method?: string
    readonly jsonBody?: unknown
    readonly extraHeaders?: Record<string, string>
    readonly expectedStatus?: number
  } = {}
): Promise<WireMeasurement & { readonly body: Buffer }> => {
  const headers: Record<string, string> = { ...options.extraHeaders }
  if (profile.acceptEncoding !== undefined) {
    headers["accept-encoding"] = profile.acceptEncoding
  }
  let body: Buffer | undefined
  if (options.jsonBody !== undefined) {
    headers["content-type"] = "application/json"
    const raw = Buffer.from(JSON.stringify(options.jsonBody), "utf8")
    if (profile.compressRequestBody) {
      body = gzipSync(raw)
      headers["content-encoding"] = "gzip"
    } else {
      body = raw
    }
  }
  const res = await measureHttp(origin, path, {
    method: options.method ?? "GET",
    headers,
    body
  })
  const expectedStatus = options.expectedStatus ?? 200
  if (res.status !== expectedStatus) {
    throw new Error(
      `Expected ${expectedStatus} for ${options.method ?? "GET"} ${path} (${profile.name}), got ${res.status}`
    )
  }
  return res
}

// ---------------------------------------------------------------------------
// Mock upstream server (artwork PNG, iTunes JSON, ID3 MP3 with byte tracking)
// ---------------------------------------------------------------------------

interface UpstreamServer {
  readonly origin: string
  readonly resetId3Counter: () => void
  readonly getId3WireBytes: () => number
  readonly close: () => Promise<void>
}

const startMockUpstream = async (): Promise<UpstreamServer> => {
  const artworkPng = generateArtworkPng(1000, 1000, 0x9e3779b9)
  const mp3Fixture = generateId3Mp3()
  const itunesResults = Array.from({ length: 30 }, (_, i) => ({
    collectionName: `${podcastNames[i % podcastNames.length]} Vol. ${i + 1}`,
    artistName: guests[i % guests.length],
    feedUrl: `https://feeds.example.test/directory-${i}.xml`,
    artworkUrl600: `https://cdn.example.test/dir-${i}-600.jpg`,
    artworkUrl100: `https://cdn.example.test/dir-${i}-100.jpg`
  }))
  const itunesBody = Buffer.from(JSON.stringify({ results: itunesResults }), "utf8")

  let id3WireBytes = 0

  const server: Server = createHttpServer((req, res) => {
    const url = req.url ?? "/"
    if (url.startsWith("/itunes")) {
      res.writeHead(200, {
        "content-type": "application/json",
        "content-length": String(itunesBody.byteLength)
      })
      res.end(itunesBody)
      return
    }
    if (url.startsWith("/art/")) {
      res.writeHead(200, {
        "content-type": "image/png",
        "content-length": String(artworkPng.byteLength)
      })
      res.end(artworkPng)
      return
    }
    if (url.startsWith("/audio/")) {
      const sock = req.socket
      const startRead = sock.bytesRead
      const startWritten = sock.bytesWritten
      res.on("finish", () => {
        id3WireBytes += sock.bytesRead - startRead + (sock.bytesWritten - startWritten)
      })
      const rangeHeader = req.headers.range
      const match = typeof rangeHeader === "string" ? /^bytes=(\d+)-(\d*)$/.exec(rangeHeader) : null
      if (match !== null) {
        const start = Number(match[1])
        const end =
          match[2] === ""
            ? mp3Fixture.byteLength - 1
            : Math.min(Number(match[2]), mp3Fixture.byteLength - 1)
        const slice = mp3Fixture.subarray(start, end + 1)
        res.writeHead(206, {
          "content-type": "audio/mpeg",
          "content-range": `bytes ${start}-${end}/${mp3Fixture.byteLength}`,
          "content-length": String(slice.byteLength)
        })
        res.end(slice)
      } else {
        res.writeHead(200, {
          "content-type": "audio/mpeg",
          "content-length": String(mp3Fixture.byteLength)
        })
        res.end(mp3Fixture)
      }
      return
    }
    res.writeHead(404)
    res.end("not found")
  })

  await new Promise<void>((resolveListen, reject) => {
    server.on("error", reject)
    server.listen(0, "127.0.0.1", () => resolveListen())
  })
  const addr = server.address()
  if (addr === null || typeof addr === "string") {
    throw new Error("Mock upstream failed to bind")
  }
  return {
    origin: `http://127.0.0.1:${addr.port}`,
    resetId3Counter: () => {
      id3WireBytes = 0
    },
    getId3WireBytes: () => id3WireBytes,
    close: () =>
      new Promise<void>((resolveClose) => {
        server.closeAllConnections()
        server.close(() => resolveClose())
      })
  }
}

// ---------------------------------------------------------------------------
// Server lifecycle & database seeding
// ---------------------------------------------------------------------------

const waitForHealth = async (origin: string, timeoutMs = 15_000): Promise<void> => {
  const deadline = Date.now() + timeoutMs
  while (Date.now() < deadline) {
    try {
      const res = await measureHttp(origin, "/api/health")
      if (res.status === 200) return
    } catch {
      // Server still starting
    }
    await new Promise((r) => setTimeout(r, 100))
  }
  throw new Error(`PodList server at ${origin} did not become healthy within ${timeoutMs}ms`)
}

const seedDatabase = async (
  dbPath: string,
  serverOrigin: string,
  upstreamOrigin: string
): Promise<{
  readonly artworkUrl: string
  readonly viewId: string
  readonly episodeIds: ReadonlyArray<string>
  readonly initialCursor: number
}> => {
  const baseTime = 1_760_000_000_000
  const podcastCount = 15
  const episodeCount = 500
  const db = new DatabaseSync(dbPath)
  const episodeIds: Array<string> = []

  try {
    db.exec("BEGIN")
    const insertSub = db.prepare(
      `INSERT INTO subscription
        (id, feed_url, title, title_folded, author, description, artwork_url, website_url, subscribed_at, playback_settings)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`
    )
    for (let p = 0; p < podcastCount; p++) {
      const title = podcastNames[p]!
      const art = `${upstreamOrigin}/art/podcast-${p}.png`
      insertSub.run(
        `sub-${p}`,
        `https://feeds.example.test/podcast-${p}.xml`,
        title,
        title.toLowerCase(),
        guests[p % guests.length]!,
        `Weekly deep-dive podcast covering ${topics[p % topics.length]}.`,
        art,
        `https://show-${p}.example.test`,
        baseTime - (podcastCount - p) * 86_400_000,
        p % 4 === 0 ? JSON.stringify({ speed: 1.25, skipIntro: 15 }) : "{}"
      )
    }

    const insertEp = db.prepare(
      `INSERT INTO episode
        (id, subscription_id, guid, title, title_folded, description, description_folded, published, duration, audio_url, artwork_url, website_url, chapters)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '[]')`
    )
    for (let e = 0; e < episodeCount; e++) {
      const p = e % podcastCount
      const id = `ep-${e}`
      episodeIds.push(id)
      const title = `${podcastNames[p]} #${Math.floor(e / podcastCount) + 1}: ${topics[(p + e) % topics.length]!.slice(0, 48)}`
      const desc = generateShowNotes(p, e)
      insertEp.run(
        id,
        `sub-${p}`,
        `guid-${p}-${e}`,
        title,
        title.toLowerCase(),
        desc,
        desc.toLowerCase(),
        baseTime - (episodeCount - e) * 3_600_000,
        1800 + (e % 30) * 120,
        `${upstreamOrigin}/audio/${id}.mp3`,
        `${upstreamOrigin}/art/podcast-${p}.png`,
        `https://show-${p}.example.test/episodes/${e}`
      )
    }
    db.exec("COMMIT")
  } finally {
    db.close()
  }

  // Register device and push realistic sync state (3 playlists, 100 entries, saved views,
  // 120 played episodes, 45 starred episodes, history/timeline listening records).
  await measureHttp(serverOrigin, "/api/devices", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      id: "bench-device",
      name: "Benchmark Runner",
      kind: "desktop",
      registeredAt: baseTime
    })
  })

  const operations: Array<Record<string, unknown>> = []
  let seq = 1
  const addOp = (change: Record<string, unknown>, recordedAt = baseTime + seq * 1000) => {
    operations.push({
      id: `seed-op-${seq}`,
      deviceId: "bench-device",
      sequence: seq,
      recordedAt,
      change
    })
    seq++
  }

  // 2 additional playlists (+ default = 3 playlists total)
  addOp({
    _tag: "CreatePlaylist",
    playlistId: "commute",
    name: "Commute",
    clearOnPlayed: true
  })
  addOp({
    _tag: "CreatePlaylist",
    playlistId: "weekend",
    name: "Weekend Deep Dives",
    clearOnPlayed: false
  })

  // Saved views so /api/reads/views/counts and /api/reads/views/:id return realistic pages
  addOp({
    _tag: "SaveView",
    view: {
      id: "view-unplayed",
      name: "Unplayed Queue",
      filter: { played: "unplayed" },
      sort: "publishedDesc",
      limit: null
    }
  })
  addOp({
    _tag: "SaveView",
    view: {
      id: "view-starred",
      name: "Starred Favorites",
      filter: { starred: true },
      sort: "publishedDesc",
      limit: null
    }
  })

  // 100 entries distributed across the 3 playlists
  const playlistIds = ["default", "commute", "weekend"] as const
  for (let i = 0; i < 100; i++) {
    addOp({
      _tag: "AddEntry",
      playlistId: playlistIds[i % playlistIds.length],
      episodeId: episodeIds[i]!,
      placement: "last"
    })
  }

  // Listening progress / history / timeline across 40 entries over 14 days
  for (let i = 0; i < 40; i++) {
    const day = `2026-10-${String(1 + (i % 14)).padStart(2, "0")}`
    addOp(
      {
        _tag: "ReportPosition",
        playlistId: playlistIds[i % playlistIds.length],
        episodeId: episodeIds[i]!,
        position: 300 + i * 35,
        listenedAt: baseTime + i * 600_000,
        listening: [{ day, subscriptionId: `sub-${i % podcastCount}`, seconds: 240 + (i % 6) * 60 }]
      },
      baseTime + i * 600_000
    )
  }

  // 120 played episodes and 45 starred episodes
  for (let i = 100; i < 220; i++) {
    addOp({
      _tag: "MarkPlayed",
      episodeId: episodeIds[i]!,
      source: i % 3 === 0 ? { _tag: "User" } : { _tag: "Playback", playlistId: "default" }
    })
  }
  for (let i = 0; i < 45; i++) {
    addOp({
      _tag: "SetStar",
      episodeId: episodeIds[i * 4]!,
      starred: true
    })
  }

  // Push in batches of 150 operations
  let cursor = 0
  for (let i = 0; i < operations.length; i += 150) {
    const batch = operations.slice(i, i + 150)
    const res = await measureHttp(serverOrigin, "/api/sync/push", {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ operations: batch })
    })
    if (res.status !== 200) {
      throw new Error(`Seed push failed (${res.status}): ${res.body.toString("utf8")}`)
    }
    cursor = (JSON.parse(res.body.toString("utf8")) as { cursor: number }).cursor
  }

  return {
    artworkUrl: `${upstreamOrigin}/art/podcast-0.png`,
    viewId: "view-unplayed",
    episodeIds,
    initialCursor: cursor
  }
}

const collectWebDistPaths = (rootDir: string): Array<string> => {
  const paths: Array<string> = []
  const walk = (dir: string) => {
    for (const entry of readdirSync(dir)) {
      const full = join(dir, entry)
      const info = statSync(full)
      if (info.isDirectory()) {
        walk(full)
      } else if (!entry.endsWith(".map") && !entry.endsWith(".br") && !entry.endsWith(".gz")) {
        const rel = relative(rootDir, full).replaceAll("\\", "/")
        paths.push(rel === "index.html" ? "/" : `/${rel}`)
      }
    }
  }
  walk(rootDir)
  return paths.sort()
}

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

const formatBytes = (bytes: number): string => {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MiB`
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KiB`
  return `${bytes} B`
}

const formatDelta = (baseline: number, current: number): string => {
  if (baseline === 0) return "0.0%"
  const pct = ((baseline - current) / baseline) * 100
  return `${pct >= 0 ? "-" : "+"}${Math.abs(pct).toFixed(1)}%`
}

// ---------------------------------------------------------------------------
// Main benchmark
// ---------------------------------------------------------------------------

const main = async () => {
  const workDir = mkdtempSync(join(tmpdir(), "podlist-wire-bench-"))
  const dbPath = join(workDir, "podlist.db")
  const artworkDir = join(workDir, "artwork")
  const upstream = await startMockUpstream()
  const serverPort = await freePort()
  const serverOrigin = `http://127.0.0.1:${serverPort}`

  const serverLogs: Array<string> = []
  const child = spawn(process.execPath, [serverEntry], {
    cwd: repoRoot,
    env: {
      ...process.env,
      HOST: "127.0.0.1",
      PORT: String(serverPort),
      DATABASE_PATH: dbPath,
      ARTWORK_DIR: artworkDir,
      ITUNES_SEARCH_URL: `${upstream.origin}/itunes`,
      ...(hasWebDist ? { WEB_ROOT: webDistDir } : {})
    },
    stdio: ["ignore", "pipe", "pipe"]
  })
  child.stdout?.on("data", (chunk: Buffer) => serverLogs.push(chunk.toString("utf8")))
  child.stderr?.on("data", (chunk: Buffer) => serverLogs.push(chunk.toString("utf8")))

  try {
    await waitForHealth(serverOrigin)
    const seeded = await seedDatabase(dbPath, serverOrigin, upstream.origin)

    const rows: Array<RowResult> = []
    const recordRow = (
      category: string,
      workload: string,
      bytes: Record<ProfileName, number>,
      encoding: Partial<Record<ProfileName, string>> = {}
    ) => {
      rows.push({ category, workload, bytes, encoding })
    }

    const measureAllProfiles = async (
      category: string,
      workload: string,
      runOne: (profile: Profile, index: number) => Promise<{ bytes: number; encoding?: string }>
    ) => {
      const bytes: Record<ProfileName, number> = { baseline: 0, gzip: 0, br: 0 }
      const encoding: Partial<Record<ProfileName, string>> = {}
      for (let i = 0; i < profiles.length; i++) {
        const profile = profiles[i]!
        const result = await runOne(profile, i)
        bytes[profile.name] = result.bytes
        if (result.encoding !== undefined) encoding[profile.name] = result.encoding
      }
      recordRow(category, workload, bytes, encoding)
    }

    // 1) API reads
    await measureAllProfiles("API Reads", "GET /api/reads/views/counts", async (profile) => {
      const r = await measureProfileRequest(serverOrigin, profile, "/api/reads/views/counts")
      return { bytes: r.totalBytes, encoding: r.contentEncoding }
    })

    await measureAllProfiles(
      "API Reads",
      `GET /api/reads/views/${seeded.viewId}?pageSize=100`,
      async (profile) => {
        const r = await measureProfileRequest(
          serverOrigin,
          profile,
          `/api/reads/views/${seeded.viewId}?pageSize=100`
        )
        return { bytes: r.totalBytes, encoding: r.contentEncoding }
      }
    )

    await measureAllProfiles(
      "API Reads",
      "GET /api/reads/subscriptions?pageSize=100",
      async (profile) => {
        const r = await measureProfileRequest(
          serverOrigin,
          profile,
          "/api/reads/subscriptions?pageSize=100"
        )
        return { bytes: r.totalBytes, encoding: r.contentEncoding }
      }
    )

    const summaryIds = seeded.episodeIds.slice(0, 100)
    await measureAllProfiles("API Reads", "POST /api/reads/episodes (100 IDs)", async (profile) => {
      const r = await measureProfileRequest(serverOrigin, profile, "/api/reads/episodes", {
        method: "POST",
        jsonBody: { ids: summaryIds }
      })
      return { bytes: r.totalBytes, encoding: r.contentEncoding }
    })

    await measureAllProfiles("API Reads", "GET /api/reads/episodes/ep-0", async (profile) => {
      const r = await measureProfileRequest(serverOrigin, profile, "/api/reads/episodes/ep-0")
      return { bytes: r.totalBytes, encoding: r.contentEncoding }
    })

    await measureAllProfiles("API Reads", "GET /api/openapi.json", async (profile) => {
      const r = await measureProfileRequest(serverOrigin, profile, "/api/openapi.json")
      return { bytes: r.totalBytes, encoding: r.contentEncoding }
    })

    await measureAllProfiles(
      "API Reads",
      "GET /api/directory/search?q=systems",
      async (profile) => {
        const r = await measureProfileRequest(
          serverOrigin,
          profile,
          "/api/directory/search?q=systems"
        )
        return { bytes: r.totalBytes, encoding: r.contentEncoding }
      }
    )

    // 2) Sync initial snapshot, incremental push/pull, and library/changes initial page
    await measureAllProfiles("Sync & Catalogue", "GET /api/sync/pull?since=0", async (profile) => {
      const r = await measureProfileRequest(serverOrigin, profile, "/api/sync/pull?since=0", {
        extraHeaders: { "x-podlist-protocol-version": "8" }
      })
      return { bytes: r.totalBytes, encoding: r.contentEncoding }
    })

    await measureAllProfiles(
      "Sync & Catalogue",
      "GET /api/library/changes?since=0",
      async (profile) => {
        const r = await measureProfileRequest(
          serverOrigin,
          profile,
          "/api/library/changes?since=0",
          {
            extraHeaders: { "x-podlist-protocol-version": "8" }
          }
        )
        return { bytes: r.totalBytes, encoding: r.contentEncoding }
      }
    )

    let currentCursor = seeded.initialCursor
    await measureAllProfiles(
      "Sync & Catalogue",
      "POST /api/sync/push + incremental pull (20 ops)",
      async (profile, profileIdx) => {
        const sinceBefore = currentCursor
        const ops = Array.from({ length: 20 }, (_, i) => ({
          id: `bench-inc-${profile.name}-${i}`,
          deviceId: "bench-device",
          sequence: 10_000 + profileIdx * 100 + i,
          recordedAt: 1_760_100_000_000 + profileIdx * 60_000 + i * 1000,
          change: {
            _tag: "ReportPosition",
            playlistId: "default",
            episodeId: seeded.episodeIds[i]!,
            position: 400 + i * 15,
            listenedAt: 1_760_100_000_000 + profileIdx * 60_000 + i * 1000,
            listening: [{ day: "2026-10-15", subscriptionId: `sub-${i % 15}`, seconds: 15 }]
          }
        }))
        const pushRes = await measureProfileRequest(serverOrigin, profile, "/api/sync/push", {
          method: "POST",
          jsonBody: { operations: ops }
        })
        const pullRes = await measureProfileRequest(
          serverOrigin,
          profile,
          `/api/sync/pull?since=${sinceBefore}`,
          { extraHeaders: { "x-podlist-protocol-version": "8" } }
        )
        currentCursor += ops.length
        return {
          bytes: pushRes.totalBytes + pullRes.totalBytes,
          encoding: pullRes.contentEncoding ?? pushRes.contentEncoding
        }
      }
    )

    // 3) Cold web static assets (if packages/web/dist exists)
    if (hasWebDist) {
      const assetPaths = collectWebDistPaths(webDistDir)
      await measureAllProfiles(
        "Web Static Assets",
        `Cold load (${assetPaths.length} files in packages/web/dist)`,
        async (profile) => {
          let sum = 0
          for (const assetPath of assetPaths) {
            const r = await measureProfileRequest(serverOrigin, profile, assetPath)
            sum += r.totalBytes
          }
          return { bytes: sum, encoding: profile.acceptEncoding }
        }
      )
    }

    // 4) Artwork fetches (thumbnail 128px + detail 512px)
    const artEncoded = encodeURIComponent(seeded.artworkUrl)
    await measureAllProfiles(
      "Artwork",
      "GET /api/artwork (size=128 thumbnail + size=512 detail)",
      async (profile) => {
        const extraHeaders: Record<string, string> =
          profile.name === "baseline"
            ? { accept: "image/webp" }
            : { accept: "image/avif, image/webp, image/*;q=0.8" }
        const thumb = await measureProfileRequest(
          serverOrigin,
          profile,
          `/api/artwork?url=${artEncoded}&size=128`,
          { extraHeaders }
        )
        const detail = await measureProfileRequest(
          serverOrigin,
          profile,
          `/api/artwork?url=${artEncoded}&size=512`,
          { extraHeaders }
        )
        return {
          bytes: thumb.totalBytes + detail.totalBytes,
          encoding: detail.contentType ?? thumb.contentType ?? "image/webp"
        }
      }
    )

    // 4b) Warm revalidation (If-None-Match -> 304 vs full refetch on baseline)
    const warmPaths = [
      "/api/reads/views/view-unplayed?pageSize=100",
      "/api/sync/pull?since=0",
      "/api/reads/episodes/ep-0",
      `/api/artwork?url=${artEncoded}&size=512`
    ] as const
    const warmEtags = new Map<string, string>()
    for (const p of warmPaths) {
      const seedRes = await measureHttp(serverOrigin, p, {
        headers: {
          "x-podlist-protocol-version": "8",
          accept: "image/avif, image/webp, image/*;q=0.8"
        }
      })
      if (seedRes.etag !== undefined) warmEtags.set(p, seedRes.etag)
    }
    await measureAllProfiles(
      "Conditional GET",
      "Warm revalidation (view + sync + episode + artwork)",
      async (profile) => {
        let sum = 0
        for (const p of warmPaths) {
          const etag = profile.name === "baseline" ? undefined : warmEtags.get(p)
          const r = await measureProfileRequest(serverOrigin, profile, p, {
            extraHeaders: {
              "x-podlist-protocol-version": "8",
              accept:
                profile.name === "baseline"
                  ? "image/webp"
                  : "image/avif, image/webp, image/*;q=0.8",
              ...(etag !== undefined ? { "if-none-match": etag } : {})
            },
            expectedStatus: etag !== undefined ? 304 : 200
          })
          sum += r.totalBytes
        }
        return {
          bytes: sum,
          encoding: profile.name === "baseline" ? "200 full" : "304 Not Modified"
        }
      }
    )

    // 5) Outbound ID3 chapter probe (each profile probes an uncached identical episode)
    await measureAllProfiles(
      "Outbound Media",
      "ID3 chapter probe (server -> upstream MP3 + API response)",
      async (profile, profileIdx) => {
        upstream.resetId3Counter()
        const epId = seeded.episodeIds[10 + profileIdx]!
        const apiRes = await measureProfileRequest(
          serverOrigin,
          profile,
          `/api/episodes/${epId}/chapters`
        )
        if (profile.name === "baseline") {
          const parsed = JSON.parse(apiRes.body.toString("utf8")) as ReadonlyArray<unknown>
          if (parsed.length !== 4) {
            throw new Error(`Expected 4 parsed ID3 chapters, got ${parsed.length}`)
          }
        }
        const upstreamBytes = upstream.getId3WireBytes()
        return {
          bytes: upstreamBytes + apiRes.totalBytes,
          encoding: `${apiRes.contentEncoding ?? "raw"} (upstream ${formatBytes(upstreamBytes)})`
        }
      }
    )

    // Aggregate totals
    const totals: Record<ProfileName, number> = { baseline: 0, gzip: 0, br: 0 }
    const apiAndSyncTotals: Record<ProfileName, number> = { baseline: 0, gzip: 0, br: 0 }
    for (const row of rows) {
      for (const p of profiles) {
        totals[p.name] += row.bytes[p.name]
        if (
          row.category === "API Reads" ||
          row.category === "Sync & Catalogue" ||
          row.category === "Web Static Assets"
        ) {
          apiAndSyncTotals[p.name] += row.bytes[p.name]
        }
      }
    }

    if (jsonOutput) {
      console.log(
        JSON.stringify(
          {
            webDistIncluded: hasWebDist,
            profiles: profiles.map((p) => p.name),
            rows,
            compressibleSubtotal: apiAndSyncTotals,
            grandTotal: totals
          },
          null,
          2
        )
      )
      return
    }

    console.log("# PodList Server Wire-Byte Benchmark\n")
    console.log(
      `Seeded catalogue: 15 podcasts, 500 episodes (~2 KiB HTML show notes each), 3 playlists, 100 entries, 120 played, 45 starred, 40 listening timeline records.`
    )
    console.log(
      `Measured metric: actual TCP socket wire bytes (\`bytesWritten + bytesRead\`, headers + body, no client auto-decompression).`
    )
    if (!hasWebDist) {
      console.log(
        `Web static assets: skipped (\`packages/web/dist\` not built; run \`pnpm --filter @podlist/web build\` to include).`
      )
    }
    console.log("")

    if (noCompressionOnly) {
      console.log("| Category | Workload | Baseline Wire Bytes |")
      console.log("| --- | --- | ---: |")
      for (const row of rows) {
        console.log(
          `| ${row.category} | \`${row.workload}\` | ${row.bytes.baseline.toLocaleString()} B (${formatBytes(row.bytes.baseline)}) |`
        )
      }
      console.log(
        `| **Subtotal (API + Sync${hasWebDist ? " + Web" : ""})** | | **${apiAndSyncTotals.baseline.toLocaleString()} B (${formatBytes(apiAndSyncTotals.baseline)})** |`
      )
      console.log(
        `| **Grand Total (All Workloads)** | | **${totals.baseline.toLocaleString()} B (${formatBytes(totals.baseline)})** |`
      )
    } else {
      console.log("| Category | Workload | Baseline | gzip | gzip Δ | br | br Δ |")
      console.log("| --- | --- | ---: | ---: | ---: | ---: | ---: |")
      for (const row of rows) {
        console.log(
          `| ${row.category} | \`${row.workload}\` | ${formatBytes(row.bytes.baseline)} | ${formatBytes(row.bytes.gzip)} | ${formatDelta(row.bytes.baseline, row.bytes.gzip)} | ${formatBytes(row.bytes.br)} | ${formatDelta(row.bytes.baseline, row.bytes.br)} |`
        )
      }
      console.log(
        `| **Subtotal (HTTP Compressible)** | **API + Sync${hasWebDist ? " + Web" : ""}** | **${formatBytes(apiAndSyncTotals.baseline)}** | **${formatBytes(apiAndSyncTotals.gzip)}** | **${formatDelta(apiAndSyncTotals.baseline, apiAndSyncTotals.gzip)}** | **${formatBytes(apiAndSyncTotals.br)}** | **${formatDelta(apiAndSyncTotals.baseline, apiAndSyncTotals.br)}** |`
      )
      console.log(
        `| **Grand Total (All Workloads)** | **Incl. Artwork & Outbound ID3** | **${formatBytes(totals.baseline)}** | **${formatBytes(totals.gzip)}** | **${formatDelta(totals.baseline, totals.gzip)}** | **${formatBytes(totals.br)}** | **${formatDelta(totals.baseline, totals.br)}** |`
      )
    }
  } catch (error) {
    if (serverLogs.length > 0) {
      console.error("--- Server logs ---")
      console.error(serverLogs.join(""))
    }
    throw error
  } finally {
    child.kill("SIGTERM")
    await new Promise<void>((resolveExit) => {
      const timer = setTimeout(() => {
        child.kill("SIGKILL")
        resolveExit()
      }, 3000)
      child.once("exit", () => {
        clearTimeout(timer)
        resolveExit()
      })
    })
    await upstream.close()
    rmSync(workDir, { recursive: true, force: true })
  }
}

await main()
