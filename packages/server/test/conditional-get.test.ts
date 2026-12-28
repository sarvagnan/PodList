import { mkdtemp, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it } from "@effect/vitest"
import { Mentions, Operation, Protocol, State, StateStore, View } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import { HttpClient, HttpClientResponse, HttpRouter, HttpServer } from "effect/http"
import { SqlClient } from "effect/sql"
import { Catalogue } from "../src/Catalogue.ts"
import { Chapters } from "../src/Chapters.ts"
import { ConditionalGetLayer } from "../src/ConditionalGet.ts"
import * as Database from "../src/Database.ts"
import { Directory } from "../src/Directory.ts"
import { ApiRoutes } from "../src/Http.ts"
import { Library } from "../src/Library.ts"
import { Poller } from "../src/Poller.ts"
import { ReadTime } from "../src/Reads.ts"
import { Subscriptions } from "../src/Subscriptions.ts"
import { defaultPlaybackSettings, SyncStore } from "../src/SyncStore.ts"

const createServer = (options?: {
  readonly sync?: typeof SyncStore.layer
  readonly now?: () => number
  readonly database?: string
  readonly seed?: boolean
  readonly published?: number
}) => {
  let chapterFetches = 0
  let audioReplaced = false
  const network = Layer.succeed(
    HttpClient.HttpClient,
    HttpClient.make((request) => {
      if (request.url.endsWith("/chapters.json")) {
        chapterFetches++
        return Effect.succeed(
          HttpClientResponse.fromWeb(
            request,
            Response.json({
              chapters: audioReplaced
                ? [{ startTime: 0, title: "Replacement audio" }]
                : [
                    { startTime: 0, title: "Intro" },
                    { startTime: 120, title: "Deep Dive" }
                  ]
            })
          )
        )
      }
      if (request.url === "https://feeds.example.test/show.xml") {
        audioReplaced = true
        return Effect.succeed(
          HttpClientResponse.fromWeb(
            request,
            new Response(`
<rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"
    xmlns:podcast="https://podcastindex.org/namespace/1.0">
  <channel><title>Science Hour</title><item>
    <guid>guid-1</guid><title>Quantum Mechanics</title>
    <enclosure url="https://cdn.example.test/replacement.mp3" type="audio/mpeg"/>
    <itunes:duration>2400</itunes:duration>
    <podcast:chapters url="https://cdn.example.test/chapters.json" type="application/json+chapters"/>
  </item></channel>
</rss>`)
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
        Effect.sync(() => [
          {
            title: `Podcast about ${query}`,
            author: "Host",
            feedUrl: `https://feeds.example.test/${encodeURIComponent(query)}.xml`,
            artworkUrl: null,
            source: "itunes"
          }
        ])
    })
  )

  const db = Database.layer(options?.database ?? ":memory:")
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
        published: options?.published ?? now - 3_600_000,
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
    options?.sync ?? SyncStore.layer,
    Poller.layer,
    Subscriptions.layer,
    Catalogue.layer,
    directoryLayer,
    Chapters.layer,
    options?.seed === false ? Layer.empty : seeded
  ).pipe(
    Layer.provideMerge(Library.layer),
    Layer.provide(network),
    Layer.provideMerge(db),
    Layer.provideMerge(readTimeLayer)
  )

  const web = HttpRouter.toWebHandler(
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

describe("ConditionalGet API middleware", () => {
  it("gates Episode row Subscription IDs and varies cached Views by protocol version", async () => {
    const server = createServer()
    const paths = [
      { url: "/api/reads/views/view-all" },
      { url: "/api/reads/filter", body: { filter: {}, sort: "publishedDesc", limit: null } },
      { url: "/api/reads/search", body: { q: "Quantum" } }
    ]
    try {
      for (const { url, body } of paths) {
        const headers = { [Protocol.versionHeader]: "9" }
        const current = await server.request(url, { headers, ...(body ? { body } : {}) })
        expect(current.status).toBe(200)
        expect(await current.json()).toMatchObject({
          items: [{ id: "ep-1", subscriptionId: "sub-1" }]
        })
        const etag = current.headers.get("etag")
        if (!body) {
          expect(current.headers.get("vary")).toContain(Protocol.versionHeader)
          expect(etag).toBeTruthy()
        }
        for (const version of [undefined, "8", "invalid", "10"]) {
          const response = await server.request(url, {
            ...(body ? { body } : {}),
            headers: {
              ...(version ? { [Protocol.versionHeader]: version } : {}),
              ...(etag ? { "if-none-match": etag } : {})
            }
          })
          expect(response.status).toBe(200)
          const { items } = (await response.json()) as { items: Array<Record<string, unknown>> }
          expect(items).toHaveLength(1)
          if (version === "10") expect(items[0]).toHaveProperty("subscriptionId", "sub-1")
          else expect(items[0]).not.toHaveProperty("subscriptionId")
        }
      }
    } finally {
      await server.dispose()
    }
  })

  it("revalidates cached first pages across a restart and serves their new continuations", async () => {
    const directory = await mkdtemp(join(tmpdir(), "podlist-read-restart-"))
    const database = join(directory, "library.sqlite")
    const paths = [
      "/api/reads/views/view-all",
      "/api/reads/views/view-recent",
      "/api/reads/subscriptions",
      "/api/reads/stats/podcasts",
      "/api/reads/stats/episodes"
    ]
    const firstPages: Array<{ etag: string; id: string }> = []
    type Page = { items: Array<{ id: string }>; continuation: string | null }
    let clock = 1_700_000_000_000
    const now = () => clock
    let server = createServer({ database, now })
    try {
      expect(
        (
          await server.request("/api/subscriptions", {
            body: {
              feedUrl: "https://feeds.example.test/new.xml"
            }
          })
        ).status
      ).toBe(200)
      for (const path of paths) {
        const response = await server.request(`${path}?pageSize=1`)
        expect(response.status).toBe(200)
        const page = (await response.json()) as Page
        expect(page.continuation).toEqual(expect.any(String))
        firstPages.push({ etag: response.headers.get("etag")!, id: page.items[0]!.id })
      }

      clock++
      const unchanged = await server.request("/api/reads/views/view-recent?pageSize=1", {
        headers: { "if-none-match": firstPages[1]!.etag }
      })
      expect(unchanged.status).toBe(304)

      await server.dispose()
      server = createServer({ database, seed: false, now })
      for (const [index, path] of paths.entries()) {
        const { etag, id } = firstPages[index]!
        const response = await server.request(`${path}?pageSize=1`, {
          headers: { "if-none-match": etag }
        })
        expect(response.status).toBe(200)
        expect(response.headers.get("etag")).not.toBe(etag)
        const page = (await response.json()) as Page
        expect(page.items[0]?.id).toBe(id)
        const next = await server.request(`${path}?pageSize=1&continuation=${page.continuation}`)
        expect(next.status).toBe(200)
        const nextPage = (await next.json()) as Page
        expect(nextPage.items).toHaveLength(1)
        expect(nextPage.items[0]?.id).not.toBe(id)
        expect(nextPage.continuation).toBeNull()
      }
    } finally {
      await server.dispose()
      await rm(directory, { recursive: true, force: true })
    }
  })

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

  it("revalidates cached chapters and returns the new list after a feed replaces the audio", async () => {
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
      expect(chFirst.headers.get("cache-control")).toBe("private, no-cache")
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
      expect(chHit.headers.get("cache-control")).toBe("private, no-cache")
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

      const refresh = await server.request("/api/subscriptions/sub-1/refresh", { method: "POST" })
      expect(refresh.status).toBe(200)
      const chAfter = await server.request("/api/episodes/ep-1/chapters", {
        headers: { "if-none-match": chEtag }
      })
      expect(chAfter.status).toBe(200)
      expect(chAfter.headers.get("etag")).not.toBe(chEtag)
      expect(await chAfter.json()).toEqual([
        expect.objectContaining({ title: "Replacement audio" })
      ])
    } finally {
      await server.dispose()
    }
  })

  it("does not tag a pull with a push committed after its snapshot", async () => {
    const op = Schema.decodeUnknownSync(Operation.Operation)({
      id: "late-star",
      deviceId: "dev-1",
      sequence: 1,
      recordedAt: 1_700_000_001_000,
      change: { _tag: "SetStar", episodeId: "ep-1", starred: true }
    })
    const sync = Layer.effect(
      SyncStore,
      Effect.gen(function* () {
        const store = yield* SyncStore
        return SyncStore.of({
          ...store,
          pull: (since, version) =>
            store
              .pull(since, version)
              .pipe(
                Effect.tap(({ cursor }) =>
                  cursor === 0 ? Effect.asVoid(store.push([op])) : Effect.void
                )
              )
        })
      })
    ).pipe(Layer.provide(SyncStore.layer))

    const path = "/api/sync/pull?since=0"
    for (const headers of [{}, { "if-none-match": '"old"' }] as const) {
      const server = createServer({ sync })
      try {
        const first = await server.request(path, { headers })
        expect(await first.json()).toMatchObject({ cursor: 0 })
        const etag = first.headers.get("etag")
        expect(etag).toBeTruthy()
        const next = await server.request(path, { headers: { "if-none-match": etag! } })
        expect(next.status).toBe(200)
        expect(await next.json()).toMatchObject({ cursor: 1 })
        expect(next.headers.get("etag")).not.toBe(etag)
      } finally {
        await server.dispose()
      }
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

  it("revalidates LastDays views and counts as an episode ages out within the same minute", async () => {
    let clock = 1_700_000_045_000
    const server = createServer({ now: () => clock, published: clock - 7 * 86_400_000 })
    try {
      const view = "/api/reads/views/view-recent"
      const counts = "/api/reads/views/counts"
      const firstView = await server.request(view)
      const firstCounts = await server.request(counts)
      expect(await firstView.json()).toMatchObject({ total: 1 })
      expect(await firstCounts.json()).toMatchObject({
        counts: expect.arrayContaining([{ id: "view-recent", count: 1 }])
      })

      const viewHeaders = { "if-none-match": firstView.headers.get("etag")! }
      const countHeaders = { "if-none-match": firstCounts.headers.get("etag")! }
      expect((await server.request(view, { headers: viewHeaders })).status).toBe(304)
      expect((await server.request(counts, { headers: countHeaders })).status).toBe(304)

      clock++
      const nextView = await server.request(view, { headers: viewHeaders })
      expect(nextView.status).toBe(200)
      expect(await nextView.json()).toMatchObject({ total: 0 })
      const nextCounts = await server.request(counts, { headers: countHeaders })
      expect(nextCounts.status).toBe(200)
      expect(await nextCounts.json()).toMatchObject({
        counts: expect.arrayContaining([{ id: "view-recent", count: 0 }])
      })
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
})
