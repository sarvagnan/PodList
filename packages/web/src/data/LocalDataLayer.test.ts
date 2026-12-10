import { describe, expect, it } from "@effect/vitest"
import { Library, Operation, PlaybackSettings, Units } from "@podlist/domain"
import { Effect, Layer, Schema, SubscriptionRef } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import vectors from "../../../domain/protocol/id3-chapters.json" with { type: "json" }
import { type DownloadStatus, Downloads } from "../downloads/DownloadService.ts"
import { DownloadStore } from "../platform/DownloadStore.ts"
import * as LocalDb from "../platform/LocalDb.ts"
import { upsertEpisodes, upsertSubscriptions } from "../sync/Catalogue.ts"
import { SyncEngine } from "../sync/SyncEngine.ts"
import { Offline, Transport } from "../sync/Transport.ts"
import { catalogueKey, DataLayer, storedChaptersKey } from "./DataLayer.ts"
import { LocalDataLayer } from "./LocalDataLayer.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})
const offline = () => Effect.fail(new Offline("offline"))
const transport = Transport.of({
  registerDevice: offline,
  push: offline,
  pull: offline,
  catalogue: offline,
  chapters: offline
})

const subscription = Schema.decodeUnknownSync(Library.Subscription)({
  id: "s",
  feedUrl: "https://feed.test/rss",
  title: "Deep Field",
  author: null,
  description: "A podcast",
  artwork: { url: "https://img.test/podcast.jpg" },
  subscribedAt: 0,
  unsubscribedAt: null,
  playedThreshold: 0,
  playbackSettings: { speed: 1.5 }
})
const removed = Schema.decodeUnknownSync(Library.Subscription)({
  ...Schema.encodeSync(Library.Subscription)(subscription),
  id: "removed",
  feedUrl: "https://feed.test/removed",
  title: "Former podcast",
  unsubscribedAt: 1
})
const episodes = ["e1", "e2", "e3"].map((id, i) =>
  Schema.decodeUnknownSync(Library.Episode)({
    id,
    subscriptionId: i === 2 ? "removed" : "s",
    guid: id,
    title: `Episode ${id}`,
    description: "Notes about café",
    published: i,
    duration: 60,
    audioUrl: `https://cdn.test/${id}.mp3`,
    artwork: null,
    chapters: [{ start: 0, title: "Opening", artwork: null, url: null }],
    audioUpdatedAt: null
  })
)
const change = Schema.decodeUnknownSync(Operation.Change)
const layer = LocalDataLayer.pipe(
  Layer.provide(DownloadStore.layerWeb),
  Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
  Layer.provideMerge(LocalDb.layerMemory),
  Layer.provide(Reactivity.layer),
  Layer.provide(Layer.succeed(Transport, transport))
)
const seed = Effect.gen(function* () {
  yield* upsertSubscriptions([subscription, removed])
  yield* upsertEpisodes(episodes)
})

