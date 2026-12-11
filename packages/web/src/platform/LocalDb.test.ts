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
