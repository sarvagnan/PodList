import { PodListApi, Reads } from "@podlist/api"
import {
  Device,
  Ids,
  Listening,
  Operation,
  type PlaybackSettings,
  Protocol,
  State,
  Units
} from "@podlist/domain"
import { Duration, Effect, Layer, Option, Queue, Schema, Semaphore, SubscriptionRef } from "effect"
import { FetchHttpClient, HttpClient, HttpClientError, HttpClientRequest } from "effect/http"
import { HttpApiClient } from "effect/http-api"
import * as Reactivity from "effect/reactivity/Reactivity"
import { noteChapters } from "../lib/showNotes.ts"
import { toPlayerChapter } from "../lib/chapters.ts"
import { getCoreWasm } from "../platform/CoreWasm.ts"
import { hasEarlierTimelinePoint } from "../sync/positionReports.ts"
import { Offline, SyncBlocked, Transport } from "../sync/Transport.ts"
import { BrowserDevice } from "./BrowserDevice.ts"
import {
  catalogueKey,
  DataLayer,
  type DataStatus,
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey,
  type RecordBatch,
  recordSteps,
  viewsKey
} from "./DataLayer.ts"
import type { PlayingLink } from "../platform/Playing.ts"
import { LiveConnection } from "./LiveConnection.ts"
import { PagedRead } from "./PagedRead.ts"

/** Episodes currently present as an Entry in at least one Playlist. */
const entryEpisodeSet = (state: State.State) => {
  const ids = new Set<string>()
  for (const playlist of state.playlists)
    for (const entry of playlist.entries) ids.add(entry.episodeId)
  return ids
}

/** Episodes the server's in-progress filter matches by Position: an Entry somewhere is past 0. */
const startedEpisodes = (state: State.State) => {
  const ids = new Set<string>()
  for (const playlist of state.playlists)
    for (const entry of playlist.entries) if (entry.position > 0) ids.add(entry.episodeId)
  return ids
}

const setsDiffer = (a: ReadonlySet<string>, b: ReadonlySet<string>) =>
  a.size !== b.size || [...a].some((id) => !b.has(id))

/** Fine-grained read invalidation flags for a confirmed State transition. */
const stateChanges = (
  previous: State.State,
  next: State.State,
  pulled: {
    readonly snapshot: State.State | null
    readonly operations: ReadonlyArray<Operation.Operation>
  }
) => {
  if (next === previous) {
    return { played: false, episodeFacts: false, entries: false, progress: false, views: false }
  }
  if (pulled.snapshot !== null) {
    return { played: true, episodeFacts: true, entries: true, progress: true, views: true }
  }
  const views =
    previous.views.length !== next.views.length ||
    previous.views.some((view, index) => view !== next.views[index])
  let played = pulled.operations.some((o) => o.change._tag === "MarkSubscriptionPlayed")
  let starred = false
  if (previous.episodeStates !== next.episodeStates) {
    const ids = new Set<string>()
    if (pulled.operations.some((o) => o.change._tag === "Rewind")) {
      for (const id of Object.keys(previous.episodeStates)) ids.add(id)
      for (const id of Object.keys(next.episodeStates)) ids.add(id)
    } else {
      for (const o of pulled.operations) {
        if (
          o.change._tag === "SetStar" ||
          o.change._tag === "MarkPlayed" ||
          o.change._tag === "MarkUnplayed"
        ) {
          ids.add(o.change.episodeId)
        }
      }
    }
    for (const id of ids) {
      const old = previous.episodeStates[id]
      const current = next.episodeStates[id]
      if (old === current) continue
      played ||= (old?.played != null) !== (current?.played != null)
      starred ||= (old?.starred === true) !== (current?.starred === true)
    }
  }
  const entries =
    previous.playlists !== next.playlists &&
    setsDiffer(entryEpisodeSet(previous), entryEpisodeSet(next))
  const progress =
    previous.playlists !== next.playlists &&
    setsDiffer(startedEpisodes(previous), startedEpisodes(next))
  return {
    played,
    episodeFacts: played || starred,
    entries,
    progress,
    views
  }
}

