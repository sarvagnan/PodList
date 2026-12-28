import { describe, expect, it, vi } from "@effect/vitest"
import { Sync } from "@podlist/api"
import {
  type Operation,
  Operation as Operations,
  PlaybackSettings,
  State,
  Units
} from "@podlist/domain"
import { Deferred, Effect, Fiber, Layer, Schema, Stream, SubscriptionRef } from "effect"
import { FetchHttpClient } from "effect/http"
import * as Reactivity from "effect/reactivity/Reactivity"
import { bulkPlan } from "../lib/episodeActions.ts"
import { Offline, SyncBlocked, Transport } from "../sync/Transport.ts"
import {
  catalogueKey,
  DataLayer,
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey,
  recordBatch,
  viewsKey
} from "./DataLayer.ts"
import { serverDataLayer } from "./ServerDataLayer.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})
const change = Schema.decodeUnknownSync(Operations.Change)
const create = (id: string) =>
  change({ _tag: "CreatePlaylist", playlistId: id, name: id, clearOnPlayed: false })
const setup = (serverVersion?: number) => {
  let confirmed = State.initial(defaults)
  let cursor = 1
  let legacy = false
  let offline = false
  let blocked = false
  let pulls = 0
  let chapterRequests = 0
  let loseResponse = false
  let pushLimit: number | undefined
  let delay: Effect.Effect<void> = Effect.void
  // The server's operation log: the operation at cursor n is log[n - 2].
  const log: Array<Operation.Operation> = []
  const committed = new Set<string>()
  const submitted: Array<ReadonlyArray<Operation.Operation>> = []
  const transport = Transport.of({
    registerDevice: (device) => {
      expect(device.kind).toBe("web")
      return Effect.void
    },
    push: (operations) =>
      Effect.gen(function* () {
        submitted.push(operations)
        if (offline) return yield* Effect.fail(new Offline("offline"))
        yield* delay
        const accepted = operations.slice(0, pushLimit)
        const fresh = accepted.filter((operation) => !committed.has(operation.id))
        for (const operation of fresh) committed.add(operation.id)
        confirmed = State.applyOperations(confirmed, fresh).state
        log.push(...fresh)
        cursor += fresh.length
        if (loseResponse) return yield* Effect.fail(new Offline("response lost"))
        return new Sync.PushResponse({
          cursor,
          accepted: fresh.length,
          ...(legacy ? {} : { acknowledged: accepted.map((operation) => operation.id) })
        })
      }),
    pull: (since) =>
      Effect.suspend(() => {
        pulls++
        if (blocked) return Effect.fail(new SyncBlocked("UpdateRequired", 6))
        if (offline) return Effect.fail(new Offline("offline"))
        const snapshot = since <= 0
        return Effect.succeed(
          new Sync.PullResponse(
            snapshot
              ? { cursor, snapshot: confirmed, operations: [] }
              : { cursor, snapshot: null, operations: log.slice(Math.max(0, since - 1)) }
          )
        )
      }),
    ...(serverVersion === undefined ? {} : { serverVersion: Effect.succeed(serverVersion) }),
    chapters: () =>
      Effect.sync(() => {
        chapterRequests++
        return []
      })
  })
  const layer = serverDataLayer({ defaults, deviceName: "Browser", origin: location.origin }).pipe(
    Layer.provide(Layer.succeed(Transport, transport)),
    Layer.provideMerge(Reactivity.layer)
  )
  return {
    layer,
    submitted,
    limit: (count: number | undefined) => {
      pushLimit = count
    },
    legacy: () => {
      legacy = true
    },
    offline: (value: boolean) => {
      offline = value
    },
    lose: (value: boolean) => {
      loseResponse = value
    },
    delay: (value: Effect.Effect<void>) => {
      delay = value
    },
    block: (value: boolean) => {
      blocked = value
    },
    pulls: () => pulls,
    chapterRequests: () => chapterRequests,
    confirmed: () => confirmed
  }
}

