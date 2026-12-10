import { assert, describe, expect, it, vi } from "@effect/vitest"
import { Deferred, Effect, Fiber, Layer, Ref } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import vectors from "../../domain/protocol/id3-chapters.json" with { type: "json" }
import {
  Chapters,
  fromId3,
  fromJsonChapters,
  id3TagByteLength,
  initialProbeBytes
} from "../src/Chapters.ts"
import { episodeCatalogueColumns } from "../src/Catalogue.ts"
import * as Database from "../src/Database.ts"
import { cursors } from "../src/Reads.ts"

/** An ID3v2.4 tag with optional leading dummy frame padding and CHAP frames. */
const id3 = (chapters: ReadonlyArray<readonly [number, string]>, paddingBytes = 0) => {
  const syncsafe = (n: number) => [(n >> 21) & 127, (n >> 14) & 127, (n >> 7) & 127, n & 127]
  const u32 = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
  const frame = (id: string, body: Array<number>) => [
    ...Buffer.from(id),
    ...syncsafe(body.length),
    0,
    0,
    ...body
  ]
  const leading = paddingBytes > 0 ? frame("APIC", new Array<number>(paddingBytes).fill(0x2a)) : []
  const frames = [
    ...leading,
    ...chapters.flatMap(([ms, title], i) => {
      const tit2 = frame("TIT2", [3, ...Buffer.from(title, "utf8")])
      return frame("CHAP", [
        ...Buffer.from(`ch${i}`),
        0,
        ...u32(ms),
        ...u32(ms + 1000),
        ...u32(0xffffffff),
        ...u32(0xffffffff),
        ...tit2
      ])
    })
  ]
  return new Uint8Array([
    ...Buffer.from("ID3"),
    4,
    0,
    0,
    ...syncsafe(frames.length),
    ...frames,
    ...Buffer.from("audio")
  ])
}

describe("chapter parsing", () => {
  it("reads Podcasting 2.0 JSON chapters, sorted, without hidden ones", () => {
    expect(
      fromJsonChapters({
        chapters: [
          { startTime: 400, title: "The city in 1977", img: "https://c.test/2.jpg" },
          { startTime: 0, title: "Cold open" },
          { startTime: 200, title: "Ad", toc: false }
        ]
      })
    ).toEqual([
      { start: 0, title: "Cold open", artworkUrl: null, url: null },
      { start: 400, title: "The city in 1977", artworkUrl: "https://c.test/2.jpg", url: null }
    ])
  })

  it.each(vectors.cases)("reads $name", ({ base64, chapters }) => {
    expect(fromId3(Buffer.from(base64, "base64"))).toEqual(
      chapters.map(({ artwork, ...chapter }) => ({ ...chapter, artworkUrl: artwork }))
    )
  })
})

const network = (calls: Ref.Ref<Array<string>>) =>
  Layer.succeed(
    HttpClient.HttpClient,
    HttpClient.make((request) =>
      Effect.gen(function* () {
        yield* Ref.update(calls, (all) => [...all, request.url])
        if (request.url.endsWith(".json")) {
          return HttpClientResponse.fromWeb(
            request,
            Response.json({ chapters: [{ startTime: 0, title: "From JSON" }] })
          )
        }
        return HttpClientResponse.fromWeb(
          request,
          new Response(id3([[0, "From ID3"]]), { status: 206 })
        )
      })
    )
  )