const mergeListeningAmounts = (
  first: ReadonlyArray<Listening.Amount> | undefined,
  second: ReadonlyArray<Listening.Amount> | undefined
): ReadonlyArray<Listening.Amount> | undefined => {
  if (!first?.length && !second?.length) return undefined
  const merged: Array<Listening.Amount> = []
  for (const amount of [...(first ?? []), ...(second ?? [])]) {
    const index = merged.findIndex(
      (existing) => existing.day === amount.day && existing.subscriptionId === amount.subscriptionId
    )
    if (index < 0) {
      merged.push(amount)
    } else {
      merged[index] = Schema.decodeUnknownSync(Listening.Amount)({
        day: amount.day,
        subscriptionId: amount.subscriptionId,
        seconds: (merged[index]?.seconds ?? 0) + amount.seconds
      })
    }
  }
  return merged
}

// A dropped stats read can be retried once without replaying earlier pages.
// Cursor failures are handled separately, since they require a fresh snapshot.
const retryDroppedRead = {
  times: 1,
  while: (error: unknown) =>
    HttpClientError.isHttpClientError(error) &&
    (error.reason._tag === "TransportError" ||
      // Fetch can also fail after headers arrive, while reading the body.
      (error.reason._tag === "DecodeError" && error.reason.cause instanceof TypeError))
}

interface StatsMembership {
  readonly library: number
  readonly stored: ReadonlySet<string>
  /** null when stored contains every ID from a dense catalogue read. */
  readonly absent: ReadonlySet<string> | null
}

const editSettleMillis = 150
const keepaliveBytes = 64 * 1024

