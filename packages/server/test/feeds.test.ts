import { readFileSync } from "node:fs"
import { assert, describe, expect, it, vi } from "@effect/vitest"
import { Effect, Layer, Ref } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import * as Database from "../src/Database.ts"
import { parseDuration, parseFeed } from "../src/FeedParser.ts"
import { episodeId, Library } from "../src/Library.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")

describe("feed parser", () => {
  it("reads podcast and Episode fields, skipping items without audio", () => {
    const feed = parseFeed(xml)
    expect(feed).toMatchObject({
      title: "Night Shift Histories",
      author: "Night Shift Media",
      link: "https://example.test/night-shift",
      artworkUrl: "https://example.test/podcast.jpg"
    })
    expect(feed.episodes).toHaveLength(2)
    expect(feed.episodes[0]).toEqual({
      guid: "ns-0212",
      title: "The night the bridge lights went out",
      description: "<p>In the summer of 1977…</p>",
      published: Date.UTC(2026, 10, 4, 6),
      duration: 4324,
      audioUrl: "https://example.test/0212.mp3",
      link: "https://example.test/episodes/0212?from=rss&lang=en",
      artworkUrl: "https://example.test/0212.jpg",
      chaptersUrl: "https://example.test/0212.chapters.json"
    })
    expect(feed.episodes[1]?.guid).toBe("https://example.test/0180.mp3")
    expect(feed.episodes[1]?.link).toBeNull()
  })

  it("parses iTunes durations", () => {
    expect([parseDuration("3600"), parseDuration("60:00"), parseDuration("1:00:00.5")]).toEqual([
      3600, 3600, 3600.5
    ])
    expect(parseDuration("soon")).toBeNull()
  })

  it("rejects documents that are not RSS", () => {
    expect(() => parseFeed("<html><body/></html>")).toThrow(/Not an RSS feed/)
  })
})

/** A fake network: serves the feed once with an ETag, then 304 when asked conditionally. */
const fakeNetwork = (requests: Ref.Ref<Array<Record<string, string>>>) =>
  Layer.succeed(
    HttpClient.HttpClient,
    HttpClient.make((request) =>
      Effect.gen(function* () {
        yield* Ref.update(requests, (all) => [...all, { ...request.headers }])
        const conditional = request.headers["if-none-match"] === '"v1"'
        return HttpClientResponse.fromWeb(
          request,
          conditional
            ? new Response(null, { status: 304 })
            : new Response(xml, { status: 200, headers: { etag: '"v1"' } })
        )
      })
    )
  )

