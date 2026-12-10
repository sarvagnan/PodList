import { SqliteClient, SqliteMigrator } from "@effect/sql-sqlite-node"
import { Sql } from "@podlist/domain"
import { Effect, Layer } from "effect"
import { Migrator, SqlClient } from "effect/sql"
import * as Catalogue from "./Catalogue.ts"
import * as Library from "./Library.ts"
import * as SyncStore from "./SyncStore.ts"

/** Server-only FTS5 trigram search tables (wa-sqlite omits FTS5). */
export const searchMigrations = {
  "0008_fts5_trigram_search": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql.unsafe(
      `CREATE VIRTUAL TABLE episode_search USING fts5(
        title_folded,
        description_folded,
        content='episode',
        content_rowid='rowid',
        tokenize='trigram'
      )`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER episode_search_ai AFTER INSERT ON episode BEGIN
        INSERT INTO episode_search(rowid, title_folded, description_folded)
        VALUES (NEW.rowid, NEW.title_folded, NEW.description_folded);
      END`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER episode_search_ad AFTER DELETE ON episode BEGIN
        INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
        VALUES ('delete', OLD.rowid, OLD.title_folded, OLD.description_folded);
      END`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER episode_search_au AFTER UPDATE OF title_folded, description_folded ON episode BEGIN
        INSERT INTO episode_search(episode_search, rowid, title_folded, description_folded)
        VALUES ('delete', OLD.rowid, OLD.title_folded, OLD.description_folded);
        INSERT INTO episode_search(rowid, title_folded, description_folded)
        VALUES (NEW.rowid, NEW.title_folded, NEW.description_folded);
      END`
    )
    yield* sql.unsafe("INSERT INTO episode_search(episode_search) VALUES ('rebuild')")

    yield* sql.unsafe(
      `CREATE VIRTUAL TABLE subscription_search USING fts5(
        title_folded,
        content='subscription',
        content_rowid='rowid',
        tokenize='trigram'
      )`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER subscription_search_ai AFTER INSERT ON subscription BEGIN
        INSERT INTO subscription_search(rowid, title_folded)
        VALUES (NEW.rowid, NEW.title_folded);
      END`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER subscription_search_ad AFTER DELETE ON subscription BEGIN
        INSERT INTO subscription_search(subscription_search, rowid, title_folded)
        VALUES ('delete', OLD.rowid, OLD.title_folded);
      END`
    )
    yield* sql.unsafe(
      `CREATE TRIGGER subscription_search_au AFTER UPDATE OF title_folded ON subscription BEGIN
        INSERT INTO subscription_search(subscription_search, rowid, title_folded)
        VALUES ('delete', OLD.rowid, OLD.title_folded);
        INSERT INTO subscription_search(rowid, title_folded)
        VALUES (NEW.rowid, NEW.title_folded);
      END`
    )
    yield* sql.unsafe("INSERT INTO subscription_search(subscription_search) VALUES ('rebuild')")
  }),
  "0011_performance_indexes": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const statements = [
      "CREATE INDEX IF NOT EXISTS episode_sub_pub_covering ON episode (subscription_id, published DESC, id, duration)",
      "CREATE INDEX IF NOT EXISTS episode_pub_covering ON episode (published DESC, id, subscription_id, duration)",
      "CREATE INDEX IF NOT EXISTS episode_duration_id ON episode (duration, id)",
      "CREATE INDEX IF NOT EXISTS episode_state_covering ON episode_state (episode_id, played_at, starred)",
      "CREATE INDEX IF NOT EXISTS episode_state_starred ON episode_state (episode_id) WHERE starred = 1",
      "CREATE INDEX IF NOT EXISTS episode_state_played ON episode_state (episode_id) WHERE played_at IS NOT NULL",
      "CREATE INDEX IF NOT EXISTS entry_index_in_progress ON entry_index (episode_id) WHERE position > 0",
      "CREATE INDEX IF NOT EXISTS episode_artwork_url ON episode (artwork_url) WHERE artwork_url IS NOT NULL",
      "CREATE INDEX IF NOT EXISTS subscription_artwork_url ON subscription (artwork_url) WHERE artwork_url IS NOT NULL",
      "CREATE INDEX IF NOT EXISTS episode_has_chapters ON episode (id) WHERE chapters <> '[]'"
    ]
    for (const statement of statements) {
      yield* sql.unsafe(statement)
    }
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

const configurePragmas = Layer.effectDiscard(
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql.unsafe("PRAGMA synchronous = NORMAL")
    yield* sql.unsafe("PRAGMA cache_size = -65536")
    yield* sql.unsafe("PRAGMA temp_store = MEMORY")
    yield* sql.unsafe("PRAGMA mmap_size = 268435456")
    yield* sql.unsafe("PRAGMA analysis_limit = 400")
  })
)

const optimizeAfterMigrations = Layer.effectDiscard(
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql.unsafe("PRAGMA optimize")
  })
)

/**
 * SQLite at `filename`, migrated before anything uses it: first the schema shared with
 * clients, then the server-only tables (tracked in their own migrations table).
 */
export const layer = (filename: string) =>
  optimizeAfterMigrations.pipe(
    Layer.provideMerge(
      SqliteMigrator.layer({
        loader: Migrator.fromRecord({
          ...SyncStore.migrations,
          ...Library.migrations,
          ...Catalogue.migrations,
          ...searchMigrations,
          ...SyncStore.performanceMigrations,
          ...Catalogue.performanceMigrations
        }),
        table: "server_migrations"
      })
    ),
    Layer.provideMerge(SqliteMigrator.layer({ loader: Sql.migrationLoader })),
    Layer.provideMerge(configurePragmas),
    Layer.provideMerge(SqliteClient.layer({ filename }))
  )
