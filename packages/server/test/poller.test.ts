import { readFileSync } from "node:fs"
import { assert, describe, expect, it, vi } from "@effect/vitest"
import { backoffMillis, feedPollDecision } from "@podlist/feeds/polling"
import { Operation } from "@podlist/domain"
import { Deferred, Effect, Fiber, Layer, Result, Schema } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import vectors from "../../domain/protocol/feed-polling.json" with { type: "json" }
import { Catalogue } from "../src/Catalogue.ts"
import * as Database from "../src/Database.ts"
import { Library } from "../src/Library.ts"
import { Poller } from "../src/Poller.ts"
import { Subscriptions } from "../src/Subscriptions.ts"
import { SyncStore } from "../src/SyncStore.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")
const minute = 60_000
const hour = 60 * minute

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
  it.effect("returns to the canonical feed only when due after a stored redirect is gone", () =>
    withClock(0, (at) => {
      const original = sub("old")
      const moved = "https://example.test/moved.xml"
      let movedStatus = 200
      const seen: Array<{
        url: string
        etag: string | undefined
        lastModified: string | undefined
      }> = []
      const publisher = Layer.succeed(
        HttpClient.HttpClient,
        HttpClient.make((request) =>
          Effect.sync(() => {
            seen.push({
              url: request.url,
              etag: request.headers["if-none-match"],
              lastModified: request.headers["if-modified-since"]
            })
            const response =
              request.url === moved
                ? new Response(movedStatus === 200 ? xml : null, {
                    status: movedStatus,
                    headers: { etag: '"moved"', "last-modified": "Tue, 14 Nov 2023 12:00:00 GMT" }
                  })
                : movedStatus === 200
                  ? new Response(null, { status: 301, headers: { location: moved } })
                  : new Response(xml)
            return HttpClientResponse.fromWeb(request, response)
          })
        )
      )
      return Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const poller = yield* Poller
        yield* sql`INSERT INTO subscription ${sql.insert(original)}`
        expect((yield* poller.refreshOne(original.id))._tag).toBe("Updated")

        movedStatus = 503
        at(30 * minute)
        yield* poller.refreshOne(original.id).pipe(Effect.flip)
        movedStatus = 410
        at(60 * minute)
        yield* poller.refreshOne(original.id).pipe(Effect.flip)
        expect(yield* poller.refreshOne(original.id)).toEqual({
          _tag: "NotDue",
          checkedAt: 60 * minute
        })
        at(119 * minute)
        expect((yield* poller.refreshOne(original.id))._tag).toBe("NotDue")
        at(120 * minute)
        expect((yield* poller.refreshOne(original.id))._tag).toBe("Updated")

        expect(seen.map(({ url }) => url)).toEqual([
          original.feed_url,
          moved,
          moved,
          moved,
          original.feed_url
        ])
        expect(seen.at(-1)).toEqual({
          url: original.feed_url,
          etag: undefined,
          lastModified: undefined
        })
      }).pipe(
        Effect.provide(
          Poller.layer.pipe(
            Layer.provide(Library.layer),
            Layer.provide(publisher),
            Layer.provideMerge(Database.layer(":memory:"))
          )
        )
      )
    })
  )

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

  it.effect("a forced check retries a failing feed and updates its next ordinary check", () =>
    withClock(10 * hour, (at) =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO subscription ${sql.insert([sub("bad")])}`
        const poller = yield* Poller
        assert.strictEqual((yield* poller.refreshAll).failed, 1)
        at(10 * hour + minute)
        const retry = yield* poller.refreshOne("bad", { force: true }).pipe(Effect.result)
        assert.strictEqual(retry._tag, "Failure")
        // The second failure doubles the delay to an hour, starting at the retry.
        at(11 * hour)
        assert.deepStrictEqual(yield* poller.refreshOne("bad"), {
          _tag: "NotDue",
          checkedAt: 10 * hour + minute
        })
        at(11 * hour + minute)
        assert.strictEqual((yield* poller.refreshAll).failed, 1)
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

/**
 * A publisher whose answers wait until `release` for the feeds in `held`. Each request is
 * recorded as it is made, before it waits, so a second fetch shows up at once.
 */
const heldPublisher = (held: ReadonlySet<string>, status = 200) =>
  Effect.gen(function* () {
    const release = yield* Deferred.make<void>()
    const requested: string[] = []
    const layer = Layer.succeed(
      HttpClient.HttpClient,
      HttpClient.make((request) =>
        Effect.gen(function* () {
          const id = new URL(request.url).pathname.slice(1, -".xml".length)
          requested.push(id)
          if (held.has(id)) yield* Deferred.await(release)
          return HttpClientResponse.fromWeb(request, new Response(xml, { status }))
        })
      )
    )
    return { layer, requested, release: Deferred.succeed(release, undefined) }
  })

/** Lets forked checks run until each is waiting on the publisher or a lock. */
const settle = Effect.yieldNow.pipe(Effect.repeat({ times: 100 }))
const until = (done: () => boolean) =>
  Effect.yieldNow.pipe(Effect.repeat({ until: done, times: 10_000 }))
const fetchesOf = (requested: ReadonlyArray<string>) =>
  Object.fromEntries(
    [...new Set(requested)].map((id) => [id, requested.filter((r) => r === id).length])
  )

describe("overlapping checks fetch each feed once", () => {
  it.effect("a stale request for a never-checked unfollowed feed cannot report a fetch", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const poller = yield* Poller
      yield* sql`INSERT INTO subscription ${sql.insert(sub("gone", 1))}`
      for (const force of [false, true]) {
        const error = yield* poller.refreshOne("gone", { force }).pipe(Effect.flip)
        expect(error._tag).toBe("SubscriptionNotFound")
      }
      expect(yield* sql`SELECT * FROM feed_state`).toEqual([])
    }).pipe(Effect.provide(services))
  )

  it.effect("a failed first Subscribe never reaches a mirror or succeeds for a second caller", () =>
    Effect.gen(function* () {
      const publisher = yield* heldPublisher(new Set(["first"]), 503)
      yield* Effect.gen(function* () {
        const subscriptions = yield* Subscriptions
        const catalogue = yield* Catalogue
        const poller = yield* Poller
        const subscribe = subscriptions
          .subscribe("https://example.test/first.xml")
          .pipe(Effect.flip)
        const first = yield* Effect.forkChild(subscribe)
        yield* until(() => publisher.requested.length > 0)
        const second = yield* Effect.forkChild(subscribe)
        const sweep = yield* Effect.forkChild(poller.refreshAll)
        yield* settle
        expect(yield* subscriptions.list).toEqual([])
        expect((yield* catalogue.changes(0)).subscriptions).toEqual([])
        yield* publisher.release
        expect((yield* Fiber.join(first)).message).toContain("503")
        expect((yield* Fiber.join(second)).message).toContain("503")
        expect((yield* Fiber.join(sweep)).skipped).toEqual([])
        expect(publisher.requested).toEqual(["first"])
        expect((yield* catalogue.changes(0)).cursor).toBe(0)
      }).pipe(
        Effect.provide(
          Layer.mergeAll(Subscriptions.layer, Catalogue.layer, Poller.layer).pipe(
            Layer.provide(Library.layer),
            Layer.provide(publisher.layer),
            Layer.provide(Database.layer(":memory:"))
          )
        )
      )
    })
  )

  it.effect("a sweep waits for Subscribe's first check and sees its result", () =>
    Effect.gen(function* () {
      const publisher = yield* heldPublisher(new Set(["first"]))
      yield* Effect.gen(function* () {
        const subscriptions = yield* Subscriptions
        const poller = yield* Poller
        const subscribe = subscriptions.subscribe("https://example.test/first.xml")
        const first = yield* Effect.forkChild(subscribe)
        yield* until(() => publisher.requested.length > 0)
        const second = yield* Effect.forkChild(subscribe)
        const sweep = yield* Effect.forkChild(poller.refreshAll)
        yield* settle
        yield* publisher.release
        const followed = yield* Fiber.join(first)
        expect(followed.title).toBe("Night Shift Histories")
        expect(yield* Fiber.join(second)).toEqual(followed)
        const summary = yield* Fiber.join(sweep)
        expect(summary.checked).toBe(0)
        expect(summary.skipped.map((s) => s.subscriptionId)).toEqual([followed.id])
        expect(publisher.requested).toEqual(["first"])
      }).pipe(
        Effect.provide(
          Layer.mergeAll(Subscriptions.layer, Poller.layer).pipe(
            Layer.provideMerge(Library.layer),
            Layer.provide(publisher.layer),
            Layer.provideMerge(Database.layer(":memory:"))
          )
        )
      )
    })
  )

  it.effect("Refresh All while the sweep is fetching waits for it and skips those feeds", () =>
    withClock(10 * hour, () =>
      Effect.gen(function* () {
        const publisher = yield* heldPublisher(new Set(["a", "b"]))
        yield* Effect.gen(function* () {
          const sql = yield* SqlClient.SqlClient
          const poller = yield* Poller
          yield* sql`INSERT INTO subscription ${sql.insert([sub("a"), sub("b")])}`
          const sweep = yield* Effect.forkChild(poller.refreshAll)
          yield* until(() => publisher.requested.length === 2)
          const refreshAll = yield* Effect.forkChild(poller.refreshAll)
          yield* settle
          expect(publisher.requested).toHaveLength(2)
          yield* publisher.release
          expect((yield* Fiber.join(sweep)).checked).toBe(2)
          const second = yield* Fiber.join(refreshAll)
          expect(second.checked).toBe(0)
          assert.sameDeepMembers(
            [...second.skipped],
            [
              { subscriptionId: "a", checkedAt: 10 * hour },
              { subscriptionId: "b", checkedAt: 10 * hour }
            ]
          )
          expect(fetchesOf(publisher.requested)).toEqual({ a: 1, b: 1 })
        }).pipe(
          Effect.provide(
            Poller.layer.pipe(
              Layer.provideMerge(Library.layer),
              Layer.provide(publisher.layer),
              Layer.provideMerge(Database.layer(":memory:"))
            )
          )
        )
      })
    )
  )

  it.effect("a feed refreshed by hand during the sweep is skipped when the sweep reaches it", () =>
    withClock(10 * hour, () =>
      Effect.gen(function* () {
        // The sweep fetches five feeds at once, so these five hold it before it reaches x.
        const held = ["f1", "f2", "f3", "f4", "f5"]
        const publisher = yield* heldPublisher(new Set(held))
        yield* Effect.gen(function* () {
          const sql = yield* SqlClient.SqlClient
          const poller = yield* Poller
          for (const id of [...held, "x"])
            yield* sql`INSERT INTO subscription ${sql.insert(sub(id))}`
          const sweep = yield* Effect.forkChild(poller.refreshAll)
          yield* until(() => publisher.requested.length === held.length)
          expect(publisher.requested).not.toContain("x")
          assert.strictEqual((yield* poller.refreshOne("x"))._tag, "Updated")
          yield* publisher.release
          const summary = yield* Fiber.join(sweep)
          expect(summary.checked).toBe(held.length)
          expect(summary.skipped).toEqual([{ subscriptionId: "x", checkedAt: 10 * hour }])
          expect(fetchesOf(publisher.requested)).toEqual(
            Object.fromEntries([...held, "x"].map((id) => [id, 1]))
          )
        }).pipe(
          Effect.provide(
            Poller.layer.pipe(
              Layer.provideMerge(Library.layer),
              Layer.provide(publisher.layer),
              Layer.provideMerge(Database.layer(":memory:"))
            )
          )
        )
      })
    )
  )
})