describe("LocalDataLayer", () => {
  it.effect(
    "keeps View results, limited counts and Subscription summaries in step with edits",
    () =>
      Effect.gen(function* () {
        yield* seed
        const data = yield* DataLayer
        yield* data.record(
          change({
            _tag: "SaveView",
            view: { id: "v", name: "Recent", filter: {}, sort: "publishedDesc", limit: 1 }
          })
        )
        expect((yield* data.viewEpisodes("v")).map((e) => e.id)).toEqual(["e2"])
        expect((yield* data.viewCounts).get("v")).toBe(1)
        expect(yield* data.viewEpisodes("missing")).toEqual([])
        expect(yield* data.entryEpisodes([])).toEqual(new Map())
        expect((yield* data.entryEpisodes(["e1", "missing"])).get("e1")?.artworkUrl).toBe(
          "https://img.test/podcast.jpg"
        )
        yield* data.record(
          change({ _tag: "MarkPlayed", episodeId: "e2", source: { _tag: "User" } })
        )
        yield* data.record(change({ _tag: "SetStar", episodeId: "e3", starred: true }))
        const found = yield* data.filterEpisodes({
          filter: { text: "CAFE", played: "unplayed" },
          sort: "publishedDesc",
          limit: null
        })
        expect(found.map((e) => [e.id, e.starred, e.played])).toEqual([
          ["e3", true, false],
          ["e1", false, false]
        ])
        expect(yield* data.subscriptions).toMatchObject([
          { id: "s", unplayed: 1, speed: 1.5, customSettings: 2 }
        ])
        expect(yield* data.subscription("s")).toMatchObject({
          episodes: 2,
          unplayed: 1,
          playedThreshold: 0,
          playbackSettings: { speed: 1.5 }
        })
        expect(yield* data.subscription("removed")).toMatchObject({ subscribed: false })
        expect(yield* data.subscription("missing")).toBeNull()
        expect((yield* SubscriptionRef.get(data.status)).pending).toBe(3)
      }).pipe(Effect.provide(layer))
  )

  it.effect(
    "batches viewCounts accurately and delta-caches entryEpisodes until catalogue invalidation",
    () =>
      Effect.gen(function* () {
        yield* seed
        const data = yield* DataLayer
        const sql = yield* SqlClient.SqlClient
        const reactivity = yield* Reactivity.Reactivity

        yield* data.recordBatch!(function* () {
          yield change({
            _tag: "SaveView",
            view: {
              id: "v-unplayed",
              name: "Unplayed",
              filter: { played: "unplayed" },
              sort: "publishedDesc",
              limit: null
            }
          })
          yield change({
            _tag: "SaveView",
            view: {
              id: "v-starred",
              name: "Starred",
              filter: { starred: true },
              sort: "publishedDesc",
              limit: null
            }
          })
          yield change({
            _tag: "SaveView",
            view: { id: "v-limited", name: "Top 1", filter: {}, sort: "publishedDesc", limit: 1 }
          })
          yield change({ _tag: "MarkPlayed", episodeId: "e2", source: { _tag: "User" } })
          yield change({ _tag: "SetStar", episodeId: "e3", starred: true })
        })

        const counts = yield* data.viewCounts
        expect(counts.get("v-unplayed")).toBe(2)
        expect(counts.get("v-starred")).toBe(1)
        expect(counts.get("v-limited")).toBe(1)

        const page = yield* data.episodePage!("v-unplayed", 0, 1)
        expect(page.total).toBe(2)
        expect(page.items).toHaveLength(1)
        const pastEnd = yield* data.episodePage!("v-unplayed", 10, 5)
        expect(pastEnd).toEqual({ items: [], total: 2 })

        // entryEpisodes caches hits and refreshes when catalogueKey invalidates.
        expect((yield* data.entryEpisodes(["e1"])).get("e1")?.title).toBe("Episode e1")
        yield* sql`UPDATE episode SET title = 'Renamed e1' WHERE id = 'e1'`
        expect((yield* data.entryEpisodes(["e1"])).get("e1")?.title).toBe("Episode e1")
        yield* reactivity.invalidate([catalogueKey])
        expect((yield* data.entryEpisodes(["e1"])).get("e1")?.title).toBe("Renamed e1")
      }).pipe(
        Effect.provide(
          LocalDataLayer.pipe(
            Layer.provide(DownloadStore.layerWeb),
            Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
            Layer.provideMerge(LocalDb.layerMemory),
            Layer.provideMerge(Reactivity.layer),
            Layer.provide(Layer.succeed(Transport, transport))
          )
        )
      )
  )

  it.effect(
    "serves detail and playback without ambient SQL, with stored Chapters while offline",
    () =>
      Effect.gen(function* () {
        yield* seed
        const data = yield* DataLayer
        // The consumer receives only the seam. All local dependencies are captured by the adapter.
        yield* Effect.gen(function* () {
          const client = yield* DataLayer
          expect(yield* client.episodeTitle("e1")).toBe("Episode e1")
          expect(yield* client.episodeTitle("missing")).toBeUndefined()
          expect(yield* client.episodeDetail("e1")).toMatchObject({
            title: "Episode e1",
            description: "Notes about café",
            artworkUrl: "https://img.test/podcast.jpg",
            storedChapters: [{ start: 0, title: "Opening" }]
          })
          expect(yield* client.chapters("e1")).toMatchObject([{ start: 0, title: "Opening" }])
          expect(yield* client.episodeDetail("missing")).toBeNull()
          expect(yield* client.playbackEpisode("e1")).toMatchObject({
            audioUrl: "https://cdn.test/e1.mp3",
            threshold: 0,
            subscriptionId: "s",
            override: { speed: 1.5 },
            chapters: [{ start: 0, title: "Opening" }]
          })
          expect(yield* client.playbackEpisode("missing")).toMatchObject({
            title: "",
            audioUrl: null,
            subscriptionId: null,
            chapters: []
          })
          const stats = yield* client.statsCatalogue
          expect(stats.podcasts.get("removed")).toBe("Former podcast")
          expect([...stats.episodes].sort()).toEqual(["e1", "e2", "e3"])
          expect(yield* client.sync.pipe(Effect.flip)).toBeInstanceOf(Offline)
          expect((yield* SubscriptionRef.get(client.status)).error).toBe("offline")
        }).pipe(Effect.provideService(DataLayer, data))
      }).pipe(Effect.provide(layer))
  )
})

