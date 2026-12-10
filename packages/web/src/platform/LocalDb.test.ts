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
          expect(sync?.synchronous).toBe(1)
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
        }).pipe(Effect.provide(LocalDb.layerWeb(name).pipe(Layer.provide(Reactivity.layer))))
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
