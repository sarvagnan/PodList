import {
  Device,
  Ids,
  type Listening,
  Operation,
  type PlaybackSettings,
  Protocol,
  State,
  StateStore,
  Units
} from "@podlist/domain"
import { Context, Duration, Effect, Layer, Queue, Schema, Semaphore, SubscriptionRef } from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { SqlClient } from "effect/sql"
import {
  catalogueKey,
  type DataStatus,
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey,
  type RecordBatch
} from "../data/DataLayer.ts"
import { LocalWork } from "../platform/LocalWork.ts"
import { getCoreWasm } from "../platform/CoreWasm.ts"
import { restoreStateClasses } from "../platform/workerState.ts"
import { episodeRow, insertCatalogueRows, subscriptionRow } from "./Catalogue.ts"
import { hasEarlierTimelinePoint } from "./positionReports.ts"
import { Offline, SyncBlocked, Transport } from "./Transport.ts"

export type { DataStatus as SyncStatus } from "../data/DataLayer.ts"
export { catalogueKey } from "../data/DataLayer.ts"

// Offline-first sync (ADR 0003). Every edit becomes an Operation in a local outbox and is
// applied at once to the local State, so the UI never waits for the network. A sync
// pushes the outbox, pulls the server's operations since the last cursor, and rebuilds:
// confirmed State = the server's; local State = confirmed + whatever is still unsent.
// Network calls happen outside the lock, so editing never waits on a slow connection.

const OperationJson = Schema.fromJsonString(Operation.Operation)
const encodeOperationRaw = Schema.encodeSync(Operation.Operation)
const OperationsJson = Schema.fromJsonString(Schema.Array(Operation.Operation))

const deepEqual = (a: unknown, b: unknown): boolean => {
  if (Object.is(a, b)) return true
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return false
  if (Array.isArray(a) || Array.isArray(b)) {
    if (!Array.isArray(a) || !Array.isArray(b) || a.length !== b.length) return false
    for (let i = 0; i < a.length; i++) {
      if (!deepEqual(a[i], b[i])) return false
    }
    return true
  }
  const aObj = a as Record<string, unknown>
  const bObj = b as Record<string, unknown>
  const aKeys = Object.keys(aObj)
  const bKeys = Object.keys(bObj)
  if (aKeys.length !== bKeys.length) return false
  for (let i = 0; i < aKeys.length; i++) {
    const key = aKeys[i]!
    if (!Object.hasOwn(bObj, key) || !deepEqual(aObj[key], bObj[key])) return false
  }
  return true
}

const sameOperation = (a: Operation.Operation, b: Operation.Operation): boolean =>
  a.id === b.id &&
  a.deviceId === b.deviceId &&
  a.sequence === b.sequence &&
  a.recordedAt === b.recordedAt &&
  a.change._tag === b.change._tag &&
  deepEqual(encodeOperationRaw(a), encodeOperationRaw(b))
const StateJson = Schema.fromJsonString(State.State)
const InFlightPushJson = Schema.fromJsonString(
  Schema.Struct({
    sentUpToSeq: Schema.Int,
    operations: Schema.Array(Operation.Operation)
  })
)

const CONFIRMED_DELTA_PREFIX = "confirmedDelta:"
const CONFIRMED_DELTA_END = "confirmedDelta;"
const CONFIRMED_DELTA_COMPACT_THRESHOLD = 256
const emptyDirty: StateStore.QueryChanges = {
  played: false,
  episodeFacts: false,
  entries: false,
  progress: false
}

/** Reads the durable confirmed State by replaying any incremental confirmedDelta journal rows. */
export const readConfirmedState = (
  defaults: PlaybackSettings.PlaybackSettings,
  decodeState?: (json: string) => Effect.Effect<State.State>
) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const [baseRow] = yield* sql<{ value: string }>`
      SELECT value FROM sync_meta WHERE key = 'confirmedState'`
    let confirmed =
      baseRow === undefined
        ? State.initial(defaults)
        : decodeState !== undefined
          ? yield* decodeState(baseRow.value)
          : Schema.decodeSync(StateJson)(baseRow.value)
    const deltaRows = yield* sql<{ key: string; value: string }>`
      SELECT key, value FROM sync_meta
      WHERE key >= ${CONFIRMED_DELTA_PREFIX} AND key < ${CONFIRMED_DELTA_END}
      ORDER BY key`
    let deltaOps = 0
    let deltaSeq = 0
    for (let i = 0; i < deltaRows.length; i++) {
      const row = deltaRows[i]!
      const ops = Schema.decodeSync(OperationsJson)(row.value)
      if (ops.length > 0) {
        confirmed = State.applyOperations(confirmed, ops).state
        deltaOps += ops.length
      }
      const parsed = Number(row.key.slice(CONFIRMED_DELTA_PREFIX.length))
      if (Number.isFinite(parsed) && parsed > deltaSeq) deltaSeq = parsed
    }
    return {
      confirmed,
      deltaOps,
      deltaSeq,
      hasBase: baseRow !== undefined
    }
  })

