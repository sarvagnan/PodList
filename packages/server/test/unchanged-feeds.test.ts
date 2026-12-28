import { readFileSync } from "node:fs"
import { expect, it, vi } from "@effect/vitest"
import { Subscriptions as Api } from "@podlist/api"
import { Effect, Layer, Schema } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import * as Database from "../src/Database.ts"
import * as Parser from "../src/FeedParser.ts"
import { Library } from "../src/Library.ts"
import { Poller } from "../src/Poller.ts"
import { Subscriptions } from "../src/Subscriptions.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")
const url = "https://example.test/feed.xml"
const interval = 30 * 60_000
const updated = { _tag: "Updated", added: 0, changed: 0 }

const run = <E>(
  test: (context: {
    library: Library["Service"]
    subscriptions: Subscriptions["Service"]
    poller: Poller["Service"]
    sql: SqlClient.SqlClient
    respond: (response: Response) => void
    requests: Array<string>
    advance: (minutes?: number) => void
  }) => Effect.Effect<void, E>
) =>
  Effect.gen(function* () {
    let response: Response | undefined
    const requests: Array<string> = []
    const publisher = Layer.succeed(
      HttpClient.HttpClient,
      HttpClient.make((request) =>
        Effect.sync(() => {
          requests.push(request.url)
          const next = response ?? new Response(xml)
          response = undefined
          return HttpClientResponse.fromWeb(request, next)
        })
      )
    )
    const clock = vi.spyOn(Date, "now").mockReturnValue(0)
    yield* Effect.gen(function* () {
      const library = yield* Library
      const subscriptions = yield* Subscriptions
      const poller = yield* Poller
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at) VALUES ('s', ${url}, 'Pending', 0)`
      yield* test({
        library,
        subscriptions,
        poller,
        sql,
        requests,
        respond: (next) => {
          response = next
        },
        advance: (minutes = 30) => clock.mockReturnValue(Date.now() + minutes * 60_000)
      })
    }).pipe(
      Effect.provide(
        Layer.merge(Poller.layer, Subscriptions.layer).pipe(
          Layer.provideMerge(Library.layer),
          Layer.provide(publisher),
          Layer.provideMerge(Database.layer(":memory:"))
        )
      ),
      Effect.ensuring(Effect.sync(() => clock.mockRestore()))
    )
  })

it.effect("a fresh Subscribe seeds the digest for the first identical poll", () =>
  run(({ subscriptions, library, advance }) =>
    Effect.gen(function* () {
      const sub = yield* subscriptions.subscribe(`${url}?new`)
      advance()
      const parse = vi.spyOn(Parser, "parseFeed")
      try {
        expect(yield* library.refresh(sub.id)).toEqual(updated)
        expect(parse).not.toHaveBeenCalled()
      } finally {
        parse.mockRestore()
      }
    })
  )
)

it.effect(
  "a due identical 200 skips parsing, renews the preview and records the new response",
  () =>
    run(({ library, poller, sql, requests, respond, advance }) =>
      Effect.gen(function* () {
        respond(new Response(xml, { headers: { etag: "old" } }))
        yield* poller.refreshAll
        const cursor = yield* sql`SELECT max(seq) FROM catalogue_change`
        advance()
        // A preview fetched after the original expired may differ from the next poll.
        respond(new Response(xml.replace("Night Shift Histories", "Preview")))
        expect((yield* library.readFeed(url)).title).toBe("Preview")
        const parse = vi.spyOn(Parser, "parseFeed")
        try {
          respond(new Response(xml, { headers: { "last-modified": "today" } }))
          expect(yield* poller.refreshAll).toEqual({
            checked: 1,
            updated: 1,
            notModified: 0,
            failed: 0,
            skipped: []
          })
          expect(parse).not.toHaveBeenCalled()
        } finally {
          parse.mockRestore()
        }
        expect(yield* sql`SELECT max(seq) FROM catalogue_change`).toEqual(cursor)
        expect(yield* sql`SELECT etag, last_modified, checked_at FROM feed_state`).toEqual([
          { etag: null, last_modified: "today", checked_at: interval }
        ])
        expect((yield* library.readFeed(url)).title).toBe("Night Shift Histories")
        expect(requests).toHaveLength(3)
        advance(5)
        yield* library.readFeed(url)
        expect(requests).toHaveLength(4)
      })
    )
)

it.effect("checks the stored catalogue after direct stores, deletions and metadata edits", () =>
  run(({ library, sql }) =>
    Effect.gen(function* () {
      yield* library.refresh("s")
      yield* library.store("s", Parser.parseFeed(xml.replace("The night the bridge", "Changed")))
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 1 })
      yield* sql`DELETE FROM episode WHERE guid = 'ns-0212'`
      expect(yield* library.refresh("s")).toEqual({ ...updated, added: 1 })
      yield* sql`UPDATE subscription SET title = 'Changed'`
      expect(yield* library.refresh("s")).toEqual(updated)
      expect(yield* sql`SELECT title FROM subscription`).toEqual([
        { title: "Night Shift Histories" }
      ])
    })
  )
)

it.effect("repairs a brought-over episode even when the row count is unchanged", () =>
  run(({ library, subscriptions, sql }) =>
    Effect.gen(function* () {
      yield* library.refresh("s")
      yield* sql`DELETE FROM episode WHERE guid = 'ns-0212'`
      yield* subscriptions.bringOver(
        Schema.decodeUnknownSync(Api.BringOverRequest)({
          subscriptions: [],
          episodes: [
            {
              feedUrl: url,
              guid: "ns-0212",
              title: "From phone",
              description: "",
              published: 0,
              duration: null,
              audioUrl: "https://example.test/0212.mp3",
              artwork: null,
              chapters: [],
              audioUpdatedAt: null
            }
          ]
        })
      )
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 1 })
      expect(yield* library.refresh("s")).toEqual(updated)
    })
  )
)

it.effect("a broken stream or invalid XML cannot mask a changed or shortened feed", () =>
  run(({ library, sql, respond }) =>
    Effect.gen(function* () {
      yield* library.refresh("s")
      const short = xml.slice(0, xml.indexOf("</item>")) + "</item></channel></rss>"
      respond(
        new Response(
          new ReadableStream({
            start(controller) {
              controller.enqueue(new TextEncoder().encode(short))
            },
            pull(controller) {
              controller.error(new Error("dropped"))
            }
          })
        )
      )
      expect((yield* library.refresh("s").pipe(Effect.flip)).message).toContain("dropped")
      for (let i = 0; i < 2; i++) {
        respond(new Response("<rss><channel><title"))
        yield* library.refresh("s").pipe(Effect.flip)
      }
      expect(yield* sql`SELECT failures FROM feed_state`).toEqual([{ failures: 3 }])
      respond(new Response(short.replace("The night the bridge", "New")))
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 1 })
      expect((yield* library.readFeed(url)).episodes).toHaveLength(1)
      expect(yield* sql`SELECT count(*) AS n FROM episode`).toEqual([{ n: 2 }])
      expect(yield* sql`SELECT failures, last_error FROM feed_state`).toEqual([
        { failures: 0, last_error: null }
      ])
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 1 })
    })
  )
)

it.effect("conflicting duplicate GUIDs still replay both updates on repeated 200s", () =>
  run(({ library, respond }) =>
    Effect.gen(function* () {
      const duplicates = xml.replace("https://example.test/0180.mp3", "ns-0212")
      respond(new Response(duplicates))
      yield* library.refresh("s")
      respond(new Response(duplicates))
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 2 })
    })
  )
)

it.effect("repeated malformed text has the same outcome as storing the parsed feed again", () =>
  run(({ library, respond }) =>
    Effect.gen(function* () {
      const malformed = xml.replace("The night the bridge", "A\0B")
      respond(new Response(malformed))
      yield* library.refresh("s")
      respond(new Response(malformed))
      const repeated = yield* library.refresh("s")
      const counts = yield* library.store("s", Parser.parseFeed(malformed))
      expect(repeated).toEqual({ _tag: "Updated", ...counts })
    })
  )
)

it.effect("revalidates after LRU eviction and records a permanent move on an identical 200", () =>
  run(({ library, sql, requests, respond, advance }) =>
    Effect.gen(function* () {
      yield* library.refresh("s")
      for (let i = 0; i < 16; i++) yield* library.readFeed(`${url}?${i}`)
      advance()
      const moved = "https://moved.test/feed"
      respond(new Response(null, { status: 301, headers: { location: moved } }))
      expect(yield* library.refresh("s")).toEqual(updated)
      expect(yield* sql`SELECT resolved_url FROM feed_state`).toEqual([{ resolved_url: moved }])
      expect((yield* library.readFeed(url)).episodes).toHaveLength(2)
      expect(requests.slice(17)).toEqual([url, moved])
      respond(new Response(null, { status: 304 }))
      expect(yield* library.refresh("s")).toEqual({ _tag: "NotModified" })
      expect(requests.at(-1)).toBe(moved)
    })
  )
)

it.effect("a rolled-back refresh cannot replace a preview or seed the next check", () =>
  run(({ library, sql, respond }) =>
    Effect.gen(function* () {
      yield* library.refresh("s")
      const changed = xml
        .replace("Night Shift Histories", "New show")
        .replace("The night the bridge", "New episode")
      respond(new Response(changed))
      yield* library
        .refresh("s")
        .pipe(Effect.andThen(Effect.fail("rollback")), sql.withTransaction, Effect.flip)
      expect((yield* library.readFeed(url)).title).toBe("Night Shift Histories")
      // SQLite can reuse both rolled-back change numbers for different writes.
      yield* sql`UPDATE subscription SET title = 'Intervening'`
      yield* sql`UPDATE episode SET title = 'Intervening' WHERE guid = 'ns-0212'`
      respond(new Response(changed))
      expect(yield* library.refresh("s")).toEqual({ ...updated, changed: 1 })
      expect((yield* library.readFeed(url)).title).toBe("New show")
    })
  )
)

it.effect("a partial response cannot publish a preview, validator or catalogue update", () =>
  run(({ library, sql, respond }) =>
    Effect.gen(function* () {
      respond(new Response(xml, { headers: { etag: "good" } }))
      yield* library.refresh("s")
      const partial = xml.replace("Night Shift Histories", "Partial")
      for (const response of [
        new Response(partial, { status: 206 }),
        new Response(partial, { headers: { "content-range": "bytes 0-200/300" } }),
        new Response(partial, {
          headers: { "content-encoding": "identity", "content-length": "10000" }
        }),
        new Response(partial, {
          headers: { "content-length": String(Buffer.byteLength(partial) + 1) }
        })
      ]) {
        respond(response)
        expect((yield* library.refresh("s").pipe(Effect.flip))._tag).toBe("FeedError")
      }
      expect(yield* sql`SELECT etag, failures FROM feed_state`).toEqual([
        { etag: "good", failures: 4 }
      ])
      expect(yield* sql`SELECT title FROM subscription`).toEqual([
        { title: "Night Shift Histories" }
      ])
      expect((yield* library.readFeed(url)).title).toBe("Night Shift Histories")
      // A decoded compressed body need not have the same size as the wire payload.
      respond(
        new Response(xml, { headers: { "content-encoding": "gzip", "content-length": "100" } })
      )
      expect(yield* library.refresh("s")).toEqual(updated)
      expect(yield* sql`SELECT failures FROM feed_state`).toEqual([{ failures: 0 }])
    })
  )
)

it.effect("30-minute sweeps keep independent digests across more shows than the preview LRU", () =>
  run(({ poller, sql, advance }) =>
    Effect.gen(function* () {
      for (let i = 0; i < 20; i++) {
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
          VALUES (${"other" + i}, ${url + "?" + i}, 'Other', 0)`
      }
      expect((yield* poller.refreshAll).updated).toBe(21)
      advance()
      yield* sql`UPDATE episode SET description = 'edited' WHERE subscription_id = 's' AND guid = 'ns-0212'`
      const parse = vi.spyOn(Parser, "parseFeed")
      try {
        expect((yield* poller.refreshAll).updated).toBe(21)
        expect(parse).toHaveBeenCalledTimes(1)
        expect(yield* sql`SELECT id FROM episode WHERE description = 'edited'`).toEqual([])
        advance()
        expect((yield* poller.refreshAll).updated).toBe(21)
        expect(parse).toHaveBeenCalledTimes(1)
      } finally {
        parse.mockRestore()
      }
    })
  )
)
