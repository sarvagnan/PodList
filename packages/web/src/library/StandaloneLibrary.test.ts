import { describe, expect, it } from "@effect/vitest"
import { backoffMillis, feedPollDecision } from "@podlist/feeds/polling"
import { type FeedRead, publisherFeeds } from "@podlist/feeds/publisher"
import { Operation, PlaybackSettings, State, StateStore, Units } from "@podlist/domain"
import { Effect, Fiber, Layer, Schema } from "effect"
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
const change = Schema.decodeUnknownSync(Operation.Change)
const playbackDefaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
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
      expect((yield* first.refresh()).checked).toBe(0)
      time = interval
      expect((yield* first.refresh()).failed).toBe(1)
      time = interval * 2
      expect((yield* first.refresh()).failed).toBe(1)

      // The backoff survives a restart, and Refresh Now obeys it too.
      const restarted = yield* makeStandaloneLibrary(publisher, () => time)
      time = interval * 3
      expect(yield* restarted.refresh()).toMatchObject({
        checked: 0,
        skipped: [{ checkedAt: interval * 2 }]
      })
      expect(attempts).toBe(3)
      time = interval * 4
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
    let now = 0
    const library = yield* makeStandaloneLibrary(
      publisherFeeds(async () => new Response(xml)),
      () => now
    )
    yield* library.subscribe(feedUrl)
    const rows = sql<{ id: string; guid: string }>`SELECT id,guid FROM episode`
    const before = yield* rows
    xml = identity.poll.next
    now = 30 * 60_000
    yield* library.refresh()
    const after = yield* rows
    for (const match of identity.poll.matches) {
      const id = after.find((e) => e.guid === match.guid)?.id
      expect(id).toBeDefined()
      expect(before.find((e) => e.id === id)?.guid ?? null).toBe(match.previous)
    }
  }).pipe(Effect.provide(memory))
)

/** The synced setting, as sync stores it in the local State tables. */
const setFeedRefreshMinutes = (minutes: number) =>
  Effect.gen(function* () {
    const before = yield* StateStore.ensure(playbackDefaults)
    yield* StateStore.save(
      before,
      State.apply(before, change({ _tag: "SetFeedRefreshInterval", minutes }), {
        at: Units.EpochMillis.make(0)
      })
    )
  })

it.effect("replays the shared polling steps and request validators", () =>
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
    let interval = polling.defaultMinutes
    for (const step of polling.steps) {
      now = step.now
      if (step.intervalMinutes !== interval) {
        interval = step.intervalMinutes
        yield* setFeedRefreshMinutes(interval)
      }
      requests.length = 0
      const headers = new Headers()
      if (step.etag) headers.set("etag", step.etag)
      if (step.lastModified) headers.set("last-modified", step.lastModified)
      response = new Response(
        step.status === 304 ? null : "<rss><channel><title>Show</title></channel></rss>",
        { status: step.status, headers }
      )
      // Scheduled checks and Refresh Now run the same rule.
      if (step.trigger === "subscribe") yield* library.subscribe(feedUrl)
      else yield* library.refresh().pipe(Effect.ignore)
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
        nextCheckAt: feedPollDecision({
          ...state,
          now,
          intervalMillis: step.intervalMinutes * 60_000
        }).nextCheckAt
      }).toEqual(step.expected)
    }
  }).pipe(Effect.provide(memory))
)

it.each(polling.decisions)("polling decision: $name", (decision) => {
  expect(
    feedPollDecision({ ...decision, intervalMillis: decision.intervalMinutes * 60_000 })
  ).toEqual({ due: decision.due, nextCheckAt: decision.nextCheckAt })
})

