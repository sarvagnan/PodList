import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { describe, expect, it, vi } from "@effect/vitest"
import { PodListApi, Reads } from "@podlist/api"
import {
  Library,
  Mentions,
  Operation,
  Protocol,
  Sql,
  State,
  StateStore,
  Units,
  View,
  ViewQuery
} from "@podlist/domain"
import { Effect, Exit, Layer, Schema } from "effect"
import { HttpServer } from "effect/http"
import { HttpApiTest } from "effect/http-api"
import { SqlClient, Statement } from "effect/sql"
import artwork from "../../domain/protocol/artwork.json" with { type: "json" }
import { buildViewVectors } from "../../domain/scripts/view-vectors.ts"
import { insertRows, migratedDatabase } from "../../domain/test/support/sqlite.ts"
import * as Database from "../src/Database.ts"
import { ReadHandlers } from "../src/Http.ts"
import { episodeId } from "../src/Library.ts"
import { make, ReadTime } from "../src/Reads.ts"
import { SyncStore } from "../src/SyncStore.ts"

const vectors = buildViewVectors()
const api = HttpApiTest.groups(PodListApi, ["reads"])
const services = Layer.mergeAll(ReadHandlers, HttpServer.layerServices, SyncStore.layer).pipe(
  Layer.provideMerge(Database.layer(":memory:"))
)
const seed = (
  episodes = vectors.episodes,
  state = Schema.decodeUnknownSync(State.State)(vectors.state)
) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    for (const s of vectors.subscriptions)
      yield* sql`INSERT INTO subscription ${sql.insert({
        id: s.id,
        feed_url: s.feedUrl,
        title: s.title,
        title_folded: Mentions.fold(s.title),
        subscribed_at: s.subscribedAt,
        unsubscribed_at: s.unsubscribedAt,
        artwork_url: s.artwork?.url ?? null,
        played_threshold: s.playedThreshold,
        playback_settings: JSON.stringify(s.playbackSettings)
      })}`
    for (const e of episodes)
      yield* sql`INSERT INTO episode ${sql.insert({
        id: e.id,
        subscription_id: e.subscriptionId,
        guid: e.guid,
        title: e.title,
        title_folded: Mentions.fold(e.title),
        description: e.description,
        description_folded: Mentions.fold(e.description),
        published: e.published,
        duration: e.duration,
        audio_url: e.audioUrl,
        artwork_url: e.artwork?.url ?? null,
        chapters: JSON.stringify(e.chapters)
      })}`
    yield* StateStore.save(null, state)
  })

// Exercise HTTP codecs, the server database and the local SQLite implementation on every shared vector.
describe("online View parity", () => {
  for (const vector of vectors.cases)
    it.effect(vector.name, () =>
      Effect.gen(function* () {
        const view = Schema.decodeUnknownSync(View.View)(vector.view)
        const state = new State.State({
          ...Schema.decodeUnknownSync(State.State)(vectors.state),
          views: [view]
        })
        const episodes = vector.episodes
          ? vector.episodes.map((e) => Schema.decodeUnknownSync(Library.Episode)(e))
          : vectors.episodes
        yield* seed(episodes, state)
        const client = yield* api
        const local = migratedDatabase()
        try {
          insertRows(
            local,
            "subscription",
            vectors.subscriptions.map((s) => ({
              id: s.id,
              feed_url: s.feedUrl,
              title: s.title,
              subscribed_at: s.subscribedAt,
              unsubscribed_at: s.unsubscribedAt
            }))
          )
          insertRows(
            local,
            "episode",
            episodes.map((e) => ({
              id: e.id,
              subscription_id: e.subscriptionId,
              guid: e.guid,
              title: e.title,
              description: e.description,
              published: e.published,
              duration: e.duration,
              audio_url: e.audioUrl
            }))
          )
          const rows = Sql.stateToRows(state)
          insertRows(local, "episode_state", rows.episode_state)
          insertRows(local, "entry_index", rows.entry_index)
          const compiled = ViewQuery.compile(
            view,
            Units.EpochMillis.make(vector.now ?? vectors.now)
          )
          const expected = local
            .prepare(compiled.sql)
            .all(...compiled.params)
            .map((r) => r.id)
          expect(expected).toEqual(vector.expected)
          const localItems = local
            .prepare(compiled.sql)
            .all(...compiled.params)
            .map((r) => ({
              id: r.id,
              subscriptionId: r.subscription_id,
              title: r.title,
              podcast: r.podcast,
              published: r.published,
              duration: r.duration,
              artworkUrl: r.artwork_url ?? r.podcast_artwork_url,
              played: r.played_at !== null,
              starred: r.starred === 1
            }))
          const collect = (saved: boolean) =>
            Effect.gen(function* () {
              const items: Reads.ViewEpisode[] = []
              const headers = { [Protocol.versionHeader]: String(Protocol.version) }
              let continuation: string | undefined
              do {
                const paging = { pageSize: 2, ...(continuation ? { continuation } : {}) }
                const page = saved
                  ? yield* client.reads.view({ params: { id: view.id }, query: paging, headers })
                  : yield* client.reads.filter({
                      headers,
                      payload: new Reads.FilterRequest({
                        filter: view.filter,
                        sort: view.sort,
                        limit: view.limit,
                        ...paging
                      })
                    })
                expect(page.total).toBe(expected.length)
                items.push(...page.items)
                continuation = page.continuation ?? undefined
              } while (continuation)
              return items.map((item) => ({ ...item }))
            })
          expect(yield* collect(true)).toEqual(localItems)
          expect(yield* collect(false)).toEqual(localItems)
          expect((yield* client.reads.counts()).counts).toEqual([
            { id: "v", count: expected.length }
          ])
        } finally {
          local.close()
        }
      }).pipe(
        Effect.provide(
          services.pipe(Layer.provide(Layer.succeed(ReadTime, () => vector.now ?? vectors.now)))
        )
      )
    )
})

