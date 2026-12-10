import { DatabaseSync } from "node:sqlite"
import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { assert, describe, it } from "@effect/vitest"
import { PodListApi, Sync } from "@podlist/api"
import { Device, Operation, State, StateStore } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import { HttpServer } from "effect/http"
import { HttpApiTest } from "effect/http-api"
import { SqlClient } from "effect/sql"
import * as Database from "../src/Database.ts"
import { SyncHandlers } from "../src/Http.ts"
import { SyncStore } from "../src/SyncStore.ts"

const serverAt = (filename: string) =>
  Layer.mergeAll(SyncHandlers, HttpServer.layerServices).pipe(
    Layer.provide(SyncStore.layer),
    Layer.provideMerge(Database.layer(filename))
  )
const client = HttpApiTest.groups(PodListApi, ["sync"])

let n = 0
const op = (deviceId: string, change: unknown) =>
  Schema.decodeUnknownSync(Operation.Operation)({
    id: `${deviceId}-${++n}`,
    deviceId,
    sequence: n,
    recordedAt: 1_000_000 + n,
    change
  })
const add = (deviceId: string, episodeId: string) =>
  op(deviceId, { _tag: "AddEntry", playlistId: "default", episodeId, placement: "last" })
const order = (state: State.State) => state.playlists[0]?.entries.map((e) => e.episodeId)