it.effect("one podcast's Refresh Now says when a feed that isn't due was last checked", () =>
  Effect.gen(function* () {
    let now = 0
    let reads = 0
    const publisher = {
      ...publisherFeeds(unexpectedFetch),
      read: async () => {
        reads++
        return feed(["first"])
      }
    }
    const library = yield* makeStandaloneLibrary(publisher, () => now)
    yield* setFeedRefreshMinutes(1440)
    // A new Subscription's first fetch happens whatever the interval.
    const sub = yield* library.subscribe(feedUrl)
    expect(reads).toBe(1)
    now = 23 * 60 * 60_000
    expect(yield* library.refresh({ subscriptionId: sub.id })).toEqual({
      checked: 0,
      updated: 0,
      notModified: 0,
      failed: 0,
      skipped: [{ subscriptionId: sub.id, checkedAt: 0 }]
    })
    expect(reads).toBe(1)
    now = 24 * 60 * 60_000
    expect((yield* library.refresh({ subscriptionId: sub.id })).updated).toBe(1)
    expect(reads).toBe(2)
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
    let now = 0
    const library = yield* makeStandaloneLibrary(publisher, () => now)
    yield* library.subscribe(feedUrl)
    const answer = sql`UPDATE episode SET chapters = '[]', chapters_fetched_at = 1`
    const fetched = sql<{ chapters_fetched_at: number | null }>`
      SELECT chapters_fetched_at FROM episode`.pipe(Effect.map(([row]) => row!.chapters_fetched_at))
    const after = (next: typeof current) =>
      Effect.gen(function* () {
        yield* answer
        current = next
        now += 30 * 60_000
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

describe("Standalone Library feed read cache", () => {
  it.effect("bypasses the feed cache on explicit refresh and updates cached data", () =>
    Effect.gen(function* () {
      let now = 0
      let reads = 0
      let guids = ["first"]
      const publisher = {
        ...publisherFeeds(unexpectedFetch),
        read: async () => {
          reads++
          return feed(guids)
        }
      }
      const library = yield* makeStandaloneLibrary(publisher, () => now)
      const sub = yield* library.subscribe(feedUrl)
      expect(reads).toBe(1)

      // Within the 5 min window, readPodcast hits cache.
      expect((yield* library.readPodcast(feedUrl)).episodes.map((e) => e.guid)).toEqual(["first"])
      expect(reads).toBe(1)

      // Explicit refresh after interval bypasses cache even if cache was recently populated.
      now = 30 * 60_000
      yield* library.readPodcast(feedUrl)
      expect(reads).toBe(2)

      guids = ["first", "second"]
      const refreshed = yield* library.refresh({ subscriptionId: sub.id })
      expect(refreshed.updated).toBe(1)
      expect(reads).toBe(3)

      // Subsequent readPodcast sees the refreshed feed from cache without re-downloading.
      expect((yield* library.readPodcast(feedUrl)).episodes.map((e) => e.guid)).toEqual([
        "first",
        "second"
      ])
      expect(reads).toBe(3)
    }).pipe(Effect.provide(memory))
  )

  it.effect("keeps newer Episode data and saves the check time of a superseded refresh", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      let now = 0
      let releaseRefresh!: () => void
      const refreshStarted = new Promise<void>((resolve) => {
        // resolved when refresh invokes publisher.read
        releaseRefresh = resolve
      })
      let allowRefreshToFinish!: () => void
      const refreshGate = new Promise<void>((resolve) => {
        allowRefreshToFinish = resolve
      })
      let call = 0
      const publisher = {
        ...publisherFeeds(unexpectedFetch),
        read: async (): Promise<FeedRead> => {
          call++
          if (call === 1) {
            return feed(["ep-1"])
          }
          if (call === 2) {
            // Slow refresh response with stale title for ep-2
            releaseRefresh()
            await refreshGate
            const stale = feed(["ep-1", "ep-2"])
            if (stale.kind === "updated") {
              return {
                ...stale,
                feed: {
                  ...stale.feed,
                  episodes: stale.feed.episodes.map((e) =>
                    e.guid === "ep-2" ? { ...e, title: "Stale From Refresh" } : e
                  )
                }
              }
            }
            return stale
          }
          // Newer bringEpisode response with fresh title for ep-2
          const fresh = feed(["ep-1", "ep-2"])
          if (fresh.kind === "updated") {
            return {
              ...fresh,
              feed: {
                ...fresh.feed,
                episodes: fresh.feed.episodes.map((e) =>
                  e.guid === "ep-2" ? { ...e, title: "Fresh From BringEpisode" } : e
                )
              }
            }
          }
          return fresh
        }
      }
      const library = yield* makeStandaloneLibrary(publisher, () => now)
      const sub = yield* library.subscribe(feedUrl)

      // Advance past both poll interval and feed cache TTL so refresh & bringEpisode both fetch.
      now = 60 * 60_000
      const refreshFiber = yield* library.refresh({ subscriptionId: sub.id }).pipe(Effect.forkChild)
      yield* Effect.promise(() => refreshStarted)

      // While refresh is in flight, bringEpisode fetches and stores newer metadata for ep-2.
      yield* library.bringEpisode(feedUrl, "ep-2")
      allowRefreshToFinish()
      const refresh = yield* Fiber.join(refreshFiber)
      expect(refresh).toMatchObject({ checked: 1, notModified: 1 })
      const next = yield* library.refresh({ subscriptionId: sub.id })
      expect(next.skipped).toEqual([{ subscriptionId: sub.id, checkedAt: now }])
      expect(call).toBe(3)

      const [row] = yield* sql<{ title: string }>`
        SELECT title FROM episode WHERE guid = 'ep-2'`
      expect(row?.title).toBe("Fresh From BringEpisode")
    }).pipe(Effect.provide(memory))
  )
})