it.effect("uses fast page counts only while all podcasts are subscribed", () =>
  Effect.gen(function* () {
    const view = Schema.decodeUnknownSync(View.View)({
      id: "unplayed",
      name: "Unplayed",
      filter: { played: "unplayed" },
      sort: "publishedDesc",
      limit: null
    })
    const initial = Schema.decodeUnknownSync(State.State)(vectors.state)
    yield* seed(vectors.episodes, new State.State({ ...initial, views: [view] }))
    const sql = yield* SqlClient.SqlClient
    const reads = yield* make
    // Played state may arrive before its episode. It must not reduce the unplayed total.
    yield* sql`INSERT INTO episode_state (episode_id, played_at) VALUES ('missing', 1)`
    yield* sql`UPDATE subscription SET unsubscribed_at = NULL WHERE id = 'gone'`
    const library = new Reads.FilterRequest({ filter: {}, sort: "publishedDesc", limit: null })
    const queries = vi.spyOn(sql, "unsafe")
    const all = yield* reads.filter(library)
    const first = yield* reads.view(view.id, { pageSize: 4 })
    try {
      for (const input of [library, view]) {
        const fast = ViewQuery.compileCount(input, Units.EpochMillis.make(0), {
          allSubscribed: true
        })
        expect(queries).toHaveBeenCalledWith(fast.sql, fast.params)
      }
    } finally {
      queries.mockRestore()
    }
    expect(all.total).toBe(8)
    expect(all.items).toHaveLength(all.total)
    expect(first.total).toBe(7)
    expect(first.continuation).toEqual(expect.any(String))
    const next = { pageSize: 4, continuation: first.continuation! }
    const second = yield* reads.view(view.id, next)
    expect(second.total).toBe(first.total)
    expect(second.continuation).toBeNull()
    expect([...first.items, ...second.items].map((item) => item.id)).toEqual([
      "h",
      "e",
      "f",
      "g",
      "a",
      "c",
      "d"
    ])

    yield* sql`UPDATE subscription SET unsubscribed_at = 1 WHERE id = 'gone'`
    expect((yield* Effect.flip(reads.view(view.id, next)))._tag).toBe("ReadChanged")
    const after = yield* reads.view(view.id, {})
    // The Star and Playlist Entry retain e and f. Only g disappears.
    expect(after.items.map((item) => item.id)).toEqual(["h", "e", "f", "a", "c", "d"])
    expect(after.total).toBe(after.items.length)
    expect(after.continuation).toBeNull()
  }).pipe(Effect.provide(services))
)