describe("Chapters.forEpisode", () => {
  it.effect("prefers JSON chapters, falls back to ID3, and stores the result once", () =>
    Effect.gen(function* () {
      const calls = yield* Ref.make<Array<string>>([])
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert({ id: "s", feed_url: "f", title: "t", subscribed_at: 0 })}`
        const episode = (id: string, chapters_url: string | null) => ({
          id,
          subscription_id: "s",
          guid: id,
          title: id,
          description: "",
          published: 0,
          audio_url: `https://cdn.test/${id}.mp3`,
          chapters_url
        })
        yield* sql`INSERT INTO episode ${sql.insert([episode("json", "https://c.test/ch.json"), episode("id3", null)])}`
        const chapters = yield* Chapters

        assert.deepStrictEqual(
          (yield* chapters.forEpisode("json")).map((c) => c.title),
          ["From JSON"]
        )
        assert.deepStrictEqual(
          (yield* chapters.forEpisode("id3")).map((c) => c.title),
          ["From ID3"]
        )
        yield* chapters.forEpisode("json")
        assert.strictEqual((yield* Ref.get(calls)).length, 2)
        const [stored] = yield* sql<{
          chapters: string
        }>`SELECT chapters FROM episode WHERE id = 'id3'`
        assert.include(stored?.chapters ?? "", "From ID3")
        const missing = yield* chapters.forEpisode("nope").pipe(Effect.flip)
        assert.strictEqual(missing._tag, "EpisodeNotFound")
      }).pipe(
        Effect.provide(
          Chapters.layer.pipe(
            Layer.provide(network(calls)),
            Layer.provideMerge(Database.layer(":memory:"))
          )
        )
      )
    })
  )
})

