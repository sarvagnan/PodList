import { readFileSync } from "node:fs"
import { createServer } from "node:http"
import { NodeHttpServer, NodeWS } from "@effect/platform-node"
import { assert, describe, expect, it } from "@effect/vitest"
import { Subscriptions as Api } from "@podlist/api"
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

it.live(
  "seeds a new live listener even when existing listeners already saw the current cursor",
  () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const first = yield* Deferred.make<LibraryCursor.CursorSnapshot>()
      const changed = yield* Deferred.make<LibraryCursor.CursorSnapshot>()
      const unsubscribe = LibraryCursor.subscribe(
        sql,
        (snapshot) => {
          if (snapshot.real.library === 0) Deferred.doneUnsafe(first, Effect.succeed(snapshot))
          else Deferred.doneUnsafe(changed, Effect.succeed(snapshot))
        },
        60_000
      )
      try {
        const old = yield* Deferred.await(first).pipe(Effect.timeout("2 seconds"))
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('sub-new', 'https://example.test/new.xml', 'New', 0)`
        LibraryCursor.notify(sql)
        const current = yield* Deferred.await(changed).pipe(Effect.timeout("2 seconds"))
        expect(current.real.library).toBeGreaterThan(old.real.library)

        const joined = yield* Deferred.make<LibraryCursor.CursorSnapshot>()
        const unsubscribeJoined = LibraryCursor.subscribe(
          sql,
          (snapshot) => {
            Deferred.doneUnsafe(joined, Effect.succeed(snapshot))
          },
          60_000
        )
        try {
          expect(yield* Deferred.await(joined).pipe(Effect.timeout("2 seconds"))).toEqual(current)
        } finally {
          unsubscribeJoined()
        }
      } finally {
        unsubscribe()
      }
    }).pipe(Effect.provide(Database.layer(":memory:")))
)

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
    // Each check here finds every feed due: their last checks were long ago.
    const sql = yield* SqlClient.SqlClient
    yield* sql`UPDATE feed_state SET checked_at = 0`
    const check = yield* poller.refreshAll.pipe(Effect.forkChild)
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
      // Catalogue changes are never held: a mirror paging them gets a's Episodes now.
      const real = yield* LibraryCursor.latest
      const pulled = yield* catalogue.changes(before.library, 2000)
      expect(pulled).toMatchObject({ cursor: real.library, more: false })
      expect(new Set(pulled.episodes.map((e) => e.subscriptionId))).toEqual(new Set(["a"]))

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

  it.live(
    "announces each person-made change at once, and the check's later changes at its end",
    () =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const subscriptions = yield* Subscriptions
        const poller = yield* Poller
        const store = yield* SyncStore
        const before = yield* setUp
        const check = yield* startCheck(before)
        expect((yield* LibraryCursor.announced).library).toBe(before.library)
        // Added after the check chose its feeds, so it does not refresh them.
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('c', 'https://example.test/c.xml', 'c', 0), ('d', 'https://example.test/d.xml', 'd', 0)`

        // Each change is announced up to the real cursor after it, which includes the check's
        // changes so far, so a client that reads then is truly up to date to there.
        let held = 0
        const announcedAtOnce = <A, E, R>(change: Effect.Effect<A, E, R>) =>
          Effect.gen(function* () {
            // A change of the check's that is still held.
            yield* sql`UPDATE subscription SET author = ${`held ${++held}`} WHERE id = 'a'`
            const announced = (yield* LibraryCursor.announced).library
            expect(announced).toBeLessThan((yield* LibraryCursor.latest).library)
            yield* change
            const real = (yield* LibraryCursor.latest).library
            expect(yield* announcedEverywhere).toEqual(everywhere(real))
            return real
          })
        const override = (id: string) =>
          Schema.decodeUnknownSync(Operation.Operation)({
            id,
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
        yield* announcedAtOnce(subscriptions.subscribe("https://example.test/e.xml"))
        yield* announcedAtOnce(
          subscriptions.importOpml(`<?xml version="1.0"?><opml version="2.0"><body>
          <outline type="rss" text="F" xmlUrl="https://example.test/f.xml"/>
        </body></opml>`)
        )
        yield* announcedAtOnce(subscriptions.bringEpisode("https://example.test/g.xml", "ns-0212"))
        yield* announcedAtOnce(
          subscriptions.bringOver(
            Schema.decodeUnknownSync(Api.BringOverRequest)({
              subscriptions: [
                {
                  feedUrl: "https://test/extinct",
                  title: "Extinct",
                  author: "Author",
                  description: "About",
                  artwork: null,
                  subscribedAt: 10,
                  unsubscribedAt: 20,
                  playedThreshold: null,
                  playbackSettings: {}
                }
              ],
              episodes: []
            })
          )
        )
        yield* announcedAtOnce(subscriptions.unsubscribe("d"))
        yield* announcedAtOnce(poller.refreshOne("c"))
        const overridden = yield* announcedAtOnce(store.push([override("override-1")]))

        // A State-only push does not release the hold.
        yield* sql`UPDATE subscription SET title = 'held' WHERE id = 'a'`
        yield* store.push([
          Schema.decodeUnknownSync(Operation.Operation)({
            id: "star-1",
            deviceId: "phone",
            sequence: 2,
            recordedAt: 2,
            change: { _tag: "SetStar", episodeId: "e", starred: true }
          })
        ])
        expect((yield* LibraryCursor.announced).library).toBe(overridden)

        yield* Deferred.succeed(gate, undefined)
        yield* Fiber.join(check)
        const after = (yield* LibraryCursor.latest).library
        expect(after).toBeGreaterThan(overridden)
        expect(yield* announcedEverywhere).toEqual(everywhere(after))
      }).pipe(Effect.provide(services))
  )

  it.live("holds until the last of two overlapping checks ends", () =>
    Effect.gen(function* () {
      const before = yield* setUp
      const first = yield* startCheck(before)
      const second = Deferred.makeUnsafe<void>()
      const overlapping = yield* LibraryCursor.feedCheck(Deferred.await(second)).pipe(
        Effect.forkChild
      )
      yield* Effect.yieldNow
      yield* Deferred.succeed(gate, undefined)
      yield* Fiber.join(first)
      expect((yield* LibraryCursor.announced).library).toBe(before.library)
      yield* Deferred.succeed(second, undefined)
      yield* Fiber.join(overlapping)
      expect((yield* LibraryCursor.announced).library).toBe((yield* LibraryCursor.latest).library)
    }).pipe(Effect.provide(services))
  )

  it.live(
    "a mirror paging catalogue changes during a check gets every updated row in that pass",
    () =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const catalogue = yield* Catalogue
        const poller = yield* Poller
        yield* setUp
        yield* Deferred.succeed(gate, undefined)
        yield* poller.refreshAll
        gate = Deferred.makeUnsafe<void>()
        // The next check finds a's Subscription and one of its Episodes changed by the feed.
        const [episode] = yield* sql<{ id: string; title: string }>`
        SELECT id, title FROM episode WHERE subscription_id = 'a' ORDER BY id LIMIT 1`
        assert.isDefined(episode)
        yield* sql`UPDATE subscription SET description = 'stale' WHERE id = 'a'`
        yield* sql`UPDATE episode SET title = 'stale' WHERE id = ${episode.id}`

        // A Device starts its first sync, in small pages, before the check.
        let page = yield* catalogue.changes(0, 5)
        const subscriptions = new Map<string, (typeof page.subscriptions)[number]>(
          page.subscriptions.map((s) => [s.id, s])
        )
        const episodes = new Map<string, (typeof page.episodes)[number]>(
          page.episodes.map((e) => [e.id, e])
        )
        expect(page.more).toBe(true)
        const check = yield* startCheck(yield* LibraryCursor.latest)
        while (page.more) {
          page = yield* catalogue.changes(page.cursor, 5)
          for (const s of page.subscriptions) subscriptions.set(s.id, s)
          for (const e of page.episodes) episodes.set(e.id, e)
        }
        // The rows the check moved above the announced cursor arrive in this same pass.
        expect(page.cursor).toBe((yield* LibraryCursor.latest).library)
        expect(page.cursor).toBeGreaterThan((yield* LibraryCursor.announced).library)
        expect(subscriptions.get("a")?.description).not.toBe("stale")
        expect(episodes.get(episode.id)?.title).toBe(episode.title)
        yield* Deferred.succeed(gate, undefined)
        yield* Fiber.join(check)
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
      socket.on("message", (data) =>
        notices.push(
          JSON.parse(
            Buffer.isBuffer(data)
              ? data.toString("utf8")
              : Buffer.from(data as ArrayBuffer).toString("utf8")
          )
        )
      )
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

  it.live("never tells a connection less than it has, and resets only on the real cursors", () => {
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
    const first = (url: string, origin: string) =>
      Effect.callback<{ library: number; reset: boolean }>((resume) => {
        const socket = new NodeWS.WebSocket(url, { headers: { origin } })
        socket.on("error", () => {})
        socket.once("message", (data) => {
          resume(
            Effect.succeed(
              JSON.parse(
                Buffer.isBuffer(data)
                  ? data.toString("utf8")
                  : Buffer.from(data as ArrayBuffer).toString("utf8")
              )
            )
          )
          socket.terminate()
        })
        return Effect.sync(() => socket.terminate())
      }).pipe(Effect.timeout("3 seconds"))
    return Effect.gen(function* () {
      const server = yield* HttpServer.HttpServer
      const origin = HttpServer.formatAddress(server.address)
      const url = `${origin.replace("http:", "ws:")}/api/live?state=0&library=`
      const before = yield* setUp
      const check = yield* startCheck(before)
      const real = (yield* LibraryCursor.latest).library
      expect((yield* LibraryCursor.announced).library).toBe(before.library)
      // A mirror already paged catalogue changes past the held cursor: it is told its own.
      expect(yield* first(`${url}${real}`, origin)).toEqual({
        state: 0,
        library: real,
        reset: false
      })
      // A client below the held cursor is told the held one.
      expect(yield* first(`${url}0`, origin)).toEqual({
        state: 0,
        library: before.library,
        reset: false
      })
      // Only a cursor above the server's real one resets.
      expect(yield* first(`${url}${real + 100}`, origin)).toEqual({
        state: 0,
        library: before.library,
        reset: true
      })
      yield* Deferred.succeed(gate, undefined)
      yield* Fiber.join(check)
    }).pipe(Effect.provide(running))
  })
})
