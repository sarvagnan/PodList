import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterAll, describe, expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { HttpRouter, HttpServer } from "effect/http"
import { SqlClient } from "effect/sql"
import sharp from "sharp"
import { ArtworkRoute, largestDownload, sizes } from "../src/Artwork.ts"
import * as Database from "../src/Database.ts"
import { Upstream } from "../src/Media.ts"

const podcastArt = "http://art.example.test/podcast.svg"
const chapterArt = "https://art.example.test/chapter-2.png"
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="3000" height="2000"><rect width="3000" height="2000" fill="#2b50c8"/></svg>`

const sharedArt = "https://art.example.test/shared.png"
const offlineArt = "https://art.example.test/offline.png"
const garbledArt = "https://art.example.test/garbled.png"
const smallArt = "https://art.example.test/small-100.png"
const photoArt = "https://art.example.test/photo-1024.jpg"
const hugeChunkedArt = "https://art.example.test/huge-chunked.png"

// Deterministic 100x100 PNG for withoutEnlargement test.
const smallPngPromise = sharp({
  create: { width: 100, height: 100, channels: 3, background: { r: 43, g: 80, b: 200 } }
})
  .png()
  .toBuffer()

// Deterministic textured 1024x1024 JPEG simulating photographic podcast cover art.
const photoJpegPromise = (() => {
  const width = 1024
  const height = 1024
  const raw = Buffer.alloc(width * height * 3)
  let seed = 42
  const nextRand = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0
    return seed / 4294967296
  }
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 3
      const wave = Math.sin(x / 18) * Math.cos(y / 23) * 60 + Math.sin((x + y) / 45) * 40
      const noise = (nextRand() - 0.5) * 45
      raw[i] = Math.max(0, Math.min(255, Math.round(120 + wave + noise)))
      raw[i + 1] = Math.max(0, Math.min(255, Math.round(90 + Math.cos(x / 31) * 70 + noise)))
      raw[i + 2] = Math.max(0, Math.min(255, Math.round(140 + Math.sin(y / 19) * 60 + noise)))
    }
  }
  return sharp(raw, { raw: { width, height, channels: 3 } })
    .jpeg({ quality: 92 })
    .toBuffer()
})()

const unreachable = new Set([offlineArt])
const fetched: Array<string> = []
const upstreamAccepts = new Map<string, string | null>()
let hugeChunksPulled = 0

const upstream = async (request: Request) => {
  fetched.push(request.url)
  upstreamAccepts.set(request.url, request.headers.get("accept"))
  if (unreachable.has(request.url)) throw new TypeError("fetch failed")
  if (request.url === garbledArt) return new Response("not an image")
  if (request.url === smallArt) {
    return new Response(new Uint8Array(await smallPngPromise), {
      headers: { "content-type": "image/png" }
    })
  }
  if (request.url === photoArt) {
    return new Response(new Uint8Array(await photoJpegPromise), {
      headers: { "content-type": "image/jpeg" }
    })
  }
  if (request.url === hugeChunkedArt) {
    // Chunked stream without Content-Length that would emit 100 MiB if not aborted.
    const chunk = new Uint8Array(1024 * 1024)
    let sent = 0
    const stream = new ReadableStream<Uint8Array>({
      pull(controller) {
        if (sent >= 100) {
          controller.close()
          return
        }
        sent++
        hugeChunksPulled++
        controller.enqueue(chunk)
      }
    })
    return new Response(stream, { headers: { "content-type": "image/png" } })
  }
  // Long enough for concurrent first requests to overlap.
  await new Promise((resolve) => setTimeout(resolve, 20))
  if (request.url.endsWith("broken.png")) return new Response("nope", { status: 500 })
  return new Response(svg, { headers: { "content-type": "image/svg+xml" } })
}

const seeded = Layer.effectDiscard(
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`INSERT INTO subscription ${sql.insert({
      id: "s",
      feed_url: "f",
      title: "t",
      subscribed_at: 0,
      artwork_url: podcastArt
    })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id: "ep1",
      subscription_id: "s",
      guid: "g",
      title: "t",
      description: "",
      published: 0,
      audio_url: "https://cdn.example.test/ep1.mp3",
      artwork_url: "https://art.example.test/broken.png",
      chapters: JSON.stringify([{ start: 0, title: "Two", artwork: { url: chapterArt } }])
    })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id: "ep2",
      subscription_id: "s",
      guid: "g2",
      title: "t",
      description: "",
      published: 0,
      audio_url: "https://cdn.example.test/ep2.mp3",
      artwork_url: sharedArt,
      chapters: "[]"
    })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id: "ep3",
      subscription_id: "s",
      guid: "g3",
      title: "t",
      description: "",
      published: 0,
      audio_url: "https://cdn.example.test/ep3.mp3",
      artwork_url: offlineArt,
      chapters: JSON.stringify([{ start: 0, title: "Bad", artwork: { url: garbledArt } }])
    })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id: "ep4",
      subscription_id: "s",
      guid: "g4",
      title: "t",
      description: "",
      published: 0,
      audio_url: "https://cdn.example.test/ep4.mp3",
      artwork_url: smallArt,
      chapters: JSON.stringify([
        { start: 0, title: "Photo", artwork: { url: photoArt } },
        { start: 10, title: "Huge", artwork: { url: hugeChunkedArt } }
      ])
    })}`
  })
)

const { handler, dispose } = HttpRouter.toWebHandler(
  Layer.mergeAll(ArtworkRoute(mkdtempSync(join(tmpdir(), "podlist-artwork-"))), seeded).pipe(
    Layer.provide(Database.layer(":memory:")),
    Layer.provide(HttpServer.layerServices),
    Layer.provide(Layer.succeed(Upstream, upstream))
  ),
  { disableLogger: true }
)
afterAll(() => dispose())

const get = (url: string, size: number, headers?: Readonly<Record<string, string>>) =>
  handler(
    new Request(
      `http://podlist.test/api/artwork?url=${encodeURIComponent(url)}&size=${size}`,
      headers === undefined ? undefined : { headers }
    )
  )

