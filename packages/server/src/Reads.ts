import { createHash, createHmac, randomBytes, timingSafeEqual } from "node:crypto"
import { Reads as Api } from "@podlist/api"
import {
  ArtworkRules,
  type PlaybackSettings,
  StateStore,
  Units,
  View,
  ViewQuery
} from "@podlist/domain"
import { Context, Effect, Layer, Option, Schema } from "effect"
import { SqlClient } from "effect/sql"
import * as LibraryCursor from "./LibraryCursor.ts"

export const ReadTime = Context.Reference<() => number>("@podlist/server/ReadTime", {
  defaultValue: () => Date.now
})

/** The cursors clients are told (see LibraryCursor). */
export const cursors = LibraryCursor.announced

const ViewJson = Schema.fromJsonString(View.View)
const decodeViewJson = Schema.decodeSync(ViewJson)
const decodeViewInput = Schema.decodeUnknownEffect(Api.ViewInput)
const serverCompileOptions: ViewQuery.CompileOptions = { useFts5: true }

interface Paging {
  readonly pageSize?: number
  readonly continuation?: string
}
interface Token {
  readonly key: string
  readonly offset: number
  readonly now: number
  readonly state: number
  readonly library: number
}
interface EpisodeRow {
  id: string
  title: string
  podcast: string
  published: number
  duration: number | null
  artwork_url: string | null
  podcast_artwork_url: string | null
  played_at: number | null
  starred: number
}
const summary = (r: Omit<EpisodeRow, "published" | "played_at" | "starred">) => ({
  id: r.id,
  title: r.title,
  podcast: r.podcast,
  duration: r.duration,
  artworkUrl: ArtworkRules.resolveLevels(null, r.artwork_url, r.podcast_artwork_url).artwork
})
const viewEpisode = (r: EpisodeRow & { subscription_id: string }, includeSubscriptionId: boolean) =>
  new Api.ViewEpisode({
    ...summary(r),
    ...(includeSubscriptionId ? { subscriptionId: r.subscription_id } : {}),
    published: r.published,
    played: r.played_at !== null,
    starred: r.starred === 1
  })

// Read both ends of the episode index with explicit limits. When all
// episodes belong to one show, SQLite can count the whole index and match plays
// by episode ID alone. The join still excludes state for missing episodes.
// If retained plays outnumber the page's episodes, probe by episode instead.
// With multiple shows, grouping plays costs an extra table lookup and sort,
// so switch to probes sooner (the measured crossover is about one third).
const subscriptionsListQuery = `WITH page AS (
  SELECT id FROM subscription WHERE unsubscribed_at IS NULL
  ORDER BY title COLLATE NOCASE, id LIMIT ? OFFSET ?
), only_show AS MATERIALIZED (
  SELECT id FROM (SELECT subscription_id AS id FROM episode ORDER BY subscription_id LIMIT 1)
  WHERE id = (SELECT subscription_id FROM episode ORDER BY subscription_id DESC LIMIT 1)
), counts AS MATERIALIZED (
  SELECT p.id, CASE WHEN p.id = (SELECT id FROM only_show)
    THEN (SELECT count(*) FROM episode)
    ELSE (SELECT count(*) FROM episode WHERE subscription_id = p.id)
  END AS episodes
  FROM page p
), sparse_played AS MATERIALIZED (
  SELECT e.subscription_id, count(*) AS played
  FROM episode_state st INDEXED BY episode_state_played
  CROSS JOIN episode e ON e.id = st.episode_id
  WHERE st.played_at IS NOT NULL
  GROUP BY e.subscription_id
)
SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  c.episodes, c.episodes - CASE
    WHEN c.episodes = 0 THEN 0
    WHEN EXISTS (
      SELECT 1 FROM episode_state INDEXED BY episode_state_played
      WHERE played_at IS NOT NULL LIMIT 1 OFFSET (
        SELECT coalesce(sum(episodes), 0) /
          CASE WHEN EXISTS (SELECT 1 FROM only_show) THEN 1 ELSE 3 END
        FROM counts
      )
    ) THEN (
      SELECT count(*) FROM episode e
      CROSS JOIN episode_state st INDEXED BY episode_state_played ON st.episode_id = e.id
      WHERE e.subscription_id = s.id AND st.played_at IS NOT NULL
    )
    WHEN c.id = (SELECT id FROM only_show) THEN (
      SELECT count(*) FROM episode_state st INDEXED BY episode_state_played
      CROSS JOIN episode e ON e.id = st.episode_id
      WHERE st.played_at IS NOT NULL
    )
    ELSE coalesce((SELECT played FROM sparse_played WHERE subscription_id = s.id), 0)
  END AS unplayed
FROM counts c JOIN subscription s ON s.id = c.id
ORDER BY s.title COLLATE NOCASE, s.id`

