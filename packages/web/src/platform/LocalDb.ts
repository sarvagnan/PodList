import * as SqliteClient from "@effect/sql-sqlite-wasm/SqliteClient"
import * as SqliteMigrator from "@effect/sql-sqlite-wasm/SqliteMigrator"
import { Sql } from "@podlist/domain"
import { Context, Effect, Exit, Layer, Schedule, Scope } from "effect"
import { Migrator, SqlClient } from "effect/sql"
import { LocalWork } from "./LocalWork.ts"

// The LocalDb seam (ADR 0007): the app talks to `effect/sql`'s SqlClient, migrated to
// the schema shared with the server. On the web it is SQLite (WASM) in a worker, on
// OPFS (ADR 0005). A native shell provides SqlClient from native SQLite instead.

/** Shared offline-client SQL. Swift and Kotlin audit this record against SharedSchema. */
const sharedClientMigrations = {
  "0001_outbox": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE outbox (
      seq INTEGER PRIMARY KEY AUTOINCREMENT,
      id TEXT NOT NULL UNIQUE,
      operation TEXT NOT NULL
    )`
    yield* sql`CREATE TABLE sync_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)`
  }),
  // Episodes stored on this Device; Manual Downloads are kept whatever the Download Rule.
  "0002_download": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE download (
      episode_id TEXT PRIMARY KEY,
      manual INTEGER NOT NULL,
      bytes INTEGER NOT NULL,
      saved_at INTEGER NOT NULL
    )`
  })
}

/** Electron's download queue. Apple uses a manifest and Android uses WorkManager. */
const desktopMigrations = {
  "0003_download_requests": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE download_request (
      episode_id TEXT PRIMARY KEY,
      manual INTEGER NOT NULL,
      failure TEXT
    )`
  })
}

// Keep the existing ledger and IDs so deployed profiles retain their queued downloads.
// Shared and desktop migration IDs are unique within this ledger.
const clientMigrations = Migrator.fromRecord({ ...sharedClientMigrations, ...desktopMigrations })

/** Web/Electron-only SQLite covering & partial indexes (outside sharedClientMigrations). */
const webPerfMigrations = Migrator.fromRecord({
  "0001_performance_indexes": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const statements = [
      "CREATE INDEX IF NOT EXISTS episode_sub_pub_covering ON episode (subscription_id, published DESC, id, duration)",
      "CREATE INDEX IF NOT EXISTS episode_pub_covering ON episode (published DESC, id, subscription_id, duration)",
      "CREATE INDEX IF NOT EXISTS episode_duration_id ON episode (duration, id)",
      "CREATE INDEX IF NOT EXISTS episode_state_covering ON episode_state (episode_id, played_at, starred)",
      "CREATE INDEX IF NOT EXISTS episode_state_starred ON episode_state (episode_id) WHERE starred = 1",
      "CREATE INDEX IF NOT EXISTS episode_state_played ON episode_state (episode_id) WHERE played_at IS NOT NULL",
      "CREATE INDEX IF NOT EXISTS entry_index_in_progress ON entry_index (episode_id) WHERE position > 0"
    ]
    for (const statement of statements) {
      yield* sql.unsafe(statement)
    }
    yield* sql.unsafe("PRAGMA optimize")
  })
})

/** Electron's Standalone schema. Native Devices have their own Device migration history. */
const standaloneMigrations = Migrator.fromRecord({
  "0001_standalone_operations": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE local_operation (
      seq INTEGER PRIMARY KEY,
      operation TEXT NOT NULL
    )`
  }),
  "0002_publisher_feeds": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`ALTER TABLE subscription ADD COLUMN website_url TEXT`
    yield* sql`ALTER TABLE episode ADD COLUMN website_url TEXT`
    yield* sql`CREATE TABLE feed_state (
      subscription_id TEXT PRIMARY KEY REFERENCES subscription (id),
      etag TEXT,
      last_modified TEXT,
      checked_at INTEGER NOT NULL,
      failures INTEGER NOT NULL DEFAULT 0
    )`
  }),
  "0003_retry_empty_chapters": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    // An empty JSON response used to be final; allow the new audio fallback once.
    yield* sql`UPDATE episode SET chapters_fetched_at = NULL WHERE chapters = '[]'`
  })
})

/**
 * SQLite in a worker, opened with retries: OPFS access handles from a just-closed
 * worker (or from the tab that handed over with "Use here") are released
 * asynchronously, so the first attempt can find the database still locked.
 */
