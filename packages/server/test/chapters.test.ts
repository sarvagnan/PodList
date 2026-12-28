import { episodeCatalogueColumns } from "../src/Catalogue.ts"
import { assert, describe, expect, it, vi } from "@effect/vitest"
import { Deferred, Effect, Fiber, Layer, Ref, Stream } from "effect"
import { HttpClient, HttpClientRequest, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import vectors from "../../domain/protocol/id3-chapters.json" with { type: "json" }
import { fromId3, id3TagByteLength, initialProbeBytes } from "@podlist/feeds/id3"
import { Chapters, fromJsonChapters, readPrefix } from "../src/Chapters.ts"
import * as Database from "../src/Database.ts"
import { parseFeed } from "../src/FeedParser.ts"
import { episodeId, Library } from "../src/Library.ts"
import { cursors } from "../src/Reads.ts"

/** An ID3v2.4 tag with CHAP frames and optional padding before or between them. */
const id3 = (
  chapters: ReadonlyArray<readonly [number, string]>,
  paddingBytes = 0,
  padAfter = 0
) => {
  const syncsafe = (n: number) => [(n >> 21) & 127, (n >> 14) & 127, (n >> 7) & 127, n & 127]
  const u32 = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
  const frame = (id: string, body: Array<number>) => [
    ...Buffer.from(id),
    ...syncsafe(body.length),
    0,
    0,
    ...body
  ]
  const padding = paddingBytes > 0 ? frame("APIC", new Array<number>(paddingBytes).fill(0x2a)) : []
  const chapterFrames = chapters.map(([ms, title], i) => {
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
  const frames = [
    ...chapterFrames.slice(0, padAfter).flat(),
    ...padding,
    ...chapterFrames.slice(padAfter).flat()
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

const seedEpisode = (id: string, chaptersUrl: string | null = null) =>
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
      chapters_url: chaptersUrl
    })}`
  })

describe("streaming JSON chapters", () => {
  const limit = 2 * 1024 * 1024

  it.effect("grows the backing buffer with the bytes read on both transports", () =>
    Effect.gen(function* () {
      const chunks = [Uint8Array.of(1), new Uint8Array(0), Uint8Array.of(2, 3)]
      const web = HttpClientResponse.fromWeb(
        HttpClientRequest.get("https://c.test/ch.json"),
        new Response(ReadableStream.from(chunks))
      )
      const stream: HttpClientResponse.HttpClientResponse["stream"] = Stream.fromIterable(chunks)
      const native = { stream } as HttpClientResponse.HttpClientResponse
      for (const response of [web, native]) {
        const bytes = yield* readPrefix(response, limit + 1)
        expect([...bytes]).toEqual([1, 2, 3])
        expect(bytes.buffer.byteLength).toBe(bytes.length)
      }
    })
  )

  for (const extra of [0, 1]) {
    it.effect(`reads a JSON response of ${limit + extra} bytes with no Content-Length`, () =>
      Effect.gen(function* () {
        const cancelled = vi.fn()
        const client = Layer.succeed(
          HttpClient.HttpClient,
          HttpClient.make((request) => {
            if (!request.url.endsWith(".json")) {
              return Effect.succeed(
                HttpClientResponse.fromWeb(
                  request,
                  new Response(id3([[0, "Fallback"]]), { status: 206 })
                )
              )
            }
            const json = new TextEncoder().encode('{"chapters":[{"startTime":0,"title":"Café"}]}')
            const stream = new ReadableStream<Uint8Array>({
              start(controller) {
                // Split a UTF-8 character and pad with valid JSON whitespace up to the byte boundary.
                const split = json.indexOf(0xc3) + 1
                controller.enqueue(json.subarray(0, split))
                controller.enqueue(json.subarray(split))
                controller.enqueue(new Uint8Array(limit - json.length).fill(32))
                if (extra === 0) controller.close()
                else controller.enqueue(Uint8Array.of(32))
              },
              cancel: cancelled
            })
            return Effect.succeed(HttpClientResponse.fromWeb(request, new Response(stream)))
          })
        )
        yield* Effect.gen(function* () {
          yield* seedEpisode("bounded", "https://c.test/ch.json")
          const chapters = yield* (yield* Chapters).forEpisode("bounded")
          expect(chapters.map((c) => c.title)).toEqual([extra === 0 ? "Café" : "Fallback"])
          expect(cancelled).toHaveBeenCalledTimes(extra)
        }).pipe(
          Effect.provide(
            Chapters.layer.pipe(
              Layer.provide(client),
              Layer.provideMerge(Database.layer(":memory:"))
            )
          )
        )
      })
    )
  }
})

describe("two-stage adaptive ID3 probe and in-flight dedup", () => {
  it.effect("retries a failed second probe instead of saving chapters from the first range", () =>
    Effect.gen(function* () {
      const tag = id3(
        [
          [0, "Opening"],
          [2000, "Later"]
        ],
        32 * 1024,
        1
      )
      expect(fromId3(tag.subarray(0, initialProbeBytes)).map((chapter) => chapter.title)).toEqual([
        "Opening"
      ])
      let secondStatus = 503
      const client = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) => {
          const range = parseRange(request.headers.range)!
          const response =
            range.start > 0 && secondStatus !== 206
              ? new Response(null, { status: secondStatus })
              : new Response(tag.subarray(range.start, range.end + 1), { status: 206 })
          return Effect.succeed(HttpClientResponse.fromWeb(request, response))
        })
      )
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* seedEpisode("retry-id3")
        const chapters = yield* Chapters
        const failure = yield* chapters.forEpisode("retry-id3").pipe(Effect.flip)
        expect(failure._tag).toBe("ChaptersUnavailable")
        expect(
          yield* sql`SELECT chapters, chapters_fetched_at FROM episode WHERE id = 'retry-id3'`
        ).toEqual([{ chapters: "[]", chapters_fetched_at: null }])

        secondStatus = 206
        expect((yield* chapters.forEpisode("retry-id3")).map((chapter) => chapter.title)).toEqual([
          "Opening",
          "Later"
        ])
      }).pipe(
        Effect.provide(
          Chapters.layer.pipe(Layer.provide(client), Layer.provideMerge(Database.layer(":memory:")))
        )
      )
    })
  )

  it.effect(
    "issues a targeted second Range request for exact remaining bytes on large ID3 tags",
    () =>
      Effect.gen(function* () {
        const ranges: Array<string | undefined> = []
        const tag = id3([[2000, "Deep Chapter"]], 1800 * 1024)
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

  it.effect("shares one chapter probe when the first of several callers disconnects", () =>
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
        const first = yield* chapters.forEpisode("concurrent").pipe(Effect.forkChild)
        yield* Deferred.await(started)
        const fibers = yield* Effect.forEach([1, 2, 3, 4], () =>
          Effect.forkChild(chapters.forEpisode("concurrent"))
        )
        yield* Effect.yieldNow
        yield* Fiber.interrupt(first)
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

  it.effect("discards chapters from a disconnected probe after the feed replaces the audio", () =>
    Effect.gen(function* () {
      const started = yield* Deferred.make<void>()
      const release = yield* Deferred.make<void>()
      const oldChapters = "https://cdn.test/old.json"
      const newChapters = "https://cdn.test/new.json"
      const client = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) =>
          Effect.gen(function* () {
            if (request.url === oldChapters) {
              yield* Deferred.succeed(started, undefined)
              yield* Deferred.await(release)
            } else {
              expect(request.url).toBe(newChapters)
            }
            return HttpClientResponse.fromWeb(
              request,
              Response.json({
                chapters: [
                  { startTime: 0, title: request.url === oldChapters ? "Old" : "Replacement" }
                ]
              })
            )
          })
        )
      )
      const feed = (audio: string, chapters: string, duration: number) =>
        parseFeed(`
        <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
            xmlns:podcast="https://podcastindex.org/namespace/1.0">
          <channel><title>Show</title><item><guid>episode</guid><title>Episode</title>
            <enclosure url="https://cdn.test/${audio}.mp3" type="audio/mpeg"/>
            <itunes:duration>${duration}</itunes:duration>
            <podcast:chapters url="${chapters}" type="application/json+chapters"/>
          </item></channel>
        </rss>`)
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
          VALUES ('s', 'https://feed.test/rss', 'Show', 0)`
        const library = yield* Library
        const chapters = yield* Chapters
        const id = episodeId("s", "episode")
        yield* library.store("s", feed("old", oldChapters, 300))

        const first = yield* chapters.forEpisode(id).pipe(Effect.forkChild)
        yield* Deferred.await(started)
        yield* Fiber.interrupt(first)
        expect(yield* library.store("s", feed("new", newChapters, 500))).toEqual({
          added: 0,
          changed: 1
        })

        // A caller that knows the replacement must not receive the old probe’s answer.
        const pending = yield* chapters
          .forEpisode(id)
          .pipe(Effect.flip, Effect.forkChild({ startImmediately: true }))
        yield* Deferred.succeed(release, undefined)
        expect((yield* Fiber.join(pending))._tag).toBe("ChaptersUnavailable")
        expect(yield* sql`SELECT chapters_fetched_at FROM episode WHERE id = ${id}`).toEqual([
          { chapters_fetched_at: null }
        ])
        expect((yield* chapters.forEpisode(id)).map((chapter) => chapter.title)).toEqual([
          "Replacement"
        ])
      }).pipe(
        Effect.provide(
          Layer.mergeAll(Library.layer, Chapters.layer).pipe(
            Layer.provide(client),
            Layer.provideMerge(Database.layer(":memory:"))
          )
        )
      )
    })
  )
})
