import { describe, expect, it } from "@effect/vitest"
import { backoffMillis, feedPollDecision } from "@podlist/feeds/polling"
import { type FeedRead, publisherFeeds } from "@podlist/feeds/publisher"
import { Effect, Layer } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import directory from "../../../domain/protocol/directory-search.json" with { type: "json" }
import identity from "../../../domain/protocol/episode-identity.json" with { type: "json" }
import polling from "../../../domain/protocol/feed-polling.json" with { type: "json" }
import * as LocalDb from "../platform/LocalDb.ts"
import { makeStandaloneLibrary } from "./StandaloneLibrary.ts"

const feedUrl = "https://example.com/feed"
const memory = LocalDb.layerMemoryStandalone.pipe(Layer.provideMerge(Reactivity.layer))
const episode = (guid: string) => ({
  guid,
  title: guid,
  description: "",
  published: 0,
  duration: 60,
  audioUrl: `https://example.com/${guid}.mp3`,
  link: null,
  artworkUrl: null,
  chaptersUrl: null
})
const feed = (guids: string[]): FeedRead => ({
  kind: "updated",
  feed: {
    title: "Test podcast",
    author: null,
    description: null,
    artworkUrl: null,
    link: "https://example.com",
    episodes: guids.map(episode)
  },
  validators: { etag: '"tag"', lastModified: null }
})
const unexpectedFetch = () => Promise.reject(new Error("Unexpected network request"))

describe("Standalone Library", () => {
  it.effect("keeps a preview transient and retains single-Episode identity on Subscribe", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const publisher = {
        ...publisherFeeds(unexpectedFetch),
        read: async () => feed(["first", "second"])
      }
      const library = yield* makeStandaloneLibrary(publisher)
      expect((yield* library.readPodcast(feedUrl)).episodes).toHaveLength(2)
      expect(yield* sql`SELECT * FROM subscription`).toEqual([])
      const id = yield* library.bringEpisode(feedUrl, "first")
      const [row] = yield* sql<{
        unsubscribed_at: number | null
      }>`SELECT unsubscribed_at FROM subscription`
      expect(row?.unsubscribed_at).not.toBeNull()
      expect(yield* sql`SELECT id, guid FROM episode`).toEqual([{ id, guid: "first" }])

      const sub = yield* library.subscribe(feedUrl)
      expect(sub.unsubscribedAt).toBeNull()
      expect(yield* library.bringEpisode(feedUrl, "first")).toBe(id)
      expect(yield* sql`SELECT guid FROM episode ORDER BY guid`).toEqual([
        { guid: "first" },
        { guid: "second" }
      ])
      yield* library.unsubscribe(sub.id)
      expect(yield* library.bringEpisode(feedUrl, "first")).toBe(id)
    }).pipe(Effect.provide(memory))
  )

  it.effect("reuses validators and respects persisted failure backoff after restart", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const interval = 30 * 60_000
      let time = 0
      let attempts = 0
      const publisher: ReturnType<typeof publisherFeeds> = {
        ...publisherFeeds(unexpectedFetch),
        read: async (_url, validators) => {
          attempts++
          if (attempts === 1) return feed(["first"])
          expect(validators?.etag).toBe('"tag"')
          if (attempts < 4) throw new Error("Feed unavailable")
          return { kind: "notModified" }
        }
      }
      const first = yield* makeStandaloneLibrary(publisher, () => time)
      yield* first.subscribe(feedUrl)
      expect((yield* first.refresh({ automatic: true })).checked).toBe(0)
      time = interval
      expect((yield* first.refresh({ automatic: true })).failed).toBe(1)
      time = interval * 2
      expect((yield* first.refresh({ automatic: true })).failed).toBe(1)

      const restarted = yield* makeStandaloneLibrary(publisher, () => time)
      time = interval * 3
      expect((yield* restarted.refresh({ automatic: true })).checked).toBe(0)
      expect(attempts).toBe(3)
      expect((yield* restarted.refresh()).notModified).toBe(1)
      expect(yield* sql`SELECT failures, etag FROM feed_state`).toEqual([
        { failures: 0, etag: '"tag"' }
      ])
    }).pipe(Effect.provide(memory))
  )
})