describe("online State adapter", () => {
  it.effect("replays the unacknowledged tail and takes back a bulk edit in order", () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const before = yield* SubscriptionRef.get(data.state)
      const ids = ["__proto__", "constructor", "toString", "e4"]
      const undo = yield* recordBatch(
        data,
        bulkPlan(
          ids.map((episodeId) => ({ _tag: "Star", episodeId, starred: true })),
          "beforeCurrent"
        )
      )
      const optimistic = yield* SubscriptionRef.get(data.state)
      expect(Object.keys(before.episodeStates)).toEqual([])
      expect(Object.getPrototypeOf(optimistic.episodeStates)).toBe(Object.prototype)
      expect(Object.keys(optimistic.episodeStates)).toEqual(ids)
      expect(undo).toEqual(
        ids.toReversed().map((episodeId) => ({ _tag: "SetStar", episodeId, starred: false }))
      )

      server.limit(2)
      yield* data.sync
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(2)
      expect(Object.keys(server.confirmed().episodeStates)).toEqual(ids.slice(0, 2))
      expect(yield* SubscriptionRef.get(data.state)).toEqual(optimistic)
      yield* recordBatch(data, () => ({ changes: undo, result: undefined }))
      expect(Object.keys((yield* SubscriptionRef.get(data.state)).episodeStates)).toEqual([])
      expect(Object.keys(optimistic.episodeStates)).toEqual(ids)
      server.limit(undefined)
      yield* data.sync
      expect(server.submitted[1]?.slice(0, 2)).toEqual(server.submitted[0]?.slice(2))
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
      expect(Object.keys(server.confirmed().episodeStates)).toEqual([])
    }).pipe(Effect.provide(server.layer))
  })

  it.effect("sends the original finish time in the operation envelope when undoing Rewind", () => {
    const server = setup(14)
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const finish = change({ _tag: "FinishEntry", playlistId: "default", episodeId: "e1" })
      yield* recordBatch(data, () => ({
        changes: [{ ...finish, restoreAt: 123 }],
        result: undefined
      }))
      yield* data.sync
      const sent = server.submitted[0]?.[0]
      expect(sent?.recordedAt).toBe(123)
      expect(sent?.change).toEqual(finish)
      expect(server.confirmed().episodeStates.e1?.played?.at).toBe(123)
    }).pipe(Effect.provide(server.layer))
  })

  it.effect("refuses a finish on a v13 server before changing local or server state", () => {
    const server = setup(13)
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const before = yield* SubscriptionRef.get(data.state)
      const finish = change({ _tag: "FinishEntry", episodeId: "e1", playlistId: "default" })
      expect((yield* Effect.exit(data.record(finish)))._tag).toBe("Failure")
      expect(yield* SubscriptionRef.get(data.state)).toBe(before)
      expect(yield* SubscriptionRef.get(data.status)).toMatchObject({
        pending: 0,
        syncBlocked: "UnsupportedOperation"
      })
      expect(server.submitted).toEqual([])
    }).pipe(Effect.provide(server.layer))
  })

  it.effect("queues a finish after offline retry and rechecks the server before sending", () => {
    const playlistId = "default"
    const episodeId = "e1"
    const snapshot = State.apply(
      State.initial(defaults),
      change({ _tag: "AddEntry", playlistId, episodeId, placement: "now" }),
      { at: Units.EpochMillis.make(1) }
    )
    const operations: Array<Operation.Operation> = []
    let version: number | null = 14
    const fetch = vi.spyOn(globalThis, "fetch").mockImplementation(async (input, init) => {
      if (version === null) throw new TypeError("offline")
      const url = new URL(input instanceof Request ? input.url : String(input))
      switch (url.pathname) {
        case "/api/devices":
          return Response.json({ id: "web", name: "Browser", kind: "web", registeredAt: 1 })
        case "/api/health":
          return Response.json({ status: "ok", protocolVersion: version })
        case "/api/sync/pull":
          return Response.json({
            cursor: 1 + operations.length,
            snapshot: url.searchParams.get("since") === "0" ? snapshot : null,
            operations
          })
        case "/api/sync/push": {
          if (typeof init?.body !== "string") throw new Error("Expected a JSON body")
          const batch = Schema.decodeUnknownSync(Schema.Array(Operations.Operation))(
            JSON.parse(init.body).operations
          )
          operations.push(...batch)
          return Response.json({ cursor: 1 + operations.length, accepted: batch.length })
        }
        default:
          throw new Error(url.pathname)
      }
    })
    const layer = serverDataLayer({
      defaults,
      deviceName: "Browser",
      origin: location.origin
    }).pipe(
      Layer.provide(Transport.layerHttp(location.origin)),
      Layer.provideMerge(Reactivity.layer)
    )
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      expect(yield* data.serverVersion!).toBe(14)
      const reactivity = yield* Reactivity.Reactivity
      const invalidated = vi.fn()
      reactivity.registerUnsafe([playedKey], invalidated)
      version = null
      yield* Effect.ignore(data.sync)
      const finish = change({ _tag: "FinishEntry", playlistId, episodeId })
      yield* data.record(finish)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)
      expect((yield* SubscriptionRef.get(data.state)).playlists[0]?.history[0]?.episodeId).toBe(
        episodeId
      )

      version = 13
      expect(yield* data.sync.pipe(Effect.flip)).toMatchObject({
        reason: "UnsupportedOperation",
        protocolVersion: 13
      })
      expect(operations).toEqual([])
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)

      version = 14
      yield* data.sync
      expect(operations.map((op) => op.change)).toEqual([finish])
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
      expect(invalidated).toHaveBeenCalledTimes(1)
    }).pipe(
      Effect.provide(layer),
      Effect.provideService(FetchHttpClient.Fetch, globalThis.fetch),
      Effect.ensuring(Effect.sync(() => fetch.mockRestore()))
    )
  })

  it.effect("retains immutable intermediate snapshots for dependent plans", () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const first = yield* recordBatch(data, function* () {
        const starred: State.State = yield change({
          _tag: "SetStar",
          episodeId: "x",
          starred: true
        })
        yield change({ _tag: "SetStar", episodeId: "x", starred: false })
        return starred
      })
      expect(first.episodeStates.x?.starred).toBe(true)
      expect((yield* SubscriptionRef.get(data.state)).episodeStates.x).toBeUndefined()
    }).pipe(Effect.provide(server.layer))
  })

  it.effect("rejects a prepared batch atomically if a later edit needs a newer server", () => {
    const server = setup(7)
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const before = yield* SubscriptionRef.get(data.state)
      const changes = [create("first"), change({ _tag: "SetFeedRefreshInterval", minutes: 120 })]
      const exit = yield* Effect.exit(recordBatch(data, () => ({ changes, result: undefined })))
      expect(exit._tag).toBe("Failure")
      expect(yield* SubscriptionRef.get(data.state)).toBe(before)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
      yield* data.sync
      expect(server.submitted).toEqual([])
    }).pipe(Effect.provide(server.layer))
  })

  it.effect(
    "keeps a failed optimistic edit, rejects new offline edits, and retries its stable operation",
    () => {
      const server = setup()
      return Effect.gen(function* () {
        const data = yield* DataLayer
        yield* data.sync
        yield* data.record(create("pending"))
        expect(
          (yield* SubscriptionRef.get(data.state)).playlists.some((p) => p.id === "pending")
        ).toBe(true)
        server.offline(true)
        yield* Effect.ignore(data.sync)
        expect(yield* SubscriptionRef.get(data.status)).toMatchObject({
          pending: 1,
          writable: false
        })
        expect((yield* Effect.exit(data.record(create("blocked"))))._tag).toBe("Failure")
        expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)
        server.offline(false)
        yield* data.sync
        expect(server.submitted[1]?.[0]).toEqual(server.submitted[0]?.[0])
        expect(yield* SubscriptionRef.get(data.status)).toMatchObject({
          pending: 0,
          writable: true
        })
      }).pipe(Effect.provide(server.layer))
    }
  )
  it.effect.each([
    [7, false],
    [8, true]
  ] as const)(
    "the feed check interval needs a v8 server (server v%i saves: %s)",
    ([version, saves]) => {
      const server = setup(version)
      return Effect.gen(function* () {
        const data = yield* DataLayer
        yield* data.sync
        expect(State.feedRefreshMinutesOf(yield* SubscriptionRef.get(data.state))).toBe(30)
        const recorded = yield* Effect.exit(
          data.record(change({ _tag: "SetFeedRefreshInterval", minutes: 120 }))
        )
        expect(recorded._tag).toBe(saves ? "Success" : "Failure")
        yield* data.sync
        expect(State.feedRefreshMinutesOf(server.confirmed())).toBe(saves ? 120 : 30)
        expect(State.feedRefreshMinutesOf(yield* SubscriptionRef.get(data.state))).toBe(
          saves ? 120 : 30
        )
      }).pipe(Effect.provide(server.layer))
    }
  )
  it.effect.each([11, 12])("gates Playback Settings before optimistic edits on v%i", (version) => {
    const server = setup(version)
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const edit = change({
        _tag: "SetAudioSettings",
        subscriptionId: "show",
        settings: { trimSilence: "off", normalizeVolume: false }
      })
      const recorded = yield* Effect.exit(data.record(edit))
      expect(recorded._tag).toBe(version === 12 ? "Success" : "Failure")
      const expected =
        version === 12
          ? {
              defaults: {},
              subscriptions: { show: { trimSilence: "off", normalizeVolume: false } }
            }
          : undefined
      expect((yield* SubscriptionRef.get(data.state)).audioSettings).toEqual(expected)
      yield* data.sync
      expect(server.confirmed().audioSettings).toEqual(expected)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
    }).pipe(Effect.provide(server.layer))
  })
  it.effect("retains edits recorded during a push and applies them after confirmed State", () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const started = yield* Deferred.make<void>()
      const release = yield* Deferred.make<void>()
      server.delay(
        Deferred.succeed(started, undefined).pipe(Effect.andThen(Deferred.await(release)))
      )
      yield* data.record(create("first"))
      const syncing = yield* Effect.forkChild(data.sync)
      yield* Deferred.await(started)
      yield* data.record(create("second"))
      yield* Deferred.succeed(release, undefined)
      yield* Fiber.join(syncing)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)
      expect((yield* SubscriptionRef.get(data.state)).playlists.map((p) => p.id)).toEqual(
        expect.arrayContaining(["first", "second"])
      )
      yield* data.sync
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
    }).pipe(Effect.provide(server.layer))
  })
  it.effect("pagehide replays the in-flight prefix before later edits", () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const started = yield* Deferred.make<void>()
      const release = yield* Deferred.make<void>()
      server.delay(
        Deferred.succeed(started, undefined).pipe(Effect.andThen(Deferred.await(release)))
      )
      yield* data.record(create("first"))
      const syncing = yield* Effect.forkChild(data.sync)
      yield* Deferred.await(started)
      yield* data.record(change({ _tag: "RenamePlaylist", playlistId: "first", name: "Second" }))
      const fetch = vi.spyOn(window, "fetch").mockResolvedValue(new Response())
      yield* Effect.addFinalizer(() => Effect.sync(() => fetch.mockRestore()))
      yield* Effect.forkScoped(data.runInBackground)
      yield* Effect.yieldNow
      window.dispatchEvent(new Event("pagehide"))
      expect(fetch).toHaveBeenCalledExactlyOnceWith(
        `${location.origin}/api/sync/push`,
        expect.objectContaining({ method: "POST", keepalive: true })
      )
      const rawBody = fetch.mock.calls[0]?.[1]?.body
      const sent = Schema.decodeUnknownSync(Schema.Array(Operations.Operation))(
        JSON.parse(typeof rawBody === "string" ? rawBody : "").operations
      )
      expect(sent[0]).toEqual(server.submitted[0]?.[0])
      expect(sent[1]?.change).toMatchObject({ _tag: "RenamePlaylist", name: "Second" })
      expect(sent[1]?.sequence).toBeGreaterThan(sent[0]!.sequence)
      yield* Deferred.succeed(release, undefined)
      yield* Fiber.join(syncing)
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  })

  it.effect.each([
    ["large prefix and one more star", 265, 1, 266],
    ["first batch fits and later batch exceeds the budget", 265, 30, 265],
    ["first batch alone exceeds the budget", 300, 1, 0]
  ] as const)("bounds the pagehide replay when %s", ([, inFlight, later, expectedCount]) => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const started = yield* Deferred.make<void>()
      const release = yield* Deferred.make<void>()
      server.delay(
        Deferred.succeed(started, undefined).pipe(Effect.andThen(Deferred.await(release)))
      )
      const starBatch = (start: number, count: number) =>
        recordBatch(data, function* () {
          for (let i = start; i < start + count; i++) {
            yield change({
              _tag: "SetStar",
              episodeId: `ep_00000000-0000-4000-8000-${i.toString(16).padStart(12, "0")}`,
              starred: true
            })
          }
        })
      yield* starBatch(0, inFlight)
      const syncing = yield* Effect.forkChild(data.sync)
      yield* Deferred.await(started)
      yield* starBatch(inFlight, later)
      const fetch = vi.spyOn(window, "fetch").mockResolvedValue(new Response())
      yield* Effect.addFinalizer(() => Effect.sync(() => fetch.mockRestore()))
      yield* Effect.forkScoped(data.runInBackground)
      yield* Effect.yieldNow
      window.dispatchEvent(new Event("pagehide"))
      if (expectedCount === 0) {
        expect(fetch).not.toHaveBeenCalled()
      } else {
        expect(fetch).toHaveBeenCalledExactlyOnceWith(
          `${location.origin}/api/sync/push`,
          expect.objectContaining({ method: "POST", keepalive: true })
        )
        const rawBody = fetch.mock.calls[0]?.[1]?.body
        const body = typeof rawBody === "string" ? rawBody : ""
        const bytes = new TextEncoder().encode(body).byteLength
        expect(bytes).toBeGreaterThan(60_000)
        expect(bytes).toBeLessThanOrEqual(64 * 1024)
        const sent = Schema.decodeUnknownSync(Schema.Array(Operations.Operation))(
          JSON.parse(body).operations
        )
        expect(sent).toHaveLength(expectedCount)
        expect(sent.slice(0, inFlight)).toEqual(server.submitted[0])
        if (expectedCount > inFlight) {
          expect(sent[inFlight]?.change).toMatchObject({
            _tag: "SetStar",
            episodeId: "ep_00000000-0000-4000-8000-000000000109"
          })
          expect(sent[inFlight]?.sequence).toBeGreaterThan(sent[inFlight - 1]!.sequence)
        }
      }
      yield* Deferred.succeed(release, undefined)
      yield* Fiber.join(syncing)
      // If the tab survives (including a return from the back/forward cache), normal
      // sync can still send everything that didn't fit in the keepalive request.
      yield* data.sync
      expect(Object.keys(server.confirmed().episodeStates)).toHaveLength(inFlight + later)
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  })

  it.effect.each([
    ["15.2 s", [15_200]],
    ["jitter", [15_000, 16_200, 15_010, 15_400, 15_080]]
  ] as const)("keeps the unmerged web Timeline offline at %s intervals", ([, intervals]) => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      yield* data.record(
        change({
          _tag: "AddEntry",
          playlistId: "default",
          episodeId: "e1",
          placement: "now"
        })
      )
      yield* data.sync
      server.offline(true)
      yield* Effect.ignore(data.sync)
      let expected = server.confirmed()
      let at = Units.EpochMillis.make(Date.now() + 10_000)
      for (let i = 0; i < 240; i++) {
        const report = change({
          _tag: "ReportPosition",
          playlistId: "default",
          episodeId: "e1",
          position: 15 * (i + 1),
          listenedAt: at,
          listening: [{ day: "2026-04-01", subscriptionId: "s", seconds: 15 }]
        })
        expected = State.apply(expected, report, { at })
        yield* data.record(report)
        at = Units.EpochMillis.make(at + intervals[i % intervals.length]!)
      }
      const timeline = expected.playlists[0]!.timeline
      expect(timeline.length).toBeGreaterThanOrEqual(59)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBeLessThanOrEqual(
        timeline.length + 1
      )
      server.offline(false)
      yield* data.sync
      const state = server.confirmed()
      expect(state.playlists[0]?.timeline).toEqual(timeline)
      expect(state.playlists[0]?.entries[0]?.position).toBe(3600)
      expect(state.listeningLog?.["2026-04-01"]?.s).toBe(3600)
    }).pipe(Effect.provide(server.layer))
  })

  it.effect("a lost response does not count Listening twice on retry", () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      yield* data.record(
        change({
          _tag: "RecordListening",
          amounts: [{ day: "2026-11-11", subscriptionId: "podcast", seconds: 15 }]
        })
      )
      server.lose(true)
      yield* Effect.ignore(data.sync)
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)
      server.lose(false)
      yield* data.sync
      expect(server.submitted[1]?.[0]?.id).toBe(server.submitted[0]?.[0]?.id)
      expect(yield* SubscriptionRef.get(data.state)).toEqual(server.confirmed())
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
    }).pipe(Effect.provide(server.layer))
  })
  it.effect("accepts successful replies from older servers without acknowledgements", () => {
    const server = setup()
    server.legacy()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      yield* data.record(create("legacy"))
      yield* data.sync
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
      expect(
        (yield* SubscriptionRef.get(data.state)).playlists.some((p) => p.id === "legacy")
      ).toBe(true)
    }).pipe(Effect.provide(server.layer))
  })
  it.effect("reopening keeps identity and drops unsent edits", () => {
    const server = setup()
    let id = ""
    return Effect.gen(function* () {
      yield* Effect.gen(function* () {
        const data = yield* DataLayer
        id = data.deviceId
        yield* data.record(create("unsent"))
      }).pipe(Effect.provide(server.layer), Effect.scoped)
      yield* Effect.gen(function* () {
        const data = yield* DataLayer
        expect(data.deviceId).toBe(id)
        expect((yield* SubscriptionRef.get(data.status)).pending).toBe(0)
        yield* data.sync
        expect(
          (yield* SubscriptionRef.get(data.state)).playlists.some((p) => p.id === "unsent")
        ).toBe(false)
      }).pipe(Effect.provide(server.layer), Effect.scoped)
    })
  })
})