describe("chapters cache", () => {
  const subscriptionId = "sub_6f1d2c3b-8a4e-4f5a-9b7c-0d1e2f3a4b5c"
  const episodeId = "ep_3fa2c1d0b9e8f7a6c5d4e3f2"
  const services = Chapters.layer.pipe(
    Layer.provide(network(Ref.makeUnsafe<Array<string>>([]))),
    Layer.provideMerge(Database.layer(":memory:"))
  )

  it.effect("fetching an Episode's chapters does not advance the Library cursor", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription ${sql.insert({ id: subscriptionId, feed_url: "https://feed.test/rss", title: "Show", subscribed_at: 0 })}`
      yield* sql`INSERT INTO episode ${sql.insert({
        id: episodeId,
        subscription_id: subscriptionId,
        guid: "guid-1",
        title: "Episode",
        description: "",
        published: 0,
        audio_url: "https://cdn.test/1.mp3",
        chapters_url: "https://c.test/ch.json"
      })}`
      const before = yield* cursors
      const chapters = yield* (yield* Chapters).forEpisode(episodeId)
      assert.deepStrictEqual(
        chapters.map((c) => c.title),
        ["From JSON"]
      )
      const [stored] = yield* sql<{ fetched: number | null }>`
        SELECT chapters_fetched_at AS fetched FROM episode WHERE id = ${episodeId}`
      assert.isNotNull(stored?.fetched)
      assert.strictEqual((yield* cursors).library, before.library)

      // A catalogue edit still advances it.
      yield* sql`UPDATE episode SET title = 'Renamed' WHERE id = ${episodeId}`
      assert.isAbove((yield* cursors).library, before.library)
    }).pipe(Effect.provide(services))
  )

  it.effect("every other episode column still records a catalogue change", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const columns = yield* sql<{ name: string }>`SELECT name FROM pragma_table_info('episode')`
      assert.sameMembers(
        [...episodeCatalogueColumns, "chapters", "chapters_fetched_at"],
        columns.map((c) => c.name)
      )
    }).pipe(Effect.provide(services))
  )
})

const parseRange = (header: string | undefined) => {
  const match = header?.match(/^bytes=(\d+)-(\d+)$/)
  return match ? { start: Number(match[1]), end: Number(match[2]) } : null
}

const seedEpisode = (id: string) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`INSERT INTO subscription ${sql.insert({ id: "s", feed_url: "f", title: "t", subscribed_at: 0 })}`
    yield* sql`INSERT INTO episode ${sql.insert({
      id,
      subscription_id: "s",
      guid: id,
      title: id,
      description: "",
      published: 0,
      audio_url: `https://cdn.test/${id}.mp3`,
      chapters_url: null
    })}`
  })

describe("two-stage adaptive ID3 probe and in-flight dedup", () => {
  it("parses id3TagByteLength including optional ID3v2.4 footer", () => {
    expect(id3TagByteLength(new Uint8Array([0x49, 0x44, 0x33]))).toBeNull()
    expect(id3TagByteLength(Buffer.from("not-an-id3-file"))).toBeNull()
    // Version 2 is unsupported
    expect(id3TagByteLength(new Uint8Array([0x49, 0x44, 0x33, 2, 0, 0, 0, 0, 0, 10]))).toBeNull()
    // Non-syncsafe size byte (MSB set)
    expect(id3TagByteLength(new Uint8Array([0x49, 0x44, 0x33, 4, 0, 0, 0, 0, 0, 0x80]))).toBeNull()
    // ID3v2.3 without footer: 10 + 256 = 266
    expect(id3TagByteLength(new Uint8Array([0x49, 0x44, 0x33, 3, 0, 0, 0, 0, 2, 0]))).toBe(266)
    // ID3v2.4 with footer flag 0x10: 10 + 256 + 10 = 276
    expect(id3TagByteLength(new Uint8Array([0x49, 0x44, 0x33, 4, 0, 0x10, 0, 0, 2, 0]))).toBe(276)
  })

  it.effect("stops after one 16 KiB request for a non-ID3 file", () =>
    Effect.gen(function* () {
      const ranges: Array<string | undefined> = []
      const file = new Uint8Array(64 * 1024).fill(0xff)
      const client = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) => {
          ranges.push(request.headers.range)
          const r = parseRange(request.headers.range)
          const slice = r ? file.subarray(r.start, r.end + 1) : file
          return Effect.succeed(
            HttpClientResponse.fromWeb(request, new Response(slice, { status: 206 }))
          )
        })
      )
      yield* Effect.gen(function* () {
        yield* seedEpisode("non-id3")
        const chapters = yield* (yield* Chapters).forEpisode("non-id3")
        expect(chapters).toEqual([])
      }).pipe(
        Effect.provide(
          Chapters.layer.pipe(Layer.provide(client), Layer.provideMerge(Database.layer(":memory:")))
        )
      )
      expect(ranges).toEqual([`bytes=0-${initialProbeBytes - 1}`])
    })
  )

  it.effect("stops after one 16 KiB request when ID3 tag fits within 16 KiB", () =>
    Effect.gen(function* () {
      const ranges: Array<string | undefined> = []
      const tag = id3([[1000, "Intro"]])
      const file = new Uint8Array(64 * 1024)
      file.set(tag, 0)
      const client = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) => {
          ranges.push(request.headers.range)
          const r = parseRange(request.headers.range)
          const slice = r ? file.subarray(r.start, r.end + 1) : file
          return Effect.succeed(
            HttpClientResponse.fromWeb(request, new Response(slice, { status: 206 }))
          )
        })
      )
      yield* Effect.gen(function* () {
        yield* seedEpisode("small-id3")
        const chapters = yield* (yield* Chapters).forEpisode("small-id3")
        expect(chapters.map((c) => c.title)).toEqual(["Intro"])
      }).pipe(
        Effect.provide(
          Chapters.layer.pipe(Layer.provide(client), Layer.provideMerge(Database.layer(":memory:")))
        )
      )
      expect(ranges).toEqual([`bytes=0-${initialProbeBytes - 1}`])
    })
  )

  it.effect(
    "issues a targeted second Range request for exact remaining bytes on large ID3 tags",
    () =>
      Effect.gen(function* () {
        const ranges: Array<string | undefined> = []
        const tag = id3([[2000, "Deep Chapter"]], 32 * 1024)
        const tagLength = id3TagByteLength(tag)!
        expect(tagLength).toBeGreaterThan(initialProbeBytes)
        const file = new Uint8Array(tagLength + 64 * 1024)
        file.set(tag, 0)
        const client = Layer.succeed(
          HttpClient.HttpClient,
          HttpClient.make((request) => {
            ranges.push(request.headers.range)
            const r = parseRange(request.headers.range)
            const slice = r ? file.subarray(r.start, r.end + 1) : file
            return Effect.succeed(
              HttpClientResponse.fromWeb(request, new Response(slice, { status: 206 }))
            )
          })
        )
        yield* Effect.gen(function* () {
          yield* seedEpisode("large-id3")
          const chapters = yield* (yield* Chapters).forEpisode("large-id3")
          expect(chapters.map((c) => c.title)).toEqual(["Deep Chapter"])
        }).pipe(
          Effect.provide(
            Chapters.layer.pipe(
              Layer.provide(client),
              Layer.provideMerge(Database.layer(":memory:"))
            )
          )
        )
        expect(ranges).toEqual([
          `bytes=0-${initialProbeBytes - 1}`,
          `bytes=${initialProbeBytes}-${tagLength - 1}`
        ])
      })
  )

  it.effect(
    "aborts streaming early at byte cap when server ignores Range and sends 200 OK with 2 MiB body",
    () =>
      Effect.gen(function* () {
        const ranges: Array<string | undefined> = []
        const cancelled = vi.fn()
        const tag = id3([[3000, "After Artwork"]], 32 * 1024)
        const tagLength = id3TagByteLength(tag)!
        const totalBody = new Uint8Array(2 * 1024 * 1024)
        totalBody.set(tag, 0)
        const chunkSize = 8 * 1024
        const bytesPulledPerRequest: Array<number> = []

        const client = Layer.succeed(
          HttpClient.HttpClient,
          HttpClient.make((request) => {
            ranges.push(request.headers.range)
            let offset = 0
            const reqIndex = bytesPulledPerRequest.push(0) - 1
            const stream = new ReadableStream<Uint8Array>({
              pull(controller) {
                if (offset >= totalBody.length) {
                  controller.close()
                  return
                }
                const next = totalBody.subarray(
                  offset,
                  Math.min(offset + chunkSize, totalBody.length)
                )
                offset += next.length
                bytesPulledPerRequest[reqIndex] = offset
                controller.enqueue(next)
              },
              cancel: cancelled
            })
            return Effect.succeed(
              HttpClientResponse.fromWeb(request, new Response(stream, { status: 200 }))
            )
          })
        )
        yield* Effect.gen(function* () {
          yield* seedEpisode("no-range-2mb")
          const chapters = yield* (yield* Chapters).forEpisode("no-range-2mb")
          expect(chapters.map((c) => c.title)).toEqual(["After Artwork"])
        }).pipe(
          Effect.provide(
            Chapters.layer.pipe(
              Layer.provide(client),
              Layer.provideMerge(Database.layer(":memory:"))
            )
          )
        )
        expect(ranges).toEqual([
          `bytes=0-${initialProbeBytes - 1}`,
          `bytes=${initialProbeBytes}-${tagLength - 1}`
        ])
        expect(cancelled).toHaveBeenCalledTimes(2)
        // Neither stage came anywhere close to reading the 2 MiB body.
        expect(bytesPulledPerRequest[0]).toBeLessThanOrEqual(initialProbeBytes + chunkSize)
        expect(bytesPulledPerRequest[1]).toBeLessThanOrEqual(tagLength + chunkSize)
      })
  )

  it.effect("deduplicates concurrent forEpisode requests into one upstream fetch", () =>
    Effect.gen(function* () {
      const started = yield* Deferred.make<void>()
      const release = yield* Deferred.make<void>()
      let fetches = 0
      const client = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) =>
          Effect.gen(function* () {
            fetches++
            yield* Deferred.succeed(started, undefined)
            yield* Deferred.await(release)
            return HttpClientResponse.fromWeb(
              request,
              new Response(id3([[0, "Shared Chapter"]]), { status: 206 })
            )
          })
        )
      )
      yield* Effect.gen(function* () {
        yield* seedEpisode("concurrent")
        const chapters = yield* Chapters
        const fibers = yield* Effect.forEach([1, 2, 3, 4, 5], () =>
          Effect.forkChild(chapters.forEpisode("concurrent"))
        )
        yield* Deferred.await(started)
        yield* Effect.yieldNow
        yield* Deferred.succeed(release, undefined)
        const results = yield* Effect.forEach(fibers, Fiber.join)
        for (const result of results) {
          expect(result.map((c) => c.title)).toEqual(["Shared Chapter"])
        }
        expect(fetches).toBe(1)
      }).pipe(
        Effect.provide(
          Chapters.layer.pipe(Layer.provide(client), Layer.provideMerge(Database.layer(":memory:")))
        )
      )
    })
  )
})
