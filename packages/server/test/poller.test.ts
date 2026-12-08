import { readFileSync } from "node:fs"
import { assert, describe, expect, it, vi } from "@effect/vitest"
import { feedPollDecision } from "@podlist/feeds/polling"
import { Operation } from "@podlist/domain"
import { Deferred, Effect, Layer, Result, Schema } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import vectors from "../../domain/protocol/feed-polling.json" with { type: "json" }
import * as Database from "../src/Database.ts"
import { Library } from "../src/Library.ts"
import { backoffMillis, Poller } from "../src/Poller.ts"
import { SyncStore } from "../src/SyncStore.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")
const minute = 60_000
const hour = 60 * minute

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

const services = Poller.layer.pipe(
  Layer.provideMerge(SyncStore.layer),
  Layer.provideMerge(Library.layer),
  Layer.provide(network),
  Layer.provideMerge(Database.layer(":memory:"))
)

const sub = (id: string, unsubscribed: number | null = null) => ({
  id,
  feed_url: `https://example.test/${id}.xml`,
  title: id,
  subscribed_at: 0,
  unsubscribed_at: unsubscribed
})

/** Runs `body` with Date.now under the test's control, starting at `start`. */
const withClock = <A, E, R>(
  start: number,
  body: (at: (now: number) => void) => Effect.Effect<A, E, R>
) =>
  Effect.suspend(() => {
    const clock = vi.spyOn(Date, "now").mockReturnValue(start)
    return body((now) => clock.mockReturnValue(now)).pipe(
      Effect.ensuring(Effect.sync(() => clock.mockRestore()))
    )
  })

let sequence = 0
const setInterval = (minutes: number) =>
  Effect.gen(function* () {
    const store = yield* SyncStore
    yield* store.push([
      Schema.decodeUnknownSync(Operation.Operation)({
        id: `interval-${++sequence}`,
        deviceId: "phone",
        sequence,
        recordedAt: Date.now(),
        change: { _tag: "SetFeedRefreshInterval", minutes }
      })
    ])
  })

describe("refreshAll", () => {
  it.effect("refreshes due feeds, records failures, then skips them until due", () =>
    withClock(10 * hour, (at) =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert([sub("good"), sub("bad"), sub("old", 1)])}`
        const poller = yield* Poller

        const first = yield* poller.refreshAll
        assert.deepStrictEqual(first, {
          checked: 2,
          updated: 1,
          notModified: 0,
          failed: 1,
          skipped: []
        })
        const [bad] = yield* sql<{ failures: number; last_error: string }>`
          SELECT failures, last_error FROM feed_state WHERE subscription_id = 'bad'`
        assert.strictEqual(bad?.failures, 1)
        assert.include(bad?.last_error ?? "", "500")

        // Straight away, nothing is due: Refresh All says when each feed was last checked.
        at(10 * hour + 29 * minute)
        const soon = yield* poller.refreshAll
        assert.strictEqual(soon.checked, 0)
        assert.sameDeepMembers(
          [...soon.skipped],
          [
            { subscriptionId: "good", checkedAt: 10 * hour },
            { subscriptionId: "bad", checkedAt: 10 * hour }
          ]
        )
        at(10 * hour + 30 * minute)
        const due = yield* poller.refreshAll
        assert.deepStrictEqual([due.checked, due.failed, due.skipped], [2, 1, []])
      }).pipe(Effect.provide(services))
    )
  )

  it.effect("uses the synced interval for the sweep, Refresh All and one refresh", () =>
    withClock(10 * hour, (at) =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert([sub("good")])}`
        const poller = yield* Poller
        yield* setInterval(120)
        assert.strictEqual((yield* poller.refreshAll).checked, 1)

        at(11 * hour)
        assert.deepStrictEqual(yield* poller.refreshAll, {
          checked: 0,
          updated: 0,
          notModified: 0,
          failed: 0,
          skipped: [{ subscriptionId: "good", checkedAt: 10 * hour }]
        })
        assert.deepStrictEqual(yield* poller.refreshOne("good"), {
          _tag: "NotDue",
          checkedAt: 10 * hour
        })

        at(12 * hour)
        assert.strictEqual((yield* poller.refreshOne("good"))._tag, "Updated")
        // Shortening the interval applies to the next check at once.
        at(12 * hour + 30 * minute)
        assert.strictEqual((yield* poller.refreshAll).checked, 0)
        yield* setInterval(30)
        assert.strictEqual((yield* poller.refreshAll).checked, 1)
      }).pipe(Effect.provide(services))
    )
  )

  it.effect("checks a new Subscription's feed whatever the interval", () =>
    withClock(10 * hour, () =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* setInterval(1440)
        yield* sql`INSERT INTO subscription ${sql.insert([sub("good")])}`
        const poller = yield* Poller
        assert.strictEqual((yield* poller.refreshOne("good"))._tag, "Updated")
        assert.strictEqual((yield* poller.refreshOne("good"))._tag, "NotDue")
      }).pipe(Effect.provide(services))
    )
  )
})