it.effect("pauses background sync, retains pending edits and only resumes on manual retry", () => {
  const server = setup()
  return Effect.gen(function* () {
    const data = yield* DataLayer
    yield* data.sync
    yield* data.record(create("pending-update"))
    server.block(true)
    yield* Effect.ignore(data.sync)
    const stoppedAt = server.pulls()
    const background = yield* Effect.forkChild(data.runInBackground)
    window.dispatchEvent(new Event("online"))
    yield* Effect.yieldNow
    yield* Effect.yieldNow
    expect(server.pulls()).toBe(stoppedAt)
    expect(yield* SubscriptionRef.get(data.status)).toMatchObject({
      pending: 1,
      writable: false,
      syncBlocked: "UpdateRequired",
      error: "Update PodList to keep syncing"
    })
    expect((yield* Effect.exit(data.record(create("blocked"))))._tag).toBe("Failure")
    server.block(false)
    yield* data.sync
    expect(yield* SubscriptionRef.get(data.status)).toMatchObject({
      pending: 0,
      writable: true,
      error: null
    })
    expect(
      (yield* SubscriptionRef.get(data.state)).playlists.some((p) => p.id === "pending-update")
    ).toBe(true)
    yield* Fiber.interrupt(background)
  }).pipe(Effect.provide(server.layer), Effect.scoped)
})