export const clientWithRetry = (databaseName: string) =>
  Layer.effectContext(
    Effect.gen(function* () {
      // Each attempt has its own scope: one that fails (or runs out of time) has its
      // worker terminated at once, so a slow attempt can't take the database late and
      // hold it while every retry finds it locked.
      const attempt = Effect.gen(function* () {
        const scope = yield* Scope.make()
        const client = yield* Effect.gen(function* () {
          const opened = yield* SqliteClient.make({
            worker: Effect.acquireRelease(
              Effect.sync(() => {
                const worker = new Worker(new URL("./localDbWorker.ts", import.meta.url), {
                  type: "module",
                  name: databaseName
                })
                let workerReady = false
                let workerClosed = false
                let onWorkerClosed: (() => void) | null = null
                const onWorkerMessage = (event: MessageEvent) => {
                  if (!Array.isArray(event.data)) return
                  if (event.data[0] === "ready") {
                    workerReady = true
                  } else if (event.data[0] === "closed") {
                    worker.removeEventListener("message", onWorkerMessage)
                    workerClosed = true
                    onWorkerClosed?.()
                  }
                }
                worker.addEventListener("message", onWorkerMessage)
                return {
                  worker,
                  isReady: () => workerReady,
                  isClosed: () => workerClosed,
                  setOnClosed: (cb: (() => void) | null) => {
                    onWorkerClosed = cb
                  }
                }
              }),
              (handle) =>
                handle.isReady() && !handle.isClosed()
                  ? Effect.callback<void>((resume) => {
                      let finished = false
                      const finish = () => {
                        if (finished) return
                        finished = true
                        handle.setOnClosed(null)
                        clearTimeout(timer)
                        handle.worker.terminate()
                        resume(Effect.void)
                      }
                      handle.setOnClosed(finish)
                      const timer = setTimeout(finish, 500)
                    })
                  : Effect.sync(() => handle.worker.terminate())
            ).pipe(Effect.map((handle) => handle.worker))
          })
          // Opened is not usable: a worker still waiting for the database answers nothing.
          // The first query is part of the attempt, so a stuck one is timed out and retried.
          yield* opened`SELECT 1`
          return opened
        }).pipe(
          Scope.provide(scope),
          // A locked database can leave the worker waiting rather than failing.
          Effect.timeout("3 seconds"),
          Effect.onExit((exit) => (Exit.isFailure(exit) ? Scope.close(scope, exit) : Effect.void))
        )
        return { client, scope }
      })
      const { client, scope } = yield* attempt.pipe(
        Effect.retry({ schedule: Schedule.spaced("250 millis"), times: 12 })
      )
      // The one that worked lives as long as the app's runtime.
      yield* Effect.addFinalizer((exit) => Scope.close(scope, exit))
      return Context.make(SqliteClient.SqliteClient, client).pipe(
        Context.add(SqlClient.SqlClient, client)
      )
    })
  )

const catalogueMigrations = Layer.mergeAll(
  Layer.unwrap(
    Effect.gen(function* () {
      const worker = yield* Effect.serviceOption(LocalWork)
      const loader =
        worker._tag === "Some"
          ? Sql.makeMigrationLoader((text) =>
              worker.value.run({ task: "fold", text }).pipe(Effect.orDie)
            )
          : Sql.migrationLoader
      return SqliteMigrator.layer({ loader })
    })
  ),
  SqliteMigrator.layer({ loader: clientMigrations, table: "client_migrations" })
)

const indexedMigrations = SqliteMigrator.layer({
  loader: webPerfMigrations,
  table: "web_perf_migrations"
}).pipe(Layer.provideMerge(catalogueMigrations))

const configureMemoryPragmas = Layer.effectDiscard(
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql.unsafe("PRAGMA synchronous = NORMAL")
    yield* sql.unsafe("PRAGMA temp_store = MEMORY")
    yield* sql.unsafe("PRAGMA cache_size = -32000")
    yield* sql.unsafe("PRAGMA analysis_limit = 400")
  })
)

// The feed columns build on the shared catalogue and only exist in Standalone.
const migrations = (standalone: boolean) =>
  standalone
    ? SqliteMigrator.layer({
        loader: standaloneMigrations,
        table: "standalone_migrations"
      }).pipe(Layer.provideMerge(indexedMigrations))
    : indexedMigrations

export const layerWeb = (databaseName = "podlist.db", standalone = false) =>
  migrations(standalone).pipe(Layer.provideMerge(clientWithRetry(databaseName)))

/**
 * The same schema in an in-memory SQLite on the current thread: for tests of logic that
 * doesn't depend on OPFS persistence (OPFS allows one open pool per origin at a time).
 */
export const layerMemory = migrations(false).pipe(
  Layer.provideMerge(configureMemoryPragmas),
  Layer.provideMerge(SqliteClient.layerMemory({}))
)

export const layerMemoryStandalone = migrations(true).pipe(
  Layer.provideMerge(configureMemoryPragmas),
  Layer.provideMerge(SqliteClient.layerMemory({}))
)