it.effect("preserves Episode ids across the shared publisher feed snapshots", () =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    let xml = identity.poll.first
    const library = yield* makeStandaloneLibrary(publisherFeeds(async () => new Response(xml)))
    yield* library.subscribe(feedUrl)
    const rows = sql<{ id: string; guid: string }>`SELECT id,guid FROM episode`
    const before = yield* rows
    xml = identity.poll.next
    yield* library.refresh()
    const after = yield* rows
    for (const match of identity.poll.matches) {
      const id = after.find((e) => e.guid === match.guid)?.id
      expect(id).toBeDefined()
      expect(before.find((e) => e.id === id)?.guid ?? null).toBe(match.previous)
    }
  }).pipe(Effect.provide(memory))
)

it.effect("replays the shared Standalone polling schedule and request validators", () =>
  Effect.gen(function* () {
    let now = 0
    let response = new Response()
    const requests: Record<string, string>[] = []
    const publisher = publisherFeeds(async (_url, init) => {
      requests.push(Object.fromEntries(new Headers(init.headers)))
      return response
    })
    const library = yield* makeStandaloneLibrary(publisher, () => now)
    const sql = yield* SqlClient.SqlClient
    for (const [i, step] of polling.standalone.entries()) {
      now = step.now
      requests.length = 0
      const headers = new Headers()
      if (step.etag) headers.set("etag", step.etag)
      if (step.lastModified) headers.set("last-modified", step.lastModified)
      response = new Response(
        step.status === 304 ? null : "<rss><channel><title>Show</title></channel></rss>",
        { status: step.status, headers }
      )
      if (i === 0) yield* library.subscribe(feedUrl)
      else yield* library.refresh({ automatic: step.automatic })
      expect(requests.length).toBe(step.due ? 1 : 0)
      if (step.due)
        expect(
          Object.fromEntries(Object.entries(requests[0] ?? {}).filter(([k]) => k.startsWith("if-")))
        ).toEqual(step.headers)
      const [state] = yield* sql<{
        checkedAt: number
        failures: number
        etag: string | null
        lastModified: string | null
      }>`SELECT checked_at AS checkedAt, failures,etag,last_modified AS lastModified FROM feed_state`
      if (!state) throw new Error("Missing feed state")
      expect({
        ...state,
        backoff: backoffMillis(state.failures),
        nextCheckAt: feedPollDecision({ ...state, now }).nextCheckAt
      }).toEqual(step.expected)
    }
  }).pipe(Effect.provide(memory))
)

for (const vector of directory.cases) {
  it.effect(vector.name, () =>
    Effect.gen(function* () {
      const publisher = publisherFeeds(async () => Response.json(vector.response))
      const library = yield* makeStandaloneLibrary(publisher)
      expect(yield* library.search("podcasts")).toEqual(vector.standalone)
    }).pipe(Effect.provide(memory))
  )
}

it.effect("a refresh keeps a Chapters answer for the same audio and clears it otherwise", () =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    let current = { ...episode("first"), chaptersUrl: null as string | null }
    const publisher = {
      ...publisherFeeds(unexpectedFetch),
      read: async (): Promise<FeedRead> => {
        const read = feed([])
        return read.kind === "updated"
          ? { ...read, feed: { ...read.feed, episodes: [current] } }
          : read
      }
    }
    const library = yield* makeStandaloneLibrary(publisher)
    yield* library.subscribe(feedUrl)
    const answer = sql`UPDATE episode SET chapters = '[]', chapters_fetched_at = 1`
    const fetched = sql<{ chapters_fetched_at: number | null }>`
      SELECT chapters_fetched_at FROM episode`.pipe(Effect.map(([row]) => row!.chapters_fetched_at))
    const after = (next: typeof current) =>
      Effect.gen(function* () {
        yield* answer
        current = next
        yield* library.refresh()
        return yield* fetched
      })

    expect(yield* after({ ...current, title: "Renamed" })).toBe(1)
    expect(yield* after({ ...current, duration: 80 })).toBe(1)
    expect(yield* after({ ...current, duration: 200 })).toBeNull()
    expect(yield* after({ ...current, audioUrl: "https://example.com/new.mp3" })).toBeNull()
    expect(
      yield* after({ ...current, chaptersUrl: "https://example.com/chapters.json" })
    ).toBeNull()
  }).pipe(Effect.provide(memory))
)