it.effect("each sync publishes State only when it changed and invalidates reads once", () => {
  const server = setup()
  return Effect.gen(function* () {
    const data = yield* DataLayer
    const reactivity = yield* Reactivity.Reactivity
    const calls = { catalogue: 0, entries: 0, both: 0 }
    reactivity.registerUnsafe([catalogueKey], () => calls.catalogue++)
    reactivity.registerUnsafe([entryMembershipKey], () => calls.entries++)
    reactivity.registerUnsafe([catalogueKey, entryMembershipKey], () => calls.both++)
    let published = 0
    yield* SubscriptionRef.changes(data.state).pipe(
      Stream.drop(1),
      Stream.runForEach(() => Effect.sync(() => published++)),
      Effect.forkScoped
    )
    yield* Effect.yieldNow

    yield* data.sync
    yield* Effect.yieldNow
    expect(calls).toEqual({ catalogue: 1, entries: 1, both: 1 })
    expect(published).toBe(1)

    yield* data.sync
    yield* Effect.yieldNow
    expect(calls).toEqual({ catalogue: 1, entries: 1, both: 1 })
    expect(published).toBe(1)

    yield* data.record(
      change({
        _tag: "AddEntry",
        playlistId: "default",
        episodeId: "e1",
        placement: "now"
      })
    )
    yield* Effect.yieldNow
    expect(published).toBe(2)
    expect(calls.both).toBe(1)
    yield* data.sync
    expect(calls).toEqual({ catalogue: 1, entries: 2, both: 2 })
  }).pipe(Effect.provide(server.layer), Effect.scoped)
})