it.effect("skips the subscription scan for filtered or limited pages", () =>
  Effect.gen(function* () {
    yield* seed()
    const sql = yield* SqlClient.SqlClient
    const reads = yield* make
    const input = Schema.decodeUnknownSync(Reads.FilterRequest)({
      filter: { podcasts: { mode: "include", subscriptionIds: ["gone"] } },
      sort: "publishedDesc",
      limit: null
    })
    const statements: string[] = []
    const record: Statement.Transformer = (statement) => {
      statements.push(statement.compile()[0])
      return Effect.succeed(statement)
    }
    const trace = Effect.provideService(Statement.CurrentTransformer, record)
    const page = reads.filter(input).pipe(trace)
    yield* sql`UPDATE subscription SET unsubscribed_at = NULL WHERE id = 'gone'`
    const active = yield* page
    expect(active.items.map((item) => item.id)).toEqual(["e", "f", "g"])
    expect(active.total).toBe(3)
    yield* reads.filter(new Reads.FilterRequest({ ...input, filter: {}, limit: 1 })).pipe(trace)
    yield* reads
      .filter(new Reads.FilterRequest({ ...input, filter: { starred: true } }))
      .pipe(trace)
    yield* reads.search(new Reads.SearchRequest({ q: "quiet" })).pipe(trace)
    yield* sql`UPDATE subscription SET unsubscribed_at = 1 WHERE id = 'gone'`
    const removed = yield* page
    expect(removed.items.map((item) => item.id)).toEqual(["e", "f"])
    expect(removed.total).toBe(2)
    const count = ViewQuery.compileCount(input, Units.EpochMillis.make(0))
    expect(statements).toContain(count.sql)
    expect(statements).not.toContainEqual(
      expect.stringContaining("FROM subscription WHERE unsubscribed_at IS NOT NULL")
    )
  }).pipe(Effect.provide(services))
)

it.effect(
  "continuations bind query and size, reject tampering and restart on changed State or Library",
  () =>
    Effect.gen(function* () {
      yield* seed()
      const reads = yield* make
      const input = new Reads.FilterRequest({
        filter: {},
        sort: "publishedDesc",
        limit: 3,
        pageSize: 1
      })
      const first = yield* reads.filter(input)
      const continuation = first.continuation as string
      expect(first.total).toBe(3)
      expect(
        (yield* Effect.flip(
          reads.filter(new Reads.FilterRequest({ ...input, pageSize: 2, continuation }))
        ))._tag
      ).toBe("InvalidContinuation")
      expect(
        (yield* Effect.flip(
          reads.filter(
            new Reads.FilterRequest({ ...input, filter: { starred: true }, continuation })
          )
        ))._tag
      ).toBe("InvalidContinuation")
      expect(
        (yield* Effect.flip(
          reads.filter(new Reads.FilterRequest({ ...input, continuation: `${continuation}x` }))
        ))._tag
      ).toBe("InvalidContinuation")
      const second = yield* reads.filter(new Reads.FilterRequest({ ...input, continuation }))
      expect(second.items[0]?.id).not.toBe(first.items[0]?.id)
      const third = yield* reads.filter(
        new Reads.FilterRequest({ ...input, continuation: second.continuation as string })
      )
      expect(third.continuation).toBeNull()
      const sql = yield* SqlClient.SqlClient
      yield* sql`UPDATE episode SET title = 'changed' WHERE id = 'a'`
      expect(
        (yield* Effect.flip(reads.filter(new Reads.FilterRequest({ ...input, continuation }))))._tag
      ).toBe("ReadChanged")
      const fresh = yield* reads.filter(input)
      const store = yield* SyncStore
      yield* store.push([
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "edit",
          deviceId: "web",
          sequence: 1,
          recordedAt: 1,
          change: { _tag: "SetStar", episodeId: "a", starred: false }
        })
      ])
      expect(
        (yield* Effect.flip(
          reads.filter(
            new Reads.FilterRequest({ ...input, continuation: fresh.continuation as string })
          )
        ))._tag
      ).toBe("ReadChanged")
    }).pipe(
      Effect.provide(services),
      Effect.provideService(ReadTime, () => vectors.now)
    )
)

