import { describe, expect, it } from "@effect/vitest"
import { Library as LibraryApi, Sync } from "@podlist/api"
import { type Device, Library, Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { type Context, Duration, Effect, Layer, Schema, SubscriptionRef } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import { TestClock } from "effect/testing"
import {
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey
} from "../data/DataLayer.ts"
import * as LocalDb from "../platform/LocalDb.ts"
import { localWorkLayer } from "../platform/LocalWorkLive.ts"
import { restoreStateClasses } from "../platform/workerState.ts"
import { upsertEpisodes, upsertSubscriptions } from "./Catalogue.ts"
import {
  catalogueKey,
  coalesceOperations,
  LiveSync,
  type LiveSyncHandle,
  type LiveSyncListener,
  readConfirmedState,
  SyncEngine
} from "./SyncEngine.ts"
import { Offline, Transport } from "./Transport.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

/** An in-memory server with the same rules as the real one: an operation log and State. */
const makeServer = () => {
  const log: Array<Operation.Operation> = []
  const registrations: Array<Device.Device> = []
  const pushedBatches: Array<ReadonlyArray<Operation.Operation>> = []
  let pullCalls = 0
  let catalogueCalls = 0
  let state = State.initial(defaults)
  let online = true
  let failPushAfterAccept = false
  let duringPush: (() => Promise<void>) | undefined
  const episodes = ["e1", "e2", "e3"].map((id, i) =>
    Schema.decodeUnknownSync(Library.Episode)({
      id,
      subscriptionId: "s",
      guid: id,
      title: `Episode ${id}`,
      description: "",
      published: i,
      duration: 60,
      audioUrl: `https://cdn.test/${id}.mp3`,
      artwork: null,
      chapters: [],
      audioUpdatedAt: null
    })
  )
  const subscription = Schema.decodeUnknownSync(Library.Subscription)({
    id: "s",
    feedUrl: "https://feed.test",
    title: "Deep Field",
    author: null,
    description: null,
    artwork: null,
    subscribedAt: 0,
    unsubscribedAt: null,
    playedThreshold: null,
    playbackSettings: {}
  })
  const catalogueLog: Array<Library.Episode | Library.Subscription> = [...episodes, subscription]
  const guard = <A>(f: () => A) =>
    online ? Effect.sync(f) : Effect.fail(new Offline("server unreachable"))
  const transport = Transport.of({
    registerDevice: (device) =>
      guard(() => {
        registrations.push(device)
      }),
    push: (operations) =>
      Effect.gen(function* () {
        if (duringPush) yield* Effect.promise(duringPush)
        return yield* Effect.suspend(() => {
          if (!online) return Effect.fail(new Offline("server unreachable"))
          pushedBatches.push(operations)
          const fresh = operations.filter((o) => !log.some((l) => l.id === o.id))
          log.push(...fresh)
          state = State.applyOperations(state, fresh).state
          if (failPushAfterAccept) {
            failPushAfterAccept = false
            return Effect.fail(new Offline("connection dropped after server commit"))
          }
          return Effect.succeed(
            new Sync.PushResponse({ cursor: log.length, accepted: fresh.length })
          )
        })
      }),
    pull: (since) =>
      guard(() => {
        pullCalls++
        return since === 0
          ? new Sync.PullResponse({ cursor: log.length, snapshot: state, operations: [] })
          : new Sync.PullResponse({
              cursor: log.length,
              snapshot: null,
              operations: log.slice(since)
            })
      }),
    chapters: () => Effect.succeed([]),
    // The Subscription's change comes after the Episodes in the first page.
    catalogue: (since) =>
      guard(() => {
        catalogueCalls++
        const page = catalogueLog.slice(since, since + 2)
        return new LibraryApi.CatalogueChanges({
          cursor: since + page.length,
          subscriptions: page.filter((r): r is Library.Subscription => "feedUrl" in r),
          episodes: page.filter((r): r is Library.Episode => "audioUrl" in r),
          referencedSubscriptions:
            page.includes(subscription) || page.length === 0 ? [] : [subscription],
          more: since + page.length < catalogueLog.length
        })
      })
  })
  return {
    registrations,
    pushedBatches,
    counts: () => ({ pulls: pullCalls, catalogue: catalogueCalls }),
    resetCounts: () => {
      pullCalls = 0
      catalogueCalls = 0
    },
    addEpisode: (id: string) => {
      const ep = Schema.decodeUnknownSync(Library.Episode)({
        id,
        subscriptionId: "s",
        guid: id,
        title: `Episode ${id}`,
        description: "",
        published: episodes.length,
        duration: 60,
        audioUrl: `https://cdn.test/${id}.mp3`,
        artwork: null,
        chapters: [],
        audioUpdatedAt: null
      })
      episodes.push(ep)
      catalogueLog.push(ep)
    },
    catalogueCursor: () => catalogueLog.length,
    stateCursor: () => log.length,
    transport,
    setOnline: (value: boolean) => {
      online = value
    },
    setFailPushAfterAccept: (value: boolean) => {
      failPushAfterAccept = value
    },
    onPush: (f: (() => Promise<void>) | undefined) => {
      duringPush = f
    },
    state: () => state
  }
}

// Each Device gets an in-memory database built once per test, so "restarting" a Device
// rebuilds only the engine, over the same database.
const newDatabase = Layer.build(LocalDb.layerMemory.pipe(Layer.provideMerge(Reactivity.layer)))
const device = (
  server: ReturnType<typeof makeServer>,
  db: Context.Context<SqlClient.SqlClient | Reactivity.Reactivity>,
  options: Pick<Parameters<typeof SyncEngine.layer>[0], "deviceKind" | "standalone" | "live"> = {}
) =>
  SyncEngine.layer({ defaults, deviceName: "test", ...options }).pipe(
    Layer.provideMerge(Layer.succeedContext(db)),
    Layer.provide(Layer.succeed(Transport, server.transport))
  )
const change = (c: unknown) => Schema.decodeUnknownSync(Operation.Change)(c)
const add = (episodeId: string) =>
  change({ _tag: "AddEntry", playlistId: "default", episodeId, placement: "last" })
const order = (s: State.State) => s.playlists[0]?.entries.map((e) => e.episodeId)

describe("SyncEngine", () => {
  it.effect("re-registers an existing desktop device with the same ID and the desktop kind", () =>
    Effect.gen(function* () {
      const server = makeServer()
      const db = yield* newDatabase
      const id = yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.sync
        yield* engine.sync
        return engine.deviceId
      }).pipe(Effect.provide(device(server, db)))
      expect(server.registrations).toMatchObject([{ id, kind: "pwa" }])

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        server.setOnline(false)
        expect(yield* engine.sync.pipe(Effect.flip)).toBeInstanceOf(Offline)
        server.setOnline(true)
        yield* engine.sync
      }).pipe(Effect.provide(device(server, db, { deviceKind: "desktop" })))

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.sync
      }).pipe(Effect.provide(device(server, db, { deviceKind: "desktop" })))
      expect(server.registrations).toMatchObject([
        { id, kind: "pwa" },
        { id, kind: "desktop" }
      ])
    })
  )

  it.effect(
    "keeps Standalone State and catalogue edits without registering or queuing a push",
    () =>
      Effect.gen(function* () {
        const server = makeServer()
        const db = yield* Layer.build(
          LocalDb.layerMemoryStandalone.pipe(Layer.provideMerge(Reactivity.layer))
        )
        const firstPage = yield* server.transport.catalogue(0)
        yield* Effect.gen(function* () {
          yield* upsertSubscriptions(firstPage.referencedSubscriptions ?? [])
          yield* upsertEpisodes(firstPage.episodes)
        }).pipe(Effect.provide(db))
        server.setOnline(false)
        const layer = device(server, db, { deviceKind: "desktop", standalone: true })
        const id = yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          yield* engine.record(add("e1"))
          yield* engine.record(change({ _tag: "MarkSubscriptionPlayed", subscriptionId: "s" }))
          yield* engine.record(
            change({
              _tag: "SetSubscriptionOverrides",
              subscriptionId: "s",
              playbackSettings: { speed: 1.5 },
              playedThreshold: 15
            })
          )
          yield* engine.sync
          expect(yield* SubscriptionRef.get(engine.status)).toMatchObject({
            pending: 0,
            ready: true
          })
          return engine.deviceId
        }).pipe(Effect.provide(layer))

        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          const sql = yield* SqlClient.SqlClient
          expect(engine.deviceId).toBe(id)
          expect(
            (yield* SubscriptionRef.get(engine.state)).episodeStates.e1?.played?.source._tag
          ).toBe("User")
          expect(yield* sql`SELECT played_threshold, playback_settings FROM subscription`).toEqual([
            { played_threshold: 15, playback_settings: '{"speed":1.5}' }
          ])
          expect(yield* sql`SELECT * FROM outbox`).toEqual([])
          const logged = yield* sql<{
            operation: string
          }>`SELECT operation FROM local_operation ORDER BY seq`
          expect(logged.map(({ operation }) => JSON.parse(operation).change._tag)).toEqual([
            "AddEntry",
            "MarkPlayed",
            "MarkPlayed",
            "SetSubscriptionOverrides"
          ])
        }).pipe(Effect.provide(layer))
        expect(server.registrations).toEqual([])
      })
  )

  it.effect("commits a dependent batch as ordered outbox operations across a Worker restart", () =>
    Effect.gen(function* () {
      const server = makeServer()
      const db = yield* newDatabase
      const transport = server.transport
      const withWorker = SyncEngine.layer({
        defaults,
        deviceName: "desktop",
        deviceKind: "desktop"
      }).pipe(
        Layer.provide(
          Layer.mergeAll(
            localWorkLayer,
            Layer.succeed(Transport, {
              ...transport,
              catalogueText: (since) =>
                transport
                  .catalogue(since)
                  .pipe(
                    Effect.map(
                      Schema.encodeSync(Schema.fromJsonString(LibraryApi.CatalogueChanges))
                    )
                  )
            })
          )
        ),
        Layer.provideMerge(Layer.succeedContext(db))
      )

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const sql = yield* SqlClient.SqlClient
        const abort = yield* Effect.exit(
          engine.recordBatch(function* () {
            yield add("discarded")
            throw new Error("Abort the batch")
          })
        )
        expect(abort._tag).toBe("Failure")
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual([])
        expect(yield* sql`SELECT * FROM outbox`).toEqual([])
        const first = yield* engine.recordBatch(function* () {
          const afterFirst = yield add("e1")
          yield add("e2")
          return order(afterFirst)
        })
        expect(first).toEqual(["e1"])
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(2)
        yield* engine.sync
        expect(yield* sql`SELECT title_folded FROM episode WHERE id = 'e2'`).toEqual([
          { title_folded: "episode e2" }
        ])
      }).pipe(Effect.provide(withWorker))

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1", "e2"])
        yield* engine.record(
          change({ _tag: "RemoveEntry", playlistId: "default", episodeId: "e1" })
        )
        yield* engine.sync
        expect(order(server.state())).toEqual(["e2"])
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e2"])
      }).pipe(Effect.provide(withWorker))
    })
  )

  it.effect("invalidates progress membership only when an Entry crosses zero", () =>
    Effect.gen(function* () {
      const server = makeServer()
      const db = yield* newDatabase
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const reactivity = yield* Reactivity.Reactivity
        yield* engine.record(add("e1"))
        const invalidated: string[] = []
        for (const key of [entryMembershipKey, playedKey, episodeFactsKey, progressMembershipKey]) {
          const stop = reactivity.registerUnsafe([key], () => invalidated.push(key))
          yield* Effect.addFinalizer(() => Effect.sync(stop))
        }
        const position = (seconds: number) =>
          engine.record(
            change({
              _tag: "ReportPosition",
              playlistId: "default",
              episodeId: "e1",
              position: seconds,
              listenedAt: Date.now()
            })
          )
        yield* position(15)
        expect(invalidated.splice(0)).toEqual([progressMembershipKey])
        yield* position(30)
        expect(invalidated).toEqual([])
        yield* engine.record(
          change({ _tag: "MarkPlayed", episodeId: "e1", source: { _tag: "User" } })
        )
        expect(invalidated).toEqual(
          expect.arrayContaining([playedKey, episodeFactsKey, entryMembershipKey])
        )
      }).pipe(Effect.provide(device(server, db)))
    })
  )

  it.effect("queues imported Operations and their checkpoint together", () =>
    Effect.gen(function* () {
      const server = makeServer()
      const db = yield* newDatabase
      const original = Schema.decodeUnknownSync(Operation.Operation)({
        id: "bring-over-op",
        deviceId: "source-device",
        sequence: 0,
        recordedAt: 1,
        change: Schema.encodeSync(Operation.Change)(add("e1"))
      })
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const sql = yield* SqlClient.SqlClient
        if (!engine.queueBringOver) throw new Error("Expected connected engine")
        const checkpoint = { key: "bringOverJob", value: '{"queued":true}' }
        yield* engine.queueBringOver([original], checkpoint)
        yield* engine.queueBringOver([original], checkpoint)
        expect(yield* sql`SELECT id FROM outbox`).toEqual([{ id: original.id }])
        expect(yield* sql`SELECT value FROM sync_meta WHERE key = ${checkpoint.key}`).toEqual([
          { value: checkpoint.value }
        ])
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1"])
      }).pipe(Effect.provide(device(server, db)))

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(1)
        yield* engine.sync
        yield* engine.sync
        expect(order(server.state())).toEqual(["e1"])
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(0)
      }).pipe(Effect.provide(device(server, db)))
    })
  )

  it.effect("applies edits immediately offline and keeps them across restarts", () =>
    Effect.gen(function* () {
      const server = makeServer()
      server.setOnline(false)
      const db = yield* newDatabase
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.record(add("e1"))
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1"])
        const failed = yield* engine.sync.pipe(Effect.flip)
        expect(failed).toBeInstanceOf(Offline)
      }).pipe(Effect.provide(device(server, db)))

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1"])
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(1)
        server.setOnline(true)
        yield* engine.sync
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(0)
        expect(order(server.state())).toEqual(["e1"])
      }).pipe(Effect.provide(device(server, db)))
    })
  )

  it.effect("brings two Devices to the same State", () =>
    Effect.gen(function* () {
      const server = makeServer()
      const phone = yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.record(add("e1"))
        yield* engine.record(add("e2"))
        yield* engine.sync
        return engine.deviceId
      }).pipe(Effect.provide(device(server, yield* newDatabase)))

      const mac = yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.sync
        yield* engine.record(
          change({ _tag: "MoveEntry", playlistId: "default", episodeId: "e2", after: null })
        )
        yield* engine.sync
        return { id: engine.deviceId, state: yield* SubscriptionRef.get(engine.state) }
      }).pipe(Effect.provide(device(server, yield* newDatabase)))

      expect(mac.id).not.toBe(phone)
      expect(order(mac.state)).toEqual(["e2", "e1"])
      expect(Schema.encodeSync(State.State)(mac.state)).toEqual(
        Schema.encodeSync(State.State)(server.state())
      )
    })
  )

  it.effect("syncs as soon as it starts, without waiting for edits to settle", () =>
    Effect.gen(function* () {
      const server = makeServer()
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.record(add("e1"))
        yield* engine.sync
      }).pipe(Effect.provide(device(server, yield* newDatabase)))

      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* Effect.forkScoped(engine.runInBackground)
        // The test clock stands still, so only an immediate first sync can bring e1 in.
        for (
          let i = 0;
          i < 50 && order(yield* SubscriptionRef.get(engine.state))?.length === 0;
          i++
        ) {
          yield* Effect.promise(() => new Promise((r) => setTimeout(r, 10)))
        }
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1"])
      }).pipe(Effect.provide(device(server, yield* newDatabase)))
    })
  )

  it.effect("keeps an edit made while a sync is talking to the server", () =>
    Effect.gen(function* () {
      const server = makeServer()
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        yield* engine.record(add("e1"))
        server.onPush(() => Effect.runPromise(engine.record(add("e2"))))
        yield* engine.sync
        server.onPush(undefined)
        expect(order(yield* SubscriptionRef.get(engine.state))).toEqual(["e1", "e2"])
        expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(1)
        expect(order(server.state())).toEqual(["e1"])
        yield* engine.sync
        expect(order(server.state())).toEqual(["e1", "e2"])
      }).pipe(Effect.provide(device(server, yield* newDatabase)))
    })
  )

  it.effect("mirrors the catalogue into the local tables, page by page", () =>
    Effect.gen(function* () {
      const server = makeServer()
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const sql = yield* SqlClient.SqlClient
        const reactivity = yield* Reactivity.Reactivity
        let invalidated = 0
        reactivity.registerUnsafe([catalogueKey], () => invalidated++)
        yield* engine.sync
        // Screens reading the catalogue re-run when new podcasts or Episodes arrive.
        expect(invalidated).toBeGreaterThan(0)
        const rows = yield* sql<{ id: string }>`SELECT id FROM episode ORDER BY id`
        expect(rows.map((r) => r.id)).toEqual(["e1", "e2", "e3"])
        const [sub] = yield* sql<{ title: string }>`SELECT title FROM subscription`
        expect(sub?.title).toBe("Deep Field")
      }).pipe(Effect.provide(device(server, yield* newDatabase)))
    })
  )

  it("coalesces consecutive ReportPosition and RecordListening ops without reordering across barriers", () => {
    const makeOp = (id: string, sequence: number, recordedAt: number, c: unknown) =>
      Schema.decodeUnknownSync(Operation.Operation)({
        id,
        deviceId: "dev-1",
        sequence,
        recordedAt,
        change: c
      })
    const ops = [
      makeOp("p1", 1, 1000, {
        _tag: "ReportPosition",
        playlistId: "default",
        episodeId: "e1",
        position: 10,
        listenedAt: 1000,
        listening: [{ day: "2026-04-01", subscriptionId: "s", seconds: 10 }]
      }),
      makeOp("p2", 2, 2000, {
        _tag: "ReportPosition",
        playlistId: "default",
        episodeId: "e1",
        position: 25,
        listenedAt: 2000,
        listening: [
          { day: "2026-04-01", subscriptionId: "s", seconds: 15 },
          { day: "2026-04-02", subscriptionId: "s", seconds: 5 }
        ]
      }),
      makeOp("mark", 3, 3000, {
        _tag: "MarkPlayed",
        episodeId: "e1",
        source: { _tag: "User" }
      }),
      makeOp("p3", 4, 4000, {
        _tag: "ReportPosition",
        playlistId: "default",
        episodeId: "e1",
        position: 30,
        listenedAt: 4000
      }),
      makeOp("p4", 5, 5000, {
        _tag: "ReportPosition",
        playlistId: "default",
        episodeId: "e2",
        position: 12,
        listenedAt: 5000
      }),
      makeOp("l1", 6, 6000, {
        _tag: "RecordListening",
        amounts: [{ day: "2026-04-01", subscriptionId: "s", seconds: 8 }]
      }),
      makeOp("l2", 7, 7000, {
        _tag: "RecordListening",
        amounts: [{ day: "2026-04-01", subscriptionId: "s", seconds: 12 }]
      })
    ]

    const result = coalesceOperations(ops)
    expect(result.map((o) => o.id)).toEqual(["p2", "mark", "p3", "p4", "l2"])
    expect(result[0]?.change).toEqual({
      _tag: "ReportPosition",
      playlistId: "default",
      episodeId: "e1",
      position: 25,
      listenedAt: 2000,
      listening: [
        { day: "2026-04-01", subscriptionId: "s", seconds: 25 },
        { day: "2026-04-02", subscriptionId: "s", seconds: 5 }
      ]
    })
    expect(result[2]?.change).toEqual({
      _tag: "ReportPosition",
      playlistId: "default",
      episodeId: "e1",
      position: 30,
      listenedAt: 4000
    })
    expect(result[4]?.change).toEqual({
      _tag: "RecordListening",
      amounts: [{ day: "2026-04-01", subscriptionId: "s", seconds: 20 }]
    })
  })

  it.effect(
    "coalesces queued ReportPosition/RecordListening ops before push and never double-counts across lost-response retries or restarts",
    () =>
      Effect.gen(function* () {
        const server = makeServer()
        const db = yield* newDatabase
        const report = (position: number, listenedAt: number, seconds: number) =>
          change({
            _tag: "ReportPosition",
            playlistId: "default",
            episodeId: "e1",
            position,
            listenedAt,
            listening: [{ day: "2026-04-01", subscriptionId: "s", seconds }]
          })

        const baseAt = Date.now() + 10_000
        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          yield* engine.record(add("e1"))
          yield* engine.sync
          server.pushedBatches.length = 0

          // Queue 5 consecutive ReportPosition ops offline -> should coalesce into 1 push op.
          for (let i = 1; i <= 5; i++) {
            yield* engine.record(report(i * 10, baseAt + 1000 * i, 10))
          }
          // Server accepts the coalesced batch (50s) and drops the connection before responding.
          server.setFailPushAfterAccept(true)
          expect(yield* engine.sync.pipe(Effect.flip)).toBeInstanceOf(Offline)
          expect(server.pushedBatches).toHaveLength(1)
          expect(server.pushedBatches[0]).toHaveLength(1)
          expect(server.state().listeningLog?.["2026-04-01"]?.s).toBe(50)

          // User listens 10s more before the retry happens.
          yield* engine.record(report(60, baseAt + 6000, 10))
        }).pipe(Effect.provide(device(server, db)))

        // Simulate full restart over the same SQLite DB before retrying.
        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          yield* engine.sync
          // Retry sends the frozen first coalesced op (deduplicated on server) + the fresh 10s op.
          expect(server.pushedBatches).toHaveLength(2)
          expect(server.pushedBatches[1]).toHaveLength(2)
          expect(server.pushedBatches[1]?.[0]?.id).toBe(server.pushedBatches[0]?.[0]?.id)
          expect(server.state().listeningLog?.["2026-04-01"]?.s).toBe(60)
          const entry = server.state().playlists[0]?.entries.find((e) => e.episodeId === "e1")
          expect(entry?.position).toBe(60)
          expect((yield* SubscriptionRef.get(engine.state)).listeningLog?.["2026-04-01"]?.s).toBe(
            60
          )
          expect((yield* SubscriptionRef.get(engine.status)).pending).toBe(0)
        }).pipe(Effect.provide(device(server, db)))
      })
  )

  it.effect(
    "skips idle polling and redundant catalogue fetches while LiveSync WebSocket is connected, and falls back to adaptive polling when disconnected",
    () =>
      Effect.gen(function* () {
        const server = makeServer()
        const db = yield* newDatabase
        let activeListener: LiveSyncListener | undefined
        const liveHandle: LiveSyncHandle = {
          start: (_getCursors, listener) => {
            activeListener = listener
            return () => {
              activeListener = undefined
            }
          }
        }
        const layer = device(server, db).pipe(Layer.provide(Layer.succeed(LiveSync, liveHandle)))

        const settle = () =>
          Effect.gen(function* () {
            for (let i = 0; i < 10; i++) yield* Effect.yieldNow
          })

        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          yield* Effect.forkScoped(engine.runInBackground)
          yield* settle()

          // Initial sync completed (pulled state + synced catalogue to cursor 4).
          expect(server.counts().catalogue).toBeGreaterThan(0)
          server.resetCounts()

          // Live WS connects and confirms current cursors match local state & catalogue.
          activeListener?.onCursors(
            { state: server.stateCursor(), library: server.catalogueCursor() },
            { reset: false, connected: true }
          )
          yield* settle()

          // 10 minutes pass while idle with WS connected -> 0 pulls, 0 catalogue fetches!
          yield* TestClock.adjust(Duration.minutes(10))
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 0, catalogue: 0 })

          // Local edit pushes & pulls state, but skips GET /api/library/changes because WS
          // reports libraryCursor === catalogueCursor!
          yield* engine.record(add("e1"))
          yield* TestClock.adjust(Duration.seconds(2))
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 1, catalogue: 0 })
          expect(order(server.state())).toEqual(["e1"])
          server.resetCounts()

          // Server adds a new episode and notifies via WS -> wakes immediately, skips pull,
          // and fetches only GET /api/library/changes!
          server.addEpisode("e4")
          activeListener?.onCursors(
            { state: server.stateCursor(), library: server.catalogueCursor() },
            { reset: false, connected: true }
          )
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 0, catalogue: 1 })
          const sql = yield* SqlClient.SqlClient
          expect(yield* sql<{ id: string }>`SELECT id FROM episode WHERE id = 'e4'`).toEqual([
            { id: "e4" }
          ])
          server.resetCounts()

          // Explicit manual engine.sync still checks catalogue (for subscribe/bringEpisode).
          yield* engine.sync
          expect(server.counts().catalogue).toBe(1)
          server.resetCounts()

          // WS disconnects -> switches to adaptive polling (1m, then 2m, then 4m).
          activeListener?.onConnectionChange(false)
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 0, catalogue: 0 })

          yield* TestClock.adjust(Duration.minutes(1))
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 1, catalogue: 1 })
          server.resetCounts()

          // Next idle poll backs off to 2 minutes: after 1 minute nothing happens yet.
          yield* TestClock.adjust(Duration.minutes(1))
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 0, catalogue: 0 })
          yield* TestClock.adjust(Duration.minutes(1))
          yield* settle()
          expect(server.counts()).toEqual({ pulls: 1, catalogue: 1 })
        }).pipe(Effect.provide(layer))
      })
  )

  it.effect(
    "skips pull and catalogue on disconnected idle polls when checkCursors reports no advance",
    () =>
      Effect.gen(function* () {
        const server = makeServer()
        const db = yield* newDatabase
        let cursorChecks = 0
        const liveHandle: LiveSyncHandle = {
          checkCursors: async () => {
            cursorChecks++
            return { state: server.stateCursor(), library: server.catalogueCursor() }
          }
        }
        const settle = () =>
          Effect.gen(function* () {
            for (let i = 0; i < 10; i++) yield* Effect.yieldNow
          })

        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          yield* Effect.forkScoped(engine.runInBackground)
          yield* settle()
          server.resetCounts()

          yield* TestClock.adjust(Duration.minutes(1))
          yield* settle()
          expect(cursorChecks).toBe(1)
          expect(server.counts()).toEqual({ pulls: 0, catalogue: 0 })
        }).pipe(Effect.provide(device(server, db, { live: liveHandle })))
      })
  )

  it.effect(
    "journals confirmedDelta across restarts and compacts into confirmedState at 256 ops",
    () =>
      Effect.gen(function* () {
        const server = makeServer()
        const db = yield* newDatabase

        // Initial snapshot + 3 incremental syncs stored in confirmedDelta rows.
        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          const sql = yield* SqlClient.SqlClient
          yield* engine.sync
          yield* engine.record(add("e1"))
          yield* engine.sync
          yield* engine.record(add("e2"))
          yield* engine.sync
          const beforeState = yield* SubscriptionRef.get(engine.state)
          yield* engine.record(
            change({
              _tag: "ReportPosition",
              playlistId: "default",
              episodeId: "e1",
              position: 42,
              listenedAt: Date.now() + 10_000
            })
          )
          const afterRecord = yield* SubscriptionRef.get(engine.state)
          expect(afterRecord).not.toBe(beforeState)
          // Pure-echo fast path keeps the same State reference on echo!
          yield* engine.sync
          expect(yield* SubscriptionRef.get(engine.state)).toBe(afterRecord)

          const deltaRows = yield* sql<{ key: string }>`
            SELECT key FROM sync_meta WHERE key >= 'confirmedDelta:' AND key < 'confirmedDelta;'`
          expect(deltaRows.length).toBeGreaterThan(0)
        }).pipe(Effect.provide(device(server, db)))

        // Cold restart replays confirmedDelta accurately.
        yield* Effect.gen(function* () {
          const engine = yield* SyncEngine
          const sql = yield* SqlClient.SqlClient
          const reloaded = yield* readConfirmedState(defaults)
          expect(reloaded.deltaOps).toBe(2)
          expect(order(reloaded.confirmed)).toEqual(["e1", "e2"])
          expect(
            reloaded.confirmed.playlists[0]?.entries.find((e) => e.episodeId === "e1")?.position
          ).toBe(42)

          // Push 255 more ops in one batch so total deltaOps >= 256 -> triggers compaction!
          yield* engine.recordBatch(function* () {
            for (let i = 1; i <= 255; i++) {
              yield change({ _tag: "SetStar", episodeId: `ep-compact-${i}`, starred: true })
            }
          })
          yield* engine.sync

          const deltaRows = yield* sql<{ key: string }>`
            SELECT key FROM sync_meta WHERE key >= 'confirmedDelta:' AND key < 'confirmedDelta;'`
          expect(deltaRows).toEqual([])
          const compacted = yield* readConfirmedState(defaults)
          expect(compacted.deltaOps).toBe(0)
          expect(compacted.confirmed.episodeStates["ep-compact-255"]?.starred).toBe(true)
          expect(Schema.encodeSync(State.State)(compacted.confirmed)).toEqual(
            Schema.encodeSync(State.State)(server.state())
          )
        }).pipe(Effect.provide(device(server, db)))
      })
  )

  it.effect("restoreStateClasses restores all Schema.Class prototypes without setPrototypeOf", () =>
    Effect.gen(function* () {
      const base = State.initial(defaults)
      const populated = State.applyOperations(base, [
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "op-1",
          deviceId: "dev-1",
          sequence: 0,
          recordedAt: 1000,
          change: { _tag: "AddEntry", playlistId: "default", episodeId: "e1", placement: "last" }
        }),
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "op-2",
          deviceId: "dev-1",
          sequence: 1,
          recordedAt: 2000,
          change: {
            _tag: "ReportPosition",
            playlistId: "default",
            episodeId: "e1",
            position: 30,
            listenedAt: 2000
          }
        }),
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "op-3",
          deviceId: "dev-1",
          sequence: 2,
          recordedAt: 3000,
          change: { _tag: "MarkPlayed", episodeId: "e1", source: { _tag: "User" } }
        })
      ]).state
      const cloned = structuredClone(populated) as State.State
      expect(cloned).not.toBeInstanceOf(State.State)
      const restored = yield* restoreStateClasses(cloned)
      expect(restored).toBeInstanceOf(State.State)
      expect(restored.episodeStates.e1).toBeInstanceOf(Library.EpisodeState)
      expect(restored.episodeStates.e1?.played).toBeInstanceOf(Library.Played)
      expect(Schema.encodeSync(State.State)(restored)).toEqual(
        Schema.encodeSync(State.State)(populated)
      )
    })
  )

  it.effect("restoreStateClasses preserves __proto__ episode ID without dropping it", () =>
    Effect.gen(function* () {
      const base = State.initial(defaults)
      const withProto = State.applyOperations(base, [
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "op-proto",
          deviceId: "dev-1",
          sequence: 0,
          recordedAt: 1000,
          change: { _tag: "SetStar", episodeId: "__proto__", starred: true }
        })
      ]).state
      const cloned = structuredClone(withProto) as State.State
      const restored = yield* restoreStateClasses(cloned)
      expect(Object.hasOwn(restored.episodeStates, "__proto__")).toBe(true)
      expect(restored.episodeStates["__proto__"]).toBeInstanceOf(Library.EpisodeState)
      expect(restored.episodeStates["__proto__"]?.starred).toBe(true)
    })
  )

  it.effect("does not treat same-ID remapped operation from pull as a pure echo", () =>
    Effect.gen(function* () {
      let pushedOp: Operation.Operation | undefined
      const customTransport = Transport.of({
        registerDevice: () => Effect.void,
        push: (ops) =>
          Effect.sync(() => {
            pushedOp = ops[0]
            return new Sync.PushResponse({ cursor: 1, accepted: ops.length })
          }),
        pull: (since) =>
          Effect.sync(() => {
            if (since === 0 && pushedOp === undefined) {
              return new Sync.PullResponse({
                cursor: 1,
                snapshot: State.initial(defaults),
                operations: []
              })
            }
            // Return the SAME operation ID, but with a remapped episodeId target!
            const remapped = Schema.decodeUnknownSync(Operation.Operation)({
              ...Schema.encodeSync(Operation.Operation)(pushedOp!),
              change: {
                _tag: "SetStar",
                episodeId: "ep-remapped",
                starred: true
              }
            })
            return new Sync.PullResponse({
              cursor: 2,
              snapshot: null,
              operations: [remapped]
            })
          }),
        catalogue: (since) =>
          Effect.succeed(
            new LibraryApi.CatalogueChanges({
              cursor: since,
              subscriptions: [],
              episodes: [],
              referencedSubscriptions: [],
              more: false
            })
          ),
        chapters: () => Effect.succeed([])
      })
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const sql = yield* SqlClient.SqlClient
        yield* engine.sync
        yield* engine.record(change({ _tag: "SetStar", episodeId: "ep-original", starred: true }))
        yield* engine.sync
        const current = yield* SubscriptionRef.get(engine.state)
        expect(current.episodeStates["ep-original"]).toBeUndefined()
        expect(current.episodeStates["ep-remapped"]?.starred).toBe(true)
        const rows = yield* sql<{ episode_id: string }>`
          SELECT episode_id FROM episode_state ORDER BY episode_id`
        expect(rows).toEqual([{ episode_id: "ep-remapped" }])
      }).pipe(
        Effect.provide(
          SyncEngine.layer({ defaults, deviceName: "test" }).pipe(
            Layer.provideMerge(LocalDb.layerMemory),
            Layer.provideMerge(Reactivity.layer),
            Layer.provide(Layer.succeed(Transport, customTransport))
          )
        )
      )
    })
  )

  it.effect("removes stale episode_state row on disk when server deduplicates a push", () =>
    Effect.gen(function* () {
      const customTransport = Transport.of({
        registerDevice: () => Effect.void,
        // Server reports deduplicated (accepted: 0) and subsequent pull returns no ops.
        push: () => Effect.succeed(new Sync.PushResponse({ cursor: 1, accepted: 0 })),
        pull: (since) =>
          Effect.succeed(
            since === 0
              ? new Sync.PullResponse({
                  cursor: 1,
                  snapshot: State.initial(defaults),
                  operations: []
                })
              : new Sync.PullResponse({
                  cursor: 1,
                  snapshot: null,
                  operations: []
                })
          ),
        catalogue: (since) =>
          Effect.succeed(
            new LibraryApi.CatalogueChanges({
              cursor: since,
              subscriptions: [],
              episodes: [],
              referencedSubscriptions: [],
              more: false
            })
          ),
        chapters: () => Effect.succeed([])
      })
      yield* Effect.gen(function* () {
        const engine = yield* SyncEngine
        const sql = yield* SqlClient.SqlClient
        yield* engine.sync
        yield* engine.record(change({ _tag: "SetStar", episodeId: "ep-dedup", starred: true }))
        const beforeRows = yield* sql<{ episode_id: string }>`SELECT episode_id FROM episode_state`
        expect(beforeRows).toEqual([{ episode_id: "ep-dedup" }])

        yield* engine.sync
        const current = yield* SubscriptionRef.get(engine.state)
        expect(current.episodeStates["ep-dedup"]).toBeUndefined()
        const afterRows = yield* sql<{ episode_id: string }>`SELECT episode_id FROM episode_state`
        expect(afterRows).toEqual([])
      }).pipe(
        Effect.provide(
          SyncEngine.layer({ defaults, deviceName: "test" }).pipe(
            Layer.provideMerge(LocalDb.layerMemory),
            Layer.provideMerge(Reactivity.layer),
            Layer.provide(Layer.succeed(Transport, customTransport))
          )
        )
      )
    })
  )
})