it.effect(
  "invalidates web reads for position reports only when progress membership changes",
  () => {
    const server = setup()
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const playlistId = (yield* SubscriptionRef.get(data.state)).activePlaylistId
      yield* data.record(
        change({ _tag: "AddEntry", playlistId, episodeId: "e1", placement: "now" })
      )
      yield* data.sync

      const reactivity = yield* Reactivity.Reactivity
      const invalidated: Array<string> = []
      for (const key of [
        catalogueKey,
        playedKey,
        episodeFactsKey,
        entryMembershipKey,
        progressMembershipKey,
        viewsKey
      ]) {
        reactivity.registerUnsafe([key], () => invalidated.push(key))
      }
      let listenedAt = Date.now()
      const report = (position: number) =>
        data.record(
          change({
            _tag: "ReportPosition",
            playlistId,
            episodeId: "e1",
            position,
            listenedAt: ++listenedAt
          })
        )
      yield* report(10)
      yield* data.sync
      expect(invalidated.splice(0)).toEqual([progressMembershipKey])

      yield* report(20)
      yield* report(30)
      yield* data.record(
        change({
          _tag: "RecordListening",
          amounts: [{ day: "2026-04-01", subscriptionId: "s", seconds: 15 }]
        })
      )
      yield* data.sync
      expect(invalidated).toEqual([])

      yield* report(0)
      yield* data.sync
      expect(invalidated).toEqual([progressMembershipKey])
    }).pipe(Effect.provide(server.layer))
  }
)

