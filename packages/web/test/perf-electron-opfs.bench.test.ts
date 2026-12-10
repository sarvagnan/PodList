import { Library as LibraryApi, Sync } from "@podlist/api"
import { Library, Operation, PlaybackSettings, State, Units, View } from "@podlist/domain"
import { type FeedRead, publisherFeeds } from "@podlist/feeds/publisher"
import { Effect, Layer, Schema } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import { describe, expect, it } from "vitest"
import { DataLayer } from "../src/data/DataLayer.ts"
import { LocalDataLayer } from "../src/data/LocalDataLayer.ts"
import { makeStandaloneLibrary } from "../src/library/StandaloneLibrary.ts"
import { DownloadStore } from "../src/platform/DownloadStore.ts"
import * as LocalDb from "../src/platform/LocalDb.ts"
import { restoreStateClasses } from "../src/platform/workerState.ts"
import { insertCatalogueRows, subscriptionRow, episodeRow } from "../src/sync/Catalogue.ts"
import { SyncEngine } from "../src/sync/SyncEngine.ts"
import { Offline, Transport } from "../src/sync/Transport.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

const change = (c: unknown) => Schema.decodeUnknownSync(Operation.Change)(c)

const makeDataset = (numSubs: number, episodesPerSub: number) => {
  const subs: Library.Subscription[] = []
  const eps: Library.Episode[] = []
  const baseTime = 1_700_000_000_000
  for (let s = 0; s < numSubs; s++) {
    const subId = `sub-${String(s).padStart(3, "0")}`
    subs.push(
      Schema.decodeUnknownSync(Library.Subscription)({
        id: subId,
        feedUrl: `https://feeds.example/${subId}.xml`,
        title: `Podcast Show ${String(s).padStart(3, "0")}`,
        author: `Host ${s}`,
        description: `Description for podcast ${s}`,
        artwork: { url: `https://cdn.example/${subId}.jpg` },
        subscribedAt: baseTime,
        unsubscribedAt: null,
        playedThreshold: s % 5 === 0 ? 30 : null,
        playbackSettings: s % 3 === 0 ? { speed: 1.5 } : {}
      })
    )
    for (let e = 0; e < episodesPerSub; e++) {
      const idx = s * episodesPerSub + e
      const epId = `ep-${String(idx).padStart(5, "0")}`
      eps.push(
        Schema.decodeUnknownSync(Library.Episode)({
          id: epId,
          subscriptionId: subId,
          guid: `guid-${epId}`,
          title: `Episode ${idx}: Deep Dive into Systems Topic ${idx % 47}`,
          description: `Show notes for episode ${idx}. Covering architecture, SQLite, performance, and audio playback.`,
          published: baseTime + idx * 60_000,
          duration: 600 + (idx % 60) * 60,
          audioUrl: `https://cdn.example/${epId}.mp3`,
          artwork: null,
          chapters: [],
          audioUpdatedAt: null
        })
      )
    }
  }
  return { subs, eps }
}