describe("sync API", () => {
  it.effect("updates the kind when a Device registers again with the same ID", () =>
    Effect.gen(function* () {
      const api = yield* client
      const decodeDevice = Schema.decodeUnknownSync(Device.Device)
      const pwa = decodeDevice({ id: "electron", name: "PodList", kind: "pwa", registeredAt: 1 })
      const desktop = decodeDevice({ ...pwa, kind: "desktop", registeredAt: 2 })
      yield* api.sync.registerDevice({ payload: pwa })
      assert.strictEqual((yield* api.sync.registerDevice({ payload: desktop })).kind, "desktop")

      const sql = yield* SqlClient.SqlClient
      const rows = yield* sql`SELECT id, kind, registered_at FROM device`
      assert.deepStrictEqual(rows, [{ id: "electron", kind: "desktop", registered_at: 1 }])
    }).pipe(Effect.provide(serverAt(":memory:")))
  )

  it.effect("registers a Device and accepts each operation once", () =>
    Effect.gen(function* () {
      const api = yield* client
      const device = Schema.decodeUnknownSync(Device.Device)({
        id: "phone",
        name: "Pixel",
        kind: "pwa",
        registeredAt: 1
      })
      assert.strictEqual((yield* api.sync.registerDevice({ payload: device })).id, "phone")

      const ops = [add("phone", "A"), add("phone", "B")]
      const first = yield* api.sync.push({
        headers: {},
        payload: new Sync.PushRequest({ operations: ops })
      })
      assert.deepStrictEqual(
        { ...first },
        { cursor: 2, accepted: 2, acknowledged: ops.map((o) => o.id) }
      )
      const again = yield* api.sync.push({
        headers: {},
        payload: new Sync.PushRequest({ operations: ops })
      })
      assert.deepStrictEqual(
        { ...again },
        { cursor: 2, accepted: 0, acknowledged: ops.map((o) => o.id) }
      )

      const pulled = yield* api.sync.pull({ headers: {}, query: { since: 0 } })
      assert.deepStrictEqual(order(pulled.snapshot as State.State), ["A", "B"])
    }).pipe(Effect.provide(serverAt(":memory:")))
  )

  it.effect("lets a Device catch up by replaying only the operations it has not seen", () =>
    Effect.gen(function* () {
      const api = yield* client
      yield* api.sync.push({
        headers: {},
        payload: new Sync.PushRequest({ operations: [add("phone", "A")] })
      })
      const phoneView = yield* api.sync.pull({ headers: {}, query: { since: 0 } })

      // Meanwhile the Mac adds and reorders.
      yield* api.sync.push({
        headers: {},
        payload: new Sync.PushRequest({
          operations: [
            add("mac", "B"),
            op("mac", { _tag: "MoveEntry", playlistId: "default", episodeId: "B", after: null })
          ]
        })
      })

      const delta = yield* api.sync.pull({ headers: {}, query: { since: phoneView.cursor } })
      assert.strictEqual(delta.snapshot, null)
      assert.strictEqual(delta.operations.length, 2)
      const replayed = State.applyOperations(
        phoneView.snapshot as State.State,
        delta.operations
      ).state
      const server = (yield* api.sync.pull({ headers: {}, query: { since: 0 } }))
        .snapshot as State.State
      assert.deepStrictEqual(
        Schema.encodeSync(State.State)(replayed),
        Schema.encodeSync(State.State)(server)
      )
      assert.deepStrictEqual(order(server), ["B", "A"])
    }).pipe(Effect.provide(serverAt(":memory:")))
  )

  it.effect("keeps State on disk across restarts", () => {
    const file = join(mkdtempSync(join(tmpdir(), "podlist-")), "sync.db")
    return Effect.gen(function* () {
      yield* Effect.gen(function* () {
        const api = yield* client
        yield* api.sync.push({
          headers: {},
          payload: new Sync.PushRequest({
            operations: [
              add("phone", "A"),
              op("phone", { _tag: "SetStar", episodeId: "A", starred: true })
            ]
          })
        })
      }).pipe(Effect.provide(serverAt(file)))

      const restarted = yield* Effect.gen(function* () {
        const api = yield* client
        return yield* api.sync.pull({ headers: {}, query: { since: 0 } })
      }).pipe(Effect.provide(serverAt(file)))
      assert.deepStrictEqual(order(restarted.snapshot as State.State), ["A"])
      assert.isTrue(restarted.snapshot?.episodeStates.A?.starred)
      assert.strictEqual(restarted.cursor, 2)
    })
  })

  it.effect("uses PRAGMA synchronous = FULL for WAL durability", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const [row] = yield* sql.unsafe<{ synchronous: number }>("PRAGMA synchronous")
      // 2 = FULL in SQLite
      assert.strictEqual(row?.synchronous, 2)
    }).pipe(Effect.provide(serverAt(":memory:")))
  )

  it.effect("does not poison SyncStore cache when a transaction rolls back", () =>
    Effect.gen(function* () {
      const store = yield* SyncStore
      const sql = yield* SqlClient.SqlClient
      yield* store.push([add("phone", "A")])

      const before = yield* store.pull(0)
      assert.deepStrictEqual(order(before.snapshot as State.State), ["A"])

      // Save modified state and call pull(0) inside a transaction that rolls back.
      const modified = State.apply(
        before.snapshot as State.State,
        op("phone", {
          _tag: "CreatePlaylist",
          playlistId: "rolled-back",
          name: "Rolled Back",
          clearOnPlayed: true
        }).change,
        { at: 2_000_000 as never }
      )
      yield* Effect.exit(
        sql.withTransaction(
          Effect.gen(function* () {
            yield* StateStore.save(before.snapshot as State.State, modified)
            const inTx = yield* store.pull(0)
            assert.strictEqual(
              inTx.snapshot?.playlists.some((p) => p.id === "rolled-back"),
              true
            )
            return yield* Effect.fail("rollback")
          })
        )
      )

      const after = yield* store.pull(0)
      assert.strictEqual(
        after.snapshot?.playlists.some((p) => p.id === "rolled-back"),
        false
      )
    }).pipe(Effect.provide(SyncStore.layer.pipe(Layer.provideMerge(Database.layer(":memory:")))))
  )

  it.effect("invalidates SyncStore cache when a second SQLite connection writes", () => {
    const file = join(mkdtempSync(join(tmpdir(), "podlist-sync-multi-")), "sync.db")
    return Effect.gen(function* () {
      const store = yield* SyncStore
      yield* store.push([add("phone", "A")])
      const first = yield* store.pull(0)
      assert.strictEqual(first.snapshot?.playlists.length, 1)

      const other = new DatabaseSync(file)
      try {
        const doc = JSON.stringify({
          id: "external",
          name: "External",
          isDefault: false,
          clearOnPlayed: true,
          entries: [],
          cursor: null,
          history: [],
          timeline: []
        })
        other
          .prepare("INSERT INTO playlist (id, ordinal, doc) VALUES (?, ?, ?)")
          .run("external", 1, doc)
      } finally {
        other.close()
      }

      const second = yield* store.pull(0)
      assert.strictEqual(
        second.snapshot?.playlists.some((p) => p.id === "external"),
        true
      )
    }).pipe(Effect.provide(SyncStore.layer.pipe(Layer.provideMerge(Database.layer(file)))))
  })
})