it.effect("publishes an unrelated edit without invalidating the former catch-all read key", () => {
  const server = setup()
  return Effect.gen(function* () {
    const data = yield* DataLayer
    yield* data.sync
    const reactivity = yield* Reactivity.Reactivity
    const invalidated = vi.fn()
    reactivity.registerUnsafe(["server:state"], invalidated)
    yield* data.record(create("new-playlist"))
    yield* data.sync
    expect(server.confirmed().playlists.some(({ id }) => id === "new-playlist")).toBe(true)
    expect(invalidated).not.toHaveBeenCalled()
  }).pipe(Effect.provide(server.layer))
})

it.effect("the Episode read returns without asking for chapters", () => {
  const server = setup()
  const id = "ep_9c4b2a1f0e3d5c6b7a8f9e0d"
  const requested: Array<string> = []
  const fetch: typeof globalThis.fetch = async (input) => {
    const url = new URL(input instanceof Request ? input.url : String(input))
    requested.push(url.pathname)
    return Response.json({
      id,
      title: "Episode",
      podcast: "Show",
      duration: 60,
      artworkUrl: null,
      published: 0,
      description: "Notes",
      audioUrl: "https://cdn.test/1.mp3",
      subscriptionId: "sub_0b9f6a52-3c1d-4e8f-a7b6-5d4c3b2a1f0e",
      threshold: null,
      override: {},
      chapters: [{ start: 0, title: "Stored", artwork: null, url: null }]
    })
  }
  return Effect.gen(function* () {
    const data = yield* DataLayer
    const detail = yield* data
      .episodeDetail(id)
      .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
    expect(detail).toMatchObject({
      title: "Episode",
      description: "Notes",
      storedChapters: [{ start: 0, title: "Stored" }]
    })
    expect(detail).not.toHaveProperty("chapters")
    expect(requested).toEqual([`/api/reads/episodes/${id}`])
    expect(server.chapterRequests()).toBe(0)
  }).pipe(Effect.provide(server.layer), Effect.scoped)
})

