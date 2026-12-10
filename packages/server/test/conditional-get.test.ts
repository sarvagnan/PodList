import { describe, expect, it } from "@effect/vitest"
import { Mentions, Operation, Protocol, State, StateStore, View } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import {
  HttpClient,
  HttpClientResponse,
  HttpRouter,
  HttpServer,
  HttpServerResponse
} from "effect/http"
import { SqlClient } from "effect/sql"
import { Catalogue } from "../src/Catalogue.ts"
import { Chapters } from "../src/Chapters.ts"
import {
  ConditionalGetLayer,
  ConditionalGetMiddleware,
  matchesIfNoneMatch
} from "../src/ConditionalGet.ts"
import * as Database from "../src/Database.ts"
import { Directory } from "../src/Directory.ts"
import { ApiRoutes } from "../src/Http.ts"
import { Library } from "../src/Library.ts"
import { Poller } from "../src/Poller.ts"
import { ReadTime } from "../src/Reads.ts"
import { Subscriptions } from "../src/Subscriptions.ts"
import { defaultPlaybackSettings, SyncStore } from "../src/SyncStore.ts"

const createServer = (options?: {
  readonly mode?: "global" | "route"
  readonly now?: () => number
  readonly directoryResults?: () => ReadonlyArray<{
    readonly title: string
    readonly author: string | null
    readonly feedUrl: string
    readonly artworkUrl: string | null
    readonly source: "itunes"
  }>
}) => {
  let chapterFetches = 0
  const network = Layer.succeed(
    HttpClient.HttpClient,
    HttpClient.make((request) => {
      if (request.url.endsWith("/chapters.json")) {
        chapterFetches++
        return Effect.succeed(
          HttpClientResponse.fromWeb(
            request,
            Response.json({
              chapters: [
                { startTime: 0, title: "Intro" },
                { startTime: 120, title: "Deep Dive" }
              ]
            })
          )
        )
      }
      if (request.url === "https://feeds.example.test/new.xml") {
        const rss = `<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel>
  <title>New Tech Show</title>
  <link>https://feeds.example.test/new</link>
  <description>Fresh feed</description>
  <item>
    <guid>new-ep-1</guid>
    <title>Episode One</title>
    <enclosure url="https://cdn.example.test/new-1.mp3" type="audio/mpeg" length="1234"/>
    <pubDate>Tue, 14 Nov 2023 12:00:00 GMT</pubDate>
  </item>
</channel></rss>`
        return Effect.succeed(
          HttpClientResponse.fromWeb(
            request,
            new Response(rss, { headers: { "content-type": "application/rss+xml" } })
          )
        )
      }
      return Effect.succeed(HttpClientResponse.fromWeb(request, new Response("", { status: 404 })))
    })
  )

  const directoryLayer = Layer.succeed(
    Directory,
    Directory.of({
      search: (query) =>
        Effect.sync(
          () =>
            options?.directoryResults?.() ?? [
              {
                title: `Podcast about ${query}`,
                author: "Host",
                feedUrl: `https://feeds.example.test/${encodeURIComponent(query)}.xml`,
                artworkUrl: null,
                source: "itunes"
              }
            ]
        )
    })
  )

  const db = Database.layer(":memory:")
  const seeded = Layer.effectDiscard(
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const now = options?.now?.() ?? 1_700_000_000_000
      yield* sql`INSERT INTO subscription ${sql.insert({
        id: "sub-1",
        feed_url: "https://feeds.example.test/show.xml",
        title: "Science Hour",
        title_folded: Mentions.fold("Science Hour"),
        subscribed_at: now - 10_000,
        playback_settings: "{}"
      })}`
      yield* sql`INSERT INTO episode ${sql.insert({
        id: "ep-1",
        subscription_id: "sub-1",
        guid: "guid-1",
        title: "Quantum Mechanics",
        title_folded: Mentions.fold("Quantum Mechanics"),
        description: "All about qubits",
        description_folded: Mentions.fold("All about qubits"),
        published: now - 3_600_000,
        duration: 1800,
        audio_url: "https://cdn.example.test/ep-1.mp3",
        chapters_url: "https://cdn.example.test/chapters.json",
        chapters: "[]"
      })}`
      const allView = Schema.decodeUnknownSync(View.View)({
        id: "view-all",
        name: "All",
        filter: {},
        sort: "publishedDesc",
        limit: null
      })
      const recentView = Schema.decodeUnknownSync(View.View)({
        id: "view-recent",
        name: "Recent 7 Days",
        filter: { published: { _tag: "LastDays", days: 7 } },
        sort: "publishedDesc",
        limit: null
      })
      const initial = new State.State({
        ...State.initial(defaultPlaybackSettings),
        views: [allView, recentView]
      })
      yield* StateStore.save(null, initial)
    })
  )

  const readTimeLayer =
    options?.now === undefined ? Layer.empty : Layer.succeed(ReadTime, options.now)

  const services = Layer.mergeAll(
    SyncStore.layer,
    Poller.layer,
    Subscriptions.layer,
    Catalogue.layer,
    directoryLayer,
    Chapters.layer,
    seeded
  ).pipe(
    Layer.provideMerge(Library.layer),
    Layer.provide(network),
    Layer.provideMerge(db),
    Layer.provideMerge(readTimeLayer)
  )

  const web =
    options?.mode === "route"
      ? HttpRouter.toWebHandler(
          ApiRoutes.pipe(
            Layer.provide(ConditionalGetMiddleware.layer),
            Layer.provide(services),
            Layer.provide(HttpServer.layerServices)
          ),
          { disableLogger: true }
        )
      : HttpRouter.toWebHandler(
          Layer.mergeAll(ApiRoutes, ConditionalGetLayer).pipe(
            Layer.provide(services),
            Layer.provide(HttpServer.layerServices)
          ),
          { disableLogger: true }
        )
  const request = (
    path: string,
    init?: {
      readonly method?: string
      readonly headers?: Readonly<Record<string, string>>
      readonly body?: unknown
    }
  ) =>
    web.handler(
      new Request(`http://podlist.test${path}`, {
        method: init?.method ?? (init?.body === undefined ? "GET" : "POST"),
        headers: {
          ...(init?.body === undefined ? {} : { "content-type": "application/json" }),
          ...init?.headers
        },
        ...(init?.body === undefined ? {} : { body: JSON.stringify(init.body) })
      })
    )

  return {
    request,
    dispose: web.dispose,
    getChapterFetches: () => chapterFetches
  }
}

