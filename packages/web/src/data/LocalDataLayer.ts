import {
  ArtworkRules,
  Library,
  type PlaybackSettings,
  type State,
  Units,
  ViewQuery
} from "@podlist/domain"
import { Effect, Layer, Schema, Stream, SubscriptionRef } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import { fromStoredChapters } from "../lib/chapters.ts"
import { desktopStandalone } from "../lib/desktopSession.ts"
import { storedOverride } from "../lib/playbackSettings.ts"
import { type DownloadStatus, Downloads } from "../downloads/DownloadService.ts"
import { resolveLocalChapters } from "../library/DownloadedChapters.ts"
import { makeStandaloneChapters } from "../library/StandaloneChapters.ts"
import { DownloadStore } from "../platform/DownloadStore.ts"
import { getCoreWasm } from "../platform/CoreWasm.ts"
import { SyncEngine } from "../sync/SyncEngine.ts"
import { Offline, Transport } from "../sync/Transport.ts"
import {
  DataLayer,
  type EpisodeDetail,
  type EpisodeSummary,
  type SubscriptionDetail,
  type SubscriptionSummary,
  catalogueKey,
  chaptersFound,
  type ViewEpisode
} from "./DataLayer.ts"

const compileView = (
  input: ViewQuery.ViewQueryInput,
  now: Units.EpochMillis,
  options?: ViewQuery.CompileOptions
): ViewQuery.CompiledQuery => {
  const core = getCoreWasm()
  if (core) {
    return core.compileView({
      filter: input.filter,
      sort: input.sort,
      limit: input.limit,
      now,
      useFts5: options?.useFts5 ?? false,
      allSubscribed: options?.allSubscribed ?? false
    })
  }
  return ViewQuery.compile(input, now, options)
}

const compileViewCount = (
  input: ViewQuery.ViewQueryInput,
  now: Units.EpochMillis,
  options?: ViewQuery.CompileOptions
): ViewQuery.CompiledQuery => {
  const core = getCoreWasm()
  if (core) {
    return core.compileViewCount({
      filter: input.filter,
      sort: input.sort,
      limit: input.limit,
      now,
      useFts5: options?.useFts5 ?? false,
      allSubscribed: options?.allSubscribed ?? false
    })
  }
  return ViewQuery.compileCount(input, now, options)
}

const compiled = (state: State.State, viewId: string) => {
  const view = state.views.find((v) => v.id === viewId)
  return view && compileView(view, Units.EpochMillis.make(Date.now()))
}

const SUMMARY_CACHE_MAX = 4096
const ENTRY_EPISODE_BATCH = 400
const VIEW_COUNT_MAX_VIEWS_PER_BATCH = 64
const VIEW_COUNT_MAX_PARAMS_PER_BATCH = 500

type EpisodeRowData = {
  id: string
  subscription_id: string
  title: string
  podcast: string
  published: number
  duration: number | null
  artwork_url: string | null
  podcast_artwork_url: string | null
  played_at: number | null
  starred: number
}

const episodesFor = (query: ViewQuery.CompiledQuery | undefined) =>
  Effect.gen(function* () {
    if (query === undefined) return []
    const sql = yield* SqlClient.SqlClient
    const rows = yield* sql.unsafe<EpisodeRowData>(query.sql, [...query.params])
    return rows.map((r): ViewEpisode => ({
      id: r.id,
      subscriptionId: r.subscription_id,
      title: r.title,
      podcast: r.podcast,
      published: r.published,
      duration: r.duration,
      artworkUrl: ArtworkRules.resolveLevels(null, r.artwork_url, r.podcast_artwork_url).artwork,
      played: r.played_at !== null,
      starred: r.starred === 1
    }))
  })

