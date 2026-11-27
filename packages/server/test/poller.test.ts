import { readFileSync } from "node:fs"
import { assert, describe, expect, it, vi } from "@effect/vitest"
import { feedPollDecision } from "@podlist/feeds/polling"
import { Effect, Layer } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import vectors from "../../domain/protocol/feed-polling.json" with { type: "json" }
import * as Database from "../src/Database.ts"
import { Library } from "../src/Library.ts"
import { backoffMillis, Poller } from "../src/Poller.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")
const minute = 60_000

describe("backoff", () => {
  it("doubles from 30 minutes and caps at a day", () => {
    expect([0, 1, 2, 3].map(backoffMillis)).toEqual([0, 30 * minute, 60 * minute, 120 * minute])
    expect(backoffMillis(20)).toBe(24 * 60 * minute)
  })
})

// "good" serves the fixture; "bad" answers 500.
const network = Layer.succeed(
  HttpClient.HttpClient,
  HttpClient.make((request) =>
    Effect.succeed(
      HttpClientResponse.fromWeb(
        request,
        request.url.includes("bad")
          ? new Response("down", { status: 500 })
          : new Response(xml, { status: 200 })
      )
    )
  )
)

describe("refreshAll", () => {
  it.effect("refreshes active feeds, records failures, then backs off from them", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const sub = (id: string, unsubscribed: number | null = null) => ({
        id,
        feed_url: `https://example.test/${id}.xml`,
        title: id,
        subscribed_at: 0,
        unsubscribed_at: unsubscribed
      })
      yield* sql`INSERT INTO subscription ${sql.insert([sub("good"), sub("bad"), sub("old", 1)])}`
      const poller = yield* Poller

      const first = yield* poller.refreshAll({ respectBackoff: true })
      assert.deepStrictEqual(first, { checked: 2, updated: 1, notModified: 0, failed: 1 })
      const [bad] = yield* sql<{ failures: number; last_error: string }>`
        SELECT failures, last_error FROM feed_state WHERE subscription_id = 'bad'`
      assert.strictEqual(bad?.failures, 1)
      assert.include(bad?.last_error ?? "", "500")

      // Straight away, the failing feed is still backing off; a manual refresh ignores that.
      const scheduled = yield* poller.refreshAll({ respectBackoff: true })
      assert.strictEqual(scheduled.failed, 0)
      const manual = yield* poller.refreshAll({ respectBackoff: false })
      assert.strictEqual(manual.failed, 1)
    }).pipe(
      Effect.provide(
        Poller.layer.pipe(
          Layer.provideMerge(Library.layer),
          Layer.provide(network),
          Layer.provideMerge(Database.layer(":memory:"))
        )
      )
    )
  )
})

it.effect("replays the server sweep schedule, persisted outcomes and conditional requests", () =>
  Effect.gen(function* () {
    let step = vectors.server[0]
    const requests: Record<string, string>[] = []
    const publisher = Layer.succeed(
      HttpClient.HttpClient,
      HttpClient.make((req) =>
        Effect.sync(() => {
          if (!step) throw new Error("No scheduled response")
          requests.push({ ...req.headers })
          const headers = new Headers()
          if (step.etag) headers.set("etag", step.etag)
          if (step.lastModified) headers.set("last-modified", step.lastModified)
          return HttpClientResponse.fromWeb(
            req,
            new Response(step.status === 304 ? null : xml, { status: step.status, headers })
          )
        })
      )
    )
    const clock = vi.spyOn(Date, "now")
    yield* Effect.gen(function* () {
      const poller = yield* Poller
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription (id,feed_url,title,subscribed_at) VALUES ('s','https://example.test/feed','Feed',0)`
      for (const attempt of vectors.server) {
        step = attempt
        clock.mockReturnValue(attempt.now)
        requests.length = 0
        yield* poller.refreshAll({ respectBackoff: attempt.automatic })
        expect(requests.length).toBe(attempt.due ? 1 : 0)
        if (attempt.due)
          expect(
            Object.fromEntries(
              Object.entries(requests[0] ?? {}).filter(([k]) => k.startsWith("if-"))
            )
          ).toEqual(attempt.headers)
        const [state] = yield* sql<{
          checkedAt: number
          failures: number
          etag: string | null
          lastModified: string | null
        }>`SELECT checked_at AS checkedAt, failures, etag, last_modified AS lastModified FROM feed_state`
        assert.isDefined(state)
        const next = feedPollDecision({ ...state, now: attempt.now, successInterval: 0 })
        expect({
          ...state,
          backoff: backoffMillis(state.failures),
          nextCheckAt: next.nextCheckAt
        }).toEqual(attempt.expected)
      }
    }).pipe(
      Effect.provide(
        Poller.layer.pipe(
          Layer.provideMerge(Library.layer),
          Layer.provide(publisher),
          Layer.provideMerge(Database.layer(":memory:"))
        )
      ),
      Effect.ensuring(Effect.sync(() => clock.mockRestore()))
    )
  })
)
