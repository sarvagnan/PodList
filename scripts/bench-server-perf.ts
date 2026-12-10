#!/usr/bin/env node
/**
 * Reproducible Server, Shared Domain & Feeds Performance Benchmark.
 *
 * Seeds a realistic SQLite database:
 *   - 30,200 episodes (99 subs x 300 eps + 1 sub x 500 eps w/ ~1.4 KB notes)
 *   - 10,000 episode_state rows
 *   - 500-entry default playlist w/ 2,000 timeline points
 *   - 20 saved views
 *   - 365-day listening log
 *   - 10,000 operation_log rows
 *
 * Usage:
 *   node scripts/bench-server-perf.ts
 *   node scripts/bench-server-perf.ts --json
 */

import { mkdtempSync, rmSync } from "node:fs"
import { createRequire } from "node:module"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { performance } from "node:perf_hooks"
import { pathToFileURL } from "node:url"

const serverPkg = new URL("../packages/server/package.json", import.meta.url)
const req = createRequire(serverPkg)
const importServerPkg = (specifier: string) => import(pathToFileURL(req.resolve(specifier)).href)

const effectMod = (await importServerPkg(
  "effect"
)) as typeof import("../packages/server/node_modules/effect/dist/index.js")
const httpMod = (await importServerPkg(
  "effect/http"
)) as typeof import("../packages/server/node_modules/effect/dist/http/index.js")
const sqlMod = (await importServerPkg(
  "effect/sql"
)) as typeof import("../packages/server/node_modules/effect/dist/sql/index.js")

const { Effect, Layer, Schema } = effectMod
const { FetchHttpClient, HttpRouter, HttpServer } = httpMod
const { SqlClient } = sqlMod

const Domain = await import("../packages/domain/src/index.ts")
const { parseFeed } = await import("../packages/feeds/src/FeedParser.ts")
const Database = await import("../packages/server/src/Database.ts")
const { SyncStore, defaultPlaybackSettings } = await import("../packages/server/src/SyncStore.ts")
const Reads = await import("../packages/server/src/Reads.ts")
const { ArtworkRoute } = await import("../packages/server/src/Artwork.ts")
const { Upstream } = await import("../packages/server/src/Media.ts")
const { Library } = await import("../packages/server/src/Library.ts")

const jsonOutput = process.argv.includes("--json")

interface BenchResult {
  readonly name: string
  readonly iterations: number
  readonly avgMs: number
  readonly medianMs: number
  readonly minMs: number
  readonly maxMs: number
  readonly opsPerSec: number
}

const summarize = (name: string, samples: ReadonlyArray<number>): BenchResult => {
  const sorted = [...samples].sort((a, b) => a - b)
  const total = samples.reduce((a, b) => a + b, 0)
  const avgMs = total / samples.length
  const mid = Math.floor(sorted.length / 2)
  const medianMs =
    sorted.length % 2 === 0 ? ((sorted[mid - 1] ?? 0) + (sorted[mid] ?? 0)) / 2 : (sorted[mid] ?? 0)
  return {
    name,
    iterations: samples.length,
    avgMs,
    medianMs,
    minMs: sorted[0] ?? 0,
    maxMs: sorted[sorted.length - 1] ?? 0,
    opsPerSec: avgMs > 0 ? 1000 / avgMs : Number.POSITIVE_INFINITY
  }
}

const benchAsync = async (
  name: string,
  iterations: number,
  fn: (i: number) => Promise<void>,
  warmup = 1,
  beforeEach?: (i: number) => Promise<void>
): Promise<BenchResult> => {
  for (let w = 0; w < warmup; w++) {
    if (beforeEach) await beforeEach(-1 - w)
    await fn(-1 - w)
  }
  const samples: Array<number> = []
  for (let i = 0; i < iterations; i++) {
    if (beforeEach) await beforeEach(i)
    const start = performance.now()
    await fn(i)
    samples.push(performance.now() - start)
  }
  return summarize(name, samples)
}

