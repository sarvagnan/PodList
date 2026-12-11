import { describe, expect, it } from "@effect/vitest"
import { Sync } from "@podlist/api"
import {
  type Operation,
  Operation as Operations,
  PlaybackSettings,
  State,
  Units
} from "@podlist/domain"
import { Deferred, Effect, Fiber, Layer, Schema, SubscriptionRef } from "effect"
import { FetchHttpClient } from "effect/http"
import * as Reactivity from "effect/reactivity/Reactivity"
import { Offline, SyncBlocked, Transport } from "../sync/Transport.ts"
import { DataLayer, recordBatch } from "./DataLayer.ts"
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
        const fresh = operations.filter((operation) => !committed.has(operation.id))
        for (const operation of fresh) committed.add(operation.id)
        confirmed = State.applyOperations(confirmed, fresh).state
        log.push(...fresh)
        cursor += fresh.length
        if (loseResponse) return yield* Effect.fail(new Offline("response lost"))
        return new Sync.PushResponse({
          cursor,
          accepted: fresh.length,
          ...(legacy ? {} : { acknowledged: operations.map((operation) => operation.id) })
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
    catalogue: () => Effect.die("Web must never pull the local Library"),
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
      expect((yield* SubscriptionRef.get(data.status)).pending).toBe(1)
      yield* data.sync
      expect(server.submitted[1]).toHaveLength(1)
      expect(server.submitted[1]?.[0]?.change).toMatchObject({
        _tag: "ReportPosition",
        position: 52,
        listening: [{ day: "2026-12-09", subscriptionId: "pod", seconds: 5 }]
      })
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  }
)