const minPollDelayMillis = 60_000
const maxPollDelayMillis = 5 * 60_000

export interface LiveCursors {
  readonly state: number
  readonly library: number
}

export interface LiveSyncListener {
  readonly onCursors: (
    cursors: LiveCursors,
    info: { readonly reset: boolean; readonly connected: boolean }
  ) => void
  readonly onConnectionChange: (connected: boolean) => void
}

/** Optional live cursor source (e.g. WebSocket `/api/live` or `/api/live/cursors`). */
export interface LiveSyncHandle {
  readonly start?: (getCursors: () => LiveCursors, listener: LiveSyncListener) => () => void
  readonly checkCursors?: () => Promise<LiveCursors>
}

export class LiveSync extends Context.Service<LiveSync, LiveSyncHandle>()(
  "@podlist/web/LiveSync"
) {}

const mergeListeningAmounts = (
  first: ReadonlyArray<Listening.Amount> | undefined,
  second: ReadonlyArray<Listening.Amount> | undefined
): ReadonlyArray<Listening.Amount> | undefined => {
  if (!first?.length && !second?.length) return undefined
  const totals = new Map<
    string,
    {
      readonly day: Listening.Amount["day"]
      readonly subscriptionId: Listening.Amount["subscriptionId"]
      seconds: number
    }
  >()
  for (const amount of [...(first ?? []), ...(second ?? [])]) {
    const key = `${amount.day}\0${amount.subscriptionId}`
    const existing = totals.get(key)
    if (existing) existing.seconds += amount.seconds
    else
      totals.set(key, {
        day: amount.day,
        subscriptionId: amount.subscriptionId,
        seconds: amount.seconds
      })
  }
  return [...totals.values()].map((entry) => ({
    day: entry.day,
    subscriptionId: entry.subscriptionId,
    seconds: Units.Seconds.make(entry.seconds)
  }))
}

/**
 * Coalesces consecutive unpushed reports when the earlier one didn't add a Timeline
 * point and the later one supersedes its Position. Keeps intervening edits in order.
 */
export const coalesceOperations = (
  operations: ReadonlyArray<Operation.Operation>,
  confirmed: State.State,
  sentPrefix: ReadonlyArray<Operation.Operation> = []
): ReadonlyArray<Operation.Operation> => {
  if (operations.length <= 1) return operations
  const coalesced: Array<Operation.Operation> = []
  let projected: State.State | undefined
  let projectedThrough = 0
  // Replay only when a pair could merge. The original operations determine which
  // reports the Timeline keeps, including points from the confirmed or sent prefix.
  const timelineAt = (end: number) => {
    projected ??= State.applyOperations(confirmed, sentPrefix).state
    projected = State.applyOperations(projected, operations.slice(projectedThrough, end)).state
    projectedThrough = end
    return projected
  }
  for (const [index, next] of operations.entries()) {
    const previous = coalesced.at(-1)
    if (
      previous &&
      previous.deviceId === next.deviceId &&
      previous.change._tag === "ReportPosition" &&
      next.change._tag === "ReportPosition" &&
      previous.change.playlistId === next.change.playlistId &&
      previous.change.episodeId === next.change.episodeId &&
      next.change.listenedAt >= previous.change.listenedAt &&
      hasEarlierTimelinePoint(timelineAt(index), previous.change)
    ) {
      const listening = mergeListeningAmounts(previous.change.listening, next.change.listening)
      coalesced[coalesced.length - 1] = new Operation.Operation({
        id: next.id,
        deviceId: next.deviceId,
        sequence: next.sequence,
        recordedAt: next.recordedAt,
        change: {
          ...next.change,
          ...(listening ? { listening } : {})
        }
      })
      continue
    }
    if (
      previous &&
      previous.deviceId === next.deviceId &&
      previous.change._tag === "RecordListening" &&
      next.change._tag === "RecordListening"
    ) {
      const amounts = mergeListeningAmounts(previous.change.amounts, next.change.amounts) ?? []
      coalesced[coalesced.length - 1] = new Operation.Operation({
        id: next.id,
        deviceId: next.deviceId,
        sequence: next.sequence,
        recordedAt: next.recordedAt,
        change: {
          _tag: "RecordListening",
          amounts
        }
      })
      continue
    }
    coalesced.push(next)
  }
  return coalesced
}