it.effect(
  "coalesces consecutive ReportPosition edits and batches recordBatch into one push",
  () => {
    const server = setup()
    const ep = "ep_333333333333333333333333"
    return Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
      const playlistId = (yield* SubscriptionRef.get(data.state)).activePlaylistId
      yield* recordBatch(data, function* () {
        yield change({ _tag: "AddEntry", playlistId, episodeId: ep, placement: "last" })
        yield change({ _tag: "SetStar", episodeId: ep, starred: true })
      })
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(2)
      yield* data.sync
      expect(server.submitted[0]).toHaveLength(2)

      const now = Date.now()
      yield* data.record(
        change({
          _tag: "ReportPosition",
          playlistId,
          episodeId: ep,
          position: 1,
          listenedAt: now - 1
        })
      )
      yield* data.record(
        change({
          _tag: "ReportPosition",
          playlistId,
          episodeId: ep,
          position: 22,
          listenedAt: now,
          listening: [{ day: "2026-12-09", subscriptionId: "pod", seconds: 2 }]
        })
      )
      yield* data.record(
        change({
          _tag: "ReportPosition",
          playlistId,
          episodeId: ep,
          position: 52,
          listenedAt: now + 10,
          listening: [{ day: "2026-12-09", subscriptionId: "pod", seconds: 3 }]
        })
      )
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(2)
      yield* data.sync
      expect(server.submitted[1]).toHaveLength(2)
      expect(server.submitted[1]?.[0]?.change).toMatchObject({
        _tag: "ReportPosition",
        position: 1,
        listenedAt: now - 1
      })
      expect(server.submitted[1]?.[1]?.change).toMatchObject({
        _tag: "ReportPosition",
        position: 52,
        listening: [{ day: "2026-12-09", subscriptionId: "pod", seconds: 5 }]
      })
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  }
)