it.effect(
  "reads retained and removed metadata, playback overrides, counts and bounded Listening metadata",
  () =>
    Effect.gen(function* () {
      yield* seed()
      const sql = yield* SqlClient.SqlClient
      yield* sql`UPDATE subscription SET artwork_url = 'show.jpg', playback_settings = '{"speed":1.5}', played_threshold = 10 WHERE id = 'gone'`
      const client = yield* api
      const episode = yield* client.reads.episode({ params: { id: "e" } })
      expect(episode.artworkUrl).toBe("show.jpg")
      expect(episode.audioUrl).toBe("https://example.test/e.mp3")
      expect(episode.override).toEqual({ speed: 1.5 })
      expect(episode.threshold).toBe(10)
      expect(episode.chapters).toEqual([])
      const payload = new Reads.SummaryRequest({ ids: ["e", "missing"] })
      for (const headers of [{}, { [Protocol.versionHeader]: "10" }]) {
        const legacy = yield* client.reads.summaries({ payload, headers })
        expect(legacy.map((e) => e.id)).toEqual(["e"])
        expect(legacy[0]).not.toHaveProperty("subscriptionId")
      }
      const summaries = yield* client.reads.summaries({
        payload,
        headers: { [Protocol.versionHeader]: "11" }
      })
      expect(summaries.map((e) => [e.id, e.subscriptionId])).toEqual([["e", "gone"]])
      const removed = yield* client.reads.subscription({ params: { id: "gone" } })
      expect(removed.subscribed).toBe(false)
      expect(removed.episodes).toBe(3)
      expect(removed.customSettings).toBe(2)
      const active = yield* client.reads.subscriptions({ query: { pageSize: 1 } })
      expect(active.total).toBe(2)
      expect(active.items).toHaveLength(1)
      expect(active.continuation).not.toBeNull()
      const podcasts = yield* client.reads.stats({ params: { kind: "podcasts" }, query: {} })
      expect(podcasts.items.some((s) => s.id === "gone")).toBe(true)
      const episodes = yield* client.reads.stats({
        params: { kind: "episodes" },
        query: { pageSize: 2 }
      })
      expect(episodes.total).toBe(8)
      expect(episodes.items).toHaveLength(2)
      const search = yield* client.reads.search({
        headers: {},
        payload: new Reads.SearchRequest({ q: "CAFÉ", pageSize: 2 })
      })
      expect(search.total).toBe(4)
      expect(search.items.map((e) => e.id)).toEqual(["h", "a"])
      expect((yield* Effect.flip(client.reads.episode({ params: { id: "missing" } })))._tag).toBe(
        "ReadNotFound"
      )
    }).pipe(
      Effect.provide(services),
      Effect.provideService(ReadTime, () => vectors.now)
    )
)