export class SyncEngine extends Context.Service<
  SyncEngine,
  {
    /** The local (optimistic) State the UI renders. */
    readonly state: SubscriptionRef.SubscriptionRef<State.State>
    readonly status: SubscriptionRef.SubscriptionRef<DataStatus>
    readonly deviceId: string
    /** Records an edit: queued for the server and applied locally straight away. */
    readonly record: (change: Operation.Change) => Effect.Effect<void>
    readonly recordBatch: RecordBatch
    /** One full sync; fails with Offline when the server can't be reached. */
    readonly sync: Effect.Effect<void, Offline>
    /** Queue mapped source operations and save a destination checkpoint in one transaction. */
    readonly queueBringOver?: (
      operations: ReadonlyArray<Operation.Operation>,
      checkpoint: { readonly key: string; readonly value: string }
    ) => Effect.Effect<void, Offline>
    /** Syncs now, after edits, every minute and when the browser comes back online. */
    readonly runInBackground: Effect.Effect<never>
  }
>()("@podlist/web/SyncEngine") {
  static readonly layer = (options: {
    readonly defaults: PlaybackSettings.PlaybackSettings
    readonly deviceName: string
    readonly deviceKind?: "pwa" | "desktop"
    readonly standalone?: boolean
    readonly live?: LiveSyncHandle
  }) =>
    Layer.effect(
      SyncEngine,
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const reactivity = yield* Reactivity.Reactivity
        const transport = yield* Transport
        const worker = yield* Effect.serviceOption(LocalWork)
        const liveService = yield* Effect.serviceOption(LiveSync)
        const liveHandle =
          options.live ?? (liveService._tag === "Some" ? liveService.value : undefined)
        const lock = yield* Semaphore.make(1)
        const withSql = <A, E>(effect: Effect.Effect<A, E, SqlClient.SqlClient>) =>
          Effect.provideService(effect, SqlClient.SqlClient, sql)

        const getMeta = (key: string) =>
          sql<{ value: string }>`SELECT value FROM sync_meta WHERE key = ${key}`.pipe(
            Effect.map(([row]) => row?.value)
          )
        const setMeta = (key: string, value: string) =>
          sql`INSERT OR REPLACE INTO sync_meta (key, value) VALUES (${key}, ${value})`

        let deviceId = yield* getMeta("deviceId")
        if (deviceId === undefined) {
          deviceId = crypto.randomUUID()
          yield* setMeta("deviceId", deviceId)
        }
        const myDevice = deviceId
        const state = yield* SubscriptionRef.make(
          yield* withSql(
            StateStore.ensure(
              options.defaults,
              worker._tag === "Some"
                ? (rows) =>
                    worker.value
                      .run({ task: "decodeRows", rows })
                      .pipe(Effect.flatMap(restoreStateClasses), Effect.orDie)
                : undefined
            )
          )
        )
        const invalidate = (dirty: StateStore.QueryChanges, catalogue = false) =>
          reactivity.invalidate([
            ...(catalogue ? [catalogueKey] : []),
            ...(dirty.played ? [playedKey] : []),
            ...(dirty.episodeFacts ? [episodeFactsKey] : []),
            ...(dirty.entries ? [entryMembershipKey] : []),
            ...(dirty.progress ? [progressMembershipKey] : [])
          ])
        const triggers = yield* Queue.sliding<void>(1)
        let pendingEdit = false
        let pendingLive = false
        let pendingWake = false
        let pendingConnectionChange = false
        const triggerEdit = () => {
          pendingEdit = true
          return Queue.offer(triggers, undefined)
        }
        const countPending = sql<{ n: number }>`SELECT count(*) AS n FROM outbox`.pipe(
          Effect.map(([row]) => row?.n ?? 0)
        )
        const initialCatalogueCursor = yield* getMeta("catalogueCursor")
        const status = yield* SubscriptionRef.make<DataStatus>({
          pending: options.standalone ? 0 : yield* countPending,
          lastSyncedAt: null,
          error: null,
          ready: options.standalone === true || initialCatalogueCursor !== undefined
        })
        const recordBatch: RecordBatch = (plan) =>
          Effect.gen(function* () {
            const before = yield* SubscriptionRef.get(state)
            const edits = plan(before)
            let step = edits.next()
            if (step.done) return step.value

            const recorded = yield* Effect.gen(function* () {
              let sequence = Number((yield* getMeta("sequence")) ?? "0")
              let after = before
              let catalogue = false
              let serverVersion: number | undefined
              const changes: Operation.Change[] = []
              const operations: Array<{ id: string; seq: number; operation: string }> = []
              const append = (change: Operation.Change, recordedAt: Units.EpochMillis) => {
                const id = Ids.OperationId.make(crypto.randomUUID())
                const operation = new Operation.Operation({
                  id,
                  deviceId: Ids.DeviceId.make(myDevice),
                  sequence,
                  recordedAt,
                  change
                })
                operations.push({
                  id,
                  seq: sequence++,
                  operation: Schema.encodeSync(OperationJson)(operation)
                })
                after = State.apply(after, change, { at: recordedAt })
                changes.push(change)
              }
              for (let processed = 0; !step.done; processed++) {
                const change = step.value
                const at = Units.EpochMillis.make(Date.now())
                if (options.standalone) {
                  if (change._tag === "SetSubscriptionOverrides") {
                    yield* sql`UPDATE subscription SET
                      playback_settings = ${JSON.stringify(change.playbackSettings)},
                      played_threshold = ${change.playedThreshold}
                      WHERE id = ${change.subscriptionId}`
                    catalogue = true
                  }
                  if (change._tag === "MarkSubscriptionPlayed") {
                    const episodes = yield* sql<{ id: string }>`
                      SELECT id FROM episode WHERE subscription_id = ${change.subscriptionId}
                      ORDER BY published, id`
                    for (const [index, { id }] of episodes.entries()) {
                      if (index % 32 === 31) yield* Effect.yieldNow
                      if (after.episodeStates[id]?.played != null) continue
                      append(
                        Schema.decodeUnknownSync(Operation.Change)({
                          _tag: "MarkPlayed",
                          episodeId: id,
                          source: { _tag: "User" }
                        }),
                        at
                      )
                    }
                  } else append(change, at)
                } else {
                  const minimum =
                    getCoreWasm()?.minimumProtocolVersion(change._tag) ??
                    Protocol.minimumVersion(change._tag) ??
                    Protocol.version + 1
                  if (minimum > Protocol.legacyVersion) {
                    serverVersion ??= yield* (
                      transport.serverVersion ?? Effect.succeed(Protocol.legacyVersion)
                    )
                    if (serverVersion < minimum)
                      return yield* Effect.die(
                        new Error("Update the PodList server to save this change")
                      )
                  }
                  append(change, at)
                }
                if (processed % 32 === 31) yield* Effect.yieldNow
                step = edits.next(after)
              }
              for (let i = 0; i < operations.length; i += 128) {
                const [first, ...rest] = operations.slice(i, i + 128)
                if (first === undefined) break
                if (options.standalone) {
                  const row = ({ seq, operation }: typeof first) => ({ seq, operation })
                  yield* sql`INSERT INTO local_operation ${sql.insert([row(first), ...rest.map(row)])}`
                } else {
                  const row = ({ id, operation }: typeof first) => ({ id, operation })
                  yield* sql`INSERT INTO outbox ${sql.insert([row(first), ...rest.map(row)])}`
                }
              }
              const dirty = yield* withSql(StateStore.saveChanges(before, after, changes))
              yield* setMeta("sequence", String(sequence))
              return { after, catalogue, dirty, count: operations.length, result: step.value }
            }).pipe(sql.withTransaction, Effect.orDie)

            yield* SubscriptionRef.set(state, recorded.after)
            yield* invalidate(recorded.dirty, recorded.catalogue)
            if (!options.standalone) {
              yield* SubscriptionRef.update(status, (s) => ({
                ...s,
                pending: s.pending + recorded.count
              }))
              yield* triggerEdit()
            }
            return recorded.result
          }).pipe(Effect.orDie, Effect.uninterruptible, lock.withPermits(1))

        const record = (change: Operation.Change) =>
          recordBatch(function* () {
            yield change
          })

        if (options.standalone) {
          return SyncEngine.of({
            state,
            status,
            deviceId: myDevice,
            record,
            recordBatch,
            sync: Effect.void,
            runInBackground: Effect.never
          })
        }
        const deviceKind = options.deviceKind ?? "pwa"
        const initialRegistered = yield* getMeta("registered")
        let deviceRegistered =
          initialRegistered !== undefined &&
          (deviceKind !== "desktop" || initialRegistered === "desktop")
        const initialConfirmed = yield* withSql(
          readConfirmedState(
            options.defaults,
            worker._tag === "Some"
              ? (json) =>
                  worker.value
                    .run({ task: "decodeState", json })
                    .pipe(Effect.flatMap(restoreStateClasses), Effect.orDie)
              : undefined
          )
        )
        let confirmed = initialConfirmed.confirmed
        let confirmedDeltaOps = initialConfirmed.deltaOps
        let confirmedDeltaSeq = initialConfirmed.deltaSeq
        let hasConfirmedBase = initialConfirmed.hasBase
        let userCursor = Number((yield* getMeta("userCursor")) ?? "0")
        let catalogueCursor: number | undefined =
          initialCatalogueCursor === undefined ? undefined : Number(initialCatalogueCursor)
        let liveConnected = false
        let liveStateCursor: number | undefined
        let liveLibraryCursor: number | undefined
        let needsFullPull = false

        let inFlightPush: {
          readonly sentUpToSeq: number
          readonly operations: ReadonlyArray<Operation.Operation>
        } | null = null
        const savedInFlight = yield* getMeta("inFlightPush")
        if (savedInFlight !== undefined) {
          try {
            inFlightPush = Schema.decodeSync(InFlightPushJson)(savedInFlight)
          } catch {
            inFlightPush = null
          }
        }

        const syncLock = yield* Semaphore.make(1)
        let blocked: SyncBlocked | undefined

        const outbox = sql<{
          seq: number
          operation: string
        }>`SELECT seq, operation FROM outbox ORDER BY seq`.pipe(
          Effect.map((rows) =>
            rows.map((r) => ({
              seq: r.seq,
              operation: Schema.decodeSync(OperationJson)(r.operation)
            }))
          )
        )

        const queueBringOver = (
          operations: ReadonlyArray<Operation.Operation>,
          checkpoint: { readonly key: string; readonly value: string }
        ) =>
          Effect.gen(function* () {
            const before = yield* SubscriptionRef.get(state)
            const applied = yield* Effect.gen(function* () {
              const fresh: Operation.Operation[] = []
              for (const operation of operations) {
                const rows = yield* sql<{ id: string }>`
                  INSERT INTO outbox (id, operation)
                  VALUES (${operation.id}, ${Schema.encodeSync(OperationJson)(operation)})
                  ON CONFLICT (id) DO NOTHING RETURNING id`
                if (rows.length) fresh.push(operation)
              }
              const after = State.applyOperations(before, fresh).state
              const dirty = yield* withSql(
                StateStore.saveChanges(
                  before,
                  after,
                  fresh.map((o) => o.change)
                )
              )
              yield* setMeta(checkpoint.key, checkpoint.value)
              return { after, dirty, pending: yield* countPending }
            }).pipe(sql.withTransaction)
            yield* SubscriptionRef.set(state, applied.after)
            yield* invalidate(applied.dirty)
            yield* SubscriptionRef.update(status, (previous) => ({
              ...previous,
              pending: applied.pending
            }))
            yield* triggerEdit()
          }).pipe(
            lock.withPermits(1),
            Effect.uninterruptible,
            Effect.mapError(
              () => new Offline("Could not save the Bring Over checkpoint. Try again.")
            )
          )

        const catalogueRows = (since: number) =>
          worker._tag === "Some" && transport.catalogueText
            ? transport.catalogueText(since).pipe(
                Effect.flatMap((json) => worker.value.run({ task: "catalogue", json })),
                Effect.mapError((error) =>
                  error instanceof Offline ? error : new Offline(error.message)
                )
              )
            : transport.catalogue(since).pipe(
                Effect.map((page) => ({
                  cursor: page.cursor,
                  more: page.more,
                  subscriptions: [
                    ...page.subscriptions,
                    ...(page.referencedSubscriptions ?? [])
                  ].map(subscriptionRow),
                  episodes: page.episodes.map(episodeRow)
                }))
              )

        const syncCatalogue = Effect.gen(function* () {
          const storedCursorRaw = yield* getMeta("catalogueCursor").pipe(Effect.orDie)
          let since = Number(storedCursorRaw ?? "0")
          const start = since
          let hasStoredCursor = storedCursorRaw !== undefined
          let receivedRows = false
          for (;;) {
            const page = yield* catalogueRows(since)
            const hasRows = page.subscriptions.length > 0 || page.episodes.length > 0
            if (hasRows || !hasStoredCursor || page.cursor !== since) {
              yield* Effect.gen(function* () {
                if (page.subscriptions.length > 0)
                  yield* withSql(insertCatalogueRows("subscription", page.subscriptions))
                if (page.episodes.length > 0)
                  yield* withSql(insertCatalogueRows("episode", page.episodes))
                yield* setMeta("catalogueCursor", String(page.cursor))
              }).pipe(sql.withTransaction, Effect.orDie)
              hasStoredCursor = true
            }
            catalogueCursor = page.cursor
            if (hasRows) {
              receivedRows = true
              yield* reactivity.invalidate([catalogueKey])
            }
            since = page.cursor
            if (!page.more) return receivedRows || since !== start
          }
        })

        const sync = (
          syncOptions: {
            readonly retry?: boolean
            readonly forceCatalogue?: boolean
            readonly idlePoll?: boolean
          } = {}
        ) =>
          Effect.gen(function* () {
            const retry = syncOptions.retry ?? false
            const forceCatalogue = syncOptions.forceCatalogue ?? true
            const idlePoll = syncOptions.idlePoll ?? false
            if (retry) blocked = undefined
            if (blocked) return yield* Effect.fail(blocked)
            if (!deviceRegistered) {
              const registered = yield* getMeta("registered").pipe(Effect.orDie)
              // Older Electron builds saved "1" after registering this ID as a PWA.
              if (
                registered === undefined ||
                (deviceKind === "desktop" && registered !== "desktop")
              ) {
                yield* transport.registerDevice(
                  Schema.decodeUnknownSync(Device.Device)({
                    id: myDevice,
                    name: options.deviceName,
                    kind: deviceKind,
                    registeredAt: Date.now()
                  })
                )
                yield* setMeta("registered", deviceKind === "desktop" ? deviceKind : "1").pipe(
                  Effect.orDie
                )
              }
              deviceRegistered = true
            }
            // Network first, outside the lock.
            const toSend = yield* outbox.pipe(Effect.orDie)
            const sentUpTo = toSend.at(-1)?.seq ?? 0
            let pushedOps: ReadonlyArray<Operation.Operation> = []
            let wasCoalescedOrResumed = false
            if (toSend.length > 0) {
              const activeInFlight =
                inFlightPush !== null && toSend.some((row) => row.seq <= inFlightPush!.sentUpToSeq)
                  ? inFlightPush
                  : null
              const freshRows =
                activeInFlight === null
                  ? toSend
                  : toSend.filter((row) => row.seq > activeInFlight.sentUpToSeq)
              const freshCoalesced = coalesceOperations(
                freshRows.map((row) => row.operation),
                confirmed,
                activeInFlight?.operations
              )
              const pushOperations =
                activeInFlight === null
                  ? freshCoalesced
                  : [...activeInFlight.operations, ...freshCoalesced]
              wasCoalescedOrResumed =
                activeInFlight !== null || freshCoalesced.length !== toSend.length
              pushedOps = pushOperations
              const nextInFlight = { sentUpToSeq: sentUpTo, operations: pushOperations }
              const changedInFlight =
                inFlightPush === null || inFlightPush.sentUpToSeq !== nextInFlight.sentUpToSeq
              inFlightPush = nextInFlight
              // Persist frozen pushed payloads so a lost-response retry never mutates or
              // double-counts already-sent operations even across a process restart.
              if (changedInFlight) {
                yield* setMeta(
                  "inFlightPush",
                  Schema.encodeSync(InFlightPushJson)(nextInFlight)
                ).pipe(Effect.orDie)
              }
              yield* transport.push(pushOperations)
            }

            let skipPull = false
            let skipCatalogue = false
            if (!forceCatalogue && catalogueCursor !== undefined) {
              if (liveConnected) {
                if (
                  toSend.length === 0 &&
                  !needsFullPull &&
                  liveStateCursor !== undefined &&
                  liveStateCursor === userCursor
                ) {
                  skipPull = true
                }
                if (liveLibraryCursor !== undefined && liveLibraryCursor === catalogueCursor) {
                  skipCatalogue = true
                }
              } else if (idlePoll && toSend.length === 0 && liveHandle?.checkCursors) {
                const checked = yield* Effect.tryPromise(() => liveHandle.checkCursors!()).pipe(
                  Effect.option
                )
                if (checked._tag === "Some") {
                  if (checked.value.state < userCursor) needsFullPull = true
                  if (!needsFullPull && checked.value.state === userCursor) skipPull = true
                  if (checked.value.library === catalogueCursor) skipCatalogue = true
                }
              }
            }

            let changed = sentUpTo > 0
            if (!skipPull) {
              const storedCursorRaw = yield* getMeta("userCursor").pipe(Effect.orDie)
              const storedCursor = Number(storedCursorRaw ?? "0")
              const cursor = needsFullPull ? 0 : storedCursor
              const pulled = yield* transport.pull(cursor)

              // Idle no-op pull fast path: no snapshot, no ops, nothing sent, cursor unchanged.
              if (
                pulled.snapshot === null &&
                pulled.operations.length === 0 &&
                sentUpTo === 0 &&
                storedCursorRaw !== undefined &&
                pulled.cursor === storedCursor
              ) {
                userCursor = pulled.cursor
                needsFullPull = false
                yield* SubscriptionRef.update(status, (s) => ({
                  ...s,
                  lastSyncedAt: Date.now(),
                  error: null,
                  syncBlocked: undefined
                }))
              } else {
                const isPureEchoCandidate =
                  !wasCoalescedOrResumed &&
                  sentUpTo > 0 &&
                  pulled.snapshot === null &&
                  pulled.operations.length === pushedOps.length &&
                  pulled.operations.every(
                    (op, i) => pushedOps[i] !== undefined && sameOperation(op, pushedOps[i]!)
                  )

                const snapshotChanged =
                  pulled.snapshot !== null && (pulled.snapshot !== confirmed || !hasConfirmedBase)
                const confirmedChanged = snapshotChanged || pulled.operations.length > 0
                const shouldCompact =
                  snapshotChanged ||
                  (confirmedChanged &&
                    (!hasConfirmedBase ||
                      confirmedDeltaOps + pulled.operations.length >=
                        CONFIRMED_DELTA_COMPACT_THRESHOLD))

                const preparedNextConfirmed =
                  !isPureEchoCandidate || shouldCompact
                    ? (pulled.snapshot ??
                      (pulled.operations.length === 0
                        ? confirmed
                        : State.applyOperations(confirmed, pulled.operations).state))
                    : undefined

                let fullConfirmedJson: string | undefined
                let deltaOpsJson: string | undefined
                if (shouldCompact && preparedNextConfirmed !== undefined) {
                  fullConfirmedJson =
                    worker._tag === "Some"
                      ? yield* worker.value
                          .run({ task: "encodeState", state: preparedNextConfirmed })
                          .pipe(Effect.mapError((error) => new Offline(error.message)))
                      : JSON.stringify(preparedNextConfirmed)
                } else if (confirmedChanged && pulled.operations.length > 0) {
                  deltaOpsJson = Schema.encodeSync(OperationsJson)(pulled.operations)
                }

                // Keep edits made while the server and Worker were preparing the confirmed State.
                yield* Effect.gen(function* () {
                  const durable = yield* Effect.gen(function* () {
                    if (sentUpTo > 0) {
                      yield* sql`DELETE FROM outbox WHERE seq <= ${sentUpTo}`
                      yield* sql`DELETE FROM sync_meta WHERE key = 'inFlightPush'`
                    }
                    const stillPending = (yield* outbox).map((o) => o.operation)
                    const before = yield* SubscriptionRef.get(state)
                    const pureEcho = isPureEchoCandidate && stillPending.length === 0
                    const nextConfirmed = pureEcho
                      ? before
                      : (preparedNextConfirmed ??
                        State.applyOperations(confirmed, pulled.operations).state)
                    const after = pureEcho
                      ? before
                      : !confirmedChanged && sentUpTo === 0
                        ? before
                        : State.applyOperations(nextConfirmed, stillPending).state
                    const dirty =
                      after === before
                        ? emptyDirty
                        : yield* withSql(
                            StateStore.saveChanges(
                              before,
                              after,
                              sentUpTo === 0 &&
                                pulled.snapshot === null &&
                                stillPending.length === 0
                                ? pulled.operations.map((o) => o.change)
                                : undefined
                            )
                          )
                    if (fullConfirmedJson !== undefined) {
                      yield* setMeta("confirmedState", fullConfirmedJson)
                      if (confirmedDeltaOps > 0 || confirmedDeltaSeq > 0) {
                        yield* sql`DELETE FROM sync_meta
                          WHERE key >= ${CONFIRMED_DELTA_PREFIX} AND key < ${CONFIRMED_DELTA_END}`
                      }
                    } else if (deltaOpsJson !== undefined) {
                      const nextSeq = confirmedDeltaSeq + 1
                      const deltaKey = `${CONFIRMED_DELTA_PREFIX}${String(nextSeq).padStart(6, "0")}`
                      yield* setMeta(deltaKey, deltaOpsJson)
                    }
                    if (storedCursorRaw === undefined || pulled.cursor !== storedCursor) {
                      yield* setMeta("userCursor", String(pulled.cursor))
                    }
                    return { nextConfirmed, after, before, dirty, pending: stillPending.length }
                  }).pipe(sql.withTransaction)
                  confirmed = durable.nextConfirmed
                  if (fullConfirmedJson !== undefined) {
                    hasConfirmedBase = true
                    confirmedDeltaOps = 0
                    confirmedDeltaSeq = 0
                  } else if (deltaOpsJson !== undefined) {
                    confirmedDeltaOps += pulled.operations.length
                    confirmedDeltaSeq += 1
                  }
                  userCursor = pulled.cursor
                  needsFullPull = false
                  if (sentUpTo > 0) inFlightPush = null
                  if (durable.after !== durable.before)
                    yield* SubscriptionRef.set(state, durable.after)
                  if (
                    durable.dirty.played ||
                    durable.dirty.episodeFacts ||
                    durable.dirty.entries ||
                    durable.dirty.progress
                  ) {
                    yield* invalidate(durable.dirty)
                  }
                  yield* SubscriptionRef.update(status, (s) => ({
                    ...s,
                    pending: durable.pending,
                    lastSyncedAt: Date.now(),
                    error: null,
                    syncBlocked: undefined
                  }))
                }).pipe(Effect.orDie, Effect.uninterruptible, lock.withPermits(1))

                if (
                  pulled.snapshot !== null ||
                  pulled.operations.length > 0 ||
                  pulled.cursor !== storedCursor
                ) {
                  changed = true
                }
              }
            }

            if (!skipCatalogue) {
              const catalogueChanged = yield* syncCatalogue
              if (catalogueChanged) changed = true
            }
            yield* SubscriptionRef.update(status, (s) => ({ ...s, ready: true }))
            return changed
          }).pipe(
            Effect.tapError((e) => {
              if (e instanceof SyncBlocked) blocked = e
              return SubscriptionRef.update(status, (s) => ({
                ...s,
                error: blocked?.message ?? e.message,
                ...(blocked ? { syncBlocked: blocked.reason } : {})
              }))
            }),
            syncLock.withPermits(1)
          )

        const runInBackground = Effect.gen(function* () {
          // Sync when the connection returns, and when the app is looked at again (the
          // phone brought back from the background), so it never shows a stale Library.
          const online = () => {
            pendingWake = true
            Queue.offerUnsafe(triggers, undefined)
          }
          const visible = () => {
            if (document.visibilityState === "visible") {
              pendingWake = true
              Queue.offerUnsafe(triggers, undefined)
            }
          }
          const listener: LiveSyncListener = {
            onCursors: (cursors, info) => {
              const wasConnected = liveConnected
              liveConnected = info.connected
              liveStateCursor = cursors.state
              liveLibraryCursor = cursors.library
              if (info.reset || cursors.state < userCursor) needsFullPull = true
              const stateChanged = needsFullPull || cursors.state !== userCursor
              const libraryChanged =
                catalogueCursor === undefined || cursors.library !== catalogueCursor
              if (stateChanged || libraryChanged) {
                pendingLive = true
                Queue.offerUnsafe(triggers, undefined)
              } else if (wasConnected !== liveConnected) {
                pendingConnectionChange = true
                Queue.offerUnsafe(triggers, undefined)
              }
            },
            onConnectionChange: (connected) => {
              if (liveConnected === connected) return
              liveConnected = connected
              if (!connected) {
                liveStateCursor = undefined
                liveLibraryCursor = undefined
              }
              pendingConnectionChange = true
              Queue.offerUnsafe(triggers, undefined)
            }
          }
          yield* Effect.acquireRelease(
            Effect.sync(() => {
              window.addEventListener("online", online)
              document.addEventListener("visibilitychange", visible)
              return liveHandle?.start?.(
                () => ({ state: userCursor, library: catalogueCursor ?? 0 }),
                listener
              )
            }),
            (stopLive) =>
              Effect.sync(() => {
                stopLive?.()
                liveConnected = false
                liveStateCursor = undefined
                liveLibraryCursor = undefined
                window.removeEventListener("online", online)
                document.removeEventListener("visibilitychange", visible)
              })
          )
          // Sync at once on start, so a fresh Device shows its Library without a wait.
          yield* Effect.ignore(sync({ retry: false, forceCatalogue: false }))
          if (liveHandle === undefined) {
            for (;;) {
              yield* Queue.take(triggers).pipe(Effect.timeout(Duration.minutes(1)), Effect.ignore)
              yield* Effect.sleep(Duration.seconds(2)) // let a burst of edits settle
              yield* Queue.clear(triggers)
              yield* Effect.ignore(sync({ retry: false, forceCatalogue: false }))
            }
          }
          let pollDelayMillis = minPollDelayMillis
          for (;;) {
            const woke = liveConnected
              ? yield* Queue.take(triggers).pipe(Effect.as(true))
              : yield* Queue.take(triggers).pipe(
                  Effect.as(true),
                  Effect.timeoutOption(Duration.millis(pollDelayMillis)),
                  Effect.map((option) => option._tag === "Some")
                )
            const hadEdit = pendingEdit
            const hadLive = pendingLive
            const hadWake = pendingWake
            const hadConnectionChange = pendingConnectionChange
            pendingEdit = false
            pendingLive = false
            pendingWake = false
            pendingConnectionChange = false

            if (woke && hadConnectionChange && !hadEdit && !hadLive && !hadWake) {
              if (liveConnected) pollDelayMillis = minPollDelayMillis
              continue
            }

            if (hadEdit) {
              yield* Effect.sleep(Duration.seconds(2)) // let a burst of edits settle
              pendingEdit = false
              yield* Queue.clear(triggers)
            }

            const changed = yield* sync({
              retry: false,
              forceCatalogue: false,
              idlePoll: !woke
            }).pipe(Effect.orElseSucceed(() => false))

            if (hadEdit || hadLive || hadWake || changed || liveConnected) {
              pollDelayMillis = minPollDelayMillis
            } else {
              pollDelayMillis = Math.min(pollDelayMillis * 2, maxPollDelayMillis)
            }
          }
        }).pipe(Effect.scoped) as Effect.Effect<never>

        return SyncEngine.of({
          state,
          status,
          deviceId: myDevice,
          record,
          recordBatch,
          sync: sync({ retry: true, forceCatalogue: true }).pipe(Effect.asVoid),
          queueBringOver,
          runInBackground
        })
      })
    )
}
