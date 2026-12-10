import * as SqliteClient from "@effect/sql-sqlite-wasm/SqliteClient"
import { describe, expect, it } from "@effect/vitest"
import { Operation, PlaybackSettings, State, StateStore, Units } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import * as LocalDb from "./LocalDb.ts"

describe("LocalDb (SQLite WASM on OPFS)", () => {
  it.effect("migrates to the shared schema and keeps data across restarts", () =>
    Effect.gen(function* () {
      const name = `test-${crypto.randomUUID()}.db`
      yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* sql`INSERT INTO setting (key, value) VALUES ('probe', '"kept"')`
      }).pipe(Effect.provide(LocalDb.layerWeb(name).pipe(Layer.provide(Reactivity.layer))))

      const value = yield* Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const tables = yield* sql<{
          name: string
        }>`SELECT name FROM sqlite_schema WHERE type = 'table'`
        expect(tables.map((t) => t.name)).toEqual(
          expect.arrayContaining(["episode", "playlist", "entry_index"])
        )
        const [row] = yield* sql<{ value: string }>`SELECT value FROM setting WHERE key = 'probe'`
        return row?.value
      }).pipe(Effect.provide(LocalDb.layerWeb(name).pipe(Layer.provide(Reactivity.layer))))
      expect(value).toBe('"kept"')
    })
  )

  it.effect(
    "configures OPFS PRAGMAs, creates all 7 performance indexes, and recovers from cached-statement errors",
    () =>
      Effect.gen(function* () {
        const name = `test-pragmas-${crypto.randomUUID()}.db`
        yield* Effect.gen(function* () {
          const sql = yield* SqlClient.SqlClient
          const [locking] = yield* sql<{ locking_mode: string }>`PRAGMA locking_mode`
          const [journal] = yield* sql<{ journal_mode: string }>`PRAGMA journal_mode`
          const [sync] = yield* sql<{ synchronous: number }>`PRAGMA synchronous`
          const [temp] = yield* sql<{ temp_store: number }>`PRAGMA temp_store`
          const [cache] = yield* sql<{ cache_size: number }>`PRAGMA cache_size`
          expect(locking?.locking_mode.toLowerCase()).toBe("exclusive")
          expect(["wal", "persist"]).toContain(journal?.journal_mode.toLowerCase())
          expect(sync?.synchronous).toBe(2)
          expect(temp?.temp_store).toBe(2)
          expect(cache?.cache_size).toBe(-32000)

          const indexes = yield* sql<{ name: string }>`
            SELECT name FROM sqlite_schema WHERE type = 'index'`
          expect(indexes.map((i) => i.name)).toEqual(
            expect.arrayContaining([
              "episode_sub_pub_covering",
              "episode_pub_covering",
              "episode_duration_id",
              "episode_state_covering",
              "episode_state_starred",
              "episode_state_played",
              "entry_index_in_progress"
            ])
          )

          // Repeated prepared statement execution + constraint error recovery
          yield* sql`INSERT INTO setting (key, value) VALUES ('k1', '"v1"')`
          const duplicate = yield* Effect.exit(
            sql`INSERT INTO setting (key, value) VALUES ('k1', '"v2"')`
          )
          expect(duplicate._tag).toBe("Failure")
          yield* sql`INSERT INTO setting (key, value) VALUES ('k2', '"v2"')`
          const rows = yield* sql<{ key: string; value: string }>`
            SELECT key, value FROM setting WHERE key IN ('k1', 'k2') ORDER BY key`
          expect(rows).toEqual([
            { key: "k1", value: '"v1"' },
            { key: "k2", value: '"v2"' }
          ])

          // Multi-statement SQL executes sequentially without pre-preparing later statements,
          // and errors clean up statement handles without leaking.
          yield* sql.unsafe(
            "BEGIN; CREATE TEMP TABLE t_seq (x INTEGER); INSERT INTO t_seq VALUES (42); COMMIT;"
          )
          const seqRows = yield* sql.unsafe<{ x: number }>("SELECT x FROM t_seq")
          expect(seqRows).toEqual([{ x: 42 }])

          const multiFail = yield* Effect.exit(
            sql.unsafe("SELECT 1; SELECT * FROM does_not_exist_table;")
          )
          expect(multiFail._tag).toBe("Failure")
          const afterFail = yield* sql<{ ok: number }>`SELECT 1 AS ok`
          expect(afterFail).toEqual([{ ok: 1 }])
        }).pipe(Effect.provide(LocalDb.layerWeb(name).pipe(Layer.provide(Reactivity.layer))))
      })
  )

  it.effect("exports WAL OPFS databases as deserialize-compatible bytes", () =>
    Effect.gen(function* () {
      const name = `test-export-${crypto.randomUUID()}.db`
      const exported = yield* Effect.gen(function* () {
        const sqlite = yield* SqliteClient.SqliteClient
        yield* sqlite`INSERT INTO setting (key, value) VALUES ('exported', '"wal-ok"')`
        const bytes = yield* sqlite.export
        // Still usable in WAL mode after export.
        yield* sqlite`INSERT INTO setting (key, value) VALUES ('after-export', '"still-ok"')`
        const [after] = yield* sqlite<{ value: string }>`
          SELECT value FROM setting WHERE key = 'after-export'`
        expect(after?.value).toBe('"still-ok"')
        return bytes
      }).pipe(Effect.provide(LocalDb.layerWeb(name).pipe(Layer.provide(Reactivity.layer))))

      expect(exported[18]).toBe(1)
      expect(exported[19]).toBe(1)

      const imported = yield* Effect.gen(function* () {
        const mem = yield* SqliteClient.SqliteClient
        yield* mem.import(exported)
        const [row] = yield* mem<{ value: string }>`
          SELECT value FROM setting WHERE key = 'exported'`
        return row?.value
      }).pipe(Effect.provide(SqliteClient.layerMemory({}).pipe(Layer.provide(Reactivity.layer))))
      expect(imported).toBe('"wal-ok"')
    })
  )
})

describe("StateStore over SQLite WASM", () => {
  it.effect("saves and reloads user State in the browser database", () =>
    Effect.gen(function* () {
      const settings = new PlaybackSettings.PlaybackSettings({
        speed: 1.2,
        skipIntro: Units.Seconds.make(0),
        skipOutro: Units.Seconds.make(0),
        volumeBoost: false
      })
      const initial = State.initial(settings)
      const changed = State.apply(
        initial,
        Schema.decodeUnknownSync(Operation.Change)({
          _tag: "AddEntry",
          playlistId: "default",
          episodeId: "ep-1",
          placement: "last"
        }),
        { at: Units.EpochMillis.make(1) }
      )
      const reloaded = yield* Effect.gen(function* () {
        yield* StateStore.save(null, changed)
        return yield* StateStore.load(settings)
      }).pipe(Effect.provide(LocalDb.layerMemory.pipe(Layer.provide(Reactivity.layer))))
      expect(reloaded.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["ep-1"])
    })
  )
})