describe("artwork", () => {
  it("exports expanded size buckets [64, 96, 128, 192, 256, 384, 512]", () => {
    expect(sizes).toEqual([64, 96, 128, 192, 256, 384, 512])
  })

  it("serves catalogue artwork at finer buckets as WebP by default, from cache after the first time", async () => {
    const response = await get(podcastArt, 96)
    expect(response.status).toBe(200)
    expect(response.headers.get("content-type")).toBe("image/webp")
    expect(response.headers.get("vary")).toBe("Accept")
    expect(response.headers.get("cache-control")).toBe(
      "public, max-age=604800, stale-while-revalidate=2592000"
    )
    expect(response.headers.get("etag")).toMatch(/^"[0-9a-f]{16}-webp"$/)
    const image = await sharp(Buffer.from(await response.arrayBuffer())).metadata()
    expect([image.format, image.width, image.height]).toEqual(["webp", 96, 96])

    // Upstream fetch sends modern image Accept header.
    expect(upstreamAccepts.get(podcastArt)).toBe("image/avif,image/webp,image/*,*/*;q=0.8")

    // 100 rounds up to 128; 150 rounds up to 192; 300 rounds up to 384 — all from disk cache.
    for (const [requested, expectedSize] of [
      [100, 128],
      [150, 192],
      [300, 384]
    ] as const) {
      const next = await get(podcastArt, requested)
      expect(next.status).toBe(200)
      const meta = await sharp(Buffer.from(await next.arrayBuffer())).metadata()
      expect([meta.format, meta.width, meta.height]).toEqual(["webp", expectedSize, expectedSize])
    }
    expect(fetched.filter((u) => u === podcastArt)).toHaveLength(1)
  })

  it("negotiates AVIF when Accept includes image/avif (case-insensitive) and respects q=0 exclusion", async () => {
    const avifRes = await get(podcastArt, 256, { accept: "IMAGE/AVIF, image/webp, */*;q=0.8" })
    expect(avifRes.status).toBe(200)
    expect(avifRes.headers.get("content-type")).toBe("image/avif")
    expect(avifRes.headers.get("vary")).toBe("Accept")
    expect(avifRes.headers.get("etag")).toMatch(/^"[0-9a-f]{16}-avif"$/)
    const avifMeta = await sharp(Buffer.from(await avifRes.arrayBuffer())).metadata()
    expect([avifMeta.format, avifMeta.width, avifMeta.height]).toEqual(["heif", 256, 256])

    // Explicit q=0 excludes AVIF and falls back to WebP.
    const fallback = await get(podcastArt, 256, { accept: "image/avif;q=0, image/webp, */*" })
    expect(fallback.status).toBe(200)
    expect(fallback.headers.get("content-type")).toBe("image/webp")
    expect(fallback.headers.get("vary")).toBe("Accept")
    expect(fallback.headers.get("etag")).not.toBe(avifRes.headers.get("etag"))

    // Both AVIF and WebP were served without any second upstream fetch.
    expect(fetched.filter((u) => u === podcastArt)).toHaveLength(1)
  })

  it("returns 304 Not Modified on matching If-None-Match (including weak comparison)", async () => {
    const first = await get(podcastArt, 192, { accept: "image/avif, image/webp" })
    expect(first.status).toBe(200)
    const etag = first.headers.get("etag")!
    expect(etag).toBeTruthy()

    const cached = await get(podcastArt, 192, {
      accept: "image/avif, image/webp",
      "if-none-match": etag
    })
    expect(cached.status).toBe(304)
    expect(await cached.arrayBuffer()).toHaveProperty("byteLength", 0)
    expect(cached.headers.get("etag")).toBe(etag)
    expect(cached.headers.get("vary")).toBe("Accept")
    expect(cached.headers.get("cache-control")).toBe(
      "public, max-age=604800, stale-while-revalidate=2592000"
    )

    // Weak form W/"..." matches strong ETag under RFC 9110 weak comparison.
    const weakMatch = await get(podcastArt, 192, {
      accept: "image/avif, image/webp",
      "if-none-match": `W/${etag}`
    })
    expect(weakMatch.status).toBe(304)

    // ETag from AVIF does not match WebP variant.
    const wrongFormat = await get(podcastArt, 192, {
      accept: "image/webp",
      "if-none-match": etag
    })
    expect(wrongFormat.status).toBe(200)
  })

  it("does not upscale small source images (withoutEnlargement)", async () => {
    const res = await get(smallArt, 512)
    expect(res.status).toBe(200)
    const meta = await sharp(Buffer.from(await res.arrayBuffer())).metadata()
    expect([meta.width, meta.height]).toEqual([100, 100])

    const avifRes = await get(smallArt, 512, { accept: "image/avif" })
    expect(avifRes.status).toBe(200)
    const avifMeta = await sharp(Buffer.from(await avifRes.arrayBuffer())).metadata()
    expect([avifMeta.width, avifMeta.height]).toEqual([100, 100])
  })

  it("produces smaller AVIF than WebP on photographic cover art", async () => {
    const webpRes = await get(photoArt, 512, { accept: "image/webp" })
    const avifRes = await get(photoArt, 512, { accept: "image/avif, image/webp" })
    expect(webpRes.status).toBe(200)
    expect(avifRes.status).toBe(200)

    const webpBytes = (await webpRes.arrayBuffer()).byteLength
    const avifBytes = (await avifRes.arrayBuffer()).byteLength
    expect(avifBytes).toBeLessThan(webpBytes)
    expect(fetched.filter((u) => u === photoArt)).toHaveLength(1)
  })

  it("aborts chunked upstream streams exceeding the byte cap and remembers the failure", async () => {
    hugeChunksPulled = 0
    const res = await get(hugeChunkedArt, 128)
    expect(res.status).toBe(502)
    const maxAllowedMiB = largestDownload / (1024 * 1024)
    expect(hugeChunksPulled).toBeLessThanOrEqual(maxAllowedMiB + 2)
    expect(hugeChunksPulled).toBeGreaterThan(0)

    // Subsequent request is answered from the recorded failure without hitting upstream again.
    const again = await get(hugeChunkedArt, 128)
    expect(again.status).toBe(502)
    expect(fetched.filter((u) => u === hugeChunkedArt)).toHaveLength(1)
  })

  it("serves Chapter images named in an Episode's Chapters", async () => {
    expect((await get(chapterArt, 512)).status).toBe(200)
  })

  it("refuses images that aren't in the catalogue, so it isn't an open proxy", async () => {
    const response = await get("http://169.254.169.254/latest/meta-data", 64)
    expect(response.status).toBe(404)
    expect(fetched).not.toContain("http://169.254.169.254/latest/meta-data")
  })

  it("makes every size from one publisher fetch", async () => {
    expect((await get(podcastArt, 256)).status).toBe(200)
    const large = await get(podcastArt, 512)
    expect(large.status).toBe(200)
    const image = await sharp(Buffer.from(await large.arrayBuffer())).metadata()
    expect([image.width, image.height]).toEqual([512, 512])
    expect(fetched.filter((u) => u === podcastArt)).toHaveLength(1)
  })

  it("shares one publisher fetch between concurrent first requests", async () => {
    const responses = await Promise.all([
      get(sharedArt, 64),
      get(sharedArt, 256, { accept: "image/avif" }),
      get(sharedArt, 512)
    ])
    expect(responses.map((r) => r.status)).toEqual([200, 200, 200])
    expect(responses[1]?.headers.get("content-type")).toBe("image/avif")
    expect(fetched.filter((u) => u === sharedArt)).toHaveLength(1)
  })

  it("answers 502 when the image host fails, and remembers it instead of asking again", async () => {
    const broken = "https://art.example.test/broken.png"
    expect((await get(broken, 64)).status).toBe(502)
    expect((await get(broken, 256)).status).toBe(502)
    expect(fetched.filter((u) => u === broken)).toHaveLength(1)
  })

  it("remembers an image the publisher can't decode", async () => {
    expect((await get(garbledArt, 64)).status).toBe(502)
    expect((await get(garbledArt, 64)).status).toBe(502)
    expect(fetched.filter((u) => u === garbledArt)).toHaveLength(1)
  })

  it("asks again after a network failure, which says nothing about the image", async () => {
    expect((await get(offlineArt, 64)).status).toBe(502)
    unreachable.delete(offlineArt)
    expect((await get(offlineArt, 64)).status).toBe(200)
    expect(fetched.filter((u) => u === offlineArt)).toHaveLength(2)
  })
})
