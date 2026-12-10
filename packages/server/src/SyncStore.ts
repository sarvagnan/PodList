import { Sync } from "@podlist/api"
import {
  type Device,
  Ids,
  Operation,
  PlaybackSettings,
  Protocol,
  State,
  StateStore,
  Units
} from "@podlist/domain"
import { Context, Effect, Layer, Option, Schema, Semaphore } from "effect"
import { SqlClient } from "effect/sql"
import * as LibraryCursor from "./LibraryCursor.ts"

// The server's copy of the user's State and the log of every operation applied to it
// (ADR 0003). Pushes are serialised; each runs in one transaction.

const OperationJson = Schema.fromJsonString(Operation.Operation)
const encodeOperation = Schema.encodeSync(OperationJson)
const decodeOperationObject = Schema.decodeUnknownSync(Operation.Operation)

const makeExpandedMarkPlayed = (o: Operation.Operation, episodeId: string): Operation.Operation =>
  Object.assign(Object.create(Operation.Operation.prototype) as Operation.Operation, {
    id: Ids.OperationId.make(`${o.id}:${episodeId}`),
    deviceId: o.deviceId,
    sequence: o.sequence,
    recordedAt: o.recordedAt,
    change: {
      _tag: "MarkPlayed" as const,
      episodeId: Ids.EpisodeId.make(episodeId),
      source: { _tag: "User" as const }
    }
  })

/** Server-only tables, migrated separately from the shared schema. */
export const migrations = {
  "0001_sync_log": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`CREATE TABLE device (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      kind TEXT NOT NULL,
      registered_at INTEGER NOT NULL
    )`
    yield* sql`CREATE TABLE operation_log (
      seq INTEGER PRIMARY KEY AUTOINCREMENT,
      id TEXT NOT NULL UNIQUE,
      device_id TEXT NOT NULL,
      received_at INTEGER NOT NULL,
      operation TEXT NOT NULL
    )`
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

/** Additive server migration indexing `change_tag` on `operation_log` for fast `pull(0)`. */
export const performanceMigrations = {
  "0009_operation_log_change_tag": Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* sql`ALTER TABLE operation_log ADD COLUMN change_tag TEXT`
    yield* sql`UPDATE operation_log SET change_tag = json_extract(operation, '$.change._tag') WHERE change_tag IS NULL`
    yield* sql`CREATE INDEX operation_log_change_tag ON operation_log (change_tag)`
  })
} satisfies Record<string, Effect.Effect<void, unknown, SqlClient.SqlClient>>

export const defaultPlaybackSettings = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

interface CachedState {
  readonly state: State.State
  readonly hasState: boolean
  readonly cursor: number
  readonly stateWriteVersion: number
  readonly dataVersion: number
}

export class SyncStore extends Context.Service<
  SyncStore,
  {
    readonly registerDevice: (device: Device.Device) => Effect.Effect<Device.Device>
    readonly push: (
      operations: ReadonlyArray<Operation.Operation>
    ) => Effect.Effect<{ readonly cursor: number; readonly accepted: number }>
    readonly pull: (
      since: number,
      clientVersion?: number
    ) => Effect.Effect<
      {
        readonly cursor: number
        readonly snapshot: State.State | null
        readonly operations: ReadonlyArray<Operation.Operation>
      },
      Sync.UpdateRequired
    >
  }