const make20Views = (subIds: ReadonlyArray<string>): ReadonlyArray<View.View> => {
  const specs: Array<{
    id: string
    name: string
    filter: unknown
    sort: string
    limit: number | null
  }> = [
    {
      id: "v01",
      name: "All unplayed",
      filter: { played: "unplayed" },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v02",
      name: "All played",
      filter: { played: "played" },
      sort: "publishedDesc",
      limit: null
    },
    { id: "v03", name: "Starred", filter: { starred: true }, sort: "publishedDesc", limit: null },
    {
      id: "v04",
      name: "In progress",
      filter: { played: "inProgress" },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v05",
      name: "Short unplayed",
      filter: { played: "unplayed", maxDuration: 1200 },
      sort: "durationAsc",
      limit: null
    },
    {
      id: "v06",
      name: "Long unplayed",
      filter: { played: "unplayed", minDuration: 2400 },
      sort: "durationDesc",
      limit: null
    },
    {
      id: "v07",
      name: "Not in playlist",
      filter: { played: "unplayed", notInAnyPlaylist: true },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v08",
      name: "Recent 100",
      filter: { played: "unplayed" },
      sort: "publishedDesc",
      limit: 100
    },
    {
      id: "v09",
      name: "Last 7 days",
      filter: { published: { _tag: "LastDays", days: 7 } },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v10",
      name: "Last 30 days",
      filter: { published: { _tag: "LastDays", days: 30 }, played: "unplayed" },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v11",
      name: "Pod group A",
      filter: {
        podcasts: { mode: "include", subscriptionIds: subIds.slice(0, 5) },
        played: "unplayed"
      },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v12",
      name: "Pod group B",
      filter: { podcasts: { mode: "include", subscriptionIds: subIds.slice(5, 10) } },
      sort: "publishedAsc",
      limit: null
    },
    {
      id: "v13",
      name: "Pod exclude A",
      filter: {
        podcasts: { mode: "exclude", subscriptionIds: subIds.slice(0, 3) },
        played: "unplayed"
      },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v14",
      name: "Unstarred unplayed",
      filter: { played: "unplayed", starred: false },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v15",
      name: "Mid length",
      filter: { minDuration: 1200, maxDuration: 2400 },
      sort: "durationAsc",
      limit: null
    },
    {
      id: "v16",
      name: "Starred unplayed",
      filter: { starred: true, played: "unplayed" },
      sort: "publishedDesc",
      limit: null
    },
    {
      id: "v17",
      name: "Pod group C",
      filter: {
        podcasts: { mode: "include", subscriptionIds: subIds.slice(10, 15) },
        minDuration: 900
      },
      sort: "publishedDesc",
      limit: 50
    },
    { id: "v18", name: "Everything", filter: {}, sort: "publishedDesc", limit: null },
    {
      id: "v19",
      name: "Oldest 200",
      filter: { played: "unplayed" },
      sort: "publishedAsc",
      limit: 200
    },
    {
      id: "v20",
      name: "Pod group D starred",
      filter: {
        podcasts: { mode: "include", subscriptionIds: subIds.slice(15, 25) },
        starred: true
      },
      sort: "publishedDesc",
      limit: null
    }
  ]
  return specs.map((s) => Schema.decodeUnknownSync(View.View)(s))
}

const seedEpisodeStates = (count: number) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const rows: Array<{
      episode_id: string
      played_at: number | null
      played_source: string | null
      starred: number
    }> = []
    for (let i = 0; i < count; i++) {
      const epId = `ep-${String(i).padStart(5, "0")}`
      const played = i % 3 === 0
      const starred = i % 10 === 0 ? 1 : 0
      if (!played && !starred) continue
      rows.push({
        episode_id: epId,
        played_at: played ? 1_700_100_000_000 + i : null,
        played_source: played
          ? JSON.stringify({ at: 1_700_100_000_000 + i, source: { _tag: "User" } })
          : null,
        starred
      })
    }
    for (let i = 0; i < rows.length; i += 128) {
      const batch = rows.slice(i, i + 128)
      if (batch.length > 0) {
        yield* sql`INSERT OR REPLACE INTO episode_state ${sql.insert(batch)}`
      }
    }
  })