describe("Listening stats catalogue", () => {
  const interruptedBody = () =>
    new Response(
      new ReadableStream({
        start(controller) {
          controller.error(new TypeError("Connection closed during body read"))
        }
      }),
      { headers: { "content-type": "application/json" } }
    )
  const page = (
    ids: string[],
    total = ids.length,
    continuation: string | null = null,
    library = 1
  ) =>
    Response.json({
      items: ids.map((id) => ({ id, title: id === "former" ? "Past show" : null })),
      total,
      continuation,
      cursors: { state: 1, library }
    })

  it.effect(
    "keeps former titles, skips empty histories and forgets deleted summaries on refresh",
    () => {
      const server = setup()
      const calls: string[] = []
      let deleted = false
      const fetch: typeof globalThis.fetch = async (input, init) => {
        const request = new Request(input, init)
        const url = new URL(request.url)
        calls.push(url.pathname)
        if (url.pathname === "/api/live/cursors") return Response.json({ state: 1, library: 1 })
        if (url.pathname.endsWith("/stats/podcasts")) {
          return url.searchParams.has("continuation")
            ? page(["former"], 2)
            : page(["current"], 2, "next")
        }
        expect(url.pathname).toBe("/api/reads/episodes")
        expect(await request.json()).toEqual({ ids: ["stored", "gone"] })
        return Response.json(
          deleted
            ? []
            : [
                {
                  id: "stored",
                  title: "Old",
                  podcast: "Past show",
                  duration: null,
                  artworkUrl: null
                }
              ]
        )
      }
      return Effect.gen(function* () {
        const data = yield* DataLayer
        const empty = yield* data.statsCatalogue([])
        expect(empty.podcasts.get("former")).toBe("Past show")
        expect(empty.episodes.size).toBe(0)
        expect(calls).toEqual(["/api/reads/stats/podcasts", "/api/reads/stats/podcasts"])
        const read = data.statsCatalogue(["stored", "gone"])
        expect((yield* read).episodes).toEqual(new Set(["stored"]))
        deleted = true
        yield* data.sync // first sync advances the catalogue generation
        expect((yield* read).episodes.size).toBe(0)
      }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
    }
  )

  it.effect(
    "bounds sparse batches and retries only missing summaries after a dropped request",
    () => {
      const server = setup()
      const played = Array.from({ length: 401 }, (_, i) => String(i))
      const sizes: number[] = []
      const fetch: typeof globalThis.fetch = async (input, init) => {
        const request = new Request(input, init)
        const url = new URL(request.url)
        if (url.pathname === "/api/live/cursors") return Response.json({ state: 1, library: 1 })
        if (url.pathname.endsWith("/stats/podcasts")) return page([])
        if (url.pathname.endsWith("/stats/episodes")) {
          expect(url.searchParams.has("continuation")).toBe(false)
          return page(["other"], 10_000, "unused")
        }
        const { ids } = (await request.json()) as { ids: string[] }
        sizes.push(ids.length)
        if (sizes.length === 2) throw new TypeError("Connection dropped")
        if (sizes.length === 4) return interruptedBody()
        return Response.json(
          ids.map((id) => ({ id, title: id, podcast: "Show", duration: null, artworkUrl: null }))
        )
      }
      return Effect.gen(function* () {
        const data = yield* DataLayer
        const read = data.statsCatalogue(played)
        expect((yield* read).episodes).toEqual(new Set(played))
        expect(sizes).toEqual([200, 200, 200, 1, 1])
        expect((yield* read).episodes).toEqual(new Set(played))
        expect(sizes).toHaveLength(5)
        // A stats read must not retain the summaries in the playlist cache.
        yield* data.entryEpisodes(["0"])
        expect(sizes).toHaveLength(6)
      }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
    }
  )

  it.effect.each(["ReadChanged", "InvalidContinuation"])(
    "restarts dense reads after %s without mixing pages",
    (_tag) => {
      const server = setup()
      const played = Array.from({ length: 201 }, (_, i) => String(i))
      let attempts = 0
      const fetch: typeof globalThis.fetch = async (input, init) => {
        const url = new URL(new Request(input, init).url)
        if (url.pathname.endsWith("/stats/podcasts")) return page([])
        expect(url.pathname).toBe("/api/reads/stats/episodes")
        const token = url.searchParams.get("continuation")
        if (token === "old")
          return Response.json({ _tag }, { status: _tag === "ReadChanged" ? 409 : 400 })
        if (token === "new") return page(["200"], 201)
        attempts++
        return attempts === 1
          ? page(["removed"], 201, "old")
          : page(played.slice(0, 200), 201, "new")
      }
      return Effect.gen(function* () {
        const data = yield* DataLayer
        expect((yield* data.statsCatalogue(played)).episodes).toEqual(new Set(played))
        expect((yield* data.statsCatalogue(["200"])).episodes.has("200")).toBe(true)
        expect(attempts).toBe(2)
      }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
    }
  )

  it.effect(
    "discards stale summaries and titles, then rechecks missing IDs when the catalogue changes",
    () => {
      const server = setup()
      let library = 1
      const requested: string[][] = []
      const fetch: typeof globalThis.fetch = async (input, init) => {
        const request = new Request(input, init)
        const url = new URL(request.url)
        if (url.pathname.endsWith("/stats/podcasts"))
          return page([String(library)], 1, null, library)
        if (url.pathname === "/api/live/cursors") return Response.json({ state: 1, library })
        const { ids } = (await request.json()) as { ids: string[] }
        requested.push(ids)
        const exists = library !== 2
        if (library === 1) library = 2
        return Response.json(
          exists
            ? [{ id: "episode", title: "Title", podcast: "Show", duration: null, artworkUrl: null }]
            : []
        )
      }
      return Effect.gen(function* () {
        const data = yield* DataLayer
        const read = data.statsCatalogue(["episode"])
        const refreshed = yield* read
        expect([...refreshed.podcasts.keys()]).toEqual(["2"])
        expect(refreshed.episodes.size).toBe(0)
        expect((yield* read).episodes.size).toBe(0)
        expect(requested).toHaveLength(2)
        library++
        expect((yield* read).episodes.has("episode")).toBe(true)
        expect(requested).toHaveLength(3)
      }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
    }
  )

  it.effect("rejects mixed dense pages and expires cached IDs on a newer podcast cursor", () => {
    const server = setup()
    const played = Array.from({ length: 201 }, (_, i) => String(i))
    let library = 1
    let walks = 0
    const fetch: typeof globalThis.fetch = async (input, init) => {
      const url = new URL(new Request(input, init).url)
      if (url.pathname.endsWith("/stats/podcasts")) return page([String(library)], 1, null, library)
      expect(url.pathname).toBe("/api/reads/stats/episodes")
      walks++
      if (library === 1) library++
      return page([String(library)], 1, null, library)
    }
    return Effect.gen(function* () {
      const data = yield* DataLayer
      const read = data.statsCatalogue(played)
      const first = yield* read
      expect([...first.podcasts.keys()]).toEqual(["2"])
      expect(first.episodes).toEqual(new Set(["2"]))
      yield* read
      expect(walks).toBe(2)
      library++
      expect((yield* read).episodes).toEqual(new Set(["3"]))
      expect(walks).toBe(3)
    }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
  })

  it.effect(
    "restarts a read invalidated by sync even when the announced cursor stays equal",
    () => {
      const server = setup()
      return Effect.gen(function* () {
        const data = yield* DataLayer
        let batches = 0
        const fetch: typeof globalThis.fetch = async (input, init) => {
          const url = new URL(new Request(input, init).url)
          if (url.pathname.endsWith("/stats/podcasts")) return page([])
          if (url.pathname === "/api/live/cursors") return Response.json({ state: 1, library: 1 })
          if (++batches === 1) {
            await Effect.runPromise(data.sync)
            return Response.json([
              { id: "removed", title: "Old", podcast: "Show", duration: null, artworkUrl: null }
            ])
          }
          return Response.json([])
        }
        const result = yield* data
          .statsCatalogue(["removed"])
          .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
        expect(result.episodes.size).toBe(0)
        expect(batches).toBe(2)
      }).pipe(Effect.provide(server.layer))
    }
  )

  it.effect("limits repeated body failures to one retry", () => {
    const server = setup()
    let calls = 0
    const fetch: typeof globalThis.fetch = async () => {
      calls++
      return interruptedBody()
    }
    return Effect.gen(function* () {
      const data = yield* DataLayer
      expect((yield* Effect.exit(data.statsCatalogue([])))._tag).toBe("Failure")
      expect(calls).toBe(2)
    }).pipe(Effect.provideService(FetchHttpClient.Fetch, fetch), Effect.provide(server.layer))
  })
})
