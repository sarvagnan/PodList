import { createHash, hash, randomUUID } from "node:crypto"
import { EpisodeIdentity, Mentions } from "@podlist/domain"
import { feedSizeLimit } from "@podlist/feeds"
import { conditionalFeedHeaders } from "@podlist/feeds/polling"
import { Context, Data, Deferred, Duration, Effect, Layer, Option, Semaphore } from "effect"
import {
  FetchHttpClient,
  HttpClient,
  HttpClientRequest,
  type HttpClientResponse
} from "effect/http"
import { SqlClient } from "effect/sql"
import { type ParsedFeed, parseFeed } from "./FeedParser.ts"
import * as LibraryCursor from "./LibraryCursor.ts"
import { putRecent } from "./Recent.ts"
import { cancelBody, readBoundedText } from "./ResponseBody.ts"

// Fetching and storing podcast feeds into the Library catalogue (the shared
// subscription and episode tables). Episodes are never deleted because a feed stopped
// listing them (Q31).

/** Server-side feed storage and refresh bookkeeping. */
export const migrations = {
  "0002_feed_state": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE feed_state (
      subscription_id TEXT PRIMARY KEY,
      etag TEXT,
      last_modified TEXT,
      checked_at INTEGER,
      failures INTEGER NOT NULL DEFAULT 0,
      last_error TEXT
    )`
  }),
  "0005_website_urls": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`ALTER TABLE subscription ADD COLUMN website_url TEXT`
    yield* sql`ALTER TABLE episode ADD COLUMN website_url TEXT`
    // Re-read unchanged feeds once to fill in metadata the previous parser ignored.
    yield* sql`UPDATE feed_state SET etag = NULL, last_modified = NULL`
  }),
  "0007_feed_state_resolved_url": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`ALTER TABLE feed_state ADD COLUMN resolved_url TEXT`
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

export class FeedError extends Data.TaggedError("FeedError")<{
  readonly subscriptionId: string
  readonly message: string
  readonly forgetRedirect?: boolean
}> {}

const maxRedirects = 5
const redirectStatuses = new Set([301, 302, 303, 307, 308])
const permanentRedirectStatuses = new Set([301, 308])
const feedCacheTtlMs = 5 * 60_000
const feedCacheMaxEntries = 16
const digestMaxEntries = 1024

/** Validates that a feed or redirect address uses HTTP(S) without embedded credentials. */
const parseFeedUrl = (feedUrl: string, subscriptionId: string) =>
  Effect.try({
    try: () => {
      const url = new URL(feedUrl)
      if (!["http:", "https:"].includes(url.protocol) || url.username || url.password)
        throw new Error("Invalid feed address")
      url.hash = ""
      return url
    },
    catch: () => new FeedError({ subscriptionId, message: "Invalid feed address" })
  })

/** The same address checks and generic publisher identity for Subscribe and Podcast pages. */
const feedRequest = (url: URL, headers: Record<string, string>) =>
  HttpClientRequest.get(url.href).pipe(
    HttpClientRequest.setHeader("accept", "application/rss+xml, application/xml, text/xml"),
    HttpClientRequest.setHeader("user-agent", "PodList"),
    HttpClientRequest.setHeaders(headers)
  )

const readFeedText = (
  response: HttpClientResponse.HttpClientResponse,
  limit: number,
  subscriptionId: string
): Effect.Effect<string, FeedError> => {
  const fail = (message: string) => new FeedError({ subscriptionId, message })
  if (response.status === 206 || response.headers["content-range"] !== undefined) {
    cancelBody(response)
    return Effect.fail(fail("Incomplete feed response"))
  }
  const contentLength = Number(response.headers["content-length"])
  // The HTTP client can decompress a body whose Content-Length describes wire bytes.
  const encoding = response.headers["content-encoding"]?.toLowerCase()
  const expected =
    (!encoding || encoding === "identity") && Number.isSafeInteger(contentLength)
      ? contentLength
      : undefined
  return readBoundedText(response, limit, expected, "Feed is too large").pipe(
    Effect.mapError((error) => fail(error.message))
  )
}

interface CachedFeed {
  // An identical poll can refill this short-lived cache without parsing until previewed.
  readonly feed: ParsedFeed | string
  readonly etag: string | null
  readonly lastModified: string | null
  readonly resolvedUrl: string | null
  readonly cachedAt: number
}

interface FeedRevision {
  readonly cursor: number
  readonly episodes: number
}

// Malformed XML can produce text that doesn't round-trip through SQLite. Such
// episodes may still compare different on a second pass with the exact same body.
const roundTrips = (row: object) =>
  Object.values(row).every(
    (field: unknown) => typeof field !== "string" || (field.isWellFormed() && !field.includes("\0"))
  )

const feedDigest = (body: string, status: number) =>
  status === 200 && body.trimEnd().endsWith("</rss>") ? hash("sha256", body) : undefined

// Numeric XML references can introduce invalid characters after UTF-8 decoding.
const canTrack = (body: string, feed: ParsedFeed) =>
  !body.includes("\0") &&
  (!body.includes("&#") || (roundTrips(feed) && feed.episodes.every(roundTrips)))

const parse = (body: string, subscriptionId: string) =>
  Effect.try({
    try: () => parseFeed(body),
    catch: (e) =>
      new FeedError({ subscriptionId, message: e instanceof Error ? e.message : String(e) })
  })

export class SubscriptionNotFound extends Data.TaggedError("SubscriptionNotFound")<{
  readonly subscriptionId: string
}> {}

export type RefreshResult =
  | { readonly _tag: "NotModified" }
  | { readonly _tag: "Updated"; readonly added: number; readonly changed: number }

interface FollowResult {
  readonly subscriptionId: string
  readonly checkedAt: number | null
}

/** Preferred initial id. An Episode keeps its id even if its GUID changes. */
export const episodeId = (subscriptionId: string, guid: string) =>
  `ep_${createHash("sha256").update(`${subscriptionId}\n${guid}`).digest("hex").slice(0, 24)}`

export const feedTimeout = Duration.seconds(20)

/** Seconds of length difference that count as the audio having been replaced (Q34). */
export const audioChangeThreshold = 30

interface StoredEpisode {
  readonly id: string
  readonly guid: string
  readonly title: string
  readonly description: string
  readonly published: number
  readonly duration: number | null
  readonly audioUrl: string
  readonly artwork_url: string | null
  readonly website_url: string | null
  readonly audio_updated_at: number | null
  readonly chapters_url: string | null
  readonly chapters_fetched_at: number | null
}

export class Library extends Context.Service<
  Library,
  {
    readonly readFeed: (feedUrl: string) => Effect.Effect<ParsedFeed, FeedError>
    /** Concurrent followers share a first fetch. Only a successful fetch enters the catalogue. */
    readonly subscribe: (feedUrl: string) => Effect.Effect<string, FeedError>
    readonly pendingSubscriptions: () => ReadonlyArray<Effect.Effect<FollowResult, FeedError>>
    /** Fetches one Subscription's feed (conditionally) and stores what changed. */
    readonly refresh: (
      subscriptionId: string
    ) => Effect.Effect<RefreshResult, FeedError | SubscriptionNotFound>
    /**
     * Runs `effect` as the only check of this Subscription's feed: another check of the
     * same feed waits for it, so it can see the new check time. Other feeds don't wait.
     */
    readonly exclusive: (
      subscriptionId: string
    ) => <A, E, R>(effect: Effect.Effect<A, E, R>) => Effect.Effect<A, E, R>
    /** Stores a parsed feed for a Subscription; returns new and changed Episode counts. */
    readonly store: (
      subscriptionId: string,
      feed: ParsedFeed
    ) => Effect.Effect<{ readonly added: number; readonly changed: number }>
  }
>()("@podlist/server/Library") {
  static readonly layer = Layer.effect(
    Library,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const http = yield* HttpClient.HttpClient
      const feedCache = new Map<string, CachedFeed>()
      // Independent of the five-minute preview LRU: scheduled checks are at least 30m apart.
      const stored = new Map<string, { digest: string; revision: FeedRevision }>()

      // Capture the real cursor in the write transaction. Counting via the subscription
      // index also covers a later deletion or move of a non-latest episode.
      const revision = (id: string) =>
        sql<FeedRevision>`SELECT (SELECT max(seq) FROM catalogue_change) AS cursor,
          count(*) AS episodes FROM episode WHERE subscription_id = ${id}`.pipe(
          Effect.map(([row]) => row),
          Effect.orDie
        )

      // Only inspect this feed's rows when the body matches and the catalogue moved.
      // The same triggers cover manual edits, direct stores, and bring-over.
      // Advance to the validated cursor in the same query, even for unrelated changes.
      const revalidate = (id: string, previous: FeedRevision) =>
        sql<FeedRevision>`WITH current AS (SELECT max(seq) AS cursor FROM catalogue_change)
          SELECT cursor, ${previous.episodes} AS episodes FROM current
          WHERE cursor = ${previous.cursor} OR (
            cursor > ${previous.cursor}
            AND (SELECT seq FROM catalogue_change
                 WHERE kind = 'subscription' AND row_id = ${id}) <= ${previous.cursor}
            AND (SELECT count(*) = ${previous.episodes} AND coalesce(max(c.seq), 0) <= ${previous.cursor}
                 FROM episode e LEFT JOIN catalogue_change c ON c.kind = 'episode' AND c.row_id = e.id
                 WHERE e.subscription_id = ${id})
          )`.pipe(
          Effect.map(([row]) => row),
          Effect.orDie
        )

      const getCachedFeed = (feedUrl: string) =>
        Effect.gen(function* () {
          const entry = feedCache.get(feedUrl)
          if (entry === undefined) return undefined
          const now = Date.now()
          if (now < entry.cachedAt || now - entry.cachedAt >= feedCacheTtlMs) {
            feedCache.delete(feedUrl)
            return undefined
          }
          // Only previously parsed, successfully stored bodies are deferred.
          const feed =
            typeof entry.feed === "string" ? yield* parse(entry.feed, feedUrl) : entry.feed
          const parsed = { ...entry, feed }
          putRecent(feedCache, feedCacheMaxEntries, feedUrl, parsed)
          return parsed
        })

      const executeWithRedirects = (
        address: string,
        subscriptionId: string,
        initialHeaders: Record<string, string>
      ) =>
        Effect.gen(function* () {
          const fail = (message: string) => new FeedError({ subscriptionId, message })
          let currentUrl = yield* parseFeedUrl(address, subscriptionId)
          const initialHref = currentUrl.href
          let headers = initialHeaders
          let allPermanent = true
          let permanentUrl: string | null = null
          for (let redirects = 0; ; redirects++) {
            const response = yield* http.execute(feedRequest(currentUrl, headers)).pipe(
              Effect.provideService(FetchHttpClient.RequestInit, { redirect: "manual" }),
              Effect.mapError((e) => fail(`Fetch failed: ${e.message}`))
            )
            if (!redirectStatuses.has(response.status)) {
              return {
                response,
                permanentUrl:
                  permanentUrl !== null && permanentUrl !== initialHref ? permanentUrl : null
              }
            }
            const location = response.headers.location
            cancelBody(response)
            if (!location || redirects >= maxRedirects)
              return yield* fail("Feed redirected too many times")
            const next = yield* parseFeedUrl(new URL(location, currentUrl).href, subscriptionId)
            if (allPermanent && permanentRedirectStatuses.has(response.status)) {
              permanentUrl = next.href
            } else {
              allPermanent = false
            }
            if (next.origin !== currentUrl.origin) headers = {}
            currentUrl = next
          }
        }).pipe(
          Effect.timeout(feedTimeout),
          Effect.mapError((e) =>
            e._tag === "FeedError"
              ? e
              : new FeedError({ subscriptionId, message: `Fetch failed: ${e.message}` })
          )
        )

      const reconcile = (subscriptionId: string, feed: ParsedFeed) =>
        Effect.gen(function* () {
          yield* sql`UPDATE subscription SET
              title = ${feed.title},
              title_folded = ${Mentions.fold(feed.title)},
              author = ${feed.author},
              description = ${feed.description},
              artwork_url = ${feed.artworkUrl},
              website_url = ${feed.link}
            WHERE id = ${subscriptionId} AND (
              title IS NOT ${feed.title} OR author IS NOT ${feed.author} OR
              description IS NOT ${feed.description} OR artwork_url IS NOT ${feed.artworkUrl} OR
              website_url IS NOT ${feed.link})`

          if (feed.episodes.length === 0) {
            return { added: 0, changed: 0, unique: true }
          }

          // Load only matching episodes by guid first (indexed), then fetch lightweight
          // fallback candidates (without description) only for unmatched feed entries.
          type MutableStoredEpisode = {
            -readonly [K in keyof StoredEpisode]: StoredEpisode[K]
          }
          type StoredEpisodeMeta = Omit<StoredEpisode, "description">
          type MutableFallbackEpisode = {
            -readonly [K in keyof StoredEpisodeMeta]: StoredEpisodeMeta[K]
          } & { description?: string }

          const guidsInFeed = new Set(feed.episodes.map((e) => e.guid))
          const uniqueGuids = [...guidsInFeed]
          const byGuid = new Map<string, MutableStoredEpisode>()
          for (let offset = 0; offset < uniqueGuids.length; offset += 500) {
            const chunk = uniqueGuids.slice(offset, offset + 500)
            const rows = yield* sql<StoredEpisode>`
              SELECT id, guid, title, description, published, duration,
                audio_url AS audioUrl, artwork_url, website_url,
                audio_updated_at, chapters_url, chapters_fetched_at
              FROM episode
              WHERE subscription_id = ${subscriptionId} AND ${sql.in("guid", chunk)}`
            for (const row of rows) {
              byGuid.set(row.guid, { ...row })
            }
          }

          const unmatched = feed.episodes.filter((e) => !byGuid.has(e.guid))
          const newIds = new Map<string, string>()
          let fallbackCandidatesFor:
            | ((episode: EpisodeIdentity.EpisodeIdentity) => Iterable<MutableFallbackEpisode>)
            | undefined
          if (unmatched.length > 0) {
            // An old GUID can return while its id still belongs to a renamed Episode,
            // even one no longer in the feed. Check the primary keys in batches.
            for (let offset = 0; offset < unmatched.length; offset += 500) {
              const candidates = unmatched.slice(offset, offset + 500).map(({ guid }) => ({
                guid,
                id: episodeId(subscriptionId, guid)
              }))
              const ids = candidates.map((candidate) => candidate.id)
              const rows = yield* sql<{ id: string }>`
                SELECT id FROM episode WHERE ${sql.in("id", ids)}`
              const occupied = new Set(rows.map((row) => row.id))
              for (const { guid, id } of candidates) {
                newIds.set(guid, occupied.has(id) ? `ep_${randomUUID()}` : id)
              }
            }
            const fallbackById = new Map<string, MutableFallbackEpisode>()
            for (const [column, values] of [
              ["audio_url", [...new Set(unmatched.map((e) => e.audioUrl))]],
              ["published", [...new Set(unmatched.map((e) => e.published))]]
            ] as const) {
              for (let offset = 0; offset < values.length; offset += 500) {
                const chunk = values.slice(offset, offset + 500)
                const rows = yield* sql<StoredEpisodeMeta>`
                SELECT id, guid, title, published, duration,
                  audio_url AS audioUrl, artwork_url, website_url,
                  audio_updated_at, chapters_url, chapters_fetched_at
                FROM episode
                WHERE subscription_id = ${subscriptionId} AND ${sql.in(column, chunk)}`
                for (const row of rows) {
                  if (!guidsInFeed.has(row.guid) && !fallbackById.has(row.id)) {
                    fallbackById.set(row.id, { ...row })
                  }
                }
              }
            }
            if (fallbackById.size > 0) {
              fallbackCandidatesFor = EpisodeIdentity.indexEpisodeCandidates([
                ...fallbackById.values()
              ])
            }
          }

          const stagedByGuid = new Map<string, MutableStoredEpisode>()

          let added = 0
          let changed = 0
          const inserts: Array<Record<string, unknown>> = []
          const updates: Array<{
            readonly id: string
            readonly guid: string
            readonly title: string
            readonly textChanged: boolean
            readonly description: string
            readonly published: number
            readonly duration: number | null
            readonly audioUrl: string
            readonly artworkUrl: string | null
            readonly websiteUrl: string | null
            readonly audioUpdatedAt: number | null
            readonly chaptersUrl: string | null
            readonly chaptersFetchedAt: number | null
          }> = []

          const now = Date.now()
          for (const e of feed.episodes) {
            let existing: MutableStoredEpisode | undefined =
              stagedByGuid.get(e.guid) ?? byGuid.get(e.guid)
            if (existing === undefined && fallbackCandidatesFor !== undefined) {
              const matchedFallback = EpisodeIdentity.matchEpisode(
                e,
                fallbackCandidatesFor(e),
                guidsInFeed
              )
              if (matchedFallback !== undefined) {
                if (matchedFallback.description === undefined) {
                  const [descRow] = yield* sql<{ description: string }>`
                    SELECT description FROM episode WHERE id = ${matchedFallback.id}`
                  matchedFallback.description = descRow?.description ?? ""
                }
                existing = matchedFallback as MutableStoredEpisode
              }
            }
            if (existing === undefined) {
              added++
              const id = newIds.get(e.guid)!
              inserts.push({
                id,
                subscription_id: subscriptionId,
                guid: e.guid,
                title: e.title,
                title_folded: Mentions.fold(e.title),
                description_folded: Mentions.fold(e.description),
                description: e.description,
                published: e.published,
                duration: e.duration,
                audio_url: e.audioUrl,
                artwork_url: e.artworkUrl,
                website_url: e.link,
                chapters_url: e.chaptersUrl
              })
              stagedByGuid.set(e.guid, {
                id,
                guid: e.guid,
                title: e.title,
                description: e.description,
                published: e.published,
                duration: e.duration,
                audioUrl: e.audioUrl,
                artwork_url: e.artworkUrl,
                website_url: e.link,
                audio_updated_at: null,
                chapters_url: e.chaptersUrl,
                chapters_fetched_at: null
              })
              continue
            }
            const same =
              existing.guid === e.guid &&
              existing.title === e.title &&
              existing.description === e.description &&
              existing.published === e.published &&
              existing.duration === e.duration &&
              existing.audioUrl === e.audioUrl &&
              existing.artwork_url === e.artworkUrl &&
              existing.website_url === e.link &&
              existing.chapters_url === e.chaptersUrl
            if (same) continue
            changed++
            // A different-length file means the audio itself was replaced (Q34).
            const audioReplaced =
              existing.duration !== null &&
              e.duration !== null &&
              Math.abs(existing.duration - e.duration) > audioChangeThreshold
            const nextAudioUpdatedAt = audioReplaced ? now : existing.audio_updated_at
            const nextChaptersFetchedAt =
              audioReplaced || existing.chapters_url !== e.chaptersUrl
                ? null
                : existing.chapters_fetched_at
            updates.push({
              id: existing.id,
              guid: e.guid,
              title: e.title,
              textChanged: existing.title !== e.title || existing.description !== e.description,
              description: e.description,
              published: e.published,
              duration: e.duration,
              audioUrl: e.audioUrl,
              artworkUrl: e.artworkUrl,
              websiteUrl: e.link,
              audioUpdatedAt: nextAudioUpdatedAt,
              chaptersUrl: e.chaptersUrl,
              chaptersFetchedAt: nextChaptersFetchedAt
            })
            // Mutate in place so subsequent items in this feed see the claimed guid/fields.
            existing.guid = e.guid
            existing.title = e.title
            existing.description = e.description
            existing.published = e.published
            existing.duration = e.duration
            existing.audioUrl = e.audioUrl
            existing.artwork_url = e.artworkUrl
            existing.website_url = e.link
            existing.audio_updated_at = nextAudioUpdatedAt
            existing.chapters_url = e.chaptersUrl
            existing.chapters_fetched_at = nextChaptersFetchedAt
            stagedByGuid.set(e.guid, existing)
          }

          for (let offset = 0; offset < inserts.length; offset += 128) {
            const [first, ...rest] = inserts.slice(offset, offset + 128)
            if (first !== undefined) {
              yield* sql`INSERT INTO episode ${sql.insert([first, ...rest])}`
            }
          }

          for (const u of updates) {
            // Mentioning either folded column in UPDATE triggers an FTS rebuild for the row.
            const text = u.textChanged
              ? sql`title = ${u.title}, title_folded = ${Mentions.fold(u.title)},
                    description = ${u.description}, description_folded = ${Mentions.fold(u.description)},`
              : sql``
            yield* sql`UPDATE episode SET
                  ${text}
                  guid = ${u.guid},
                  published = ${u.published},
                  duration = ${u.duration},
                  audio_url = ${u.audioUrl},
                  artwork_url = ${u.artworkUrl},
                  website_url = ${u.websiteUrl},
                  audio_updated_at = ${u.audioUpdatedAt},
                  chapters_url = ${u.chaptersUrl},
                  chapters_fetched_at = ${u.chaptersFetchedAt}
                WHERE id = ${u.id}`
          }

          return { added, changed, unique: uniqueGuids.length === feed.episodes.length }
        })

      const persist = (subscriptionId: string, feed: ParsedFeed, track = false) =>
        Effect.gen(function* () {
          const { added, changed, unique } = yield* reconcile(subscriptionId, feed)
          // Conflicting duplicate GUIDs can replay real changes on every check.
          // Capture the revision inside this transaction so a later writer can't be missed.
          const snapshot = track && unique ? yield* revision(subscriptionId) : undefined
          return { counts: { added, changed }, snapshot }
        }).pipe(
          sql.withTransaction,
          Effect.tap(({ counts: { added, changed } }) =>
            added > 0 || changed > 0 ? Effect.sync(() => LibraryCursor.notify(sql)) : Effect.void
          ),
          Effect.orDie
        )

      const store = (subscriptionId: string, feed: ParsedFeed) =>
        Effect.map(persist(subscriptionId, feed), ({ counts }) => counts)

      const storeResponse = (id: string, body: string, digest: string | undefined) =>
        Effect.gen(function* () {
          const previous = stored.get(id)
          if (previous && previous.digest === digest) {
            const snapshot = yield* revalidate(id, previous.revision)
            if (snapshot) return { feed: body, counts: { added: 0, changed: 0 }, snapshot }
          }

          const feed = yield* parse(body, id)
          const track = digest !== undefined && canTrack(body, feed)
          const result = yield* persist(id, feed, track)
          return { feed, ...result }
        })

      const preview = (feedUrl: string, track = false) =>
        Effect.gen(function* () {
          const cached = yield* getCachedFeed(feedUrl)
          if (cached !== undefined) return { ...cached, digest: undefined }
          const fail = (message: string) => new FeedError({ subscriptionId: feedUrl, message })
          const { response, permanentUrl } = yield* executeWithRedirects(feedUrl, feedUrl, {})
          if (response.status < 200 || response.status >= 300) {
            cancelBody(response)
            return yield* fail(`Feed answered HTTP ${response.status}`)
          }
          const body = yield* readFeedText(response, feedSizeLimit, feedUrl)
          const feed = yield* parse(body, feedUrl)
          const entry = {
            feed,
            etag: response.headers.etag ?? null,
            lastModified: response.headers["last-modified"] ?? null,
            resolvedUrl: permanentUrl,
            cachedAt: Date.now()
          }
          putRecent(feedCache, feedCacheMaxEntries, feedUrl, entry)
          const digest =
            track && canTrack(body, feed) ? feedDigest(body, response.status) : undefined
          return { ...entry, digest }
        })

      const readFeed = (feedUrl: string) => Effect.map(preview(feedUrl), ({ feed }) => feed)

      const remember = (
        subscriptionId: string,
        etag: string | null,
        lastModified: string | null,
        resolvedUrl: string | null,
        now: number
      ) =>
        sql`INSERT INTO feed_state ${sql.insert({
          subscription_id: subscriptionId,
          etag,
          last_modified: lastModified,
          resolved_url: resolvedUrl,
          checked_at: now,
          failures: 0,
          last_error: null
        })} ON CONFLICT (subscription_id) DO UPDATE SET
                etag = excluded.etag, last_modified = excluded.last_modified,
                resolved_url = excluded.resolved_url,
                checked_at = excluded.checked_at, failures = 0, last_error = NULL`.pipe(
          Effect.orDie
        )

      const follow = (feedUrl: string) =>
        Effect.gen(function* () {
          // A previously followed podcast already has a Back Catalogue. A single
          // Episode brought in from a preview still needs its first full fetch.
          const reactivate = sql<{ id: string }>`UPDATE subscription SET unsubscribed_at = NULL
            WHERE feed_url = ${feedUrl} AND (unsubscribed_at IS NULL OR EXISTS (
              SELECT 1 FROM feed_state WHERE subscription_id = subscription.id
            )) RETURNING id`.pipe(Effect.orDie)
          const [known] = yield* reactivate
          if (known) return { subscriptionId: known.id, checkedAt: null }

          const topLevel = Option.isNone(yield* Effect.serviceOption(sql.transactionService))
          const { feed, etag, lastModified, resolvedUrl, digest } = yield* preview(
            feedUrl,
            topLevel
          )
          const result = yield* Effect.gen(function* () {
            // Bring-over or another writer may have supplied the identity during the fetch.
            const [existing] = yield* reactivate
            if (existing)
              return { subscriptionId: existing.id, checkedAt: null, snapshot: undefined }
            const checkedAt = Date.now()
            const [row] = yield* sql<{ id: string }>`INSERT INTO subscription ${sql.insert({
              id: `sub_${randomUUID()}`,
              feed_url: feedUrl,
              title: feed.title,
              title_folded: Mentions.fold(feed.title),
              subscribed_at: checkedAt
            })} ON CONFLICT (feed_url) DO UPDATE SET unsubscribed_at = NULL RETURNING id`
            if (!row) return yield* Effect.die(new Error("Subscription was not stored"))
            const { unique } = yield* reconcile(row.id, feed)
            yield* remember(row.id, etag, lastModified, resolvedUrl, checkedAt)
            const snapshot = digest !== undefined && unique ? yield* revision(row.id) : undefined
            return { subscriptionId: row.id, checkedAt, snapshot }
          }).pipe(sql.withTransaction, Effect.orDie)
          if (digest !== undefined && result.snapshot !== undefined) {
            putRecent(stored, digestMaxEntries, result.subscriptionId, {
              digest,
              revision: result.snapshot
            })
          }
          return result
        })

      const pending = new Map<string, Deferred.Deferred<FollowResult, FeedError>>()
      const pendingSubscriptions = () => Array.from(pending.values(), (d) => Deferred.await(d))
      const subscribe = (feedUrl: string) =>
        Effect.uninterruptibleMask((restore) => {
          const current = pending.get(feedUrl)
          if (current) return restore(Deferred.await(current))
          const result = Deferred.makeUnsafe<FollowResult, FeedError>()
          pending.set(feedUrl, result)
          return restore(follow(feedUrl)).pipe(
            Effect.onExit((exit) => {
              pending.delete(feedUrl)
              return Deferred.done(result, exit)
            })
          )
        }).pipe(Effect.map(({ subscriptionId }) => subscriptionId))

      const refresh = (subscriptionId: string) =>
        Effect.gen(function* () {
          const [subscription] = yield* sql<{ feed_url: string }>`
            SELECT feed_url FROM subscription WHERE id = ${subscriptionId}`.pipe(Effect.orDie)
          if (subscription === undefined) return yield* new SubscriptionNotFound({ subscriptionId })
          const [state] = yield* sql<{
            etag: string | null
            last_modified: string | null
            resolved_url: string | null
          }>`
            SELECT etag, last_modified, resolved_url FROM feed_state WHERE subscription_id = ${subscriptionId}`.pipe(
            Effect.orDie
          )

          const targetUrl = state?.resolved_url ?? subscription.feed_url
          const conditional = conditionalFeedHeaders(
            state && { etag: state.etag, lastModified: state.last_modified }
          )
          const { response, permanentUrl } = yield* executeWithRedirects(
            targetUrl,
            subscriptionId,
            conditional
          )
          const nextResolvedUrl =
            permanentUrl !== null
              ? permanentUrl === subscription.feed_url
                ? null
                : permanentUrl
              : (state?.resolved_url ?? null)
          const now = Date.now()

          if (response.status === 304) {
            cancelBody(response)
            const nextEtag = response.headers.etag ?? state?.etag ?? null
            const nextLastModified =
              response.headers["last-modified"] ?? state?.last_modified ?? null
            yield* remember(subscriptionId, nextEtag, nextLastModified, nextResolvedUrl, now)
            return { _tag: "NotModified" } as const
          }
          if (response.status < 200 || response.status >= 300) {
            cancelBody(response)
            return yield* new FeedError({
              subscriptionId,
              message: `Feed answered HTTP ${response.status}`,
              // Retry at the canonical address on the next due check after a definitive loss.
              forgetRedirect:
                state?.resolved_url != null && (response.status === 404 || response.status === 410)
            })
          }
          const body = yield* readFeedText(response, feedSizeLimit, subscriptionId)
          // A caller's transaction may still roll back. Publish neither cache in that case.
          const topLevel = Option.isNone(yield* Effect.serviceOption(sql.transactionService))
          const digest = topLevel ? feedDigest(body, response.status) : undefined
          const { feed, counts, snapshot } = yield* storeResponse(subscriptionId, body, digest)
          const etag = response.headers.etag ?? null
          const lastModified = response.headers["last-modified"] ?? null
          yield* remember(subscriptionId, etag, lastModified, nextResolvedUrl, now)
          if (!topLevel) return { _tag: "Updated", ...counts } as const
          if (digest !== undefined && snapshot !== undefined) {
            putRecent(stored, digestMaxEntries, subscriptionId, { digest, revision: snapshot })
          }
          putRecent(feedCache, feedCacheMaxEntries, subscription.feed_url, {
            feed,
            etag,
            lastModified,
            resolvedUrl: nextResolvedUrl,
            cachedAt: now
          })
          return { _tag: "Updated", ...counts } as const
        }).pipe(
          Effect.tapError((e) => {
            if (e._tag === "SubscriptionNotFound") return Effect.void
            const forgetRedirect = e.forgetRedirect === true ? 1 : 0
            return sql`INSERT INTO feed_state ${sql.insert({
              subscription_id: subscriptionId,
              checked_at: Date.now(),
              failures: 1,
              last_error: e.message
            })} ON CONFLICT (subscription_id) DO UPDATE SET
                checked_at = excluded.checked_at,
                failures = feed_state.failures + 1,
                last_error = excluded.last_error,
                resolved_url = CASE WHEN ${forgetRedirect} THEN NULL ELSE feed_state.resolved_url END,
                etag = CASE WHEN ${forgetRedirect} THEN NULL ELSE feed_state.etag END,
                last_modified = CASE WHEN ${forgetRedirect} THEN NULL ELSE feed_state.last_modified END`.pipe(
              Effect.orDie
            )
          })
        )

      const locks = new Map<string, Semaphore.Semaphore>()
      const exclusive =
        (subscriptionId: string) =>
        <A, E, R>(effect: Effect.Effect<A, E, R>) =>
          Effect.suspend(() => {
            let lock = locks.get(subscriptionId)
            if (lock === undefined) {
              lock = Semaphore.makeUnsafe(1)
              locks.set(subscriptionId, lock)
            }
            return lock.withPermits(1)(effect)
          })

      return Library.of({ readFeed, subscribe, pendingSubscriptions, refresh, exclusive, store })
    })
  )
}