/** Point lookup for a single subscription: scans only that subscription's episodes. */
const singleSubscriptionQuery = `SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  (SELECT count(*) FROM episode e WHERE e.subscription_id = s.id) AS episodes,
  (SELECT count(*) - count(st.played_at) FROM episode e
    LEFT JOIN episode_state st ON st.episode_id = e.id
    WHERE e.subscription_id = s.id) AS unplayed
FROM subscription s
WHERE s.id = ?`

type SubscriptionRow = Omit<
  Api.SubscriptionDetail,
  "playbackSettings" | "speed" | "customSettings" | "subscribed"
> & {
  playbackSettings: string
  subscribed: number
}
const subscription = (r: SubscriptionRow) => {
  const playbackSettings = JSON.parse(
    r.playbackSettings
  ) as PlaybackSettings.PlaybackSettingsOverride
  return new Api.SubscriptionDetail({
    ...r,
    playbackSettings,
    subscribed: r.subscribed === 1,
    speed: playbackSettings.speed ?? null,
    customSettings:
      Object.values(playbackSettings).filter((v) => v !== undefined).length +
      (r.playedThreshold === null ? 0 : 1)
  })
}

interface PageQueries {
  readonly items: ViewQuery.CompiledQuery
  readonly count: ViewQuery.CompiledQuery
  readonly hasInnerLimit?: boolean
  /** The subscription query pages IDs before aggregating episode counts. */
  readonly paged?: boolean
}

const dayMs = 24 * 60 * 60 * 1000

interface CachedViewMeta {
  readonly id: string
  readonly view: View.View
  readonly lastDays: number | null
  readonly staticCount: number | null
}

interface CountsCacheEntry {
  readonly state: number
  readonly library: number
  readonly announcedLibrary: number
  readonly stateWriteVersion: number
  readonly dataVersion: number
  readonly allSubscribed: boolean
  readonly views: ReadonlyArray<CachedViewMeta>
  readonly hasLastDays: boolean
  readonly cachedAt: number
  readonly expiresAt: number
  readonly result: Api.ViewCounts
}

