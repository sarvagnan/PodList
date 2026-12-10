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
import { Offline, SyncBlocked, Transport } from "../sync/Transport.ts"
import { BrowserDevice } from "./BrowserDevice.ts"
import {
  catalogueKey,
  DataLayer,
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey,
  recordBatch,
  serverStateKey,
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
  let registrations = 0
  let chapterRequests = 0
  let loseResponse = false
  let delay: Effect.Effect<void> = Effect.void
  let snapshotNext = false
  // The server's operation log: the operation at cursor n is log[n - 2].
  const log: Array<Operation.Operation> = []
  const committed = new Set<string>()
  const submitted: Array<ReadonlyArray<Operation.Operation>> = []
  const transport = Transport.of({
    registerDevice: (device) => {
      registrations++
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
        const snapshot = since <= 0 || snapshotNext
        snapshotNext = false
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
    registrations: () => registrations,
    /** Another Device's operation reaches the server. */
    remote: (change: Operation.Change) => {
      const operation = Schema.decodeUnknownSync(Operations.Operation)({
        id: crypto.randomUUID(),
        deviceId: "other-device",
        sequence: cursor,
        recordedAt: Date.now(),
        change: Schema.encodeSync(Operations.Change)(change)
      })
      committed.add(operation.id)
      confirmed = State.applyOperations(confirmed, [operation]).state
      log.push(operation)
      cursor++
    },
    /** The next pull answers with a snapshot, as after a reset. */
    snapshotNext: () => {
      snapshotNext = true
    },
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

it.effect("each sync publishes State only when it changed and invalidates reads once", () => {
  const server = setup()
  return Effect.gen(function* () {
    const data = yield* DataLayer
    const reactivity = yield* Reactivity.Reactivity
    const calls = { catalogue: 0, state: 0, both: 0 }
    reactivity.registerUnsafe([catalogueKey], () => calls.catalogue++)
    reactivity.registerUnsafe([serverStateKey], () => calls.state++)
    // A View or the Subscriptions list depends on both keys.
    reactivity.registerUnsafe([catalogueKey, serverStateKey], () => calls.both++)
    let published = 0
    yield* SubscriptionRef.changes(data.state).pipe(
      Stream.drop(1),
      Stream.runForEach(() => Effect.sync(() => published++)),
      Effect.forkScoped
    )
    yield* Effect.yieldNow

    // The first sync reloads the Library and receives the server's State.
    yield* data.sync
    yield* Effect.yieldNow
    expect(calls).toEqual({ catalogue: 1, state: 1, both: 1 })
    expect(published).toBe(1)

    // Nothing changed: no reload, and readers see no new State.
    yield* data.sync
    yield* Effect.yieldNow
    expect(calls).toEqual({ catalogue: 1, state: 1, both: 1 })
    expect(published).toBe(1)

    // An edit shows at once; its reads reload after the server has it.
    yield* data.record(create("edit"))
    yield* Effect.yieldNow
    expect(published).toBe(2)
    expect(calls.both).toBe(1)
    yield* data.sync
    yield* Effect.yieldNow
    expect(calls).toEqual({ catalogue: 1, state: 2, both: 2 })
  }).pipe(Effect.provide(server.layer), Effect.scoped)
})

it.effect(
  "this tab's own position reports reload server reads only when a Position crosses 0",
  () => {
    const server = setup()
    const episodeId = "ep_9c4b2a1f0e3d5c6b7a8f9e0d"
    return Effect.gen(function* () {
      const data = yield* DataLayer
      const reactivity = yield* Reactivity.Reactivity
      let reloads = 0
      // Subscriptions, Views, Searches and counts depend on both keys.
      reactivity.registerUnsafe([catalogueKey, serverStateKey], () => reloads++)
      const synced = (expected: number) =>
        Effect.gen(function* () {
          yield* data.sync
          yield* Effect.yieldNow
          expect(reloads).toBe(expected)
        })
      yield* synced(1)
      const playlistId = (yield* SubscriptionRef.get(data.state)).activePlaylistId
      yield* data.record(change({ _tag: "AddEntry", playlistId, episodeId, placement: "now" }))
      yield* synced(2)
      let listenedAt = Date.now()
      const report = (position: number) =>
        data.record(
          change({
            _tag: "ReportPosition",
            playlistId,
            episodeId,
            position,
            listenedAt: (listenedAt += 1000),
            listening: [{ day: "2026-12-08", subscriptionId: "podcast", seconds: 10 }]
          })
        )
      const entryPosition = Effect.map(
        SubscriptionRef.get(data.state),
        (state) =>
          state.playlists
            .find((p) => p.id === playlistId)
            ?.entries.find((e) => e.episodeId === episodeId)?.position
      )

      // The first report past 0 puts the Episode In Progress: in-progress Views reload.
      yield* report(10)
      yield* synced(3)
      // Later reports and Listening change nothing the server's reads return.
      yield* report(20)
      yield* synced(3)
      yield* report(30)
      yield* data.record(
        change({
          _tag: "RecordListening",
          amounts: [{ day: "2026-12-08", subscriptionId: "podcast", seconds: 5 }]
        })
      )
      yield* synced(3)
      expect(yield* entryPosition).toBe(30)
      // Back to 0 takes it out of progress.
      yield* report(0)
      yield* synced(4)
      yield* report(15)
      yield* synced(5)

      // Another Device's report reloads.
      server.remote(
        change({
          _tag: "ReportPosition",
          playlistId,
          episodeId,
          position: 40,
          listenedAt: (listenedAt += 1000)
        })
      )
      yield* synced(6)
      expect(yield* entryPosition).toBe(40)

      // A snapshot reloads, even when this tab's report is the only change.
      yield* report(50)
      server.snapshotNext()
      yield* synced(7)

      // Played from Playback reloads, even alongside this tab's reports.
      yield* report(60)
      yield* data.record(
        change({ _tag: "MarkPlayed", episodeId, source: { _tag: "Playback", playlistId } })
      )
      yield* synced(8)
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  }
)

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

it.effect("persists device registration across reopens so reloads skip register-device", () => {
  const server = setup()
  const uniqueOrigin = `https://reg-${crypto.randomUUID()}.test`
  const makeLayer = () =>
    serverDataLayer({ defaults, deviceName: "Browser", origin: uniqueOrigin }).pipe(
      Layer.provide(
        Layer.succeed(
          Transport,
          Transport.of({
            registerDevice: () =>
              Effect.sync(() => {
                registrations++
              }),
            push: () => Effect.succeed(new Sync.PushResponse({ cursor: 1, accepted: 0 })),
            pull: () =>
              Effect.succeed(
                new Sync.PullResponse({
                  cursor: 1,
                  snapshot: State.initial(defaults),
                  operations: []
                })
              ),
            catalogue: () => Effect.die("unused"),
            chapters: () => Effect.succeed([])
          })
        )
      ),
      Layer.provideMerge(Reactivity.layer)
    )
  let registrations = 0
  return Effect.gen(function* () {
    yield* Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
    }).pipe(Effect.provide(makeLayer()), Effect.scoped)
    expect(registrations).toBe(1)

    yield* Effect.gen(function* () {
      const data = yield* DataLayer
      yield* data.sync
    }).pipe(Effect.provide(makeLayer()), Effect.scoped)
    expect(registrations).toBe(1)
    expect(server.pulls()).toBe(0)
  })
})

it.effect("splits fine invalidation keys so starring or reordering skips unrelated reads", () => {
  const server = setup()
  const ep1 = "ep_111111111111111111111111"
  const ep2 = "ep_222222222222222222222222"
  return Effect.gen(function* () {
    const data = yield* DataLayer
    const reactivity = yield* Reactivity.Reactivity
    const counts = { played: 0, facts: 0, entries: 0, progress: 0, views: 0 }
    reactivity.registerUnsafe([playedKey], () => counts.played++)
    reactivity.registerUnsafe([episodeFactsKey], () => counts.facts++)
    reactivity.registerUnsafe([entryMembershipKey], () => counts.entries++)
    reactivity.registerUnsafe([progressMembershipKey], () => counts.progress++)
    reactivity.registerUnsafe([viewsKey], () => counts.views++)

    // Initial snapshot invalidates all keys once.
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts).toEqual({ played: 1, facts: 1, entries: 1, progress: 1, views: 1 })

    // Adding two entries invalidates only entryMembershipKey.
    const playlistId = (yield* SubscriptionRef.get(data.state)).activePlaylistId
    yield* recordBatch(data, function* () {
      yield change({ _tag: "AddEntry", playlistId, episodeId: ep1, placement: "last" })
      yield change({ _tag: "AddEntry", playlistId, episodeId: ep2, placement: "last" })
    })
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts).toEqual({ played: 1, facts: 1, entries: 2, progress: 1, views: 1 })

    // Reordering entries invalidates NONE of the fine keys.
    yield* data.record(change({ _tag: "MoveEntry", playlistId, episodeId: ep2, after: null }))
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts).toEqual({ played: 1, facts: 1, entries: 2, progress: 1, views: 1 })

    // Starring 1 episode invalidates ONLY episodeFactsKey (not playedKey/subscriptions).
    yield* data.record(change({ _tag: "SetStar", episodeId: ep1, starred: true }))
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts).toEqual({ played: 1, facts: 2, entries: 2, progress: 1, views: 1 })

    // Reporting position crossing 0 invalidates ONLY progressMembershipKey.
    yield* data.record(
      change({
        _tag: "ReportPosition",
        playlistId,
        episodeId: ep1,
        position: 15,
        listenedAt: Date.now()
      })
    )
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts).toEqual({ played: 1, facts: 2, entries: 2, progress: 2, views: 1 })

    // Marking Played invalidates playedKey and episodeFactsKey (and entries/progress if cleared).
    yield* data.record(change({ _tag: "MarkPlayed", episodeId: ep2, source: { _tag: "User" } }))
    yield* data.sync
    yield* Effect.yieldNow
    expect(counts.played).toBe(2)
    expect(counts.facts).toBe(3)
    expect(counts.views).toBe(1)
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

it.effect(
  "delta-caches entryEpisodes by ID and reuses cached titles without detail fetches",
  () => {
    const server = setup()
    const summaryCalls: Array<ReadonlyArray<string>> = []
    let episodeDetailCalls = 0
    const fetch: typeof globalThis.fetch = async (input, init) => {
      const url = new URL(input instanceof Request ? input.url : String(input))
      if (url.pathname === "/api/reads/episodes") {
        const raw =
          input instanceof Request
            ? await input.clone().text()
            : init?.body instanceof Uint8Array
              ? new TextDecoder().decode(init.body)
              : String(init?.body ?? "{}")
        const body = JSON.parse(raw) as { ids: ReadonlyArray<string> }
        summaryCalls.push(body.ids)
        return Response.json(
          body.ids.map((id) => ({
            id,
            title: `Title ${id}`,
            podcast: "Show",
            duration: 60,
            artworkUrl: null
          }))
        )
      }
      if (url.pathname.startsWith("/api/reads/episodes/")) {
        episodeDetailCalls++
      }
      return new Response(null, { status: 404 })
    }
    return Effect.gen(function* () {
      const data = yield* DataLayer
      const first = yield* data
        .entryEpisodes(["a", "b"])
        .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
      expect([...first.keys()]).toEqual(["a", "b"])
      expect(summaryCalls).toEqual([["a", "b"]])

      // Adding "c" fetches ONLY "c", reusing cached "a" and "b".
      const second = yield* data
        .entryEpisodes(["a", "b", "c"])
        .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
      expect(second.get("c")?.title).toBe("Title c")
      expect(summaryCalls).toEqual([["a", "b"], ["c"]])

      // Removing "b" makes ZERO network requests.
      const third = yield* data
        .entryEpisodes(["a", "c"])
        .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
      expect([...third.keys()]).toEqual(["a", "c"])
      expect(summaryCalls).toHaveLength(2)

      // episodeTitle reuses cached summary instead of GET /api/reads/episodes/:id.
      const title = yield* data
        .episodeTitle("a")
        .pipe(Effect.provideService(FetchHttpClient.Fetch, fetch))
      expect(title).toBe("Title a")
      expect(episodeDetailCalls).toBe(0)
    }).pipe(Effect.provide(server.layer), Effect.scoped)
  }
)

it.live(
  "avoids startup double-sync and skips visibilitychange reload while WebSocket stays connected",
  () => {
    const server = setup()
    const sockets: Array<{
      onmessage?: (event: { data: string }) => void
      onclose?: () => void
      close: () => void
    }> = []
    class FakeWebSocket {
      onmessage?: (event: { data: string }) => void
      onclose?: () => void
      onerror?: () => void
      constructor() {
        sockets.push(this)
      }
      close() {
        this.onclose?.()
      }
    }
    const previousWs = globalThis.WebSocket
    globalThis.WebSocket = FakeWebSocket as unknown as typeof WebSocket
    return Effect.gen(function* () {
      const data = yield* DataLayer
      const reactivity = yield* Reactivity.Reactivity
      let catalogueReloads = 0
      reactivity.registerUnsafe([catalogueKey], () => catalogueReloads++)

      const background = yield* Effect.forkChild(data.runInBackground)
      yield* Effect.sleep("25 millis")
      expect(server.pulls()).toBe(1)
      expect(catalogueReloads).toBe(1)
      expect(sockets).toHaveLength(1)

      // Initial WS cursor announcement matching state cursor must not trigger a 2nd sync or catalogue refresh.
      sockets[0]?.onmessage?.({ data: JSON.stringify({ state: 1, library: 5, reset: false }) })
      yield* Effect.sleep("25 millis")
      expect(server.pulls()).toBe(1)
      expect(catalogueReloads).toBe(1)

      // Tab visibility returning while WS stays connected must not sync or nuke catalogueKey.
      document.dispatchEvent(new Event("visibilitychange"))
      yield* Effect.sleep("25 millis")
      expect(server.pulls()).toBe(1)
      expect(catalogueReloads).toBe(1)

      // A genuine libraryCursor advance DOES refresh catalogueKey.
      sockets[0]?.onmessage?.({ data: JSON.stringify({ state: 1, library: 6, reset: false }) })
      yield* Effect.sleep("25 millis")
      expect(server.pulls()).toBe(2)
      expect(catalogueReloads).toBe(2)

      yield* Fiber.interrupt(background)
    }).pipe(
      Effect.provide(server.layer),
      Effect.scoped,
      Effect.ensuring(
        Effect.sync(() => {
          globalThis.WebSocket = previousWs
        })
      )
    )
  }
)

it.live(
  "keeps >64-op batches atomic on pagehide and strictly monotonic across in-flight refills",
  () => {
    const server = setup()
    const deviceId = crypto.randomUUID()
    const registeredAt = Date.now()
    let nextSeq = 1
    const pendingResolvers: Array<() => void> = []
    let delayNextAllocations = false
    const fakeProfile = {
      allocateCount: (count: number) => {
        const start = nextSeq
        nextSeq += count
        const result = { id: deviceId, registeredAt, nextSequence: start }
        if (!delayNextAllocations) return Promise.resolve(result)
        return new Promise<typeof result>((resolve) => {
          pendingResolvers.push(() => resolve(result))
        })
      },
      isRegistered: () => Promise.resolve(true),
      markRegistered: () => Promise.resolve(),
      clearRegistered: () => Promise.resolve(),
      close: () => {}
    }
    const openSpy = vi.spyOn(BrowserDevice, "open").mockResolvedValue(fakeProfile as never)
    const keepalivePayloads: Array<ReadonlyArray<{ readonly sequence: number }>> = []
    const fetchSpy = vi.spyOn(globalThis, "fetch").mockImplementation(async (input, init) => {
      const url = input instanceof Request ? input.url : String(input)
      if (url.endsWith("/api/sync/push") && typeof init?.body === "string") {
        const parsed = JSON.parse(init.body) as {
          operations: ReadonlyArray<{ readonly sequence: number }>
        }
        keepalivePayloads.push(parsed.operations)
        return Response.json({ cursor: 100, accepted: parsed.operations.length, acknowledged: [] })
      }
      return new Response(null, { status: 404 })
    })
    const previousWs = globalThis.WebSocket
    class SilentWebSocket {
      close() {}
    }
    globalThis.WebSocket = SilentWebSocket as unknown as typeof WebSocket

    return Effect.gen(function* () {
      const data = yield* DataLayer
      const background = yield* Effect.forkChild(data.runInBackground)
      yield* Effect.sleep("25 millis")

      // Delay the overflow allocation and start a 65-op batch (exceeding the 64-op pre-reserved block).
      delayNextAllocations = true
      const batchFiber = yield* Effect.forkChild(
        recordBatch(data, function* () {
          for (let i = 0; i < 65; i++) {
            yield change({
              _tag: "SetStar",
              episodeId: `ep-bulk-${i}`,
              starred: true
            })
          }
        })
      )
      yield* Effect.sleep("15 millis")
      expect(pendingResolvers).toHaveLength(1)

      // pagehide while the 65-op batch allocation is pending must NOT send a partial 64-op prefix!
      window.dispatchEvent(new Event("pagehide"))
      expect(keepalivePayloads).toHaveLength(0)

      // Release the delayed allocation; all 65 operations now become ready atomically.
      const release = pendingResolvers.shift()!
      release()
      yield* Fiber.join(batchFiber)

      window.dispatchEvent(new Event("pagehide"))
      expect(keepalivePayloads).toHaveLength(1)
      expect(keepalivePayloads[0]).toHaveLength(65)
      const seqs = keepalivePayloads[0]!.map((op) => op.sequence)
      expect(seqs).toEqual(Array.from({ length: 65 }, (_, i) => i + 1))

      // Trigger a background refill (remaining reserved drops below 16) while keeping allocation delayed,
      // then submit another bulk batch exceeding remaining reserved and verify sequences stay strictly monotonic.
      for (let i = 0; i < 50; i++) {
        yield* data.record(change({ _tag: "SetStar", episodeId: `ep-drain-${i}`, starred: true }))
      }
      // Background refill should now be in flight (remaining = 13 < 16).
      yield* Effect.sleep("10 millis")
      expect(pendingResolvers.length).toBeGreaterThanOrEqual(1)

      const secondBatchFiber = yield* Effect.forkChild(
        recordBatch(data, function* () {
          for (let i = 0; i < 20; i++) {
            yield change({ _tag: "SetStar", episodeId: `ep-after-refill-${i}`, starred: true })
          }
        })
      )
      yield* Effect.sleep("15 millis")
      // Release the in-flight refill; second batch must consume it in order without leapfrogging.
      while (pendingResolvers.length > 0) pendingResolvers.shift()!()
      yield* Fiber.join(secondBatchFiber)

      delayNextAllocations = false
      yield* data.sync
      const pushedSeqs = server.submitted.flat().map((op) => op.sequence)
      for (let i = 1; i < pushedSeqs.length; i++) {
        expect(pushedSeqs[i]).toBeGreaterThan(pushedSeqs[i - 1]!)
      }

      yield* Fiber.interrupt(background)
    }).pipe(
      Effect.provide(server.layer),
      Effect.scoped,
      Effect.ensuring(
        Effect.sync(() => {
          openSpy.mockRestore()
          fetchSpy.mockRestore()
          globalThis.WebSocket = previousWs
        })
      )
    )
  }
)
