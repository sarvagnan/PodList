import { readFileSync } from "node:fs"
import { createServer } from "node:http"
import { NodeHttpServer, NodeWS } from "@effect/platform-node"
import { assert, describe, expect, it } from "@effect/vitest"
import { Operation } from "@podlist/domain"
import { Deferred, Effect, Fiber, Layer, Schema } from "effect"
import { HttpClient, HttpClientResponse, HttpRouter, HttpServer } from "effect/http"
import { SqlClient } from "effect/sql"
import { Catalogue } from "../src/Catalogue.ts"
import * as Database from "../src/Database.ts"
import { Library } from "../src/Library.ts"
import * as LibraryCursor from "../src/LibraryCursor.ts"
import { LiveRoute } from "../src/Live.ts"
import { liveWebSocketOptions } from "../src/LiveSocket.ts"
import { Poller } from "../src/Poller.ts"
import { make } from "../src/Reads.ts"
import { Subscriptions } from "../src/Subscriptions.ts"
import { SyncStore } from "../src/SyncStore.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")

// Feeds "a" and "c" answer at once. Feed "b" waits for the gate, then answers with
// `slowAnswer`, so a test can look at the cursors in the middle of a feed check.
let gate = Deferred.makeUnsafe<void>()
let slowAnswer = () => new Response(xml, { status: 200 })
const network = Layer.succeed(
  HttpClient.HttpClient,
  HttpClient.make((request) =>
    Effect.gen(function* () {
      if (request.url.includes("/b.xml")) {
        yield* Deferred.await(gate)
        return HttpClientResponse.fromWeb(request, slowAnswer())
      }
      return HttpClientResponse.fromWeb(request, new Response(xml, { status: 200 }))
    })
  )
)
const services = Layer.mergeAll(Poller.layer, Subscriptions.layer, Catalogue.layer).pipe(
  Layer.provideMerge(Library.layer),
  Layer.provide(network),
  Layer.provideMerge(SyncStore.layer),
  Layer.provideMerge(Database.layer(":memory:"))
)

/** Subscriptions a, b and c; returns the cursors from before any feed was read. */
const setUp = Effect.gen(function* () {
  gate = Deferred.makeUnsafe<void>()
  slowAnswer = () => new Response(xml, { status: 200 })
  const sql = yield* SqlClient.SqlClient
  const sub = (id: string) => ({
    id,
    feed_url: `https://example.test/${id}.xml`,
    title: id,
    subscribed_at: 0
  })
  yield* sql`INSERT INTO subscription ${sql.insert([sub("a"), sub("b")])}`
  return yield* LibraryCursor.latest
})

/** Starts a feed check of a and b, and waits until a's Episodes are stored while b waits. */
const startCheck = (before: { readonly library: number }) =>
  Effect.gen(function* () {
    const poller = yield* Poller
    const check = yield* poller.refreshAll({ respectBackoff: false }).pipe(Effect.forkChild)
    yield* Effect.sleep("5 millis").pipe(
      Effect.andThen(LibraryCursor.latest),
      Effect.repeat({ until: (real) => real.library > before.library })
    )
    return check
  })

const announcedEverywhere = Effect.gen(function* () {
  const reads = yield* make
  return {
    live: (yield* LibraryCursor.announced).library,
    cursorsRead: (yield* reads.cursors).library,
    subscriptionsRead: (yield* reads.subscriptions({})).cursors.library,
    countsRead: (yield* reads.counts).cursors.library
  }
})

const everywhere = (library: number) => ({
  live: library,
  cursorsRead: library,
  subscriptionsRead: library,
  countsRead: library
})

