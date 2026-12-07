import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { afterAll, describe, expect, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { HttpRouter, HttpServer } from "effect/http"
import { SqlClient } from "effect/sql"
import sharp from "sharp"
import { ArtworkRoute } from "../src/Artwork.ts"
import * as Database from "../src/Database.ts"
import { Upstream } from "../src/Media.ts"

const podcastArt = "http://art.example.test/podcast.svg"
const chapterArt = "https://art.example.test/chapter-2.png"
const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="3000" height="2000"><rect width="3000" height="2000" fill="#2b50c8"/></svg>`

const sharedArt = "https://art.example.test/shared.png"
const offlineArt = "https://art.example.test/offline.png"
const garbledArt = "https://art.example.test/garbled.png"
const unreachable = new Set([offlineArt])
const fetched: Array<string> = []
const upstream = async (request: Request) => {
  fetched.push(request.url)
  if (unreachable.has(request.url)) throw new TypeError("fetch failed")
  if (request.url === garbledArt) return new Response("not an image")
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

const get = (url: string, size: number) =>
  handler(
    new Request(`http://podlist.test/api/artwork?url=${encodeURIComponent(url)}&size=${size}`)
  )

describe("artwork", () => {
  it("serves catalogue artwork as a square WebP at the next size up, from cache after the first time", async () => {
    const response = await get(podcastArt, 96)
    expect(response.status).toBe(200)
    expect(response.headers.get("content-type")).toBe("image/webp")
    const image = await sharp(Buffer.from(await response.arrayBuffer())).metadata()
    expect([image.format, image.width, image.height]).toEqual(["webp", 128, 128])

    const again = await get(podcastArt, 100)
    expect(again.status).toBe(200)
    expect(fetched.filter((u) => u === podcastArt)).toHaveLength(1)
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
      get(sharedArt, 256),
      get(sharedArt, 512)
    ])
    expect(responses.map((r) => r.status)).toEqual([200, 200, 200])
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