describe("matchesIfNoneMatch (RFC 9110 weak comparison)", () => {
  it("matches weak against strong, comma-separated lists, quoted commas, and *", () => {
    expect(matchesIfNoneMatch('W/"abc"', 'W/"abc"')).toBe(true)
    expect(matchesIfNoneMatch('"abc"', 'W/"abc"')).toBe(true)
    expect(matchesIfNoneMatch('W/"abc"', '"abc"')).toBe(true)
    expect(matchesIfNoneMatch('"x", W/"abc", "y"', 'W/"abc"')).toBe(true)
    expect(matchesIfNoneMatch('"a,b"', 'W/"a,b"')).toBe(true)
    expect(matchesIfNoneMatch("*", 'W/"anything"')).toBe(true)
    expect(matchesIfNoneMatch('"other"', 'W/"abc"')).toBe(false)
    expect(matchesIfNoneMatch(undefined, 'W/"abc"')).toBe(false)
    expect(matchesIfNoneMatch("", 'W/"abc"')).toBe(false)
  })
})

describe("ConditionalGet API middleware", () => {
  it("adds weak ETags and returns 304 on matching If-None-Match across read, sync, and library routes", async () => {
    const server = createServer()
    try {
      const endpoints = [
        "/api/reads/episodes/ep-1",
        "/api/reads/subscriptions",
        "/api/reads/subscriptions/sub-1",
        "/api/reads/views/counts",
        "/api/reads/views/view-all",
        "/api/reads/stats/podcasts",
        "/api/reads/stats/episodes",
        "/api/live/cursors",
        "/api/sync/pull?since=0",
        "/api/library/changes?since=0",
        "/api/subscriptions"
      ] as const

      for (const path of endpoints) {
        const first = await server.request(path, {
          headers: { [Protocol.versionHeader]: String(Protocol.version) }
        })
        expect(first.status).toBe(200)
        const etag = first.headers.get("etag")
        expect(etag).toMatch(/^W\/"[0-9a-f]{16}"$/)
        expect(first.headers.get("cache-control")).toBe("private, no-cache")

        // Without If-None-Match, client ALWAYS receives 200 OK unchanged.
        const noHeader = await server.request(path, {
          headers: { [Protocol.versionHeader]: String(Protocol.version) }
        })
        expect(noHeader.status).toBe(200)
        expect(noHeader.headers.get("etag")).toBe(etag)

        // Matching weak ETag -> 304 Not Modified with empty body.
        const hit = await server.request(path, {
          headers: {
            [Protocol.versionHeader]: String(Protocol.version),
            "if-none-match": etag!
          }
        })
        expect(hit.status).toBe(304)
        expect((await hit.arrayBuffer()).byteLength).toBe(0)
        expect(hit.headers.get("etag")).toBe(etag)
        expect(hit.headers.get("cache-control")).toBe("private, no-cache")

        // Strong form (without W/) also matches via RFC 9110 weak comparison.
        const strongHit = await server.request(path, {
          headers: {
            [Protocol.versionHeader]: String(Protocol.version),
            "if-none-match": etag!.slice(2)
          }
        })
        expect(strongHit.status).toBe(304)
      }
    } finally {
      await server.dispose()
    }
  })

  it("supports chapters caching (private, max-age=3600, must-revalidate) and invalidates episode detail when chapters load", async () => {
    const server = createServer()
    try {
      // Read episode before chapters are fetched.
      const epBefore = await server.request("/api/reads/episodes/ep-1")
      expect(epBefore.status).toBe(200)
      const epEtagBefore = epBefore.headers.get("etag")!
      expect(((await epBefore.json()) as { chapters: ReadonlyArray<unknown> }).chapters).toEqual([])

      // First chapters request fetches and caches chapters, returning 200 + ETag.
      const chFirst = await server.request("/api/episodes/ep-1/chapters")
      expect(chFirst.status).toBe(200)
      expect(chFirst.headers.get("cache-control")).toBe("private, max-age=3600, must-revalidate")
      const chEtag = chFirst.headers.get("etag")!
      expect(chEtag).toMatch(/^W\/"[0-9a-f]{16}"$/)
      expect(await chFirst.json()).toHaveLength(2)
      expect(server.getChapterFetches()).toBe(1)

      // Second chapters request with matching If-None-Match returns 304 without refetching.
      const chHit = await server.request("/api/episodes/ep-1/chapters", {
        headers: { "if-none-match": chEtag }
      })
      expect(chHit.status).toBe(304)
      expect(chHit.headers.get("etag")).toBe(chEtag)
      expect(chHit.headers.get("cache-control")).toBe("private, max-age=3600, must-revalidate")
      expect(server.getChapterFetches()).toBe(1)

      // Episode detail ETag changed because chapters were populated -> returns 200 with chapters!
      const epAfter = await server.request("/api/reads/episodes/ep-1", {
        headers: { "if-none-match": epEtagBefore }
      })
      expect(epAfter.status).toBe(200)
      expect(epAfter.headers.get("etag")).not.toBe(epEtagBefore)
      expect(
        ((await epAfter.json()) as { chapters: ReadonlyArray<unknown> }).chapters
      ).toHaveLength(2)
    } finally {
      await server.dispose()
    }
  })

  it("invalidates ETags on state mutation (SyncStore.push) and varies by protocol version", async () => {
    const server = createServer()
    try {
      const pull1 = await server.request("/api/sync/pull?since=0", {
        headers: { [Protocol.versionHeader]: "8" }
      })
      const pullEtag1 = pull1.headers.get("etag")!
      expect(pull1.headers.get("vary")).toContain(Protocol.versionHeader)

      const counts1 = await server.request("/api/reads/views/counts")
      const countsEtag1 = counts1.headers.get("etag")!

      // Different protocol version on /api/library/changes produces a different ETag.
      const libV4 = await server.request("/api/library/changes?since=0", {
        headers: { [Protocol.versionHeader]: "4" }
      })
      const libV8 = await server.request("/api/library/changes?since=0", {
        headers: { [Protocol.versionHeader]: "8" }
      })
      expect(libV4.headers.get("etag")).not.toBe(libV8.headers.get("etag"))
      expect(libV8.headers.get("vary")).toContain(Protocol.versionHeader)

      // Push a state operation (Star ep-1) -> advances state cursor.
      const op = Schema.encodeSync(Operation.Operation)(
        Schema.decodeUnknownSync(Operation.Operation)({
          id: "op-1",
          deviceId: "dev-1",
          sequence: 1,
          recordedAt: 1_700_000_001_000,
          change: { _tag: "SetStar", episodeId: "ep-1", starred: true }
        })
      )
      const pushed = await server.request("/api/sync/push", {
        method: "POST",
        headers: { "if-none-match": "*" },
        body: { operations: [op] }
      })
      expect(pushed.status).toBe(200)

      // Old ETags must now miss and return 200 with updated data and new ETags.
      const pull2 = await server.request("/api/sync/pull?since=0", {
        headers: {
          [Protocol.versionHeader]: "8",
          "if-none-match": pullEtag1
        }
      })
      expect(pull2.status).toBe(200)
      expect(pull2.headers.get("etag")).not.toBe(pullEtag1)
      expect(((await pull2.json()) as { cursor: number }).cursor).toBe(1)

      const counts2 = await server.request("/api/reads/views/counts", {
        headers: { "if-none-match": countsEtag1 }
      })
      expect(counts2.status).toBe(200)
      expect(counts2.headers.get("etag")).not.toBe(countsEtag1)
      expect(((await counts2.json()) as { cursors: { state: number } }).cursors.state).toBe(1)
    } finally {
      await server.dispose()
    }
  })

  it("rolls LastDays view ETags on UTC minute boundaries so rolling windows never go stale", async () => {
    let clock = 1_700_000_040_000 // mid-minute
    const server = createServer({ now: () => clock })
    try {
      const first = await server.request("/api/reads/views/view-recent")
      expect(first.status).toBe(200)
      const etag1 = first.headers.get("etag")!

      // Within the same UTC minute -> 304.
      clock += 10_000
      const sameMinute = await server.request("/api/reads/views/view-recent", {
        headers: { "if-none-match": etag1 }
      })
      expect(sameMinute.status).toBe(304)

      // Crossing into the next UTC minute -> 200 with a new ETag!
      clock += 60_000
      const nextMinute = await server.request("/api/reads/views/view-recent", {
        headers: { "if-none-match": etag1 }
      })
      expect(nextMinute.status).toBe(200)
      expect(nextMinute.headers.get("etag")).not.toBe(etag1)

      // /api/reads/views/counts also respects UTC minute rollover when a LastDays view exists.
      const counts1 = await server.request("/api/reads/views/counts")
      const countsEtag1 = counts1.headers.get("etag")!
      expect(
        (
          await server.request("/api/reads/views/counts", {
            headers: { "if-none-match": countsEtag1 }
          })
        ).status
      ).toBe(304)
      clock += 60_000
      const counts2 = await server.request("/api/reads/views/counts", {
        headers: { "if-none-match": countsEtag1 }
      })
      expect(counts2.status).toBe(200)
      expect(counts2.headers.get("etag")).not.toBe(countsEtag1)
    } finally {
      await server.dispose()
    }
  })

  it("invalidates library and read ETags when a catalogue mutation occurs", async () => {
    const server = createServer()
    try {
      const changes1 = await server.request("/api/library/changes?since=0", {
        headers: { [Protocol.versionHeader]: "8" }
      })
      const changesEtag1 = changes1.headers.get("etag")!
      const subs1 = await server.request("/api/subscriptions", {
        headers: { [Protocol.versionHeader]: "8" }
      })
      const subsEtag1 = subs1.headers.get("etag")!
      const readSubs1 = await server.request("/api/reads/subscriptions")
      const readSubsEtag1 = readSubs1.headers.get("etag")!

      // Subscribing to a new feed advances libraryCursor without advancing stateCursor.
      const subRes = await server.request("/api/subscriptions", {
        method: "POST",
        headers: { [Protocol.versionHeader]: "8" },
        body: { feedUrl: "https://feeds.example.test/new.xml" }
      })
      expect(subRes.status).toBe(200)

      const changes2 = await server.request("/api/library/changes?since=0", {
        headers: { [Protocol.versionHeader]: "8", "if-none-match": changesEtag1 }
      })
      expect(changes2.status).toBe(200)
      expect(changes2.headers.get("etag")).not.toBe(changesEtag1)

      const subs2 = await server.request("/api/subscriptions", {
        headers: { [Protocol.versionHeader]: "8", "if-none-match": subsEtag1 }
      })
      expect(subs2.status).toBe(200)
      expect(subs2.headers.get("etag")).not.toBe(subsEtag1)
      expect(await subs2.json()).toHaveLength(2)

      const readSubs2 = await server.request("/api/reads/subscriptions", {
        headers: { "if-none-match": readSubsEtag1 }
      })
      expect(readSubs2.status).toBe(200)
      expect(readSubs2.headers.get("etag")).not.toBe(readSubsEtag1)
    } finally {
      await server.dispose()
    }
  })

  it("caches /api/openapi.json (public, max-age=3600) and /api/directory/search (private, max-age=300)", async () => {
    let version = 1
    const server = createServer({
      directoryResults: () => [
        {
          title: `Show v${version}`,
          author: "Host",
          feedUrl: "https://feeds.example.test/show.xml",
          artworkUrl: null,
          source: "itunes"
        }
      ]
    })
    try {
      // OpenAPI
      const spec1 = await server.request("/api/openapi.json")
      expect(spec1.status).toBe(200)
      expect(spec1.headers.get("cache-control")).toBe("public, max-age=3600")
      const specEtag = spec1.headers.get("etag")!
      expect(specEtag).toMatch(/^W\/"openapi-v8-[0-9a-f]{16}"$/)

      const spec2 = await server.request("/api/openapi.json", {
        headers: { "if-none-match": specEtag }
      })
      expect(spec2.status).toBe(304)
      expect(spec2.headers.get("etag")).toBe(specEtag)
      expect(spec2.headers.get("cache-control")).toBe("public, max-age=3600")

      // Directory search (content-hash weak ETag)
      const dir1 = await server.request("/api/directory/search?q=science")
      expect(dir1.status).toBe(200)
      expect(dir1.headers.get("cache-control")).toBe("private, max-age=300")
      const dirEtag1 = dir1.headers.get("etag")!
      expect(dirEtag1).toMatch(/^W\/"dir-[0-9a-f]{16}"$/)

      const dirHit = await server.request("/api/directory/search?q=science", {
        headers: { "if-none-match": dirEtag1 }
      })
      expect(dirHit.status).toBe(304)

      // When upstream directory results change, content hash changes -> 200 with new ETag.
      version = 2
      const dirMiss = await server.request("/api/directory/search?q=science", {
        headers: { "if-none-match": dirEtag1 }
      })
      expect(dirMiss.status).toBe(200)
      expect(dirMiss.headers.get("etag")).not.toBe(dirEtag1)
    } finally {
      await server.dispose()
    }
  })

  it("never returns 304 for errors (404, 426), non-GET requests, or uncached endpoints", async () => {
    const server = createServer()
    try {
      // 404 on missing episode/chapters/view even with If-None-Match: *
      expect(
        (
          await server.request("/api/reads/episodes/does-not-exist", {
            headers: { "if-none-match": "*" }
          })
        ).status
      ).toBe(404)
      expect(
        (
          await server.request("/api/episodes/does-not-exist/chapters", {
            headers: { "if-none-match": "*" }
          })
        ).status
      ).toBe(404)
      expect(
        (
          await server.request("/api/reads/views/does-not-exist", {
            headers: { "if-none-match": "*" }
          })
        ).status
      ).toBe(404)

      // 426 UpdateRequired on outdated protocol version even with If-None-Match: *
      expect(
        (
          await server.request("/api/sync/pull?since=0", {
            headers: {
              [Protocol.versionHeader]: "1",
              "if-none-match": "*"
            }
          })
        ).status
      ).toBe(426)

      // POST /api/reads/filter never gets 304 even with If-None-Match: *
      const post = await server.request("/api/reads/filter", {
        method: "POST",
        headers: { "if-none-match": "*" },
        body: { filter: {}, sort: "publishedDesc", limit: null }
      })
      expect(post.status).toBe(200)
      expect(post.headers.get("etag")).toBeNull()

      // /api/health stays untouched
      const health = await server.request("/api/health", {
        headers: { "if-none-match": "*" }
      })
      expect(health.status).toBe(200)
      expect(health.headers.get("etag")).toBeNull()
    } finally {
      await server.dispose()
    }
  })

  it("works identically when composed as route-scoped ConditionalGetMiddleware.layer", async () => {
    const server = createServer({ mode: "route" })
    try {
      const first = await server.request("/api/live/cursors")
      expect(first.status).toBe(200)
      const etag = first.headers.get("etag")!
      expect(etag).toMatch(/^W\/"[0-9a-f]{16}"$/)

      const second = await server.request("/api/live/cursors", {
        headers: { "if-none-match": etag }
      })
      expect(second.status).toBe(304)
    } finally {
      await server.dispose()
    }
  })

  it("recomputes ETag when state advances between pre-check and response", async () => {
    const dbLayer = Database.layer(":memory:")
    const customRoute = HttpRouter.use((router) =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* router.add(
          "GET",
          "/api/live/cursors",
          Effect.gen(function* () {
            // Simulate a concurrent write happening while the GET handler runs.
            yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
              VALUES ('race-sub', 'https://example.test/race.xml', 'Race', 0)`.pipe(Effect.orDie)
            const [row] = yield* sql<{ library: number }>`
              SELECT COALESCE(max(seq), 0) AS library FROM catalogue_change`.pipe(Effect.orDie)
            return HttpServerResponse.jsonUnsafe({ state: 0, library: row?.library ?? 0 })
          })
        )
      })
    )
    const web = HttpRouter.toWebHandler(
      Layer.mergeAll(customRoute, ConditionalGetLayer).pipe(
        Layer.provide(dbLayer),
        Layer.provide(HttpServer.layerServices)
      ),
      { disableLogger: true }
    )
    try {
      const res = await web.handler(
        new Request("http://podlist.test/api/live/cursors", {
          headers: { "if-none-match": 'W/"stale-etag"' }
        })
      )
      expect(res.status).toBe(200)
      const body = (await res.json()) as { state: number; library: number }
      expect(body.library).toBeGreaterThan(0)
      const returnedEtag = res.headers.get("etag")!
      expect(returnedEtag).toMatch(/^W\/"[0-9a-f]{16}"$/)

      // A follow-up request with the returned ETag must match the post-write state (304),
      // proving preEtag from before the concurrent write was NOT reused.
      const followUp = await web.handler(
        new Request("http://podlist.test/api/live/cursors", {
          headers: { "if-none-match": returnedEtag }
        })
      )
      expect(followUp.status).toBe(304)
    } finally {
      await web.dispose()
    }
  })
})