>()("@podlist/server/SyncStore") {
  static readonly layer = Layer.effect(
    SyncStore,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const lock = yield* Semaphore.make(1)
      let cached: CachedState | undefined

      const loadState = StateStore.load(defaultPlaybackSettings).pipe(
        Effect.provideService(SqlClient.SqlClient, sql)
      )
      const saveFull = (after: State.State) =>
        StateStore.save(null, after).pipe(Effect.provideService(SqlClient.SqlClient, sql))
      const saveIncremental = (
        before: State.State,
        after: State.State,
        changes: ReadonlyArray<Operation.Change>
      ) =>
        StateStore.saveChanges(before, after, changes).pipe(
          Effect.provideService(SqlClient.SqlClient, sql)
        )

      const stateProbe = sql<{ cursor: number | null; hasState: number }>`
        SELECT
          (SELECT max(seq) FROM operation_log) AS cursor,
          EXISTS (SELECT 1 FROM setting LIMIT 1) AS hasState`.pipe(
        Effect.map((rows) => ({
          cursor: rows[0]?.cursor ?? 0,
          hasState: (rows[0]?.hasState ?? 0) === 1
        }))
      )

      const readDataVersion = sql
        .unsafe<{ data_version: number }>("PRAGMA data_version")
        .pipe(Effect.map((rows) => rows[0]?.data_version ?? 0))

      const isTopLevelTransaction = Effect.map(
        Effect.serviceOption(sql.transactionService),
        Option.isNone
      )

      const loadAuthoritativeState = (allowCache: boolean) =>
        Effect.gen(function* () {
          const probe = yield* stateProbe
          const dataVersion = yield* readDataVersion
          const writeVer = StateStore.writeVersion(sql)
          if (
            allowCache &&
            cached !== undefined &&
            cached.cursor === probe.cursor &&
            cached.hasState === probe.hasState &&
            cached.stateWriteVersion === writeVer &&
            cached.dataVersion === dataVersion
          ) {
            return cached
          }
          const state = yield* loadState
          const next: CachedState = {
            state,
            hasState: probe.hasState,
            cursor: probe.cursor,
            stateWriteVersion: StateStore.writeVersion(sql),
            dataVersion
          }
          if (allowCache) cached = next
          return next
        })

      const registerDevice = (device: Device.Device) =>
        sql`INSERT INTO device ${sql.insert({
          id: device.id,
          name: device.name,
          kind: device.kind,
          registered_at: device.registeredAt
        })}
          ON CONFLICT (id) DO UPDATE SET name = excluded.name, kind = excluded.kind`.pipe(
          Effect.as(device),
          Effect.orDie
        )

      /**
       * Changes that need the Library catalogue are resolved here, so every Device
       * replays the same concrete operations: marking a whole Subscription Played
       * becomes one Played per Episode, and Subscription overrides update the
       * catalogue record.
       */
      const expandServerSide = (o: Operation.Operation, state: State.State) =>
        Effect.gen(function* () {
          const change = o.change
          if (change._tag === "SetSubscriptionOverrides") {
            yield* sql`UPDATE subscription SET
                playback_settings = ${JSON.stringify(change.playbackSettings)},
                played_threshold = ${change.playedThreshold}
              WHERE id = ${change.subscriptionId}`
            return [o]
          }
          if (change._tag !== "MarkSubscriptionPlayed") return [o]
          const episodes = yield* sql<{ id: string }>`
            SELECT e.id FROM episode e
            WHERE e.subscription_id = ${change.subscriptionId}
            ORDER BY e.published`
          const result: Array<Operation.Operation> = [o]
          for (let i = 0; i < episodes.length; i++) {
            const id = episodes[i]!.id
            const epState = Object.hasOwn(state.episodeStates, id)
              ? state.episodeStates[id]
              : undefined
            if (epState?.played == null) {
              result.push(makeExpandedMarkPlayed(o, id))
            }
          }
          return result
        })

      const push = (operations: ReadonlyArray<Operation.Operation>) => {
        const stored = Effect.gen(function* () {
          const allowCache = yield* isTopLevelTransaction
          return yield* Effect.gen(function* () {
            const seenIds = new Set<string>()
            if (operations.length > 0) {
              const ids = operations.map((o) => o.id)
              for (let offset = 0; offset < ids.length; offset += 500) {
                const chunk = ids.slice(offset, offset + 500)
                const rows = yield* sql<{
                  id: string
                }>`SELECT id FROM operation_log WHERE ${sql.in("id", chunk)}`
                for (let i = 0; i < rows.length; i++) seenIds.add(rows[i]!.id)
              }
            }
            const unique: Array<Operation.Operation> = []
            for (let i = 0; i < operations.length; i++) {
              const o = operations[i]!
              if (seenIds.has(o.id)) continue
              seenIds.add(o.id)
              unique.push(o)
            }

            if (unique.length === 0) {
              const probe = yield* stateProbe
              return { cursor: probe.cursor, accepted: 0 }
            }

            const current = yield* loadAuthoritativeState(allowCache)
            // Expand against the result of preceding intentions in this push, not
            // the pre-push episode_state index (ADR 0003's ordered replay).
            const expanded: Array<Operation.Operation> = []
            const changes: Array<Operation.Change> = []
            let after = current.state
            for (const operation of unique) {
              const concrete = yield* expandServerSide(operation, after)
              after = State.applyOperations(after, concrete).state
              for (let i = 0; i < concrete.length; i++) {
                const item = concrete[i]!
                expanded.push(item)
                changes.push(item.change)
              }
            }

            if (current.hasState) {
              yield* saveIncremental(current.state, after, changes)
            } else {
              yield* saveFull(after)
            }

            const now = Date.now()
            for (let offset = 0; offset < expanded.length; offset += 128) {
              const [first, ...rest] = expanded.slice(offset, offset + 128).map((o) => ({
                id: o.id,
                device_id: o.deviceId,
                received_at: now,
                operation: encodeOperation(o),
                change_tag: o.change._tag
              }))
              if (first !== undefined) {
                yield* sql`INSERT INTO operation_log ${sql.insert([first, ...rest])}`
              }
            }

            const [row] = yield* sql<{ cursor: number | null }>`
              SELECT max(seq) AS cursor FROM operation_log`
            const cursor = row?.cursor ?? 0
            yield* sql.afterCommit(
              Effect.sync(() => {
                cached = allowCache
                  ? {
                      state: after,
                      hasState: true,
                      cursor,
                      stateWriteVersion: StateStore.writeVersion(sql),
                      dataVersion: current.dataVersion
                    }
                  : undefined
                LibraryCursor.notify(sql)
              })
            )
            return { cursor, accepted: unique.length }
          }).pipe(
            sql.withTransaction,
            Effect.tapError(() =>
              Effect.sync(() => {
                if (allowCache) cached = undefined
              })
            )
          )
        }).pipe(Effect.orDie, lock.withPermits(1))
        // Subscription overrides change the catalogue: a person-made change, announced at once.
        return operations.some((o) => o.change._tag === "SetSubscriptionOverrides")
          ? stored.pipe(LibraryCursor.personMade, Effect.provideService(SqlClient.SqlClient, sql))
          : stored
      }

      const checkProtocolSupport = (types: ReadonlyArray<string>, clientVersion: number) => {
        const unsupported = new Set<string>()
        for (let i = 0; i < types.length; i++) {
          const name = types[i]!
          if ((Protocol.minimumVersion(name) ?? Protocol.version + 1) > clientVersion) {
            unsupported.add(name)
          }
        }
        const unsupportedOperations = [...unsupported].sort()
        if (clientVersion < Protocol.legacyVersion || unsupportedOperations.length > 0) {
          return Effect.fail(
            new Sync.UpdateRequired({
              minimumProtocolVersion: Protocol.requiredVersion(types),
              unsupportedOperations
            })
          )
        }
        return Effect.void
      }

      const pull = (since: number, clientVersion = Protocol.version) =>
        Effect.gen(function* () {
          const allowCache = yield* isTopLevelTransaction
          return yield* Effect.gen(function* () {
            if (since <= 0) {
              const current = yield* loadAuthoritativeState(allowCache)
              const tagRows = yield* sql<{ tag: string | null }>`
                SELECT DISTINCT change_tag AS tag FROM operation_log`
              const types: Array<string> = []
              let hasNullTag = false
              for (let i = 0; i < tagRows.length; i++) {
                const tag = tagRows[i]!.tag
                if (tag === null) hasNullTag = true
                else types.push(tag)
              }
              if (hasNullTag) {
                const fallback = yield* sql<{ tag: string | null }>`
                  SELECT DISTINCT json_extract(operation, '$.change._tag') AS tag
                  FROM operation_log WHERE change_tag IS NULL`
                for (let i = 0; i < fallback.length; i++) {
                  const tag = fallback[i]!.tag
                  if (tag !== null) types.push(tag)
                }
              }
              yield* checkProtocolSupport(types, clientVersion)
              return { cursor: current.cursor, snapshot: current.state, operations: [] }
            }

            const [cursorRow] = yield* sql<{ cursor: number | null }>`
              SELECT max(seq) AS cursor FROM operation_log`
            const cursor = cursorRow?.cursor ?? 0
            const rows = yield* sql<{ operation: string; change_tag: string | null }>`
              SELECT operation, change_tag FROM operation_log WHERE seq > ${since} ORDER BY seq`
            const parsed: Array<unknown> = new Array(rows.length)
            const types: Array<string> = new Array(rows.length)
            for (let i = 0; i < rows.length; i++) {
              const row = rows[i]!
              const obj = JSON.parse(row.operation) as { change: { _tag: string } }
              parsed[i] = obj
              types[i] = row.change_tag ?? obj.change._tag
            }
            yield* checkProtocolSupport(types, clientVersion)
            return {
              cursor,
              snapshot: null,
              operations: parsed.map((obj) => decodeOperationObject(obj))
            }
          }).pipe(sql.withTransaction)
        }).pipe(Effect.catchTag("SqlError", Effect.die))

      return SyncStore.of({ registerDevice, push, pull })
    })
  )
}