const benchSync = (
  name: string,
  iterations: number,
  fn: (i: number) => void,
  warmup = 1
): BenchResult => {
  for (let w = 0; w < warmup; w++) fn(-1 - w)
  const samples: Array<number> = []
  for (let i = 0; i < iterations; i++) {
    const start = performance.now()
    fn(i)
    samples.push(performance.now() - start)
  }
  return summarize(name, samples)
}

const BASE_NOTE =
  "In this deep-dive episode we explore distributed systems engineering, storage engines, " +
  "query optimization, SQLite indexing strategies, audio streaming latency, and resilient " +
  "offline-first synchronization protocols across desktop, mobile, and web platforms. " +
  "We discuss practical lessons from production deployments, benchmark methodology, memory " +
  "allocation profiles, and how small architectural invariants compound over years of maintenance. "

const makeNote = (subIdx: number, epIdx: number): string => {
  const uniqueTag =
    subIdx === 42 && epIdx % 10 === 0
      ? "Featured topic: QuantumCompaction & Café résumé benchmarks. "
      : subIdx % 7 === 0 && epIdx % 25 === 0
        ? "Special segment on SQLite trigram indexing and latency budgets. "
        : `Podcast ${subIdx} installment ${epIdx} covering engineering craft and design notes. `
  return `${uniqueTag}${BASE_NOTE}${BASE_NOTE}${BASE_NOTE}${BASE_NOTE.slice(0, 120)}`
}

const NOW = 1_750_000_000_000
const DAY_MS = 86_400_000

const buildXmlFeed = (count: number): string => {
  const items: Array<string> = []
  for (let i = 0; i < count; i++) {
    const pubDate = new Date(NOW - i * DAY_MS).toUTCString()
    items.push(
      `<item>` +
        `<guid isPermaLink="false">xml-guid-${i}</guid>` +
        `<title>XML Episode ${i}: Systems &amp; Performance</title>` +
        `<description>${makeNote(1, i).replace(/&/g, "&amp;")}</description>` +
        `<pubDate>${pubDate}</pubDate>` +
        `<itunes:duration>00:45:${String(i % 60).padStart(2, "0")}</itunes:duration>` +
        `<enclosure url="https://cdn.example.test/xml/ep-${i}.mp3" length="42000000" type="audio/mpeg"/>` +
        `<link>https://example.test/xml/ep-${i}</link>` +
        `</item>`
    )
  }
  return (
    `<?xml version="1.0" encoding="UTF-8"?>\n` +
    `<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">` +
    `<channel>` +
    `<title>Benchmark Feed</title>` +
    `<itunes:author>PodList Bench</itunes:author>` +
    `<description>Synthetic 1k episode feed</description>` +
    `<link>https://example.test/feed</link>` +
    items.join("") +
    `</channel></rss>`
  )
}

const workDir = mkdtempSync(join(tmpdir(), "podlist-bench-"))
const dbFile = join(workDir, "bench.sqlite")
const artworkDir = join(workDir, "artwork")

