import { Library as Domain } from "@podlist/domain"
import { Context, Effect, Layer, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { type SubscriptionRow, toSubscription } from "./Subscriptions.ts"

// Clients mirror the Library catalogue (subscription and episode tables) so Views run
// offline. Triggers stamp every inserted, updated or deleted row with a rising change number;
// a client asks for everything changed since the last number it saw. The trigger
// deletes then inserts rather than relying on ON CONFLICT REPLACE, because SQLite
// applies the outer statement's conflict policy inside triggers.

/** Every episode column except the chapters cache (`chapters`, `chapters_fetched_at`). */
export const episodeCatalogueColumns = [
  "id",
  "subscription_id",
  "guid",
  "title",
  "title_folded",
  "description",
  "description_folded",
  "published",
  "duration",
  "audio_url",
  "artwork_url",
  "audio_updated_at",
  "chapters_url",
  "website_url"
] as const

export const migrations = {
  "0003_catalogue_changes": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE catalogue_change (
      seq INTEGER PRIMARY KEY AUTOINCREMENT,
      kind TEXT NOT NULL,
      row_id TEXT NOT NULL
    )`
    yield* sql`CREATE UNIQUE INDEX catalogue_change_row ON catalogue_change (kind, row_id)`
    for (const table of ["subscription", "episode"]) {
      for (const event of ["INSERT", "UPDATE"]) {
        yield* sql.unsafe(`CREATE TRIGGER ${table}_${event.toLowerCase()}_change
          AFTER ${event} ON ${table}
          BEGIN
            DELETE FROM catalogue_change WHERE kind = '${table}' AND row_id = NEW.id;
            INSERT INTO catalogue_change (kind, row_id) VALUES ('${table}', NEW.id);
          END`)
      }
    }
  }),
  "0004_catalogue_deletes": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    // Keep a tombstone even for provisional Subscribe cleanup. The log's high-water
    // mark must advance when a visible row disappears, including its last row.
    for (const table of ["subscription", "episode"]) {
      yield* sql.unsafe(`CREATE TRIGGER ${table}_delete_change
        AFTER DELETE ON ${table}
        BEGIN
          DELETE FROM catalogue_change WHERE kind = '${table}' AND row_id = OLD.id;
          INSERT INTO catalogue_change (kind, row_id) VALUES ('${table}', OLD.id);
        END`)
    }
  }),
  "0006_chapters_cache_is_not_a_change": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    // Storing fetched chapters fills a cache; it must not advance the Library cursor and
    // make every client reload. Clients fetch an Episode's chapters when they show them.
    yield* sql`DROP TRIGGER episode_update_change`
    yield* sql.unsafe(`CREATE TRIGGER episode_update_change
      AFTER UPDATE OF ${episodeCatalogueColumns.join(", ")} ON episode
      BEGIN
        DELETE FROM catalogue_change WHERE kind = 'episode' AND row_id = NEW.id;
        INSERT INTO catalogue_change (kind, row_id) VALUES ('episode', NEW.id);
      END`)
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

/** Keeps explicit DELETE + INSERT in AFTER INSERT triggers so outer INSERT OR IGNORE still bumps seq. */
export const performanceMigrations = {
  "0010_catalogue_insert_trigger": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    for (const table of ["subscription", "episode"]) {
      yield* sql.unsafe(`DROP TRIGGER ${table}_insert_change`)
      yield* sql.unsafe(`CREATE TRIGGER ${table}_insert_change
        AFTER INSERT ON ${table}
        BEGIN
          DELETE FROM catalogue_change WHERE kind = '${table}' AND row_id = NEW.id;
          INSERT INTO catalogue_change (kind, row_id) VALUES ('${table}', NEW.id);
        END`)
    }
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

export interface CatalogueChanges {
  readonly cursor: number
  readonly subscriptions: ReadonlyArray<Domain.Subscription>
  readonly episodes: ReadonlyArray<Domain.Episode>
  readonly referencedSubscriptions?: ReadonlyArray<Domain.Subscription>
  /** True when more changes remain after `cursor`; ask again from there. */
  readonly more: boolean
}

interface EpisodeRow {
  readonly id: string
  readonly subscription_id: string
  readonly guid: string
  readonly title: string
  readonly description: string
  readonly published: number
  readonly duration: number | null
  readonly audio_url: string
  readonly artwork_url: string | null
  readonly website_url: string | null
  readonly chapters: string
  readonly audio_updated_at: number | null
}

const decodeChapters = Schema.decodeUnknownSync(Schema.Array(Domain.Chapter))
const toEpisode = (row: EpisodeRow): Domain.Episode =>
  Object.assign(Object.create(Domain.Episode.prototype) as Domain.Episode, {
    id: row.id,
    subscriptionId: row.subscription_id,
    guid: row.guid,
    title: row.title,
    description: row.description,
    published: row.published,
    duration: row.duration,
    audioUrl: row.audio_url,
    websiteUrl: row.website_url,
    artwork:
      row.artwork_url === null
        ? null
        : Object.assign(Object.create(Domain.Artwork.prototype) as Domain.Artwork, {
            url: row.artwork_url
          }),
    chapters: row.chapters === "[]" ? [] : decodeChapters(JSON.parse(row.chapters)),
    audioUpdatedAt: row.audio_updated_at
  })

export const defaultPageSize = 500

export class Catalogue extends Context.Service<
  Catalogue,
  {
    readonly changes: (
      since: number,
      limit?: number,
      includeReferencedSubscriptions?: boolean
    ) => Effect.Effect<CatalogueChanges>
  }
>()("@podlist/server/Catalogue") {
  static readonly layer = Layer.effect(
    Catalogue,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const changes = (
        since: number,
        limit = defaultPageSize,
        includeReferencedSubscriptions = false
      ) =>
        Effect.gen(function* () {
          const page = yield* sql<{ seq: number; kind: string; row_id: string }>`
            SELECT seq, kind, row_id FROM catalogue_change WHERE seq > ${since}
            ORDER BY seq LIMIT ${limit + 1}`
          const rows = page.slice(0, limit)
          const ids = (kind: string) => rows.filter((r) => r.kind === kind).map((r) => r.row_id)
          const changedSubscriptionIds = new Set(ids("subscription"))
          const episodeIds = ids("episode")
          const episodes =
            episodeIds.length === 0
              ? []
              : yield* sql<EpisodeRow>`
                  SELECT id, subscription_id, guid, title, description, published, duration,
                    audio_url, artwork_url, website_url, chapters, audio_updated_at
                  FROM episode WHERE ${sql.in("id", episodeIds)}`
          const subscriptionIds = new Set(changedSubscriptionIds)
          if (includeReferencedSubscriptions) {
            for (const episode of episodes) subscriptionIds.add(episode.subscription_id)
          }
          const subscriptionRows =
            subscriptionIds.size === 0
              ? []
              : yield* sql<SubscriptionRow>`
                  SELECT id, feed_url, title, author, description, artwork_url, website_url,
                    subscribed_at, unsubscribed_at, played_threshold, playback_settings
                  FROM subscription WHERE ${sql.in("id", [...subscriptionIds])}`
          const subscriptions: Domain.Subscription[] = []
          const referencedSubscriptions: Domain.Subscription[] = []
          for (const row of subscriptionRows) {
            const destination = changedSubscriptionIds.has(row.id)
              ? subscriptions
              : referencedSubscriptions
            destination.push(toSubscription(row))
          }
          return {
            cursor: rows.at(-1)?.seq ?? since,
            subscriptions,
            episodes: episodes.map(toEpisode),
            ...(includeReferencedSubscriptions ? { referencedSubscriptions } : {}),
            more: page.length > limit
          }
        }).pipe(sql.withTransaction, Effect.orDie)
      return Catalogue.of({ changes })
    })
  )
}