describe("Connected Chapters", () => {
  const episodeId = "ep_5e7a9c1b3d2f4e6a8c0b1d3f"
  const found = [{ start: 0, title: "From the server", artwork: null, url: null }]
  const server = {
    requests: 0,
    online: true,
    answer: found as ReadonlyArray<unknown>,
    during: Effect.void as Effect.Effect<void>
  }
  const connected = LocalDataLayer.pipe(
    Layer.provide(DownloadStore.layerWeb),
    Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
    Layer.provideMerge(LocalDb.layerMemory),
    Layer.provideMerge(Reactivity.layer),
    Layer.provide(
      Layer.succeed(
        Transport,
        Transport.of({
          ...transport,
          chapters: () =>
            Effect.suspend(() => {
              server.requests++
              return server.during.pipe(
                Effect.andThen(
                  server.online
                    ? Effect.succeed(
                        Schema.decodeUnknownSync(Schema.Array(Library.Chapter))(server.answer)
                      )
                    : Effect.fail(new Offline("offline"))
                )
              )
            })
        })
      )
    )
  )
  const episode = Schema.decodeUnknownSync(Library.Episode)({
    ...Schema.encodeSync(Library.Episode)(episodes[0]!),
    id: episodeId,
    chapters: []
  })

  it.effect("keeps Chapters the server found for offline use, without a reload", () =>
    Effect.gen(function* () {
      Object.assign(server, { requests: 0, online: true, answer: found, during: Effect.void })
      yield* upsertSubscriptions([subscription])
      yield* upsertEpisodes([episode])
      const data = yield* DataLayer
      const reactivity = yield* Reactivity.Reactivity
      let reloads = 0
      reactivity.registerUnsafe([catalogueKey], () => reloads++)

      expect(yield* data.chapters(episodeId)).toMatchObject([{ title: "From the server" }])
      expect(server.requests).toBe(1)
      // Saving them is not a Library change, so an open pane doesn't ask again.
      expect(reloads).toBe(0)

      server.online = false
      expect(yield* data.chapters(episodeId)).toMatchObject([{ title: "From the server" }])
      expect(server.requests).toBe(1)
    }).pipe(Effect.provide(connected))
  )

  it.effect("doesn't save a failed request, or Chapters for audio replaced meanwhile", () =>
    Effect.gen(function* () {
      Object.assign(server, { requests: 0, online: false, answer: found, during: Effect.void })
      const sql = yield* SqlClient.SqlClient
      yield* upsertSubscriptions([subscription])
      yield* upsertEpisodes([episode])
      const data = yield* DataLayer
      // Not an answer: playback asks again at the next play.
      expect(yield* data.chapters(episodeId).pipe(Effect.flip)).toBeInstanceOf(Offline)

      // The catalogue replaces the audio while the request is in flight.
      server.online = true
      server.during = upsertEpisodes([
        Schema.decodeUnknownSync(Library.Episode)({
          ...Schema.encodeSync(Library.Episode)(episode),
          audioUrl: "https://cdn.test/replaced.mp3"
        })
      ]).pipe(Effect.provideService(SqlClient.SqlClient, sql), Effect.orDie)
      expect(yield* data.chapters(episodeId)).toMatchObject([{ title: "From the server" }])
      server.during = Effect.void
      server.online = false
      expect(yield* data.chapters(episodeId).pipe(Effect.flip)).toBeInstanceOf(Offline)
      expect(server.requests).toBe(3)
    }).pipe(Effect.provide(connected))
  )
})

