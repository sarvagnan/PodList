import * as SqliteClient from "@effect/sql-sqlite-wasm/SqliteClient"
import * as SqliteMigrator from "@effect/sql-sqlite-wasm/SqliteMigrator"
import { Sql } from "@podlist/domain"
import { Context, Effect, Exit, Layer, Schedule, Scope } from "effect"
import { Migrator, SqlClient } from "effect/sql"

// The database of the old installed web app: SQLite (WASM) in a worker, on OPFS (ADR 0005).
// Today's web client keeps nothing in it. `upgrade/PwaCarryOver.ts` opens it once, to send
// what it still holds to the server.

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

/**
 * SQLite in a worker, opened with retries: OPFS access handles from a just-closed worker (or
 * from the old app's last tab) are released asynchronously, so the first attempt can find the
 * database still locked.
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
      // The one that worked lives as long as the layer.
      yield* Effect.addFinalizer((exit) => Scope.close(scope, exit))
      return Context.make(SqliteClient.SqliteClient, client).pipe(
        Context.add(SqlClient.SqlClient, client)
      )
    })
  )

const migrations = Layer.mergeAll(
  SqliteMigrator.layer({ loader: Sql.migrationLoader }),
  SqliteMigrator.layer({
    loader: Migrator.fromRecord(sharedClientMigrations),
    table: "client_migrations"
  })
)

/** The database as the old app made it, for tests of the upgrade. */
export const layerWeb = (databaseName: string) =>
  migrations.pipe(Layer.provideMerge(clientWithRetry(databaseName)))