it.effect("the sweep at server start leaves recently checked feeds alone", () =>
  withClock(10 * hour, () =>
    Effect.gen(function* () {
      const requested: string[] = []
      const fetched = yield* Deferred.make<void>()
      const publisher = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) =>
          Effect.gen(function* () {
            requested.push(request.url)
            yield* Deferred.succeed(fetched, undefined)
            return HttpClientResponse.fromWeb(request, new Response(xml, { status: 200 }))
          })
        )
      )
      const database = Database.layer(":memory:")
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert([sub("recent"), sub("stale")])}`
        yield* sql`INSERT INTO feed_state ${sql.insert([
          { subscription_id: "recent", checked_at: 10 * hour - 5 * minute, failures: 0 },
          { subscription_id: "stale", checked_at: 10 * hour - 31 * minute, failures: 0 }
        ])}`
        // Starting the server starts the sweep.
        yield* Layer.build(Poller.background.pipe(Layer.provide(Poller.layer)))
        yield* Deferred.await(fetched)
        expect(requested).toEqual(["https://example.test/stale.xml"])
      }).pipe(
        Effect.provide(
          Layer.mergeAll(Library.layer.pipe(Layer.provide(publisher))).pipe(
            Layer.provideMerge(database)
          )
        ),
        Effect.scoped
      )
    })
  )
)

const triggers = ["refreshOne", "refreshAll"] as const
it.effect.each(triggers)(
  "replays the shared polling steps with manual checks through %s",
  (manualTrigger) =>
    Effect.gen(function* () {
      let step = vectors.steps[0]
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
        let interval = 30
        for (const attempt of vectors.steps) {
          step = attempt
          clock.mockReturnValue(attempt.now)
          if (attempt.intervalMinutes !== interval) {
            interval = attempt.intervalMinutes
            yield* setInterval(interval)
          }
          requests.length = 0
          const before = yield* sql<{ checkedAt: number }>`
            SELECT checked_at AS checkedAt FROM feed_state`
          if (attempt.trigger === "manual" && manualTrigger === "refreshOne") {
            const result = yield* poller.refreshOne("s").pipe(Effect.result)
            if (!attempt.due)
              assert.deepStrictEqual(
                result,
                Result.succeed({ _tag: "NotDue", checkedAt: before[0]?.checkedAt ?? -1 })
              )
          } else {
            const summary = yield* poller.refreshAll
            assert.deepStrictEqual(
              summary.skipped,
              attempt.due ? [] : [{ subscriptionId: "s", checkedAt: before[0]?.checkedAt ?? -1 }]
            )
          }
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
          const next = feedPollDecision({
            ...state,
            now: attempt.now,
            intervalMillis: attempt.intervalMinutes * minute
          })
          expect({
            ...state,
            backoff: backoffMillis(state.failures),
            nextCheckAt: next.nextCheckAt
          }).toEqual(attempt.expected)
        }
      }).pipe(
        Effect.provide(
          Poller.layer.pipe(
            Layer.provideMerge(SyncStore.layer),
            Layer.provideMerge(Library.layer),
            Layer.provide(publisher),
            Layer.provideMerge(Database.layer(":memory:"))
          )
        ),
        Effect.ensuring(Effect.sync(() => clock.mockRestore()))
      )
    })
)