describe("Library refresh", () => {
  it.effect("stores the Back Catalogue, then sends a conditional request", () =>
    Effect.gen(function* () {
      const requests = yield* Ref.make<Array<Record<string, string>>>([])
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert({
          id: "ns",
          feed_url: "https://example.test/feed.xml",
          title: "pending",
          subscribed_at: 0
        })}`
        const library = yield* Library

        const first = yield* library.refresh("ns")
        assert.deepStrictEqual(first, { _tag: "Updated", added: 2, changed: 0 })
        const second = yield* library.refresh("ns")
        assert.deepStrictEqual(second, { _tag: "NotModified" })
        const headers = yield* Ref.get(requests)
        assert.strictEqual(headers[1]?.["if-none-match"], '"v1"')

        const rows = yield* sql<{
          id: string
          title: string
        }>`SELECT id, title FROM episode ORDER BY published DESC`
        assert.deepStrictEqual(
          rows.map((r) => r.id),
          [episodeId("ns", "ns-0212"), episodeId("ns", "https://example.test/0180.mp3")]
        )
        const [sub] = yield* sql<{ title: string }>`SELECT title FROM subscription WHERE id = 'ns'`
        assert.strictEqual(sub?.title, "Night Shift Histories")
      }).pipe(
        Effect.provide(
          Library.layer.pipe(
            Layer.provideMerge(Database.layer(":memory:")),
            Layer.provide(fakeNetwork(requests))
          )
        )
      )
    })
  )

  it.effect("never deletes an Episode the feed stopped listing, and counts changes", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription ${sql.insert({ id: "ns", feed_url: "x", title: "t", subscribed_at: 0 })}`
      const library = yield* Library
      const feed = parseFeed(xml)
      yield* library.store("ns", feed)
      const [newest] = feed.episodes
      assert.isDefined(newest)
      const trimmed = { ...feed, episodes: [{ ...newest, title: "Renamed" }] }
      assert.deepStrictEqual(yield* library.store("ns", trimmed), { added: 0, changed: 1 })
      const [{ count } = { count: 0 }] = yield* sql<{
        count: number
      }>`SELECT count(*) AS count FROM episode`
      assert.strictEqual(count, 2)
    }).pipe(
      Effect.provide(
        Library.layer.pipe(
          Layer.provideMerge(Database.layer(":memory:")),
          Layer.provide(
            Layer.succeed(
              HttpClient.HttpClient,
              HttpClient.make(() => Effect.die("offline"))
            )
          )
        )
      )
    )
  )

  it.effect(
    "persists 301/308 redirect targets in feed_state, preserves canonical feed_url, and updates 304 validators",
    () =>
      Effect.gen(function* () {
        const seen: Array<{ url: string; ifNoneMatch: string | undefined }> = []
        let poll = 0
        const redirectNetwork = Layer.succeed(
          HttpClient.HttpClient,
          HttpClient.make((request) =>
            Effect.sync(() => {
              seen.push({ url: request.url, ifNoneMatch: request.headers["if-none-match"] })
              if (request.url === "https://old.example.test/feed.xml") {
                return HttpClientResponse.fromWeb(
                  request,
                  new Response(null, {
                    status: 301,
                    headers: { location: "https://migrated.example.test/rss.xml" }
                  })
                )
              }
              poll++
              if (poll === 1) {
                return HttpClientResponse.fromWeb(
                  request,
                  new Response(xml, { status: 200, headers: { etag: '"v1"' } })
                )
              }
              if (poll === 2) {
                return HttpClientResponse.fromWeb(
                  request,
                  new Response(null, { status: 304, headers: { etag: '"v2"' } })
                )
              }
              return HttpClientResponse.fromWeb(request, new Response(null, { status: 304 }))
            })
          )
        )
        yield* Effect.gen(function* () {
          const sql = yield* SqlClient.SqlClient
          yield* sql`INSERT INTO subscription ${sql.insert({
            id: "migrated",
            feed_url: "https://old.example.test/feed.xml",
            title: "pending",
            subscribed_at: 0
          })}`
          const library = yield* Library

          assert.deepStrictEqual(yield* library.refresh("migrated"), {
            _tag: "Updated",
            added: 2,
            changed: 0
          })
          // Canonical subscription.feed_url stays untouched; feed_state stores resolved_url.
          const [sub] = yield* sql<{ feed_url: string }>`
            SELECT feed_url FROM subscription WHERE id = 'migrated'`
          assert.strictEqual(sub?.feed_url, "https://old.example.test/feed.xml")
          const [state1] = yield* sql<{ resolved_url: string | null; etag: string | null }>`
            SELECT resolved_url, etag FROM feed_state WHERE subscription_id = 'migrated'`
          assert.strictEqual(state1?.resolved_url, "https://migrated.example.test/rss.xml")
          assert.strictEqual(state1?.etag, '"v1"')

          // Second poll hits the resolved URL directly with If-None-Match and updates ETag on 304.
          assert.deepStrictEqual(yield* library.refresh("migrated"), { _tag: "NotModified" })
          const [state2] = yield* sql<{ etag: string | null }>`
            SELECT etag FROM feed_state WHERE subscription_id = 'migrated'`
          assert.strictEqual(state2?.etag, '"v2"')

          // Third poll sends the refreshed ETag '"v2"'.
          assert.deepStrictEqual(yield* library.refresh("migrated"), { _tag: "NotModified" })
        }).pipe(
          Effect.provide(
            Library.layer.pipe(
              Layer.provideMerge(Database.layer(":memory:")),
              Layer.provide(redirectNetwork)
            )
          )
        )
        expect(seen).toEqual([
          { url: "https://old.example.test/feed.xml", ifNoneMatch: undefined },
          { url: "https://migrated.example.test/rss.xml", ifNoneMatch: undefined },
          { url: "https://migrated.example.test/rss.xml", ifNoneMatch: '"v1"' },
          { url: "https://migrated.example.test/rss.xml", ifNoneMatch: '"v2"' }
        ])
      })
  )

  it.effect("does not persist 302 temporary redirects in feed_state", () =>
    Effect.gen(function* () {
      const seen: Array<string> = []
      const tempRedirectNetwork = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) => {
          seen.push(request.url)
          if (request.url === "https://temp.example.test/feed.xml") {
            return Effect.succeed(
              HttpClientResponse.fromWeb(
                request,
                new Response(null, {
                  status: 302,
                  headers: { location: "https://mirror.example.test/feed.xml" }
                })
              )
            )
          }
          return Effect.succeed(HttpClientResponse.fromWeb(request, new Response(xml)))
        })
      )
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert({
          id: "temp",
          feed_url: "https://temp.example.test/feed.xml",
          title: "pending",
          subscribed_at: 0
        })}`
        const library = yield* Library
        yield* library.refresh("temp")
        const [state] = yield* sql<{ resolved_url: string | null }>`
          SELECT resolved_url FROM feed_state WHERE subscription_id = 'temp'`
        assert.isNull(state?.resolved_url)
      }).pipe(
        Effect.provide(
          Library.layer.pipe(
            Layer.provideMerge(Database.layer(":memory:")),
            Layer.provide(tempRedirectNetwork)
          )
        )
      )
      expect(seen).toEqual([
        "https://temp.example.test/feed.xml",
        "https://mirror.example.test/feed.xml"
      ])
    })
  )

  it.effect("aborts streaming feed reads once the streaming byte limit is exceeded", () =>
    Effect.gen(function* () {
      const cancelled = vi.fn()
      const oneMiB = new Uint8Array(1024 * 1024).fill(0x20)
      let chunksSent = 0
      const oversizedNetwork = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) => {
          const stream = new ReadableStream<Uint8Array>({
            pull(controller) {
              if (chunksSent >= 100) {
                controller.close()
                return
              }
              chunksSent++
              controller.enqueue(oneMiB)
            },
            cancel: cancelled
          })
          return Effect.succeed(HttpClientResponse.fromWeb(request, new Response(stream)))
        })
      )
      const error = yield* Effect.gen(function* () {
        const library = yield* Library
        return yield* library.readFeed("https://huge.example.test/feed.xml").pipe(Effect.flip)
      }).pipe(
        Effect.provide(
          Library.layer.pipe(
            Layer.provideMerge(Database.layer(":memory:")),
            Layer.provide(oversizedNetwork)
          )
        )
      )
      expect(error.message).toContain("too large")
      expect(cancelled).toHaveBeenCalledOnce()
      // Stopped right after crossing 32 MiB instead of buffering all 100 MiB.
      expect(chunksSent).toBeLessThanOrEqual(34)
    })
  )
})