describe("Chapters from a download", () => {
  const episodeId = "ep_download_chapters"
  const vector = vectors.cases.find((c) => c.chapters.length > 0)!
  const id3 = Uint8Array.from(atob(vector.base64), (char) => char.charCodeAt(0))
  const server = { requests: 0 }
  const file = { stored: false }
  const downloaded = LocalDataLayer.pipe(
    Layer.provideMerge(
      Layer.effect(
        Downloads,
        Effect.gen(function* () {
          return Downloads.of({
            status: yield* SubscriptionRef.make<ReadonlyMap<string, DownloadStatus>>(new Map()),
            download: () => Effect.void,
            cancel: () => Effect.void,
            remove: () => Effect.void,
            playableUrl: () => Effect.succeed(null)
          })
        })
      )
    ),
    Layer.provide(
      Layer.succeed(
        DownloadStore,
        DownloadStore.of({
          save: () => Effect.die("unused"),
          has: () => Effect.succeed(file.stored),
          remove: () => Effect.void,
          list: Effect.succeed([]),
          readPrefix: (id, bytes) =>
            Effect.succeed(file.stored && id === episodeId ? id3.subarray(0, bytes) : null),
          playableUrl: () => Effect.succeed(null)
        })
      )
    ),
    Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
    Layer.provideMerge(LocalDb.layerMemory),
    Layer.provideMerge(Reactivity.layer),
    Layer.provide(
      Layer.succeed(
        Transport,
        Transport.of({
          ...transport,
          chapters: () =>
            Effect.sync(() => {
              server.requests++
              return []
            })
        })
      )
    )
  )
  const episode = Schema.decodeUnknownSync(Library.Episode)({
    ...Schema.encodeSync(Library.Episode)(episodes[0]!),
    id: episodeId,
    chapters: []
  })

  it.effect("reads them from the stored file when it lands, not when the Episode is read", () =>
    Effect.gen(function* () {
      Object.assign(server, { requests: 0 })
      file.stored = false
      yield* upsertSubscriptions([subscription])
      yield* upsertEpisodes([episode])
      const data = yield* DataLayer
      const downloads = yield* Downloads
      const reactivity = yield* Reactivity.Reactivity

      // Opening the Episode shows what is stored, and asks no one.
      expect((yield* data.episodeDetail(episodeId))?.storedChapters).toEqual([])
      expect(server.requests).toBe(0)

      const stored = new Promise<void>((resolve) =>
        reactivity.registerUnsafe([storedChaptersKey(episodeId)], () => resolve())
      )
      yield* SubscriptionRef.set(
        downloads.status,
        new Map([[episodeId, { _tag: "Downloading", received: 0, total: null } as DownloadStatus]])
      )
      file.stored = true
      yield* SubscriptionRef.set(
        downloads.status,
        new Map([
          [episodeId, { _tag: "Stored", bytes: id3.length, manual: true } as DownloadStatus]
        ])
      )
      yield* Effect.promise(() => stored)

      expect((yield* data.episodeDetail(episodeId))?.storedChapters).toEqual(
        vector.chapters.map((c) => ({ start: c.start, title: c.title, artworkUrl: null }))
      )
      // The file answered: no request to the server, or through it to the publisher.
      expect(server.requests).toBe(0)
    }).pipe(Effect.provide(downloaded))
  )
})

describe("LocalDataLayer query edge cases", () => {
  it.effect("episodePage works with empty filter when all podcasts are subscribed", () =>
    Effect.gen(function* () {
      yield* upsertSubscriptions([subscription])
      yield* upsertEpisodes(episodes.slice(0, 2))
      const data = yield* DataLayer
      const page = yield* data.episodePage!(
        { filter: {}, sort: "publishedDesc", limit: null },
        0,
        50
      )
      expect(page.total).toBe(2)
      expect(page.items).toHaveLength(2)
    }).pipe(Effect.provide(layer))
  )

  it.effect("entryEpisodes never drops an already-cached hit on LRU eviction", () =>
    Effect.gen(function* () {
      yield* upsertSubscriptions([subscription])
      const bulk = Array.from({ length: 2060 }, (_, i) =>
        Schema.decodeUnknownSync(Library.Episode)({
          ...Schema.encodeSync(Library.Episode)(episodes[0]!),
          id: `bulk-ep-${i}`,
          guid: `bulk-guid-${i}`,
          title: `Bulk Episode ${i}`,
          published: 1_700_000_000_000 + i * 1000
        })
      )
      yield* upsertEpisodes(bulk)
      const data = yield* DataLayer

      // Warm cache with bulk-ep-0.
      const warm = yield* data.entryEpisodes(["bulk-ep-0"])
      expect(warm.get("bulk-ep-0")?.title).toBe("Bulk Episode 0")

      // Request bulk-ep-0 together with 2059 misses (> 2048 LRU capacity): bulk-ep-0 must NOT be dropped!
      const allIds = bulk.map((e) => e.id)
      const fetched = yield* data.entryEpisodes(allIds)
      expect(fetched.size).toBe(bulk.length)
      expect(fetched.get("bulk-ep-0")?.title).toBe("Bulk Episode 0")
      expect(fetched.get("bulk-ep-2059")?.title).toBe("Bulk Episode 2059")
    }).pipe(Effect.provide(layer))
  )
})