it.effect("pages active subscriptions across title ties with sparse and dense play history", () =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at, unsubscribed_at)
      VALUES ('gone', 'gone', 'A', 1, 2), ('b', 'b', 'SHOW', 1, NULL),
             ('a', 'a', 'show', 1, NULL), ('empty', 'empty', 'Z', 1, NULL)`
    yield* sql`WITH RECURSIVE n(i) AS (VALUES (1) UNION ALL SELECT i+1 FROM n WHERE i < 100)
      INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
      SELECT 'e'||i, CASE WHEN i <= 3 THEN 'a' ELSE 'b' END, i, 'title', '', i, 'url' FROM n`
    yield* sql`INSERT INTO episode_state (episode_id, played_at, starred)
      VALUES ('e2', NULL, 1)`
    const client = yield* api
    // The 97-episode page and the full page switch plans at different play counts.
    // A retained state with no local episode contributes to neither show's totals.
    for (const played of [0, 1, 30, 31, 32, 97]) {
      if (played === 1)
        yield* sql`INSERT INTO episode_state (episode_id, played_at) VALUES ('e1', 0), ('gone-id', 1)`
      yield* sql`INSERT OR IGNORE INTO episode_state (episode_id, played_at)
        SELECT id, 1 FROM episode WHERE subscription_id = 'b' ORDER BY published LIMIT ${played}`
      const first = yield* client.reads.subscriptions({ query: { pageSize: 1 } })
      expect(first.total).toBe(3)
      expect(first.items).toMatchObject([{ id: "a", episodes: 3, unplayed: played ? 2 : 3 }])
      const second = yield* client.reads.subscriptions({
        query: { pageSize: 1, continuation: first.continuation! }
      })
      expect(second.items).toMatchObject([{ id: "b", episodes: 97, unplayed: 97 - played }])
      const last = yield* client.reads.subscriptions({
        query: { pageSize: 1, continuation: second.continuation! }
      })
      expect(last.total).toBe(3)
      expect(last.items).toMatchObject([{ id: "empty", episodes: 0, unplayed: 0 }])
      expect(last.continuation).toBeNull()
      const whole = yield* client.reads.subscriptions({ query: {} })
      expect(whole.items).toEqual([...first.items, ...second.items, ...last.items])
    }
    // One show owns all episodes, even though the others remain subscribed.
    yield* sql`UPDATE episode SET subscription_id = 'b' WHERE subscription_id = 'a'`
    const single = yield* client.reads.subscriptions({ query: {} })
    expect(single.items).toMatchObject([
      { id: "a", episodes: 0, unplayed: 0 },
      { id: "b", episodes: 100, unplayed: 2 },
      { id: "empty", episodes: 0, unplayed: 0 }
    ])
    yield* sql`UPDATE subscription SET unsubscribed_at = 2 WHERE id = 'b'`
    const remaining = yield* client.reads.subscriptions({ query: {} })
    expect(remaining.items).toMatchObject([
      { id: "a", episodes: 0, unplayed: 0 },
      { id: "empty", episodes: 0, unplayed: 0 }
    ])
  }).pipe(Effect.provide(services))
)

it.effect("bounds pages and keeps LastDays fixed while continuing", () => {
  let at = vectors.now
  return Effect.gen(function* () {
    yield* seed()
    const client = yield* api
    const input = new Reads.FilterRequest({
      filter: { published: { _tag: "LastDays", days: 1 } },
      sort: "publishedDesc",
      limit: null,
      pageSize: 2
    })
    const first = yield* client.reads.filter({ headers: {}, payload: input })
    expect(first.total).toBe(5)
    at += 30 * 86_400_000
    const second = yield* client.reads.filter({
      headers: {},
      payload: new Reads.FilterRequest({ ...input, continuation: first.continuation as string })
    })
    expect(second.total).toBe(5)
    expect(second.items.map((e) => e.id)).toEqual(["f", "a"])
    const fresh = yield* client.reads.filter({ headers: {}, payload: input })
    expect(fresh.total).toBe(0)
    const sql = yield* SqlClient.SqlClient
    for (let i = 0; i < 205; i++)
      yield* sql`INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
      VALUES (${`bulk-${i}`}, 'tech', ${`bulk-${i}`}, 'Bulk', '', 0, 'audio')`
    const request = { filter: {}, sort: "publishedDesc" as const, limit: null }
    expect(
      (yield* client.reads.filter({ headers: {}, payload: new Reads.FilterRequest(request) })).items
    ).toHaveLength(100)
    const largest = yield* client.reads.filter({
      headers: {},
      payload: new Reads.FilterRequest({ ...request, pageSize: 200 })
    })
    expect(largest.items).toHaveLength(200)
    expect(largest.total).toBe(212)
    const remaining = yield* client.reads.filter({
      headers: {},
      payload: new Reads.FilterRequest({
        ...request,
        pageSize: 200,
        continuation: largest.continuation as string
      })
    })
    expect(remaining.items).toHaveLength(12)
    expect(remaining.continuation).toBeNull()
    yield* sql`UPDATE subscription SET title = 'New title' WHERE id = 'tech'`
    const changed = yield* Effect.flip(
      client.reads.filter({
        headers: {},
        payload: new Reads.FilterRequest({
          ...request,
          pageSize: 200,
          continuation: largest.continuation as string
        })
      })
    )
    expect(changed._tag).toBe("ReadChanged")
  }).pipe(
    Effect.provide(services),
    Effect.provideService(ReadTime, () => at)
  )
})

it.effect("continues a LastDays view with a pre-1970 episode in the catalogue", () =>
  Effect.gen(function* () {
    const view = Schema.decodeUnknownSync(View.View)({
      id: "recent",
      name: "Last 7 Days",
      filter: { published: { _tag: "LastDays", days: 7 } },
      sort: "publishedDesc",
      limit: null
    })
    const state = new State.State({
      ...Schema.decodeUnknownSync(State.State)(vectors.state),
      views: [view]
    })
    yield* seed([], state)
    const sql = yield* SqlClient.SqlClient
    const episode = (guid: string, published: number) => ({
      id: episodeId("tech", guid),
      subscription_id: "tech",
      guid,
      title: guid,
      description: "",
      published,
      audio_url: `https://example.test/${guid}.mp3`
    })
    yield* sql`INSERT INTO episode ${sql.insert([
      episode("archived", Date.UTC(1962, 0, 1)),
      ...Array.from({ length: 101 }, (_, i) => episode(`recent-${i}`, vectors.now - i))
    ])}`

    const client = yield* api
    const params = { id: view.id }
    const first = yield* client.reads.view({ params, query: {}, headers: {} })
    expect(first.total).toBe(101)
    expect(first.items).toHaveLength(100)
    expect(first.continuation).toEqual(expect.any(String))
    const second = yield* client.reads.view({
      params,
      headers: {},
      query: { continuation: first.continuation! }
    })
    expect(second.items.map((episode) => episode.id)).toEqual([episodeId("tech", "recent-100")])
    expect(second.continuation).toBeNull()
  }).pipe(
    Effect.provide(services),
    Effect.provideService(ReadTime, () => vectors.now)
  )
)