/** One reader instance owns its continuation signing key. A restart requires fresh pages. */
export const make = Effect.gen(function* () {
  const sql = yield* SqlClient.SqlClient
  const now = yield* ReadTime
  const secret = randomBytes(32)
  const continuationKeyId = createHash("sha256").update(secret).digest("hex")
  let countsCache: CountsCacheEntry | undefined
  const sign = (s: string) => createHmac("sha256", secret).update(s).digest()
  const encode = (token: Token) => {
    const body = Buffer.from(JSON.stringify(token)).toString("base64url")
    return `${body}.${sign(body).toString("base64url")}`
  }
  const decode = (encoded: string) =>
    Effect.try({
      try: (): Token => {
        if (encoded.length > 2048) throw new Error("Token too long")
        const [body, signature, extra] = encoded.split(".")
        if (!body || !signature || extra !== undefined) throw new Error("Invalid token")
        const mac = Buffer.from(signature, "base64url")
        if (mac.length !== 32 || !timingSafeEqual(mac, sign(body)))
          throw new Error("Invalid signature")
        return JSON.parse(Buffer.from(body, "base64url").toString("utf8")) as Token
      },
      catch: () => new Api.InvalidContinuation()
    })
  // Object member order is not part of a filter's identity on the wire.
  const fingerprint = (value: unknown) =>
    JSON.stringify(value, (_key, item: unknown) =>
      item !== null && typeof item === "object" && !Array.isArray(item)
        ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a.localeCompare(b)))
        : item
    )
  const provideSql = Effect.provideService(SqlClient.SqlClient, sql)
  const current = cursors.pipe(provideSql)
  const page = <R extends object>(
    scope: unknown,
    paging: Paging,
    query: (at: number) => Effect.Effect<PageQueries, Api.InvalidReadQuery>,
    lastDays?: number
  ) =>
    Effect.gen(function* () {
      const size = paging.pageSize ?? 100
      const key = createHash("sha256")
        .update(fingerprint([scope, size]))
        .digest("hex")
      // Continuations follow the real cursors, so a page never mixes two versions of the data.
      const revision = yield* LibraryCursor.latest.pipe(provideSql)
      const token =
        paging.continuation === undefined ? undefined : yield* decode(paging.continuation)
      if (token && (token.state !== revision.state || token.library !== revision.library))
        return yield* new Api.ReadChanged()
      if (token && token.key !== key) return yield* new Api.InvalidContinuation()
      const at = token?.now ?? (lastDays === undefined ? 0 : now())
      const offset = token?.offset ?? 0
      const compiled = yield* query(at)
      const [count] = yield* sql
        .unsafe<{ total: number }>(compiled.count.sql, [...compiled.count.params])
        .pipe(Effect.orDie)
      const total = count?.total ?? 0
      const itemsSql = compiled.paged
        ? compiled.items.sql
        : compiled.hasInnerLimit
          ? `SELECT * FROM (${compiled.items.sql}) LIMIT ? OFFSET ?`
          : `${compiled.items.sql}\nLIMIT ? OFFSET ?`
      const items = yield* sql
        .unsafe<R>(itemsSql, [...compiled.items.params, size, offset])
        .pipe(Effect.orDie)
      const nextOffset = offset + items.length
      let continuation: string | null = null
      if (nextOffset < total) {
        let pinnedAt = at
        if (token === undefined && lastDays !== undefined) {
          // Use the start of the current membership window so a clock tick alone doesn't
          // change the signed continuation. The cursor check guards against catalogue changes.
          const window = lastDays * dayMs
          const [row] = yield* sql<{ expired: number | null }>`
            SELECT max(published) AS expired FROM episode WHERE published < ${at - window}`.pipe(
            Effect.orDie
          )
          // At the epoch, any earlier boundary yields the same membership.
          pinnedAt = row?.expired == null ? 0 : Math.max(0, row.expired + window + 1)
        }
        continuation = encode({ key, offset: nextOffset, now: pinnedAt, ...revision })
      }
      return {
        items,
        total,
        cursors: yield* LibraryCursor.announce(revision).pipe(provideSql),
        continuation
      }
    }).pipe(sql.withTransaction, Effect.catchTag("SqlError", Effect.die))

  // Every episode references a subscription. Check in the count's transaction so an
  // unsubscribe cannot change which episodes need a Star or Entry to remain visible.
  const checkAllSubscribed = sql<{ hasUnsub: number }>`
    SELECT EXISTS (SELECT 1 FROM subscription WHERE unsubscribed_at IS NOT NULL) AS hasUnsub`.pipe(
    Effect.map(([row]) => row?.hasUnsub === 0),
    Effect.orDie
  )

  const compilePair = (input: ViewQuery.ViewQueryInput, at: number) =>
    Effect.gen(function* () {
      const validated = yield* decodeViewInput(input).pipe(
        Effect.mapError(() => new Api.InvalidReadQuery())
      )
      // A subscription scan can cost more than a selective or limited count. Reserve
      // it for the whole-library count and the unplayed subtraction fast path.
      const { played, ...otherFilters } = validated.filter
      const allSubscribed =
        validated.limit === null &&
        (played === undefined || played === "unplayed") &&
        Object.keys(otherFilters).length === 0 &&
        (yield* checkAllSubscribed)
      return yield* Effect.try({
        try: (): PageQueries => {
          const epoch = Units.EpochMillis.make(at)
          return {
            items: ViewQuery.compile(validated, epoch, serverCompileOptions),
            count: ViewQuery.compileCount(validated, epoch, {
              ...serverCompileOptions,
              allSubscribed
            }),
            hasInnerLimit: validated.limit !== null
          }
        },
        catch: () => new Api.InvalidReadQuery()
      })
    })

  const compileCountOnly = (input: ViewQuery.ViewQueryInput, at: number, allSubscribed: boolean) =>
    decodeViewInput(input).pipe(
      Effect.mapError(() => new Api.InvalidReadQuery()),
      Effect.flatMap((validated) =>
        Effect.try({
          try: () =>
            ViewQuery.compileCount(validated, Units.EpochMillis.make(at), {
              useFts5: true,
              allSubscribed
            }),
          catch: () => new Api.InvalidReadQuery()
        })
      )
    )

  const filter = (
    input: ViewQuery.ViewQueryInput,
    paging: Paging,
    scope: unknown,
    includeSubscriptionId: boolean
  ) =>
    page<EpisodeRow & { subscription_id: string }>(
      scope,
      paging,
      (at) => compilePair(input, at),
      input.filter.published?._tag === "LastDays" ? input.filter.published.days : undefined
    ).pipe(
      Effect.map(
        (p) =>
          new Api.EpisodePage({
            ...p,
            items: p.items.map((row) => viewEpisode(row, includeSubscriptionId))
          })
      )
    )
  const savedView = (id: string) =>
    Effect.gen(function* () {
      const [row] = yield* sql<{ doc: string }>`SELECT doc FROM view WHERE id = ${id}`.pipe(
        Effect.orDie
      )
      if (!row) return yield* new Api.ReadNotFound()
      return decodeViewJson(row.doc)
    })
  return {
    continuationKeyId,
    cursors: current,
    filter: (payload: Api.FilterRequest, includeSubscriptionId = false) =>
      filter(
        payload,
        payload,
        ["filter", { filter: payload.filter, sort: payload.sort, limit: payload.limit }],
        includeSubscriptionId
      ),
    search: (payload: Api.SearchRequest, includeSubscriptionId = false) =>
      filter(
        { filter: { text: payload.q }, sort: "publishedDesc", limit: null },
        payload,
        ["search", payload.q],
        includeSubscriptionId
      ),
    view: (id: string, paging: Paging, includeSubscriptionId = false) =>
      Effect.gen(function* () {
        const view = yield* savedView(id)
        return yield* filter(view, paging, ["view", view], includeSubscriptionId)
      }).pipe(sql.withTransaction, Effect.catchTag("SqlError", Effect.die)),
    counts: Effect.gen(function* () {
      const allowCache = Option.isNone(yield* Effect.serviceOption(sql.transactionService))
      const computeLastDaysExpiry = (daysSet: ReadonlySet<number>, at: number) =>
        Effect.gen(function* () {
          let expiresAt = Number.POSITIVE_INFINITY
          for (const days of daysSet) {
            const cutoff = at - days * dayMs
            const [row] = yield* sql<{ minPub: number | null }>`
              SELECT min(published) AS minPub FROM episode WHERE published >= ${cutoff}`.pipe(
              Effect.orDie
            )
            if (row?.minPub !== null && row?.minPub !== undefined) {
              expiresAt = Math.min(expiresAt, row.minPub + days * dayMs + 1)
            }
          }
          return expiresAt
        })

      return yield* Effect.gen(function* () {
        const real = yield* LibraryCursor.latest.pipe(provideSql)
        const revision = yield* LibraryCursor.announce(real).pipe(provideSql)
        const [dvRow] = yield* sql
          .unsafe<{ data_version: number }>("PRAGMA data_version")
          .pipe(Effect.orDie)
        const dataVersion = dvRow?.data_version ?? 0
        const writeVer = StateStore.writeVersion(sql)
        const at = now()
        const sameRevision =
          allowCache &&
          countsCache !== undefined &&
          countsCache.state === real.state &&
          countsCache.library === real.library &&
          countsCache.announcedLibrary === revision.library &&
          countsCache.stateWriteVersion === writeVer &&
          countsCache.dataVersion === dataVersion

        if (sameRevision && countsCache !== undefined) {
          if (
            !countsCache.hasLastDays ||
            (at >= countsCache.cachedAt && at < countsCache.expiresAt)
          ) {
            return countsCache.result
          }
          // Revision unchanged; only refresh relative-date (LastDays) views.
          const counts: Array<{ readonly id: string; readonly count: number }> = []
          const daysSet = new Set<number>()
          for (const entry of countsCache.views) {
            if (entry.lastDays === null && entry.staticCount !== null) {
              counts.push({ id: entry.id, count: entry.staticCount })
              continue
            }
            if (entry.lastDays !== null) daysSet.add(entry.lastDays)
            const query = yield* compileCountOnly(entry.view, at, countsCache.allSubscribed)
            const [count] = yield* sql
              .unsafe<{ total: number }>(query.sql, [...query.params])
              .pipe(Effect.orDie)
            counts.push({ id: entry.id, count: count?.total ?? 0 })
          }
          const expiresAt = yield* computeLastDaysExpiry(daysSet, at)
          const result = new Api.ViewCounts({ counts, cursors: revision })
          countsCache = { ...countsCache, cachedAt: at, expiresAt, result }
          return result
        }

        const allSubscribed = yield* checkAllSubscribed
        const rows = yield* sql<{
          id: string
          doc: string
        }>`SELECT id, doc FROM view ORDER BY ordinal`.pipe(Effect.orDie)
        const counts: Array<{ readonly id: string; readonly count: number }> = []
        const views: Array<CachedViewMeta> = []
        const daysSet = new Set<number>()
        for (const row of rows) {
          const view = decodeViewJson(row.doc)
          const lastDays =
            view.filter.published?._tag === "LastDays" ? view.filter.published.days : null
          if (lastDays !== null) daysSet.add(lastDays)
          const query = yield* compileCountOnly(view, at, allSubscribed)
          const [count] = yield* sql
            .unsafe<{ total: number }>(query.sql, [...query.params])
            .pipe(Effect.orDie)
          const total = count?.total ?? 0
          counts.push({ id: row.id, count: total })
          views.push({ id: row.id, view, lastDays, staticCount: lastDays === null ? total : null })
        }
        const hasLastDays = daysSet.size > 0
        const expiresAt = hasLastDays
          ? yield* computeLastDaysExpiry(daysSet, at)
          : Number.POSITIVE_INFINITY
        const result = new Api.ViewCounts({ counts, cursors: revision })
        if (allowCache) {
          countsCache = {
            state: real.state,
            library: real.library,
            announcedLibrary: revision.library,
            stateWriteVersion: writeVer,
            dataVersion,
            allSubscribed,
            views,
            hasLastDays,
            cachedAt: at,
            expiresAt,
            result
          }
        }
        return result
      }).pipe(sql.withTransaction)
    }).pipe(Effect.catchTag("SqlError", Effect.die)),
    summaries: (ids: ReadonlyArray<string>, includeSubscriptionId = false) =>
      Effect.gen(function* () {
        if (ids.length === 0) return []
        const rows = yield* sql<
          EpisodeRow & { subscription_id: string }
        >`SELECT e.id, e.subscription_id, e.title, s.title AS podcast, e.duration, e.artwork_url,
        s.artwork_url AS podcast_artwork_url FROM episode e JOIN subscription s ON s.id = e.subscription_id
        WHERE ${sql.in("e.id", [...ids])}`.pipe(Effect.orDie)
        return rows.map(
          (r) =>
            new Api.EpisodeSummary({
              ...summary(r),
              ...(includeSubscriptionId ? { subscriptionId: r.subscription_id } : {})
            })
        )
      }),
    episode: (id: string) =>
      Effect.gen(function* () {
        const [row] = yield* sql<
          EpisodeRow & {
            description: string
            audioUrl: string
            subscriptionId: string
            threshold: number | null
            override: string
            chapters: string
          }
        >`SELECT e.id, e.title, e.published, e.duration, e.artwork_url, e.description,
        e.chapters, s.title AS podcast,
        s.artwork_url AS podcast_artwork_url, e.audio_url AS audioUrl, s.id AS subscriptionId,
        s.played_threshold AS threshold, s.playback_settings AS override
        FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE e.id = ${id}`.pipe(
          Effect.orDie
        )
        if (!row) return yield* new Api.ReadNotFound()
        return new Api.EpisodeDetail({
          ...summary(row),
          published: row.published,
          description: row.description,
          audioUrl: row.audioUrl,
          subscriptionId: row.subscriptionId,
          threshold: row.threshold,
          override: JSON.parse(row.override),
          chapters: JSON.parse(row.chapters)
        })
      }),
    subscriptions: (paging: Paging) =>
      page<SubscriptionRow>("subscriptions", paging, () =>
        Effect.succeed({
          items: { sql: subscriptionsListQuery, params: [] },
          paged: true,
          count: {
            sql: "SELECT count(*) AS total FROM subscription WHERE unsubscribed_at IS NULL",
            params: []
          }
        })
      ).pipe(
        Effect.map((p) => new Api.SubscriptionPage({ ...p, items: p.items.map(subscription) }))
      ),
    subscription: (id: string) =>
      Effect.gen(function* () {
        const [row] = yield* sql
          .unsafe<SubscriptionRow>(singleSubscriptionQuery, [id])
          .pipe(Effect.orDie)
        if (!row) return yield* new Api.ReadNotFound()
        return subscription(row)
      }),
    stats: (kind: "podcasts" | "episodes", paging: Paging) =>
      page<{ id: string; title: string | null }>(["stats", kind], paging, () =>
        Effect.succeed({
          items: {
            sql:
              kind === "podcasts"
                ? "SELECT id, title FROM subscription ORDER BY id"
                : "SELECT id, NULL AS title FROM episode ORDER BY id",
            params: []
          },
          count: {
            sql:
              kind === "podcasts"
                ? "SELECT count(*) AS total FROM subscription"
                : "SELECT count(*) AS total FROM episode",
            params: []
          }
        })
      ).pipe(Effect.map((p) => new Api.StatsPage(p)))
  }
})

export const Reader = Context.Service<Effect.Success<typeof make>>("@podlist/server/Reader")
export const layer = Layer.effect(Reader, make)