describe("PR #13 Performance Benchmarks (Web / OPFS / Sync / Standalone)", () => {
  it("1. restoreStateClasses on 10k episodeStates + 500 entries", async () => {
    const episodeStates: Record<string, unknown> = {}
    for (let i = 0; i < 10_000; i++) {
      const id = `ep-${i}`
      episodeStates[id] = {
        episodeId: id,
        played: i % 2 === 0 ? { at: 1_700_000_000_000 + i, source: { _tag: "User" } } : null,
        starred: i % 5 === 0
      }
    }
    const entries = Array.from({ length: 500 }, (_, i) => ({
      episodeId: `ep-${i}`,
      position: i * 10,
      positionAt: 1_700_000_000_000 + i
    }))
    const raw = {
      playlists: [
        {
          id: "default",
          name: "Default",
          isDefault: true,
          clearOnPlayed: true,
          entries,
          cursor: "ep-0",
          history: [],
          timeline: []
        }
      ],
      activePlaylistId: "default",
      episodeStates,
      views: [],
      downloadRules: [],
      playbackSettings: { speed: 1, skipIntro: 0, skipOutro: 0, volumeBoost: false }
    }
    // Warm up once
    await Effect.runPromise(restoreStateClasses(structuredClone(raw) as unknown as State.State))

    const runs = 5
    let totalMs = 0
    for (let r = 0; r < runs; r++) {
      const cloned = structuredClone(raw) as unknown as State.State
      const t0 = performance.now()
      const restored = await Effect.runPromise(restoreStateClasses(cloned))
      totalMs += performance.now() - t0
      expect(restored).toBeInstanceOf(State.State)
      expect(restored.episodeStates["ep-0"]).toBeInstanceOf(Library.EpisodeState)
      expect(restored.episodeStates["ep-0"]?.played).toBeInstanceOf(Library.Played)
    }
    console.log(
      `[BENCH] restoreStateClasses (10k episodes, avg of ${runs}): ${(totalMs / runs).toFixed(2)} ms`
    )
  }, 60_000)

  it("2. LocalDataLayer.viewCounts (20 views x 10k eps) & subscriptions (50 subs x 10k eps) & episodePage", async () => {
    const { subs, eps } = makeDataset(50, 200) // 50 subs * 200 = 10,000 episodes
    const views = make20Views(subs.map((s) => s.id))
    const offline = () => Effect.fail(new Offline("offline"))
    const transport = Transport.of({
      registerDevice: offline,
      push: offline,
      pull: offline,
      catalogue: offline,
      chapters: offline
    })
    const layer = LocalDataLayer.pipe(
      Layer.provide(DownloadStore.layerWeb),
      Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "bench" })),
      Layer.provideMerge(LocalDb.layerMemory),
      Layer.provide(Reactivity.layer),
      Layer.provide(Layer.succeed(Transport, transport))
    )

    await Effect.runPromise(
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const data = yield* DataLayer
        yield* Effect.gen(function* () {
          yield* insertCatalogueRows("subscription", subs.map(subscriptionRow))
          yield* insertCatalogueRows("episode", eps.map(episodeRow))
          yield* seedEpisodeStates(eps.length)
        }).pipe(sql.withTransaction)
        yield* data.recordBatch(function* () {
          for (const view of views) {
            yield change({ _tag: "SaveView", view: Schema.encodeSync(View.View)(view) })
          }
          for (let i = 0; i < 50; i++) {
            yield change({
              _tag: "AddEntry",
              playlistId: "default",
              episodeId: `ep-${String(i).padStart(5, "0")}`,
              placement: "last"
            })
          }
        })

        // Warmup
        const warmCounts = yield* data.viewCounts
        expect(warmCounts.size).toBe(20)

        const vcRuns = 5
        const tVc0 = performance.now()
        for (let r = 0; r < vcRuns; r++) {
          const c = yield* data.viewCounts
          expect(c.size).toBe(20)
        }
        const vcMs = (performance.now() - tVc0) / vcRuns

        const subRuns = 10
        const tSub0 = performance.now()
        for (let r = 0; r < subRuns; r++) {
          const list = yield* data.subscriptions
          expect(list).toHaveLength(50)
        }
        const subMs = (performance.now() - tSub0) / subRuns

        const pageRuns = 5
        const tPage0 = performance.now()
        for (let r = 0; r < pageRuns; r++) {
          const page = yield* data.episodePage("v01", 0, 50)
          expect(page.items).toHaveLength(50)
        }
        const pageMs = (performance.now() - tPage0) / pageRuns

        const entryIds = Array.from({ length: 50 }, (_, i) => `ep-${String(i).padStart(5, "0")}`)
        yield* data.entryEpisodes(entryIds)
        const eeRuns = 20
        const tEe0 = performance.now()
        for (let r = 0; r < eeRuns; r++) {
          const m = yield* data.entryEpisodes(entryIds)
          expect(m.size).toBe(50)
        }
        const eeMs = (performance.now() - tEe0) / eeRuns

        console.log(`[BENCH] LocalDataLayer.viewCounts (20 views x 10k eps): ${vcMs.toFixed(2)} ms`)
        console.log(
          `[BENCH] LocalDataLayer.subscriptions (50 subs x 10k eps): ${subMs.toFixed(2)} ms`
        )
        console.log(
          `[BENCH] LocalDataLayer.episodePage (10k eps, page 50): ${pageMs.toFixed(2)} ms`
        )
        console.log(`[BENCH] LocalDataLayer.entryEpisodes (50 ids, cached): ${eeMs.toFixed(3)} ms`)
      }).pipe(Effect.provide(layer))
    )
  }, 120_000)

  it("3. OPFS SQLite (real Chromium OPFS): 100 small transactions + 2k bulk insert", async () => {
    const dbName = `bench-opfs-${crypto.randomUUID()}.db`
    const { subs, eps } = makeDataset(10, 200) // 2,000 episodes
    const subRows = subs.map(subscriptionRow)
    const epRows = eps.map(episodeRow)
    await Effect.runPromise(
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient

        const tBulk0 = performance.now()
        yield* Effect.gen(function* () {
          yield* insertCatalogueRows("subscription", subRows)
          yield* insertCatalogueRows("episode", epRows)
        }).pipe(sql.withTransaction)
        const bulkMs = performance.now() - tBulk0

        const tTxn0 = performance.now()
        for (let i = 0; i < 100; i++) {
          yield* sql`INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('benchTick', ${String(i)})`.pipe(
            sql.withTransaction
          )
        }
        const txnMs = performance.now() - tTxn0

        const tRead0 = performance.now()
        for (let i = 0; i < 100; i++) {
          const rows = yield* sql<{
            id: string
          }>`SELECT id FROM episode WHERE subscription_id = 'sub-000' ORDER BY published DESC LIMIT 20`
          expect(rows).toHaveLength(20)
        }
        const readMs = performance.now() - tRead0

        console.log(`[BENCH] OPFS bulk insert (2k eps in 1 txn): ${bulkMs.toFixed(2)} ms`)
        console.log(`[BENCH] OPFS 100x small commit txns: ${txnMs.toFixed(2)} ms`)
        console.log(`[BENCH] OPFS 100x repeated indexed reads: ${readMs.toFixed(2)} ms`)
      }).pipe(Effect.provide(LocalDb.layerWeb(dbName).pipe(Layer.provide(Reactivity.layer))))
    )
  }, 120_000)

  it("4. SyncEngine: 50x idle pull & 50x 1-op ReportPosition push+pull with 10k episodeStates", async () => {
    const episodeStates: Record<string, Library.EpisodeState> = {}
    for (let i = 0; i < 10_000; i++) {
      const id = `ep-${String(i).padStart(5, "0")}`
      episodeStates[id] = Schema.decodeUnknownSync(Library.EpisodeState)({
        episodeId: id,
        played: i % 2 === 0 ? { at: 1_700_000_000_000 + i, source: { _tag: "User" } } : null,
        starred: i % 10 === 0
      })
    }
    const baseState = new State.State({
      ...State.initial(defaults),
      episodeStates
    })
    const seedOp = Schema.decodeUnknownSync(Operation.Operation)({
      id: "bench-seed-op-1",
      deviceId: "seed-device",
      sequence: 1,
      recordedAt: 1_700_000_000_000,
      change: {
        _tag: "AddEntry",
        playlistId: "default",
        episodeId: "ep-00001",
        placement: "last"
      }
    })
    const serverLog: Operation.Operation[] = [seedOp]
    let serverState = State.applyOperations(baseState, serverLog).state
    let assertIdlePull = false
    let idlePullCount = 0

    const transport = Transport.of({
      registerDevice: () => Effect.void,
      push: (ops) =>
        Effect.sync(() => {
          const fresh = ops.filter((o) => !serverLog.some((l) => l.id === o.id))
          serverLog.push(...fresh)
          serverState = State.applyOperations(serverState, fresh).state
          return new Sync.PushResponse({ cursor: serverLog.length, accepted: fresh.length })
        }),
      pull: (since) =>
        Effect.sync(() => {
          const response =
            since === 0
              ? new Sync.PullResponse({
                  cursor: serverLog.length,
                  snapshot: serverState,
                  operations: []
                })
              : new Sync.PullResponse({
                  cursor: serverLog.length,
                  snapshot: null,
                  operations: serverLog.slice(since)
                })
          if (assertIdlePull) {
            expect(since).toBeGreaterThan(0)
            expect(response.snapshot).toBeNull()
            expect(response.operations).toHaveLength(0)
            idlePullCount++
          }
          return response
        }),
      catalogue: (since) =>
        Effect.sync(
          () =>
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

    const layer = SyncEngine.layer({ defaults, deviceName: "bench" }).pipe(
      Layer.provideMerge(LocalDb.layerMemory),
      Layer.provide(Reactivity.layer),
      Layer.provide(Layer.succeed(Transport, transport))
    )

    await Effect.runPromise(
      Effect.gen(function* () {
        const engine = yield* SyncEngine
        // Initial snapshot pull (10k episodeStates, cursor = 1)
        yield* engine.sync

        // 50x idle pulls with positive cursor
        assertIdlePull = true
        const tIdle0 = performance.now()
        for (let i = 0; i < 50; i++) {
          yield* engine.sync
        }
        const idleMs = performance.now() - tIdle0
        assertIdlePull = false
        expect(idlePullCount).toBe(50)

        // 50x 1-op ReportPosition record + sync
        const tPos0 = performance.now()
        for (let i = 1; i <= 50; i++) {
          yield* engine.record(
            change({
              _tag: "ReportPosition",
              playlistId: "default",
              episodeId: "ep-00001",
              position: i * 15,
              listenedAt: 1_700_000_100_000 + i * 15_000
            })
          )
          yield* engine.sync
        }
        const posMs = performance.now() - tPos0

        console.log(`[BENCH] SyncEngine 50x idle pull (10k episodeStates): ${idleMs.toFixed(2)} ms`)
        console.log(
          `[BENCH] SyncEngine 50x 1-op ReportPosition push+pull (10k episodeStates): ${posMs.toFixed(2)} ms`
        )
      }).pipe(Effect.provide(layer))
    )
  }, 120_000)

  it("5. StandaloneLibrary: re-ingest 1k-ep unchanged feed + refresh 15 feeds (15ms simulated RTT)", async () => {
    const bigFeed: FeedRead = {
      kind: "updated",
      feed: {
        title: "Big Podcast",
        author: "Host",
        description: "A podcast with 1000 episodes",
        artworkUrl: "https://cdn.example/big.jpg",
        link: "https://example.com/big",
        episodes: Array.from({ length: 1000 }, (_, i) => ({
          guid: `big-ep-${i}`,
          title: `Episode ${i}: Long Discussion on Topic ${i}`,
          description:
            `Detailed show notes with café, résumé, naïve, and extensive text for episode ${i}. `.repeat(
              8
            ),
          published: 1_700_000_000_000 + i * 3600_000,
          duration: 1800,
          audioUrl: `https://cdn.example/big-${i}.mp3`,
          link: `https://example.com/big/${i}`,
          artworkUrl: null,
          chaptersUrl: null
        }))
      },
      validators: { etag: '"v1"', lastModified: null }
    }

    let now = 0
    const memory = LocalDb.layerMemoryStandalone.pipe(Layer.provideMerge(Reactivity.layer))
    await Effect.runPromise(
      Effect.gen(function* () {
        const publisher = {
          ...publisherFeeds(() => Promise.reject(new Error("unused"))),
          read: async () => bigFeed
        }
        const lib = yield* makeStandaloneLibrary(publisher, () => now)
        const sub = yield* lib.subscribe("https://example.com/big.xml")

        now += 60 * 60_000
        const t0 = performance.now()
        const res = yield* lib.refresh({ subscriptionId: sub.id })
        const reingestMs = performance.now() - t0
        expect(res.updated).toBe(1)
        console.log(
          `[BENCH] StandaloneLibrary.store re-ingest 1k unchanged eps: ${reingestMs.toFixed(2)} ms`
        )
      }).pipe(Effect.provide(memory))
    )

    // 15 feeds with 20ms simulated fetch latency
    now = 0
    const memory2 = LocalDb.layerMemoryStandalone.pipe(Layer.provideMerge(Reactivity.layer))
    await Effect.runPromise(
      Effect.gen(function* () {
        let simulateLatency = false
        const publisher = {
          ...publisherFeeds(() => Promise.reject(new Error("unused"))),
          read: async (url: string): Promise<FeedRead> => {
            if (simulateLatency) await new Promise((r) => setTimeout(r, 20))
            return {
              kind: "updated",
              feed: {
                title: `Show ${url}`,
                author: null,
                description: null,
                artworkUrl: null,
                link: null,
                episodes: Array.from({ length: 20 }, (_, i) => ({
                  guid: `${url}-${i}`,
                  title: `Ep ${i}`,
                  description: "notes",
                  published: 1_700_000_000_000 + i * 1000,
                  duration: 600,
                  audioUrl: `${url}/${i}.mp3`,
                  link: null,
                  artworkUrl: null,
                  chaptersUrl: null
                }))
              },
              validators: { etag: null, lastModified: null }
            }
          }
        }
        const lib = yield* makeStandaloneLibrary(publisher, () => now)
        for (let i = 0; i < 15; i++) {
          yield* lib.subscribe(`https://example.com/feed-${i}.xml`)
        }
        now += 60 * 60_000
        simulateLatency = true
        const t0 = performance.now()
        const res = yield* lib.refresh()
        const refreshAllMs = performance.now() - t0
        expect(res.updated).toBe(15)
        console.log(
          `[BENCH] StandaloneLibrary.refresh 15 feeds (20ms RTT each): ${refreshAllMs.toFixed(2)} ms`
        )
      }).pipe(Effect.provide(memory2))
    )
  }, 120_000)
})