describe("library cursor during a feed check", () => {
  it.live("holds the announced cursor until the check ends, then announces every change", () =>
    Effect.gen(function* () {
      const catalogue = yield* Catalogue
      const before = yield* setUp
      const check = yield* startCheck(before)

      // a's Episodes are stored, but clients are still told the cursor from before the check.
      expect(yield* announcedEverywhere).toEqual(everywhere(before.library))
      const held = yield* catalogue.changes(before.library)
      expect(held).toMatchObject({ cursor: before.library, episodes: [], more: false })

      yield* Deferred.succeed(gate, undefined)
      const summary = yield* Fiber.join(check)
      expect(summary).toMatchObject({ checked: 2, updated: 2, failed: 0 })

      const after = yield* LibraryCursor.latest
      expect(after.library).toBeGreaterThan(before.library)
      expect(yield* announcedEverywhere).toEqual(everywhere(after.library))
      const released = yield* catalogue.changes(before.library, 2000)
      expect(released.cursor).toBe(after.library)
      expect(new Set(released.episodes.map((e) => e.subscriptionId))).toEqual(new Set(["a", "b"]))
    }).pipe(Effect.provide(services))
  )

  it.live("announces a person-made change at once, and the check's later changes at its end", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const catalogue = yield* Catalogue
      const subscriptions = yield* Subscriptions
      const poller = yield* Poller
      const store = yield* SyncStore
      const before = yield* setUp
      const check = yield* startCheck(before)
      const start = (yield* LibraryCursor.announced).library
      expect(start).toBe(before.library)
      // Added after the check chose its feeds, so it does not refresh them.
      yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('c', 'https://example.test/c.xml', 'c', 0), ('d', 'https://example.test/d.xml', 'd', 0)`

      // Unsubscribe: announced up to the real cursor after it, which includes the check's
      // changes so far (a's Episodes), so a client that reads now is truly up to date to there.
      yield* subscriptions.unsubscribe("d")
      const unsubscribed = (yield* LibraryCursor.latest).library
      expect(unsubscribed).toBeGreaterThan(start)
      expect(yield* announcedEverywhere).toEqual(everywhere(unsubscribed))
      const upToPerson = yield* catalogue.changes(start, 2000)
      expect(upToPerson.cursor).toBe(unsubscribed)
      expect(upToPerson.subscriptions.map((s) => s.id)).toContain("d")
      expect(new Set(upToPerson.episodes.map((e) => e.subscriptionId))).toEqual(new Set(["a"]))

      // Refreshing one Subscription and changing its overrides are person-made too.
      yield* poller.refreshOne("c")
      const refreshed = (yield* LibraryCursor.latest).library
      expect(refreshed).toBeGreaterThan(unsubscribed)
      expect((yield* LibraryCursor.announced).library).toBe(refreshed)
      yield* store.push([
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "override-1",
          deviceId: "phone",
          sequence: 1,
          recordedAt: 1,
          change: {
            _tag: "SetSubscriptionOverrides",
            subscriptionId: "c",
            playbackSettings: { speed: 1.5 },
            playedThreshold: null
          }
        })
      ])
      const overridden = (yield* LibraryCursor.latest).library
      expect(overridden).toBeGreaterThan(refreshed)
      expect((yield* LibraryCursor.announced).library).toBe(overridden)

      // A State-only push does not release the hold.
      yield* store.push([
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "star-1",
          deviceId: "phone",
          sequence: 2,
          recordedAt: 2,
          change: { _tag: "SetStar", episodeId: "e", starred: true }
        })
      ])
      yield* sql`UPDATE subscription SET title = 'held' WHERE id = 'a'`
      expect((yield* LibraryCursor.announced).library).toBe(overridden)

      yield* Deferred.succeed(gate, undefined)
      yield* Fiber.join(check)
      const after = (yield* LibraryCursor.latest).library
      expect(after).toBeGreaterThan(overridden)
      expect(yield* announcedEverywhere).toEqual(everywhere(after))
      const rest = yield* catalogue.changes(overridden, 2000)
      expect(rest.cursor).toBe(after)
      expect(new Set(rest.episodes.map((e) => e.subscriptionId))).toEqual(new Set(["b"]))
    }).pipe(Effect.provide(services))
  )

  it.live("releases the hold when a feed fails, when the check is interrupted or fails", () =>
    Effect.gen(function* () {
      const before = yield* setUp

      // b answers 500: the check still ends and announces a's Episodes.
      slowAnswer = () => new Response("down", { status: 500 })
      const failing = yield* startCheck(before)
      expect((yield* LibraryCursor.announced).library).toBe(before.library)
      yield* Deferred.succeed(gate, undefined)
      expect(yield* Fiber.join(failing)).toMatchObject({ updated: 1, failed: 1 })
      const afterFailure = yield* LibraryCursor.latest
      expect((yield* LibraryCursor.announced).library).toBe(afterFailure.library)

      // Interrupted while b is still being fetched.
      gate = Deferred.makeUnsafe<void>()
      const sql = yield* SqlClient.SqlClient
      yield* sql`UPDATE episode SET title = 'Edited' WHERE subscription_id = 'a'`
      const interrupted = yield* startCheck(yield* LibraryCursor.latest)
      const moved = yield* LibraryCursor.latest
      expect((yield* LibraryCursor.announced).library).toBeLessThan(moved.library)
      yield* Fiber.interrupt(interrupted)
      expect((yield* LibraryCursor.announced).library).toBe(moved.library)

      // Any check that fails or dies releases it as well.
      const real = yield* LibraryCursor.latest
      yield* LibraryCursor.feedCheck(
        Effect.gen(function* () {
          yield* sql`UPDATE subscription SET title = 'Renamed' WHERE id = 'a'`
          expect((yield* LibraryCursor.announced).library).toBe(real.library)
          return yield* Effect.fail("boom")
        })
      ).pipe(Effect.flip)
      expect((yield* LibraryCursor.announced).library).toBe(real.library + 1)
    }).pipe(Effect.provide(services))
  )

  it.live("keeps the live socket on the held cursor and notifies once when the check ends", () => {
    const running = HttpRouter.serve(LiveRoute).pipe(
      Layer.provideMerge(
        NodeHttpServer.layer(createServer, {
          port: 0,
          host: "127.0.0.1",
          websocket: liveWebSocketOptions()
        })
      ),
      Layer.provideMerge(services)
    )
    return Effect.gen(function* () {
      const server = yield* HttpServer.HttpServer
      const origin = HttpServer.formatAddress(server.address)
      const before = yield* setUp
      const notices: Array<{ library: number; reset: boolean }> = []
      const socket = new NodeWS.WebSocket(
        `${origin.replace("http:", "ws:")}/api/live?state=0&library=${before.library}`,
        { headers: { origin } }
      )
      socket.on("error", () => {})
      socket.on("message", (data) => notices.push(JSON.parse(data.toString())))
      try {
        const check = yield* startCheck(before)
        // Several notification ticks pass while a's Episodes sit behind the hold.
        yield* Effect.sleep("1200 millis")
        yield* Deferred.succeed(gate, undefined)
        yield* Fiber.join(check)
        const after = yield* LibraryCursor.latest
        yield* Effect.sleep("50 millis").pipe(
          Effect.repeat({ until: () => notices.length >= 2 }),
          Effect.timeout("3 seconds")
        )
        expect(notices.map((n) => [n.library, n.reset])).toEqual([
          [before.library, false],
          [after.library, false]
        ])
      } finally {
        socket.terminate()
      }
    }).pipe(Effect.provide(running))
  })
})

it.effect("caps catalogue changes at the announced cursor, so none is skipped", () =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const catalogue = yield* Catalogue
    const start = yield* LibraryCursor.latest
    assert.strictEqual(start.library, 0)
    yield* LibraryCursor.feedCheck(
      Effect.gen(function* () {
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at) VALUES ('x', 'x', 'x', 0)`
        expect(yield* catalogue.changes(0)).toMatchObject({ cursor: 0, subscriptions: [] })
      })
    )
    expect((yield* catalogue.changes(0)).subscriptions.map((s) => s.id)).toEqual(["x"])
  }).pipe(Effect.provide(services))
)