export const serverDataLayer = (options: {
  readonly defaults: PlaybackSettings.PlaybackSettings
  readonly deviceName: string
  readonly origin: string
}) =>
  Layer.effect(
    DataLayer,
    Effect.gen(function* () {
      const transport = yield* Transport
      const reactivity = yield* Reactivity.Reactivity
      const readHeaders = { [Protocol.versionHeader]: String(Protocol.version) }
      const client = yield* HttpApiClient.make(PodListApi, {
        transformClient: HttpClient.mapRequest(HttpClientRequest.prependUrl(options.origin))
      })
      const profile = yield* Effect.acquireRelease(
        Effect.promise(() => BrowserDevice.open()),
        (profile) => Effect.sync(() => profile.close())
      )
      const sequenceBlockSize = 64
      const identity = yield* Effect.promise(() => profile.allocateCount(sequenceBlockSize))
      const reservedRanges: Array<{ next: number; readonly end: number }> = [
        { next: identity.nextSequence, end: identity.nextSequence + sequenceBlockSize }
      ]
      let allocationTail: Promise<void> = Promise.resolve()
      let refillScheduled = false
      const remainingReserved = () => {
        let total = 0
        for (const range of reservedRanges) total += range.end - range.next
        return total
      }
      // Serialize every profile.allocateCount call so reservedRanges stays strictly ascending.
      const enqueueAllocation = (count: number): Promise<void> => {
        const run = allocationTail.then(async () => {
          const allocation = await profile.allocateCount(count)
          reservedRanges.push({
            next: allocation.nextSequence,
            end: allocation.nextSequence + count
          })
        })
        allocationTail = run.catch(() => {})
        return run
      }
      const refillSequences = () => {
        if (refillScheduled) return
        refillScheduled = true
        void enqueueAllocation(sequenceBlockSize)
          .catch(() => {})
          .finally(() => {
            refillScheduled = false
          })
      }
      const takeReservedBatch = (count: number): Array<number> | null => {
        if (remainingReserved() < count) return null
        const sequences: Array<number> = []
        while (sequences.length < count && reservedRanges.length > 0) {
          const head = reservedRanges[0]!
          while (sequences.length < count && head.next < head.end) {
            sequences.push(head.next++)
          }
          if (head.next >= head.end) reservedRanges.shift()
        }
        if (remainingReserved() < 16) refillSequences()
        return sequences
      }
      const allocateBatch = (count: number): Effect.Effect<Array<number>, Offline> =>
        Effect.gen(function* () {
          const immediate = takeReservedBatch(count)
          if (immediate !== null) return immediate
          // Drain any in-flight background refill first so sequences stay strictly monotonic.
          yield* Effect.promise(() => allocationTail)
          const afterRefill = takeReservedBatch(count)
          if (afterRefill !== null) return afterRefill
          const needed = Math.max(sequenceBlockSize, count - remainingReserved())
          yield* Effect.tryPromise({
            try: () => enqueueAllocation(needed),
            catch: (e) => new Offline(String(e))
          })
          const allocated = takeReservedBatch(count)
          if (allocated === null) {
            return yield* Effect.fail(new Offline("Unable to reserve operation sequences"))
          }
          return allocated
        })
      let confirmed = State.initial(options.defaults)
      let cursor = 0
      let libraryCursor: number | null = null
      let reset = false
      let refresh = true
      let registered = yield* Effect.tryPromise(() =>
        profile.isRegistered(identity.id, options.origin)
      ).pipe(Effect.orElseSucceed(() => false))
      let blocked: SyncBlocked | undefined
      let knownOffline = !navigator.onLine
      let catalogueGeneration = 0
      const summaryCache = new Map<string, Reads.EpisodeSummary>()
      let statsMembership: StatsMembership | undefined
      let nextBatchId = 0
      type Pending = Pick<Operation.Operation, "id" | "change" | "recordedAt"> & {
        readonly batchId: number
        operation?: Operation.Operation
        allocating?: boolean
        pushed?: boolean
      }
      let pending: Array<Pending> = []
      const state = yield* SubscriptionRef.make(confirmed)
      const status = yield* SubscriptionRef.make<DataStatus>({
        pending: 0,
        lastSyncedAt: null,
        error: null,
        ready: false,
        writable: !knownOffline
      })
      let playing: PlayingLink | undefined
      const triggers = yield* Queue.sliding<void>(1)
      const flushSignal = yield* Queue.sliding<void>(1)
      let immediate = false
      const requestSync = (kind: "edit" | "immediate") => {
        if (kind === "immediate") {
          immediate = true
          Queue.offerUnsafe(flushSignal, undefined)
        }
        Queue.offerUnsafe(triggers, undefined)
      }
      const lock = yield* Semaphore.make(1)
      const edits = yield* Semaphore.make(1)
      const encodeOperation = (edit: Pending, sequence: number): Operation.Operation =>
        Schema.decodeUnknownSync(Operation.Operation)({
          id: edit.id,
          deviceId: identity.id,
          sequence,
          recordedAt: edit.recordedAt,
          change: Schema.encodeSync(Operation.Change)(edit.change)
        })
      const appendPending = (edit: Pending, before: State.State) => {
        const tail = pending.at(-1)
        if (
          tail !== undefined &&
          !tail.pushed &&
          tail.change._tag === "ReportPosition" &&
          edit.change._tag === "ReportPosition" &&
          tail.change.playlistId === edit.change.playlistId &&
          tail.change.episodeId === edit.change.episodeId &&
          edit.change.listenedAt >= tail.change.listenedAt &&
          hasEarlierTimelinePoint(before, tail.change)
        ) {
          const listening = mergeListeningAmounts(tail.change.listening, edit.change.listening)
          const mergedChange = Schema.decodeUnknownSync(Operation.Change)({
            ...edit.change,
            ...(listening === undefined ? {} : { listening })
          })
          const merged: Pending = {
            id: tail.id,
            batchId: tail.batchId,
            recordedAt: edit.recordedAt,
            change: mergedChange,
            ...(tail.operation === undefined
              ? {}
              : {
                  operation: encodeOperation(
                    {
                      id: tail.id,
                      batchId: tail.batchId,
                      recordedAt: edit.recordedAt,
                      change: mergedChange
                    },
                    tail.operation.sequence
                  )
                })
          }
          pending[pending.length - 1] = merged
          return
        }
        pending.push(edit)
      }
      // Publish only a different State: readers re-render, and every publish is a change to them.
      const updateState = () =>
        SubscriptionRef.updateSome(state, (shown) => {
          const next = pending.length ? State.applyOperations(confirmed, pending).state : confirmed
          return next === shown ? Option.none() : Option.some(next)
        })
      const failure = (error: unknown) => {
        if (error instanceof SyncBlocked) blocked = error
        knownOffline = true
        return SubscriptionRef.update(status, (s) => ({
          ...s,
          error: blocked?.message ?? (error instanceof Error ? error.message : String(error)),
          ...(blocked ? { syncBlocked: blocked.reason } : {}),
          writable: false
        }))
      }
      const sync = Effect.gen(function* () {
        if (blocked) return yield* Effect.fail(blocked)
        if (!registered) {
          yield* transport.registerDevice(
            Schema.decodeUnknownSync(Device.Device)({
              id: identity.id,
              name: options.deviceName,
              kind: "web",
              registeredAt: identity.registeredAt
            })
          )
          registered = true
          yield* Effect.tryPromise(() => profile.markRegistered(identity.id, options.origin)).pipe(
            Effect.ignore
          )
        }
        const sent = yield* Effect.gen(function* () {
          const sent: Array<Pending> = []
          for (const edit of pending) {
            if (edit.allocating) break
            sent.push(edit)
          }
          const unallocated = sent.filter((edit) => edit.operation === undefined)
          if (unallocated.length > 0) {
            const sequences = yield* allocateBatch(unallocated.length)
            for (const [index, edit] of unallocated.entries()) {
              edit.operation = encodeOperation(edit, sequences[index]!)
            }
          }
          for (const edit of sent) edit.pushed = true
          return sent
        }).pipe(edits.withPermits(1))
        const pushed = sent.length
          ? yield* transport.push(sent.map((edit) => edit.operation as Operation.Operation))
          : null
        const full = reset
        reset = false
        const pulled = yield* transport.pull(full ? 0 : cursor).pipe(
          Effect.tapError(() =>
            Effect.sync(() => {
              reset ||= full
            })
          )
        )
        const previous = confirmed
        yield* Effect.gen(function* () {
          confirmed = pulled.snapshot ?? State.applyOperations(confirmed, pulled.operations).state
          cursor = pulled.cursor
          const acknowledged = new Set(pushed?.acknowledged ?? sent.map((edit) => edit.id))
          pending = pending.filter((edit) => !acknowledged.has(edit.id))
          yield* updateState()
          knownOffline = !navigator.onLine
          yield* SubscriptionRef.update(status, (s) => ({
            ...s,
            ready: true,
            pending: pending.length,
            lastSyncedAt: Date.now(),
            error: null,
            syncBlocked: undefined,
            writable: !knownOffline
          }))
        }).pipe(edits.withPermits(1))
        // One invalidation per sync, so a read that depends on multiple keys is fetched once.
        const dirty = stateChanges(previous, confirmed, pulled)
        const refreshCatalogue = refresh
        if (refreshCatalogue) {
          catalogueGeneration++
          summaryCache.clear()
          statsMembership = undefined
        }
        const changed = [
          ...(refreshCatalogue ? [catalogueKey] : []),
          ...(dirty.played ? [playedKey] : []),
          ...(dirty.episodeFacts ? [episodeFactsKey] : []),
          ...(dirty.entries ? [entryMembershipKey] : []),
          ...(dirty.progress ? [progressMembershipKey] : []),
          ...(dirty.views ? [viewsKey] : [])
        ]
        refresh = false
        if (changed.length > 0) yield* reactivity.invalidate(changed)
      }).pipe(lock.withPermits(1), Effect.tapError(failure))

      const recordBatch: RecordBatch = (plan) =>
        Effect.gen(function* () {
          const before = yield* SubscriptionRef.get(state)
          const batch = plan(before)
          const prepared = "changes" in batch
          const iterator = recordSteps(batch)
          let step = iterator.next()
          if (step.done) return step.value

          let after = before
          let serverVersion: number | undefined
          const staged: Array<Pending> = []
          while (!step.done) {
            const change = step.value
            // Playback reports keep the measured tail in tab memory while disconnected.
            // User edits are blocked in both the UI and this boundary.
            const report =
              change._tag === "ReportPosition" ||
              change._tag === "RecordListening" ||
              (change._tag === "MarkPlayed" && change.source._tag === "Playback")
            if ((knownOffline || !navigator.onLine) && !report)
              return yield* Effect.die(new Error("New edits need a connection to your server."))
            const minimum =
              getCoreWasm()?.minimumProtocolVersion(change._tag) ??
              Protocol.minimumVersion(change._tag) ??
              Protocol.version + 1
            if (minimum > Protocol.legacyVersion) {
              serverVersion ??= yield* (
                transport.serverVersion ?? Effect.succeed(Protocol.legacyVersion)
              ).pipe(Effect.orDie)
              if (serverVersion < minimum) {
                yield* transport.invalidateServerVersion ?? Effect.void
                return yield* Effect.die(new Error("Update the PodList server to save this change"))
              }
            }
            const recordedAt = Units.EpochMillis.make(Date.now())
            staged.push({
              id: Ids.OperationId.make(crypto.randomUUID()),
              batchId: nextBatchId + 1,
              recordedAt,
              change
            })
            // Only a generator observes intermediate snapshots. Prepared edits are
            // applied together with the rest of the pending queue in updateState.
            if (!prepared) after = State.apply(after, change, { at: recordedAt })
            step = iterator.next(after)
          }
          nextBatchId += 1
          // A position report can replace the tail of the queue only if it stands alone.
          // Otherwise that tail could be sent before the rest of this batch is assigned sequences.
          if (staged.length === 1) appendPending(staged[0]!, before)
          else for (const edit of staged) pending.push(edit)
          // Assign sequences atomically for the entire batch from this tab's pre-reserved
          // IndexedDB block so pagehide keepalive never sends a partial prefix on reload.
          const toAllocate = staged.filter(
            (edit) => edit.operation === undefined && pending.includes(edit)
          )
          if (toAllocate.length > 0) {
            const immediate = takeReservedBatch(toAllocate.length)
            if (immediate !== null) {
              for (const [index, edit] of toAllocate.entries()) {
                edit.operation = encodeOperation(edit, immediate[index]!)
              }
            } else {
              for (const edit of toAllocate) edit.allocating = true
              const sequences = yield* allocateBatch(toAllocate.length).pipe(
                Effect.option,
                Effect.ensuring(
                  Effect.sync(() => {
                    for (const edit of toAllocate) edit.allocating = false
                  })
                )
              )
              if (sequences._tag === "Some") {
                for (const [index, edit] of toAllocate.entries()) {
                  if (edit.operation !== undefined || !pending.includes(edit)) continue
                  edit.operation = encodeOperation(edit, sequences.value[index]!)
                }
              }
            }
          }
          yield* updateState()
          yield* SubscriptionRef.update(status, (s) => ({ ...s, pending: pending.length }))
          requestSync("edit")
          return step.value
        }).pipe(edits.withPermits(1))

      const record = (change: Operation.Change) =>
        recordBatch(function* () {
          yield change
        })

      const runInBackground = Effect.gen(function* () {
        const run = Effect.runFork
        let disposed = false
        const notify = (
          next: { state: number; library: number },
          restart: boolean,
          connected: boolean
        ) => {
          reset ||= restart || next.state < cursor
          const initialLibrary = libraryCursor === null
          const libraryChanged = !initialLibrary && next.library !== libraryCursor
          libraryCursor = next.library
          if (restart) {
            registered = false
            void profile.clearRegistered(identity.id, options.origin).catch(() => {})
          }
          if (libraryChanged || restart) refresh = true
          if ((connected && !initialLibrary) || restart) {
            run(transport.invalidateServerVersion ?? Effect.void)
          }
          if (
            next.state !== cursor ||
            libraryChanged ||
            reset ||
            (connected && (knownOffline || pending.length > 0))
          ) {
            requestSync("immediate")
          }
        }
        const live = new LiveConnection(
          options.origin,
          () => ({ state: cursor, library: libraryCursor ?? 0 }),
          notify,
          () => Effect.runPromise(client.reads.cursors()),
          (error) => {
            run(failure(error))
          },
          playing
        )
        const online = () => {
          run(transport.invalidateServerVersion ?? Effect.void)
          live.checkNow()
          requestSync("immediate")
        }
        const offline = () => {
          run(failure(new Offline("Offline")))
        }
        const visible = () => {
          if (document.visibilityState !== "visible") return
          if (live.isConnected && !knownOffline && pending.length === 0) return
          if (!live.isConnected) live.checkNow()
          if (knownOffline || pending.length > 0) requestSync("immediate")
        }
        const beforeUnload = (event: BeforeUnloadEvent) => {
          if (!pending.length) return
          requestSync("immediate")
          event.preventDefault()
          event.returnValue = ""
        }
        let keepaliveInFlight = false
        const pageHide = () => {
          if (pending.length === 0) return
          if (!blocked && !knownOffline && registered && !keepaliveInFlight) {
            // The original push can be aborted on unload. Replay a prefix with the
            // same operation IDs, stopping before any batch that cannot fit in full.
            const incompleteBatches = new Set<number>()
            for (const edit of pending) {
              if (edit.operation === undefined) incompleteBatches.add(edit.batchId)
            }
            const prefix = '{"operations":['
            const suffix = "]}"
            const encoder = new TextEncoder()
            const encoded: Array<string> = []
            let bodyBytes = prefix.length + suffix.length
            let complete = 0
            for (const [index, edit] of pending.entries()) {
              if (edit.operation === undefined || incompleteBatches.has(edit.batchId)) break
              const operation = JSON.stringify(
                Schema.encodeSync(Operation.Operation)(edit.operation)
              )
              bodyBytes += encoder.encode(operation).byteLength + (index === 0 ? 0 : 1)
              if (bodyBytes > keepaliveBytes) break
              encoded.push(operation)
              if (pending[index + 1]?.batchId !== edit.batchId) complete = encoded.length
            }
            if (complete > 0) {
              for (const edit of pending.slice(0, complete)) edit.pushed = true
              keepaliveInFlight = true
              void fetch(`${options.origin}/api/sync/push`, {
                method: "POST",
                keepalive: true,
                headers: {
                  "content-type": "application/json",
                  [Protocol.versionHeader]: String(Protocol.version)
                },
                body: prefix + encoded.slice(0, complete).join(",") + suffix
              })
                .catch(() => {})
                .finally(() => {
                  keepaliveInFlight = false
                })
            }
          }
          requestSync("immediate")
        }
        yield* Effect.acquireRelease(
          Effect.sync(() => {
            window.addEventListener("online", online)
            window.addEventListener("offline", offline)
            window.addEventListener("beforeunload", beforeUnload)
            window.addEventListener("pagehide", pageHide)
            document.addEventListener("visibilitychange", visible)
          }),
          () =>
            Effect.sync(() => {
              disposed = true
              live.stop()
              window.removeEventListener("online", online)
              window.removeEventListener("offline", offline)
              window.removeEventListener("beforeunload", beforeUnload)
              window.removeEventListener("pagehide", pageHide)
              document.removeEventListener("visibilitychange", visible)
            })
        )
        // Finish the initial sync before opening the live socket so its initial
        // cursor announcement doesn't collide with startup and double-sync.
        yield* Effect.ignore(sync)
        if (!disposed) live.start()
        for (;;) {
          yield* Queue.take(triggers)
          if (!immediate) {
            yield* Queue.clear(flushSignal)
            if (!immediate) {
              yield* Effect.raceFirst(
                Effect.sleep(Duration.millis(editSettleMillis)),
                Queue.take(flushSignal)
              )
            }
          }
          immediate = false
          yield* Queue.clear(triggers)
          yield* Effect.ignore(sync)
        }
      }).pipe(Effect.scoped) as Effect.Effect<never>
      const reads = new Map<string, PagedRead<Reads.ViewEpisode>>()
      const paged = (
        key: string,
        fetchPage: (continuation?: string) => Effect.Effect<Reads.EpisodePage, unknown>
      ) => {
        let read = reads.get(key)
        if (!read) {
          read = new PagedRead((continuation) => Effect.runPromise(fetchPage(continuation)))
          reads.set(key, read)
        }
        return Effect.tryPromise(() => read.read())
      }
      const subscriptions = new PagedRead((continuation) =>
        Effect.runPromise(
          client.reads.subscriptions({
            query: { pageSize: 100, ...(continuation ? { continuation } : {}) }
          })
        )
      )
      const entryEpisodes = (ids: ReadonlyArray<string>) =>
        Effect.gen(function* () {
          const generation = catalogueGeneration
          const missing = [...new Set(ids.filter((id) => !summaryCache.has(id)))]
          const fetched = new Map<string, Reads.EpisodeSummary>()
          for (let i = 0; i < missing.length; i += 200) {
            const rows = yield* client.reads.summaries({
              headers: readHeaders,
              payload: new Reads.SummaryRequest({ ids: missing.slice(i, i + 200) })
            })
            for (const row of rows) {
              fetched.set(row.id, row)
              if (generation === catalogueGeneration) summaryCache.set(row.id, row)
            }
          }
          const result = new Map<string, Reads.EpisodeSummary>()
          for (const id of ids) {
            const row = summaryCache.get(id) ?? fetched.get(id)
            if (row !== undefined) result.set(id, row)
          }
          return result
        })
      const statsPage = (kind: "podcasts" | "episodes", continuation?: string) =>
        client.reads
          .stats({
            params: { kind },
            query: { pageSize: 200, ...(continuation ? { continuation } : {}) }
          })
          .pipe(Effect.retry(retryDroppedRead))
      const visitStatsPages = (
        kind: "podcasts" | "episodes",
        first: Reads.StatsPage,
        visit: (item: Reads.StatsPage["items"][number]) => void
      ) =>
        Effect.gen(function* () {
          let page = first
          for (;;) {
            if (page.cursors.library !== first.cursors.library)
              return yield* new Reads.ReadChanged()
            for (const item of page.items) visit(item)
            if (page.continuation === null) return
            page = yield* statsPage(kind, page.continuation)
          }
        })
      const storedEpisodes = (playedIds: ReadonlyArray<string>, library: number) =>
        Effect.gen(function* () {
          const cached = statsMembership?.library === library ? statsMembership : undefined
          if (cached?.absent === null) return cached

          // Retain membership only for the latest Played IDs. Never put the title,
          // artwork and other metadata of an entire listening history in the playlist cache.
          const stored = new Set<string>()
          const absent = new Set<string>()
          const unchecked: string[] = []
          for (const id of playedIds) {
            if (cached?.stored.has(id)) stored.add(id)
            else if (cached?.absent?.has(id)) absent.add(id)
            else unchecked.push(id)
          }
          // When several summary batches are needed, the first ID page gives the
          // catalogue size and doubles as page one of the dense path.
          if (unchecked.length > 200) {
            const first = yield* statsPage("episodes")
            if (first.cursors.library !== library) return yield* new Reads.ReadChanged()
            if (unchecked.length * 5 >= first.total) {
              yield* visitStatsPages("episodes", first, (row) => stored.add(row.id))
              return { library, stored, absent: null }
            }
          }
          for (let i = 0; i < unchecked.length; i += 200) {
            const rows = yield* client.reads
              .summaries({
                headers: readHeaders,
                payload: new Reads.SummaryRequest({ ids: unchecked.slice(i, i + 200) })
              })
              .pipe(Effect.retry(retryDroppedRead))
            for (const row of rows) stored.add(row.id)
          }
          if (unchecked.length > 0) {
            // Summary responses have no cursor. Check once after the last batch,
            // even when the live connection hasn't reported the change yet.
            const latest = yield* client.reads.cursors().pipe(Effect.retry(retryDroppedRead))
            if (latest.library !== library) return yield* new Reads.ReadChanged()
            for (const id of unchecked) if (!stored.has(id)) absent.add(id)
          }
          return { library, stored, absent }
        })
      const episode = (id: string) => client.reads.episode({ params: { id } })
      return DataLayer.of({
        state,
        status,
        deviceId: identity.id,
        record,
        recordBatch,
        sync: Effect.suspend(() => {
          blocked = undefined
          return Effect.andThen(transport.invalidateServerVersion ?? Effect.void, sync)
        }),
        connectPlaying: (link) => {
          playing = link
        },
        serverVersion: transport.serverVersion ?? Effect.succeed(Protocol.legacyVersion),
        runInBackground,
        entryEpisodes,
        subscriptions: Effect.tryPromise(() => subscriptions.read()),
        subscription: (id) =>
          client.reads
            .subscription({ params: { id } })
            .pipe(Effect.catchTag("ReadNotFound", () => Effect.succeed(null))),
        viewEpisodes: (id) =>
          paged(`view:${id}`, (continuation) =>
            client.reads.view({
              params: { id },
              headers: readHeaders,
              query: { pageSize: 100, ...(continuation ? { continuation } : {}) }
            })
          ),
        filterEpisodes: (input) =>
          paged(`filter:${JSON.stringify(input)}`, (continuation) =>
            client.reads.filter({
              headers: readHeaders,
              payload: new Reads.FilterRequest({
                ...input,
                pageSize: 100,
                ...(continuation ? { continuation } : {})
              })
            })
          ),
        viewCounts: client.reads
          .counts()
          .pipe(Effect.map((result) => new Map(result.counts.map((row) => [row.id, row.count])))),
        episodeDetail: (id) =>
          episode(id).pipe(
            Effect.map(({ chapters, ...detail }) => ({
              ...detail,
              storedChapters: chapters.map(toPlayerChapter)
            })),
            Effect.catchTag("ReadNotFound", () => Effect.succeed(null))
          ),
        statsCatalogue: (playedIds) =>
          Effect.gen(function* () {
            const generation = catalogueGeneration
            const first = yield* statsPage("podcasts")
            const podcasts = new Map<string, string>()
            yield* visitStatsPages("podcasts", first, (row) =>
              podcasts.set(row.id, row.title ?? "")
            )
            const membership = yield* storedEpisodes(playedIds, first.cursors.library)
            if (generation !== catalogueGeneration) return yield* new Reads.ReadChanged()
            statsMembership = membership
            return { podcasts, episodes: membership.stored }
          }).pipe(
            // Discard the entire partial result if a cursor changes between pages.
            Effect.retry({
              times: 2,
              while: (error) =>
                error instanceof Reads.ReadChanged || error instanceof Reads.InvalidContinuation
            })
          ),
        episodeTitle: (id) => {
          const cached = summaryCache.get(id)
          if (cached !== undefined) return Effect.succeed(cached.title)
          return episode(id).pipe(
            Effect.map((e) => e.title),
            Effect.catchTag("ReadNotFound", () => Effect.succeed(undefined))
          )
        },
        playbackEpisode: (id) =>
          episode(id).pipe(
            Effect.map((e) => ({
              ...e,
              chapters: e.chapters.length
                ? e.chapters.map(toPlayerChapter)
                : noteChapters(e.description, e.duration)
            })),
            Effect.orElseSucceed(() => ({
              title: "",
              audioUrl: null,
              podcast: "",
              artworkUrl: null,
              duration: null,
              threshold: null,
              subscriptionId: null,
              override: {},
              chapters: []
            }))
          ),
        chapters: transport.chapters
      })
    })
  ).pipe(Layer.provide(FetchHttpClient.layer))