/** Today's SQLite reads and offline sync, shared by web and Electron until cutover. */
export const LocalDataLayer = Layer.effect(
  DataLayer,
  Effect.gen(function* () {
    const engine = yield* SyncEngine
    const sql = yield* SqlClient.SqlClient
    const transport = yield* Transport
    // Some local readers only compose SQLite and sync. Desktop also supplies OPFS.
    const downloads = yield* Effect.serviceOption(DownloadStore)
    const readPrefix = (id: string, bytes: number) =>
      downloads._tag === "Some" ? downloads.value.readPrefix(id, bytes) : Effect.succeed(null)
    const standaloneChapters = desktopStandalone ? yield* makeStandaloneChapters(readPrefix) : null
    const decodeChapters = Schema.decodeUnknownSync(Schema.Array(Library.Chapter))
    const chaptersFor =
      standaloneChapters ??
      ((id: string) =>
        Effect.gen(function* () {
          const [row] = yield* sql<{
            chapters: string
            chapters_url: string | null
            audio_url: string
          }>`
          SELECT chapters, chapters_url, audio_url FROM episode WHERE id = ${id}
        `.pipe(Effect.orDie)
          if (!row) return []
          const cached = yield* Effect.try(() => decodeChapters(JSON.parse(row.chapters))).pipe(
            Effect.orElseSucceed(() => [])
          )
          if (cached.length) return cached
          let failed = false
          const found = yield* resolveLocalChapters({
            cached,
            preferDownload: row.chapters_url === null,
            readPrefix: (bytes) => readPrefix(id, bytes),
            remote: transport.chapters(id).pipe(
              Effect.tapError(() =>
                Effect.sync(() => {
                  failed = true
                })
              )
            )
          })
          // Nothing found because the server couldn't be asked: not an answer, so playback
          // asks again at the next play.
          if (!found.length && failed)
            return yield* Effect.fail(new Offline("Could not read Chapters. Try again."))
          // Keep what the server or a stored file found, as Standalone does: the server's
          // cache fill is not a Library change, so it never arrives in a catalogue page. A
          // failed request saves nothing, and nor do Chapters for audio a catalogue page
          // replaced meanwhile.
          if (found.length)
            yield* sql`UPDATE episode SET chapters = ${JSON.stringify(found)},
              chapters_fetched_at = ${Date.now()}
              WHERE id = ${id} AND audio_url = ${row.audio_url}`.pipe(Effect.orDie)
          return found
        }))
    // Chapters are found when playback starts or a download lands, never on reading an
    // Episode: each find can be a request to its publisher. A landed file answers for the
    // audio, so its ID3 Chapters are read now; panes show what this stores.
    const watched = yield* Effect.serviceOption(Downloads)
    if (watched._tag === "Some") {
      const reactivity = yield* Reactivity.Reactivity
      const scope = yield* Effect.scope
      // What was already stored at launch; the stream replays the latest value.
      let before: ReadonlyMap<string, DownloadStatus> = yield* SubscriptionRef.get(
        watched.value.status
      )
      yield* SubscriptionRef.changes(watched.value.status).pipe(
        Stream.runForEach((now) => {
          const landed = [...now].flatMap(([id, status]) =>
            status._tag === "Stored" && before.get(id)?._tag !== "Stored" ? [id] : []
          )
          before = now
          return Effect.forEach(
            landed,
            (id) =>
              (standaloneChapters
                ? standaloneChapters(id, { landed: true })
                : chaptersFor(id)
              ).pipe(
                Effect.andThen(reactivity.invalidate(chaptersFound(id))),
                Effect.ignore,
                Effect.forkIn(scope)
              ),
            { discard: true }
          )
        }),
        Effect.forkIn(scope)
      )
    }
    const withSql = <A, E>(effect: Effect.Effect<A, E, SqlClient.SqlClient>) =>
      Effect.provideService(effect, SqlClient.SqlClient, sql)

    const summaryCache = new Map<string, EpisodeSummary>()
    let catalogueGeneration = 0
    const maybeReactivity = yield* Effect.serviceOption(Reactivity.Reactivity)
    if (maybeReactivity._tag === "Some") {
      const stop = maybeReactivity.value.registerUnsafe([catalogueKey], () => {
        summaryCache.clear()
        catalogueGeneration++
      })
      yield* Effect.addFinalizer(() => Effect.sync(stop))
    }

    const rememberSummary = (summary: EpisodeSummary) => {
      if (summaryCache.has(summary.id)) {
        summaryCache.delete(summary.id)
      } else if (summaryCache.size >= SUMMARY_CACHE_MAX) {
        const oldest = summaryCache.keys().next().value
        if (oldest !== undefined) summaryCache.delete(oldest)
      }
      summaryCache.set(summary.id, summary)
    }

    return DataLayer.of({
      state: engine.state,
      status: engine.status,
      deviceId: engine.deviceId,
      record: engine.record,
      recordBatch: engine.recordBatch,
      sync: engine.sync,
      runInBackground: engine.runInBackground,
      entryEpisodes: (ids) =>
        Effect.gen(function* () {
          if (ids.length === 0) return new Map<string, EpisodeSummary>()
          const generation = catalogueGeneration
          const hits = new Map<string, EpisodeSummary>()
          const missingSet = new Set<string>()
          for (let i = 0; i < ids.length; i++) {
            const id = ids[i]!
            if (hits.has(id) || missingSet.has(id)) continue
            const hit = summaryCache.get(id)
            if (hit !== undefined) {
              summaryCache.delete(id)
              summaryCache.set(id, hit)
              hits.set(id, hit)
            } else {
              missingSet.add(id)
            }
          }
          const fetched = new Map<string, EpisodeSummary>()
          if (missingSet.size > 0) {
            const missing = [...missingSet]
            for (let offset = 0; offset < missing.length; offset += ENTRY_EPISODE_BATCH) {
              const batch = missing.slice(offset, offset + ENTRY_EPISODE_BATCH)
              const rows = yield* sql<{
                id: string
                title: string
                podcast: string
                duration: number | null
                artwork_url: string | null
                podcast_artwork_url: string | null
              }>`SELECT e.id, e.title, s.title AS podcast, e.duration, e.artwork_url,
                 s.artwork_url AS podcast_artwork_url
               FROM episode e
               JOIN subscription s ON s.id = e.subscription_id
               WHERE ${sql.in("e.id", batch)}`
              for (let i = 0; i < rows.length; i++) {
                const r = rows[i]!
                const summary: EpisodeSummary = {
                  id: r.id,
                  title: r.title,
                  podcast: r.podcast,
                  duration: r.duration,
                  artworkUrl: ArtworkRules.resolveLevels(null, r.artwork_url, r.podcast_artwork_url)
                    .artwork
                }
                fetched.set(r.id, summary)
                if (generation === catalogueGeneration) rememberSummary(summary)
              }
            }
          }
          const result = new Map<string, EpisodeSummary>()
          for (let i = 0; i < ids.length; i++) {
            const id = ids[i]!
            const summary = hits.get(id) ?? fetched.get(id)
            if (summary !== undefined) result.set(id, summary)
          }
          return result
        }),
      subscriptions: Effect.gen(function* () {
        const rows = yield* sql<
          Omit<SubscriptionSummary, "speed" | "customSettings"> & {
            readonly playbackSettings: string
            readonly playedThreshold: number | null
          }
        >`
      SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.artwork_url AS artworkUrl,
        s.playback_settings AS playbackSettings, s.played_threshold AS playedThreshold,
        COALESCE(ec.episodes, 0) - COALESCE(pc.played, 0) AS unplayed
      FROM subscription s
      LEFT JOIN (
        SELECT subscription_id, count(*) AS episodes
        FROM episode
        GROUP BY subscription_id
      ) ec ON ec.subscription_id = s.id
      LEFT JOIN (
        SELECT e.subscription_id, count(*) AS played
        FROM episode_state st
        JOIN episode e ON e.id = st.episode_id
        WHERE st.played_at IS NOT NULL
        GROUP BY e.subscription_id
      ) pc ON pc.subscription_id = s.id
      WHERE s.unsubscribed_at IS NULL
      ORDER BY s.title COLLATE NOCASE`
        return rows.map(({ playbackSettings, playedThreshold, ...row }): SubscriptionSummary => {
          let overrides: PlaybackSettings.PlaybackSettingsOverride = {}
          try {
            overrides = JSON.parse(playbackSettings) as PlaybackSettings.PlaybackSettingsOverride
          } catch {
            // Unreadable overrides count as none.
          }
          return {
            ...row,
            speed: overrides.speed ?? null,
            customSettings:
              Object.values(overrides).filter((v) => v !== undefined).length +
              (playedThreshold === null ? 0 : 1)
          }
        })
      }),
      subscription: (subscriptionId) =>
        Effect.gen(function* () {
          const [row] = yield* sql<{
            id: string
            feed_url: string
            title: string
            author: string | null
            description: string | null
            artwork_url: string | null
            website_url?: string | null
            unsubscribed_at: number | null
            played_threshold: number | null
            playback_settings: string
            episodes: number
            played: number
          }>`
          SELECT s.*,
            (SELECT count(*) FROM episode e WHERE e.subscription_id = s.id) AS episodes,
            (SELECT count(*) FROM episode_state st JOIN episode e ON e.id = st.episode_id
              WHERE e.subscription_id = s.id AND st.played_at IS NOT NULL) AS played
          FROM subscription s WHERE s.id = ${subscriptionId}`
          if (row === undefined) return null
          let playbackSettings: PlaybackSettings.PlaybackSettingsOverride = {}
          try {
            playbackSettings = JSON.parse(
              row.playback_settings
            ) as PlaybackSettings.PlaybackSettingsOverride
          } catch {
            // Unreadable overrides count as none.
          }
          return {
            id: row.id,
            feedUrl: row.feed_url,
            title: row.title,
            author: row.author,
            description: row.description,
            artworkUrl: row.artwork_url,
            ...(row.website_url ? { websiteUrl: row.website_url } : {}),
            subscribed: row.unsubscribed_at === null,
            playedThreshold: row.played_threshold,
            playbackSettings,
            episodes: row.episodes,
            unplayed: row.episodes - row.played
          } satisfies SubscriptionDetail
        }),
      viewEpisodes: (viewId) =>
        Effect.gen(function* () {
          const state = yield* SubscriptionRef.get(engine.state)
          return yield* withSql(episodesFor(compiled(state, viewId)))
        }),
      filterEpisodes: (input) =>
        withSql(episodesFor(compileView(input, Units.EpochMillis.make(Date.now())))),
      episodePage: (source, offset, limit) =>
        Effect.gen(function* () {
          const input: ViewQuery.ViewQueryInput | undefined =
            typeof source === "string"
              ? (yield* SubscriptionRef.get(engine.state)).views.find((v) => v.id === source)
              : source
          if (input === undefined) return { items: [], total: 0 }
          const [unsubRow] = yield* sql<{ hasUnsub: number }>`
            SELECT EXISTS (SELECT 1 FROM subscription WHERE unsubscribed_at IS NOT NULL) AS hasUnsub`
          const compileOptions = { allSubscribed: (unsubRow?.hasUnsub ?? 0) === 0 }
          const now = Units.EpochMillis.make(Date.now())
          const countQuery = compileViewCount(input, now, compileOptions)
          const [row] = yield* sql.unsafe<{ total: number }>(countQuery.sql, [...countQuery.params])
          const total = row?.total ?? 0
          if (total === 0 || offset >= total) return { items: [], total }
          const itemsQuery = compileView(input, now, compileOptions)
          const itemsSql =
            input.limit !== null
              ? `SELECT * FROM (${itemsQuery.sql}) LIMIT ? OFFSET ?`
              : `${itemsQuery.sql}\nLIMIT ? OFFSET ?`
          const items = yield* withSql(
            episodesFor({
              sql: itemsSql,
              params: [...itemsQuery.params, limit, offset]
            })
          )
          return { items, total }
        }).pipe(sql.withTransaction),
      viewCounts: Effect.gen(function* () {
        const state = yield* SubscriptionRef.get(engine.state)
        const counts = new Map<string, number>()
        if (state.views.length === 0) return counts
        return yield* Effect.gen(function* () {
          const [unsubRow] = yield* sql<{ hasUnsub: number }>`
            SELECT EXISTS (SELECT 1 FROM subscription WHERE unsubscribed_at IS NOT NULL) AS hasUnsub`
          const allSubscribed = (unsubRow?.hasUnsub ?? 0) === 0
          const now = Units.EpochMillis.make(Date.now())
          const options = { allSubscribed }

          let parts: Array<string> = []
          let params: Array<string | number> = []
          const flushBatch = () =>
            Effect.gen(function* () {
              if (parts.length === 0) return
              const rows = yield* sql.unsafe<{ id: string; n: number }>(
                parts.join("\nUNION ALL\n"),
                params
              )
              for (let i = 0; i < rows.length; i++) {
                const r = rows[i]!
                counts.set(r.id, r.n ?? 0)
              }
              parts = []
              params = []
            })

          for (let i = 0; i < state.views.length; i++) {
            const view = state.views[i]!
            const query = compileViewCount(view, now, options)
            const neededParams = 1 + query.params.length
            if (neededParams > VIEW_COUNT_MAX_PARAMS_PER_BATCH) {
              yield* flushBatch()
              const [row] = yield* sql.unsafe<{ total: number }>(query.sql, [...query.params])
              counts.set(view.id, row?.total ?? 0)
              continue
            }
            if (
              parts.length > 0 &&
              (parts.length >= VIEW_COUNT_MAX_VIEWS_PER_BATCH ||
                params.length + neededParams > VIEW_COUNT_MAX_PARAMS_PER_BATCH)
            ) {
              yield* flushBatch()
            }
            parts.push(`SELECT ? AS id, (${query.sql}) AS n`)
            params.push(view.id, ...query.params)
          }
          yield* flushBatch()
          return counts
        }).pipe(sql.withTransaction)
      }),
      episodeDetail: (episodeId) =>
        Effect.gen(function* () {
          const [row] = yield* sql<
            Omit<EpisodeDetail, "storedChapters" | "artworkUrl"> & {
              website_url: string | null
              artwork_url: string | null
              podcast_artwork_url: string | null
              chapters: string
            }
          >`
          SELECT e.id, e.title, s.title AS podcast, e.subscription_id AS subscriptionId,
            e.published, e.duration, e.description,
            e.artwork_url, s.artwork_url AS podcast_artwork_url, e.chapters,
            ${sql.literal(desktopStandalone ? "e.website_url" : "NULL")} AS website_url
          FROM episode e JOIN subscription s ON s.id = e.subscription_id
          WHERE e.id = ${episodeId}`
          if (row === undefined) return null
          const { artwork_url, podcast_artwork_url, website_url, chapters, ...rest } = row
          return {
            ...rest,
            artworkUrl: ArtworkRules.resolveLevels(null, artwork_url, podcast_artwork_url).artwork,
            ...(website_url ? { websiteUrl: website_url } : {}),
            storedChapters: fromStoredChapters(chapters)
          }
        }),
      statsCatalogue: Effect.gen(function* () {
        const [subscriptions, episodes] = yield* Effect.all([
          sql`SELECT id, title FROM subscription`.values,
          sql`SELECT id FROM episode`.values
        ])
        const podcasts = new Map<string, string>()
        for (let i = 0; i < subscriptions.length; i++) {
          const row = subscriptions[i]!
          podcasts.set(row[0] as string, row[1] as string)
        }
        const episodeIds = new Set<string>()
        for (let i = 0; i < episodes.length; i++) {
          episodeIds.add(episodes[i]![0] as string)
        }
        return { podcasts, episodes: episodeIds }
      }),
      hasLibraryEpisode: (id) =>
        sql`SELECT e.id FROM episode e JOIN subscription s ON s.id = e.subscription_id
          WHERE e.id = ${id} AND (s.unsubscribed_at IS NULL
            OR EXISTS (SELECT 1 FROM episode_state WHERE episode_id = e.id AND starred = 1)
            OR EXISTS (SELECT 1 FROM entry_index WHERE episode_id = e.id))`.pipe(
          Effect.map((rows) => rows.length > 0)
        ),
      episodeTitle: (episodeId) =>
        sql<{ title: string }>`SELECT title FROM episode WHERE id = ${episodeId}`.pipe(
          Effect.map((rows) => rows[0]?.title)
        ),
      playbackEpisode: (episodeId) =>
        Effect.gen(function* () {
          const [row] = yield* sql<{
            title: string
            audio_url: string
            podcast: string
            duration: number | null
            artwork_url: string | null
            podcast_artwork_url: string | null
            played_threshold: number | null
            chapters: string
            subscription_id: string
            playback_settings: string | null
          }>`SELECT e.title, e.audio_url, s.title AS podcast, e.duration, e.artwork_url,
                 s.artwork_url AS podcast_artwork_url, s.played_threshold, e.chapters,
                 s.id AS subscription_id, s.playback_settings
               FROM episode e JOIN subscription s ON s.id = e.subscription_id
               WHERE e.id = ${episodeId}`.pipe(Effect.orDie)
          return {
            title: row?.title ?? "",
            audioUrl: row?.audio_url ?? null,
            podcast: row?.podcast ?? "",
            artworkUrl: ArtworkRules.resolveLevels(null, row?.artwork_url, row?.podcast_artwork_url)
              .artwork,
            duration: row?.duration ?? null,
            threshold: row?.played_threshold ?? null,
            subscriptionId: row?.subscription_id ?? null,
            override: storedOverride(row?.playback_settings ?? null),
            chapters: row ? fromStoredChapters(row.chapters) : []
          }
        }),
      chapters: chaptersFor
    })
  })
)