const run = async () => {
  const ServicesLayer = Layer.mergeAll(SyncStore.layer, Library.layer).pipe(
    Layer.provide(FetchHttpClient.layer),
    Layer.provideMerge(Database.layer(dbFile))
  )

  const program = Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const syncStore = yield* SyncStore
    const library = yield* Library
    const reads = yield* Reads.make.pipe(Effect.provideService(Reads.ReadTime, () => NOW))

    const seedStart = performance.now()

    // Seed 100 subscriptions + 30,200 episodes (99 x 300 + 1 x 500) + 1 sub for Library.store 1k feed
    const episodeIds: Array<string> = []
    const markSubId = "sub_099"
    const storeSubId = "sub_feed1k"
    const subCount = 100

    yield* Effect.gen(function* () {
      for (let s = 0; s < subCount; s++) {
        const subId = `sub_${String(s).padStart(3, "0")}`
        const title = `Podcast Show ${String(s).padStart(3, "0")}${s === 42 ? " Café Systems" : ""}`
        yield* sql`INSERT INTO subscription ${sql.insert({
          id: subId,
          feed_url: `https://feeds.example.test/${subId}.xml`,
          title,
          title_folded: Domain.Mentions.fold(title),
          author: `Host ${s}`,
          description: `Description for ${title}`,
          artwork_url: `https://art.example.test/${subId}.jpg`,
          subscribed_at: NOW - 400 * DAY_MS,
          unsubscribed_at: null,
          played_threshold: null,
          playback_settings: "{}"
        })}`
      }
      yield* sql`INSERT INTO subscription ${sql.insert({
        id: storeSubId,
        feed_url: `https://feeds.example.test/${storeSubId}.xml`,
        title: "Feed Store Benchmark Show",
        title_folded: Domain.Mentions.fold("Feed Store Benchmark Show"),
        author: "Host Bench",
        description: "Show used for 1k-ep Library.store benchmark",
        artwork_url: "https://art.example.test/feed1k.jpg",
        subscribed_at: NOW - 400 * DAY_MS,
        unsubscribed_at: null,
        played_threshold: null,
        playback_settings: "{}"
      })}`

      const batch: Array<Record<string, unknown>> = []
      const flushEpisodes = () =>
        Effect.gen(function* () {
          if (batch.length === 0) return
          const rows = batch.splice(0, batch.length)
          yield* sql`INSERT INTO episode ${sql.insert(rows)}`
        })

      for (let s = 0; s < subCount; s++) {
        const subId = `sub_${String(s).padStart(3, "0")}`
        const epTotal = s === 99 ? 500 : 300
        for (let e = 0; e < epTotal; e++) {
          const epId = `ep_${String(s).padStart(3, "0")}_${String(e).padStart(4, "0")}`
          if (s !== 99) episodeIds.push(epId)
          const title = `Episode ${e} of Show ${s}${s === 42 && e % 10 === 0 ? " QuantumCompaction" : ""}`
          const description = makeNote(s, e)
          batch.push({
            id: epId,
            subscription_id: subId,
            guid: `guid-${subId}-${e}`,
            title,
            title_folded: Domain.Mentions.fold(title),
            description,
            description_folded: Domain.Mentions.fold(description),
            published: NOW - (e * 12 + s) * 3_600_000,
            duration: 900 + ((s * 31 + e * 17) % 5400),
            audio_url: `https://cdn.example.test/${subId}/${e}.mp3`,
            artwork_url: e % 10 === 0 ? `https://art.example.test/${epId}.jpg` : null,
            chapters:
              s === 0 && e < 20
                ? JSON.stringify([
                    {
                      start: 0,
                      title: "Intro",
                      artwork: { url: `https://art.example.test/ch-${e}.jpg` }
                    }
                  ])
                : "[]"
          })
          if (batch.length >= 250) yield* flushEpisodes()
        }
      }
      // Seed 1,000 existing episodes in storeSubId for Library.store benchmark
      for (let e = 0; e < 1000; e++) {
        const title = `Feed1K Episode ${e}`
        const description = makeNote(5, e)
        batch.push({
          id: `ep_feed1k_${String(e).padStart(4, "0")}`,
          subscription_id: storeSubId,
          guid: `feed1k-guid-${e}`,
          title,
          title_folded: Domain.Mentions.fold(title),
          description,
          description_folded: Domain.Mentions.fold(description),
          published: NOW - e * DAY_MS,
          duration: 1800 + (e % 1800),
          audio_url: `https://cdn.example.test/feed1k/${e}.mp3`,
          artwork_url: null,
          chapters: "[]"
        })
        if (batch.length >= 250) yield* flushEpisodes()
      }
      yield* flushEpisodes()
    }).pipe(sql.withTransaction, Effect.orDie)

    // Build State: 10k episode_state, 500-entry playlist w/ 2k timeline, 20 saved views, 365d listening log
    const episodeStates: Record<string, Domain.Library.EpisodeState> = {}
    for (let i = 0; i < 10_000; i++) {
      const epId = Domain.Ids.EpisodeId.make(episodeIds[i]!)
      const isPlayed = i < 9_500
      const isStarred = i >= 9_000
      episodeStates[epId] = new Domain.Library.EpisodeState({
        episodeId: epId,
        played: isPlayed
          ? new Domain.Library.Played({
              at: Domain.Units.EpochMillis.make(NOW - (i + 1) * 60_000),
              source:
                i % 2 === 0
                  ? { _tag: "Playback", playlistId: Domain.Playlist.DefaultPlaylistId }
                  : { _tag: "User" }
            })
          : null,
        starred: isStarred
      })
    }

    const entries: Array<Domain.Playlist.Entry> = []
    for (let i = 0; i < 500; i++) {
      entries.push(
        new Domain.Playlist.Entry({
          episodeId: Domain.Ids.EpisodeId.make(episodeIds[10_000 + i]!),
          position: Domain.Units.Seconds.make(i < 50 ? 120 + i * 5 : 0),
          positionAt: Domain.Units.EpochMillis.make(NOW - (500 - i) * 1000)
        })
      )
    }

    const timeline: Array<Domain.Playlist.TimelinePoint> = []
    for (let i = 0; i < 2000; i++) {
      timeline.push(
        new Domain.Playlist.TimelinePoint({
          at: Domain.Units.EpochMillis.make(NOW - (2000 - i) * 120_000),
          episodeId: Domain.Ids.EpisodeId.make(episodeIds[10_000 + (i % 500)]!),
          position: Domain.Units.Seconds.make((i * 45) % 3600)
        })
      )
    }

    const playlist = new Domain.Playlist.Playlist({
      id: Domain.Playlist.DefaultPlaylistId,
      name: "Default",
      isDefault: true,
      clearOnPlayed: true,
      entries,
      cursor: entries[0]!.episodeId,
      history: [],
      timeline
    })

    const decodeView = Schema.decodeUnknownSync(Domain.View.View)
    const views: Array<Domain.View.View> = [
      decodeView({
        id: "view_starred",
        name: "Starred",
        filter: { starred: true },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_unplayed",
        name: "Unplayed",
        filter: { played: "unplayed" },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_inprogress",
        name: "In Progress",
        filter: { played: "inProgress" },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_played",
        name: "Played",
        filter: { played: "played" },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_last7",
        name: "Last 7 Days",
        filter: { published: { _tag: "LastDays", days: 7 } },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_last30_unplayed",
        name: "Last 30 Days Unplayed",
        filter: { published: { _tag: "LastDays", days: 30 }, played: "unplayed" },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_short",
        name: "Short Episodes",
        filter: { maxDuration: 1800, played: "unplayed" },
        sort: "durationAsc",
        limit: 50
      }),
      decodeView({
        id: "view_long",
        name: "Long Episodes",
        filter: { minDuration: 3600 },
        sort: "durationDesc",
        limit: 100
      }),
      decodeView({
        id: "view_not_queued",
        name: "Not Queued",
        filter: { played: "unplayed", notInAnyPlaylist: true },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_search_quantum",
        name: "Quantum Search",
        filter: { text: "quantumcompaction" },
        sort: "publishedDesc",
        limit: null
      }),
      decodeView({
        id: "view_search_sqlite",
        name: "SQLite Trigram",
        filter: { text: "sqlite trigram" },
        sort: "publishedDesc",
        limit: null
      })
    ]
    for (let v = views.length; v < 20; v++) {
      views.push(
        decodeView({
          id: `view_podcast_${v}`,
          name: `Podcast Group ${v}`,
          filter: {
            podcasts: {
              mode: "include",
              subscriptionIds: [
                `sub_${String(v).padStart(3, "0")}`,
                `sub_${String(v + 20).padStart(3, "0")}`
              ]
            },
            played: v % 2 === 0 ? "unplayed" : "played"
          },
          sort: v % 3 === 0 ? "durationAsc" : "publishedDesc",
          limit: v % 4 === 0 ? 25 : null
        })
      )
    }

    const listeningLog: Record<string, Record<string, Domain.Units.Seconds>> = {}
    for (let d = 0; d < 365; d++) {
      const date = new Date(NOW - d * DAY_MS)
      const day = Domain.Listening.localDay(date)
      const perDay: Record<string, Domain.Units.Seconds> = {}
      for (let p = 0; p < 5; p++) {
        const subId = `sub_${String((d + p) % 20).padStart(3, "0")}`
        perDay[subId] = Domain.Units.Seconds.make(600 + ((d * 13 + p * 7) % 1800))
      }
      listeningLog[day] = perDay
    }

    const seededState = new Domain.State.State({
      playlists: [playlist],
      activePlaylistId: Domain.Playlist.DefaultPlaylistId,
      episodeStates,
      views,
      downloadRules: [],
      playbackSettings: defaultPlaybackSettings,
      listeningLog
    })

    yield* Domain.StateStore.save(null, seededState).pipe(
      Effect.provideService(SqlClient.SqlClient, sql),
      sql.withTransaction,
      Effect.orDie
    )

    // Seed 10,000 operation_log rows
    const encodeOp = Schema.encodeSync(Schema.fromJsonString(Domain.Operation.Operation))
    const decodeOp = Schema.decodeUnknownSync(Domain.Operation.Operation)
    yield* Effect.gen(function* () {
      const hasChangeTag = (yield* sql<{ name: string }>`PRAGMA table_info(operation_log)`).some(
        (col) => col.name === "change_tag"
      )
      const batch: Array<Record<string, unknown>> = []
      for (let i = 0; i < 10_000; i++) {
        const epId = episodeIds[i % episodeIds.length]!
        const op = decodeOp({
          id: `seed-op-${i}`,
          deviceId: "dev_seed",
          sequence: i + 1,
          recordedAt: NOW - (10_000 - i) * 1000,
          change:
            i % 3 === 0
              ? {
                  _tag: "ReportPosition",
                  playlistId: "default",
                  episodeId: epId,
                  position: 100 + (i % 600),
                  listenedAt: NOW - (10_000 - i) * 1000
                }
              : i % 3 === 1
                ? { _tag: "SetStar", episodeId: epId, starred: true }
                : { _tag: "MarkPlayed", episodeId: epId, source: { _tag: "User" } }
        })
        batch.push(
          hasChangeTag
            ? {
                id: op.id,
                device_id: op.deviceId,
                received_at: NOW - (10_000 - i) * 1000,
                operation: encodeOp(op),
                change_tag: op.change._tag
              }
            : {
                id: op.id,
                device_id: op.deviceId,
                received_at: NOW - (10_000 - i) * 1000,
                operation: encodeOp(op)
              }
        )
        if (batch.length >= 250) {
          yield* sql`INSERT INTO operation_log ${sql.insert(batch.splice(0, batch.length))}`
        }
      }
      if (batch.length > 0) {
        yield* sql`INSERT INTO operation_log ${sql.insert(batch)}`
      }
    }).pipe(sql.withTransaction, Effect.orDie)

    const seedMs = performance.now() - seedStart
    if (!jsonOutput) {
      console.log(`Seeded database in ${(seedMs / 1000).toFixed(2)}s (${dbFile})`)
    }

    // Build Artwork web handler on the same SQLite client
    const artworkLayer = Layer.mergeAll(ArtworkRoute(artworkDir), HttpServer.layerServices).pipe(
      Layer.provide(
        Layer.succeed(Upstream, async () => new Response("not found", { status: 404 }))
      ),
      Layer.provide(Layer.succeed(SqlClient.SqlClient, sql))
    )
    const artworkWeb = HttpRouter.toWebHandler(artworkLayer)

    const results: Array<BenchResult> = []
    let opSeq = 20_000

    // 1. SyncStore.push([ReportPosition])
    const reportTargetEp = entries[0]!.episodeId
    results.push(
      yield* Effect.promise(() =>
        benchAsync("SyncStore.push([ReportPosition])", 15, async (i) => {
          opSeq++
          const at = NOW + (i + 10) * 1000
          const op = decodeOp({
            id: `bench-pos-${opSeq}`,
            deviceId: "dev_bench",
            sequence: opSeq,
            recordedAt: at,
            change: {
              _tag: "ReportPosition",
              playlistId: "default",
              episodeId: reportTargetEp,
              position: 200 + Math.max(0, i + 10),
              listenedAt: at
            }
          })
          await Effect.runPromise(syncStore.push([op]))
        })
      )
    )

    // 2. SyncStore.push([MarkSubscriptionPlayed]) (500 eps)
    results.push(
      yield* Effect.promise(() =>
        benchAsync(
          "SyncStore.push([MarkSubscriptionPlayed] 500 eps)",
          1,
          async () => {
            opSeq++
            const op = decodeOp({
              id: `bench-mark-sub-${opSeq}`,
              deviceId: "dev_bench",
              sequence: opSeq,
              recordedAt: NOW + 500_000,
              change: {
                _tag: "MarkSubscriptionPlayed",
                subscriptionId: markSubId
              }
            })
            await Effect.runPromise(syncStore.push([op]))
          },
          0
        )
      )
    )

    // 3. SyncStore.pull(0)
    results.push(
      yield* Effect.promise(() =>
        benchAsync("SyncStore.pull(0)", 5, async () => {
          await Effect.runPromise(syncStore.pull(0))
        })
      )
    )

    // 4. Reads.search (text search)
    results.push(
      yield* Effect.promise(() =>
        benchAsync("Reads.search ('quantumcompaction')", 10, async () => {
          await Effect.runPromise(reads.search({ q: "quantumcompaction", pageSize: 50 }))
        })
      )
    )

    // 5. Reads.counts (cold — fresh cursor each call by bumping a harmless SetStar or using fresh Reads.make)
    results.push(
      yield* Effect.promise(() =>
        benchAsync(
          "Reads.counts (cold)",
          3,
          async () => {
            const freshReads = await Effect.runPromise(
              Reads.make.pipe(
                Effect.provideService(SqlClient.SqlClient, sql),
                Effect.provideService(Reads.ReadTime, () => NOW)
              )
            )
            await Effect.runPromise(freshReads.counts)
          },
          0
        )
      )
    )

    // 6. Reads.counts (warm — same Reads instance & cursors)
    results.push(
      yield* Effect.promise(() =>
        benchAsync("Reads.counts (warm)", 10, async () => {
          await Effect.runPromise(reads.counts)
        })
      )
    )

    // 7. Reads.view(starred)
    results.push(
      yield* Effect.promise(() =>
        benchAsync("Reads.view(starred)", 15, async () => {
          await Effect.runPromise(reads.view("view_starred", { pageSize: 50 }))
        })
      )
    )

    // 8. Reads.subscriptions
    results.push(
      yield* Effect.promise(() =>
        benchAsync("Reads.subscriptions", 15, async () => {
          await Effect.runPromise(reads.subscriptions({ pageSize: 100 }))
        })
      )
    )

    // 9. Artwork.inCatalogue miss
    results.push(
      yield* Effect.promise(() =>
        benchAsync("Artwork.inCatalogue (miss)", 20, async (i) => {
          const url = encodeURIComponent(`https://not-in-catalogue.example.test/miss-${i}.jpg`)
          const res = await artworkWeb.handler(
            new Request(`http://localhost/api/artwork?url=${url}&size=128`)
          )
          if (res.status !== 404) throw new Error(`Expected 404, got ${res.status}`)
        })
      )
    )

    // 10. Library.store (1k-ep feed: 950 unchanged, 30 changed title/desc, 20 new)
    const feed1kEpisodes = Array.from({ length: 1000 }, (_, i) => ({
      guid: i < 980 ? `feed1k-guid-${i}` : `feed1k-new-guid-${i}`,
      title:
        i >= 980
          ? `Feed1K New Episode ${i}`
          : i >= 950
            ? `Feed1K Episode ${i} (updated)`
            : `Feed1K Episode ${i}`,
      description: makeNote(5, i),
      published: i >= 980 ? NOW + (i - 979) * 60_000 : NOW - i * DAY_MS,
      duration: 1800 + (i % 1800),
      audioUrl:
        i >= 980
          ? `https://cdn.example.test/feed1k/new-${i}.mp3`
          : `https://cdn.example.test/feed1k/${i}.mp3`,
      link: null,
      artworkUrl: null,
      chaptersUrl: null
    }))
    const feed1k = {
      title: "Feed Store Benchmark Show",
      author: "Host Bench",
      description: "Show used for 1k-ep Library.store benchmark",
      artworkUrl: "https://art.example.test/feed1k.jpg",
      episodes: feed1kEpisodes,
      link: null
    }
    const resetFeed1kFixture = Effect.gen(function* () {
      yield* sql`DELETE FROM episode WHERE subscription_id = ${storeSubId} AND id NOT LIKE 'ep_feed1k_%'`
      for (let e = 950; e < 980; e++) {
        const title = `Feed1K Episode ${e}`
        yield* sql`UPDATE episode SET title = ${title}, title_folded = ${Domain.Mentions.fold(title)}
          WHERE id = ${`ep_feed1k_${String(e).padStart(4, "0")}`}`
      }
    }).pipe(sql.withTransaction, Effect.orDie)
    results.push(
      yield* Effect.promise(() =>
        benchAsync(
          "Library.store (1k-ep feed)",
          3,
          async () => {
            const stored = await Effect.runPromise(library.store(storeSubId, feed1k))
            if (stored.added !== 20 || stored.changed !== 30) {
              throw new Error(`Expected { added: 20, changed: 30 }, got ${JSON.stringify(stored)}`)
            }
          },
          0,
          async () => {
            await Effect.runPromise(resetFeed1kFixture)
          }
        )
      )
    )

    // 11. Mentions.fold (5k notes)
    const notes5k = Array.from({ length: 5000 }, (_, i) => makeNote(i % 100, i))
    results.push(
      benchSync("Mentions.fold (5k notes)", 5, () => {
        for (let i = 0; i < notes5k.length; i++) {
          Domain.Mentions.fold(notes5k[i]!)
        }
      })
    )

    // 12. Listening.stats (365d log, 10k played)
    const played10k = Object.values(episodeStates)
      .map((s) => s.played)
      .filter((p): p is NonNullable<typeof p> => p !== null)
    const nowDate = new Date(NOW)
    results.push(
      benchSync("Listening.stats (365d, 10k played)", 10, () => {
        Domain.Listening.stats(listeningLog, played10k, nowDate)
      })
    )

    // 13. FeedParser.parseFeed (1k-ep XML)
    const xml1k = buildXmlFeed(1000)
    results.push(
      benchSync("FeedParser.parseFeed (1k-ep XML)", 5, () => {
        parseFeed(xml1k)
      })
    )

    yield* Effect.promise(() => artworkWeb.dispose())
    return results
  })

  try {
    const results = await Effect.runPromise(program.pipe(Effect.provide(ServicesLayer)))
    if (jsonOutput) {
      console.log(JSON.stringify(results, null, 2))
    } else {
      console.log("")
      console.log(
        `${"Benchmark".padEnd(50)} ${"Avg (ms)".padStart(10)} ${"Med (ms)".padStart(10)} ${"Ops/s".padStart(10)}`
      )
      console.log("-".repeat(84))
      for (const r of results) {
        console.log(
          `${r.name.padEnd(50)} ${r.avgMs.toFixed(2).padStart(10)} ${r.medianMs.toFixed(2).padStart(10)} ${r.opsPerSec.toFixed(1).padStart(10)}`
        )
      }
    }
  } finally {
    rmSync(workDir, { recursive: true, force: true })
  }
}

await run()
