import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { createServer, type IncomingHttpHeaders, request as httpRequest } from "node:http"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  brotliDecompressSync,
  deflateSync,
  gunzipSync,
  gzipSync,
  inflateSync,
  zstdDecompressSync
} from "node:zlib"
import { NodeHttpServer } from "@effect/platform-node"
import { describe, expect, it } from "@effect/vitest"
import { Mentions, Operation } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import { FetchHttpClient, HttpRouter, HttpServer, HttpServerResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import sharp from "sharp"
import { Catalogue } from "../src/Catalogue.ts"
import { Chapters } from "../src/Chapters.ts"
import { acceptedRequestEncodings, wireCompressionMiddleware } from "../src/Compression.ts"
import * as Database from "../src/Database.ts"
import { Directory } from "../src/Directory.ts"
import { serverRoutes } from "../src/Http.ts"
import { Library } from "../src/Library.ts"
import { liveWebSocketOptions } from "../src/LiveSocket.ts"
import { Upstream } from "../src/Media.ts"
import { Poller } from "../src/Poller.ts"
import { Subscriptions } from "../src/Subscriptions.ts"
import { SyncStore } from "../src/SyncStore.ts"

interface RawResponse {
  readonly status: number
  readonly headers: IncomingHttpHeaders
  readonly body: Buffer
}

const rawRequest = (
  origin: string,
  path: string,
  options: {
    readonly method?: string
    readonly headers?: Record<string, string>
    readonly body?: Buffer | string
  } = {}
): Promise<RawResponse> =>
  new Promise((resolve, reject) => {
    const req = httpRequest(
      `${origin}${path}`,
      {
        method: options.method ?? "GET",
        headers: options.headers
      },
      (res) => {
        const chunks: Array<Buffer> = []
        res.on("data", (chunk: Buffer) => chunks.push(chunk))
        res.on("end", () =>
          resolve({
            status: res.statusCode ?? 0,
            headers: res.headers,
            body: Buffer.concat(chunks)
          })
        )
        res.on("error", reject)
      }
    )
    req.on("error", reject)
    if (options.body !== undefined) req.write(options.body)
    req.end()
  })

const decodeBody = (encoding: string | undefined, body: Buffer): Buffer => {
  if (encoding === undefined) return body
  if (encoding === "br") return brotliDecompressSync(body)
  if (encoding === "zstd") return zstdDecompressSync(body)
  if (encoding === "gzip") return gunzipSync(body)
  if (encoding === "deflate") return inflateSync(body)
  throw new Error(`Unexpected Content-Encoding: ${encoding}`)
}

const podcastArt = "https://art.example.test/show.png"
const episodeAudio = "https://cdn.example.test/ep-0.mp3"
const audioPayload = Buffer.alloc(4096, 0x41)

// Deterministic high-detail PNG so resized WebP artwork exceeds minSize (512 B) and genuinely
// exercises content-type skipping for image/webp.
const makeTestArtworkPng = async () => {
  const width = 512
  const height = 512
  const raw = Buffer.alloc(width * height * 3)
  let seed = 0x12345678
  for (let i = 0; i < raw.length; i++) {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    raw[i] = (seed >>> 24) & 0xff
  }
  return sharp(raw, { raw: { width, height, channels: 3 } })
    .png()
    .toBuffer()
}

let cachedTestArtworkPng: Promise<Buffer> | undefined
const getTestArtworkPng = () => (cachedTestArtworkPng ??= makeTestArtworkPng())

const mockUpstream = async (request: Request) => {
  if (request.url === podcastArt) {
    const png = await getTestArtworkPng()
    return new Response(new Uint8Array(png), { headers: { "content-type": "image/png" } })
  }
  if (request.url === episodeAudio) {
    return new Response(audioPayload, {
      status: request.headers.has("range") ? 206 : 200,
      headers: {
        "content-type": "audio/mpeg",
        "content-length": String(audioPayload.byteLength)
      }
    })
  }
  return new Response("not found", { status: 404 })
}

const syntheticEdgeRoutes = HttpRouter.addAll([
  HttpRouter.route(
    "GET",
    "/test/etag",
    HttpServerResponse.text("x".repeat(2048), {
      contentType: "text/plain; charset=utf-8",
      headers: { etag: '"strong-v1"' }
    })
  ),
  HttpRouter.route("GET", "/test/no-content", HttpServerResponse.empty({ status: 204 })),
  HttpRouter.route(
    "GET",
    "/test/partial",
    HttpServerResponse.text("p".repeat(2048), {
      status: 206,
      contentType: "text/plain; charset=utf-8"
    })
  ),
  HttpRouter.route("GET", "/test/not-modified", HttpServerResponse.empty({ status: 304 }))
])

const withTestServer = <A, E>(
  use: (origin: string) => Effect.Effect<A, E, SqlClient.SqlClient | SyncStore>
) =>
  Effect.scoped(
    Effect.gen(function* () {
      const dir = yield* Effect.acquireRelease(
        Effect.sync(() => mkdtempSync(join(tmpdir(), "podlist-compression-"))),
        (path) => Effect.sync(() => rmSync(path, { recursive: true, force: true }))
      )
      const artworkDir = join(dir, "artwork")
      const webRoot = join(dir, "web")
      const webFontDir = join(webRoot, "assets")
      mkdirSync(webFontDir, { recursive: true })
      writeFileSync(join(webFontDir, "inter.woff2"), Buffer.alloc(2048, 0x77))
      writeFileSync(
        join(webRoot, "index.html"),
        `<html><body>${"hello ".repeat(300)}</body></html>`
      )

      const services = Layer.mergeAll(
        SyncStore.layer,
        Poller.layer,
        Subscriptions.layer,
        Catalogue.layer,
        Directory.layer,
        Chapters.layer
      ).pipe(
        Layer.provideMerge(Library.layer),
        Layer.provide(FetchHttpClient.layer),
        Layer.provideMerge(Database.layer(":memory:"))
      )

      const routes = Layer.mergeAll(serverRoutes({ artworkDir, webRoot }), syntheticEdgeRoutes)

      const app = HttpRouter.serve(routes, {
        middleware: wireCompressionMiddleware,
        disableLogger: true,
        disableListenLog: true
      }).pipe(
        Layer.provideMerge(
          NodeHttpServer.layer(createServer, {
            port: 0,
            host: "127.0.0.1",
            websocket: liveWebSocketOptions()
          })
        ),
        Layer.provide(Layer.succeed(Upstream, mockUpstream)),
        Layer.provideMerge(services)
      )

      return yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const store = yield* SyncStore
        yield* sql`INSERT INTO subscription ${sql.insert({
          id: "sub-1",
          feed_url: "https://feeds.example.test/show.xml",
          title: "Distributed Systems Weekly",
          title_folded: Mentions.fold("Distributed Systems Weekly"),
          description: "Weekly interviews and deep dives into protocols, storage, and networking.",
          subscribed_at: 1_700_000_000_000,
          artwork_url: podcastArt
        })}`
        for (let i = 0; i < 20; i++) {
          const title = `Episode ${i}: Wire Efficiency and Compression Deep Dive`
          const description = `<p>Detailed show notes for episode ${i}. ${"Notes about HTTP compression, streaming, caching, and podcast syndication. ".repeat(12)}</p>`
          yield* sql`INSERT INTO episode ${sql.insert({
            id: `ep-${i}`,
            subscription_id: "sub-1",
            guid: `guid-${i}`,
            title,
            title_folded: Mentions.fold(title),
            description,
            description_folded: Mentions.fold(description),
            published: 1_700_000_000_000 + i * 86_400_000,
            duration: 2400 + i * 60,
            audio_url: i === 0 ? episodeAudio : `https://cdn.example.test/ep-${i}.mp3`,
            artwork_url: podcastArt,
            chapters: "[]"
          })}`
        }
        yield* store.push(
          Array.from({ length: 15 }, (_, i) =>
            Schema.decodeUnknownSync(Operation.Operation)({
              id: `seed-star-${i}`,
              deviceId: "seed-device",
              sequence: i + 1,
              recordedAt: 1_700_000_000_000 + i,
              change: { _tag: "SetStar", episodeId: `ep-${i}`, starred: true }
            })
          )
        )
        const server = yield* HttpServer.HttpServer
        return yield* use(HttpServer.formatAddress(server.address))
      }).pipe(Effect.provide(app))
    })
  )

describe("server HTTP compression and request decompression", () => {
  it.live("negotiates br, zstd, gzip, deflate, and uncompressed fallback on API routes", () =>
    withTestServer((origin) =>
      Effect.promise(async () => {
        for (const path of [
          "/api/openapi.json",
          "/api/sync/pull?since=0",
          "/api/library/changes?since=0"
        ]) {
          const plain = await rawRequest(origin, path)
          expect(plain.status).toBe(200)
          expect(plain.headers["content-encoding"]).toBeUndefined()
          expect(plain.headers["vary"]).toContain("Accept-Encoding")
          expect(plain.headers["accept-encoding"]).toBe(acceptedRequestEncodings)
          expect(plain.body.byteLength).toBeGreaterThan(512)

          for (const algorithm of ["br", "zstd", "gzip", "deflate"] as const) {
            const res = await rawRequest(origin, path, {
              headers: { "accept-encoding": algorithm }
            })
            expect(res.status).toBe(200)
            expect(res.headers["content-encoding"]).toBe(algorithm)
            expect(res.headers["vary"]).toContain("Accept-Encoding")
            expect(res.headers["accept-encoding"]).toBe(acceptedRequestEncodings)
            expect(res.body.byteLength).toBeLessThan(plain.body.byteLength)
            expect(Number(res.headers["content-length"])).toBe(res.body.byteLength)
            const decoded = decodeBody(res.headers["content-encoding"], res.body)
            expect(decoded.equals(plain.body)).toBe(true)
          }

          // Server preference order: br > zstd > gzip > deflate.
          const preferredBr = await rawRequest(origin, path, {
            headers: { "accept-encoding": "gzip, deflate, zstd, br" }
          })
          expect(preferredBr.headers["content-encoding"]).toBe("br")

          const preferredZstd = await rawRequest(origin, path, {
            headers: { "accept-encoding": "gzip, deflate, zstd" }
          })
          expect(preferredZstd.headers["content-encoding"]).toBe("zstd")
        }
      })
    )
  )

  it.live(
    "skips small responses, non-compressible media, 204/206/304, and weakens strong ETags",
    () =>
      withTestServer((origin) =>
        Effect.promise(async () => {
          const acceptAll = { "accept-encoding": "br, zstd, gzip, deflate" }

          // Small response (<512 B): uncompressed, still advertises Accept-Encoding & Vary.
          const health = await rawRequest(origin, "/api/health", { headers: acceptAll })
          expect(health.status).toBe(200)
          expect(health.headers["content-encoding"]).toBeUndefined()
          expect(health.headers["vary"]).toContain("Accept-Encoding")
          expect(health.headers["accept-encoding"]).toBe(acceptedRequestEncodings)
          expect(JSON.parse(health.body.toString("utf8"))).toMatchObject({ status: "ok" })

          // Artwork (image/webp) must NOT be compressed.
          const artwork = await rawRequest(
            origin,
            `/api/artwork?url=${encodeURIComponent(podcastArt)}&size=256`,
            { headers: acceptAll }
          )
          expect(artwork.status).toBe(200)
          expect(artwork.headers["content-type"]).toBe("image/webp")
          expect(artwork.headers["content-encoding"]).toBeUndefined()
          expect(artwork.body.byteLength).toBeGreaterThan(512)

          // Audio proxy (audio/mpeg) must NOT be compressed.
          const audio = await rawRequest(origin, "/api/episodes/ep-0/audio", { headers: acceptAll })
          expect(audio.status).toBe(200)
          expect(audio.headers["content-type"]).toBe("audio/mpeg")
          expect(audio.headers["content-encoding"]).toBeUndefined()
          expect(audio.body.equals(audioPayload)).toBe(true)

          // font/woff2 static asset must NOT be compressed, while index.html IS compressed.
          const font = await rawRequest(origin, "/assets/inter.woff2", { headers: acceptAll })
          expect(font.status).toBe(200)
          expect(font.headers["content-type"]).toBe("font/woff2")
          expect(font.headers["content-encoding"]).toBeUndefined()

          const shell = await rawRequest(origin, "/", { headers: acceptAll })
          expect(shell.status).toBe(200)
          expect(shell.headers["content-encoding"]).toBe("br")
          expect(shell.headers["vary"]).toContain("Accept-Encoding")

          // 204 / 206 / 304 must NOT be compressed.
          for (const [path, status] of [
            ["/test/no-content", 204],
            ["/test/partial", 206],
            ["/test/not-modified", 304]
          ] as const) {
            const res = await rawRequest(origin, path, { headers: acceptAll })
            expect(res.status).toBe(status)
            expect(res.headers["content-encoding"]).toBeUndefined()
          }

          // Strong ETag must be weakened when compressed.
          const etagRes = await rawRequest(origin, "/test/etag", { headers: acceptAll })
          expect(etagRes.status).toBe(200)
          expect(etagRes.headers["content-encoding"]).toBe("br")
          expect(etagRes.headers["etag"]).toBe('W/"strong-v1"')
        })
      )
  )

  it.live("decompresses gzip and deflate POST bodies on sync/push and reads/filter", () =>
    withTestServer((origin) =>
      Effect.promise(async () => {
        const pushPayload = JSON.stringify({
          operations: [
            {
              id: "gzip-op-1",
              deviceId: "test-client",
              sequence: 1,
              recordedAt: 1_700_000_001_000,
              change: { _tag: "SetStar", episodeId: "ep-19", starred: true }
            }
          ]
        })
        const gzippedPush = gzipSync(Buffer.from(pushPayload, "utf8"))
        const pushRes = await rawRequest(origin, "/api/sync/push", {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "content-encoding": "gzip",
            "content-length": String(gzippedPush.byteLength)
          },
          body: gzippedPush
        })
        expect(pushRes.status).toBe(200)
        expect(pushRes.headers["accept-encoding"]).toBe(acceptedRequestEncodings)
        expect(JSON.parse(pushRes.body.toString("utf8"))).toMatchObject({
          accepted: 1,
          acknowledged: ["gzip-op-1"]
        })

        const filterPayload = JSON.stringify({
          filter: { starred: true },
          sort: "publishedDesc",
          limit: null,
          pageSize: 50
        })
        for (const [encoding, body] of [
          ["gzip", gzipSync(Buffer.from(filterPayload, "utf8"))],
          ["deflate", deflateSync(Buffer.from(filterPayload, "utf8"))]
        ] as const) {
          const res = await rawRequest(origin, "/api/reads/filter", {
            method: "POST",
            headers: {
              "content-type": "application/json",
              "content-encoding": encoding,
              "accept-encoding": "br"
            },
            body
          })
          expect(res.status).toBe(200)
          const decoded = decodeBody(res.headers["content-encoding"], res.body)
          const json = JSON.parse(decoded.toString("utf8")) as {
            total: number
            items: Array<{ id: string }>
          }
          expect(json.total).toBe(16)
          expect(json.items.some((item) => item.id === "ep-19")).toBe(true)
        }

        // Unsupported Content-Encoding is rejected with 415 + Accept-Encoding: gzip, deflate.
        const unsupported = await rawRequest(origin, "/api/sync/push", {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "content-encoding": "br"
          },
          body: Buffer.from("not-accepted")
        })
        expect(unsupported.status).toBe(415)
        expect(unsupported.headers["accept-encoding"]).toBe(acceptedRequestEncodings)

        // Malformed gzip on /api/reads/filter returns 400 (parse error), not 413.
        const corrupt = await rawRequest(origin, "/api/reads/filter", {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "content-encoding": "gzip"
          },
          body: Buffer.from("definitely-not-gzip-bytes")
        })
        expect(corrupt.status).toBe(400)
      })
    )
  )

  it.live("enforces decompressed byte limits (zip-bomb protection) with 413", () =>
    withTestServer((origin) =>
      Effect.promise(async () => {
        // 128 KiB JSON compresses to < 300 bytes on the wire, but exceeds the 64 KiB read cap.
        const readBombJson = JSON.stringify({
          filter: {},
          sort: "publishedDesc",
          limit: null,
          padding: "a".repeat(128 * 1024)
        })
        const readBombGzip = gzipSync(Buffer.from(readBombJson, "utf8"))
        expect(readBombGzip.byteLength).toBeLessThan(1024)

        const readRes = await rawRequest(origin, "/api/reads/filter", {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "content-encoding": "gzip",
            "content-length": String(readBombGzip.byteLength)
          },
          body: readBombGzip
        })
        expect(readRes.status).toBe(413)

        // 17 MiB payload compresses to ~17 KiB on the wire, but exceeds the 16 MiB server cap.
        const serverBombGzip = gzipSync(Buffer.alloc(17 * 1024 * 1024, 0x20))
        expect(serverBombGzip.byteLength).toBeLessThan(64 * 1024)

        const syncRes = await rawRequest(origin, "/api/sync/push", {
          method: "POST",
          headers: {
            "content-type": "application/json",
            "content-encoding": "gzip",
            "content-length": String(serverBombGzip.byteLength)
          },
          body: serverBombGzip
        })
        expect(syncRes.status).toBe(413)
      })
    )
  )
})