it.effect("resolves catalogue artwork for the shared cases without playback position", () =>
  Effect.gen(function* () {
    yield* seed()
    const client = yield* api
    const sql = yield* SqlClient.SqlClient
    for (const v of artwork.cases.filter((v) => v.position === null)) {
      yield* sql`UPDATE episode SET artwork_url = ${v.episode} WHERE id = 'e'`
      yield* sql`UPDATE subscription SET artwork_url = ${v.podcast} WHERE id = (SELECT subscription_id FROM episode WHERE id = 'e')`
      expect((yield* client.reads.episode({ params: { id: "e" } })).artworkUrl).toBe(v.expected)
    }
  }).pipe(Effect.provide(services))
)

it.effect("does not poison Reads.counts cache on transaction rollback", () =>
  Effect.gen(function* () {
    yield* seed()
    const sql = yield* SqlClient.SqlClient
    const reads = yield* make
    const view = Schema.decodeUnknownSync(View.View)({
      id: "v-all",
      name: "All",
      filter: {},
      sort: "publishedDesc",
      limit: null
    })
    const initial = Schema.decodeUnknownSync(State.State)(vectors.state)
    yield* StateStore.save(null, new State.State({ ...initial, views: [view] }))

    const before = yield* reads.counts
    expect(before.counts).toHaveLength(1)

    const extraView = Schema.decodeUnknownSync(View.View)({
      id: "v-temp",
      name: "Temp",
      filter: { starred: true },
      sort: "publishedDesc",
      limit: null
    })
    const rollback = yield* Effect.exit(
      sql.withTransaction(
        Effect.gen(function* () {
          yield* StateStore.save(
            new State.State({ ...initial, views: [view] }),
            new State.State({ ...initial, views: [view, extraView] })
          )
          const inTx = yield* reads.counts
          expect(inTx.counts.map((c) => c.id)).toEqual(["v-all", "v-temp"])
          return yield* Effect.fail("rollback")
        })
      )
    )
    expect(rollback).toEqual(Exit.fail("rollback"))

    const after = yield* reads.counts
    expect(after.counts.map((c) => c.id)).toEqual(["v-all"])
  }).pipe(Effect.provide(services))
)

it.effect("invalidates Reads.counts cache when a second connection writes", () => {
  const directory = mkdtempSync(join(tmpdir(), "podlist-reads-multi-"))
  const file = join(directory, "reads.db")
  return Effect.gen(function* () {
    yield* seed()
    const reads = yield* make
    const view = Schema.decodeUnknownSync(View.View)({
      id: "v-starred",
      name: "Starred",
      filter: { starred: true },
      sort: "publishedDesc",
      limit: null
    })
    const initial = Schema.decodeUnknownSync(State.State)(vectors.state)
    yield* StateStore.save(null, new State.State({ ...initial, views: [view] }))

    const before = yield* reads.counts
    const beforeStarred = before.counts.find((c) => c.id === "v-starred")?.count ?? -1

    const other = new DatabaseSync(file)
    try {
      other
        .prepare(
          "INSERT OR REPLACE INTO episode_state (episode_id, played_at, played_source, starred) VALUES (?, NULL, NULL, 1)"
        )
        .run("b")
    } finally {
      other.close()
    }

    const after = yield* reads.counts
    const afterStarred = after.counts.find((c) => c.id === "v-starred")?.count ?? -1
    expect(afterStarred).toBe(beforeStarred + 1)
    // Also verify a brand-new view inserted by the second connection shows up immediately.
    const other2 = new DatabaseSync(file)
    try {
      other2.prepare("INSERT INTO view (id, ordinal, doc) VALUES (?, ?, ?)").run(
        "v-ext",
        1,
        JSON.stringify({
          id: "v-ext",
          name: "Ext",
          filter: {},
          sort: "publishedDesc",
          limit: null
        })
      )
    } finally {
      other2.close()
    }
    const afterView = yield* reads.counts
    expect(afterView.counts.map((c) => c.id)).toEqual(["v-starred", "v-ext"])
  }).pipe(
    Effect.provide(Database.layer(file)),
    Effect.ensuring(Effect.sync(() => rmSync(directory, { recursive: true, force: true })))
  )
})
