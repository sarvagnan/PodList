import { Reads as Api } from "@podlist/api"
import { Effect } from "effect"
import { SqlClient } from "effect/sql"

// Clients redo their Library reads whenever the announced library cursor moves. A feed
// check updates feeds one by one, so while one runs the server keeps announcing the
// cursor from before the check, and announces the real one when the check ends: one
// refresh per check instead of one per updated feed.
//
// Person-made changes (Subscribe, Unsubscribe, OPML import, bring over, one Subscription's
// refresh, Subscription overrides) are announced at once: the announced cursor moves up to
// the real cursor after that change. Catalogue change numbers rise in commit order, so
// every check change below that number is already visible to reads, and the check's later
// changes are announced when it ends.
//
// Only announcements are held: the live socket, the cursors read and the cursors in read
// responses. Catalogue changes are never held back, so a mirror that pages them always
// gets every change, and may store a cursor above the announced one. The socket therefore
// never tells a connection less than it already has, and resets only when the real
// cursors are below what the connection has.

/** The real cursors: the newest State operation and the newest catalogue change. */
export const latest = Effect.gen(function* () {
  const sql = yield* SqlClient.SqlClient
  const [row] = yield* sql<{ state: number; library: number }>`SELECT
    COALESCE((SELECT max(seq) FROM operation_log), 0) AS state,
    COALESCE((SELECT max(seq) FROM catalogue_change), 0) AS library`
  return new Api.Cursors(row ?? { state: 0, library: 0 })
}).pipe(Effect.orDie)

interface Hold {
  /** Feed checks running now; the hold ends when the last one does. */
  checks: number
  /** The library cursor clients are told while the hold lasts. */
  library: number
}

// Keyed by database client: the hold belongs to the database whose cursor it holds, and
// every service and route of one server shares that client.
const holds = new WeakMap<SqlClient.SqlClient, Hold>()

/** The highest library cursor announced now. */
const ceiling = Effect.gen(function* () {
  const sql = yield* SqlClient.SqlClient
  return holds.get(sql)?.library ?? Number.MAX_SAFE_INTEGER
})

/** What clients are told of these real cursors: the library cursor is held during a feed check. */
export const announce = (real: Api.Cursors) =>
  Effect.map(ceiling, (held) =>
    real.library <= held ? real : new Api.Cursors({ state: real.state, library: held })
  )

/** The cursors clients are told now. */
export const announced = Effect.flatMap(latest, announce)

/** Real and announced cursor snapshot shared across all live sockets on one database. */
export interface CursorSnapshot {
  readonly real: Api.Cursors
  readonly held: number
}

/** Reads the current real and announced cursor snapshot for this database. */
export const snapshot = Effect.gen(function* () {
  const real = yield* latest
  const held = (yield* announce(real)).library
  return { real, held } satisfies CursorSnapshot
})

/** Computes a live notice for one connection from a shared cursor snapshot (zero SQL). */
export const noticeFromSnapshot = (
  snapshot: CursorSnapshot,
  last: { readonly state: number; readonly library: number }
) => {
  const libraryReset = snapshot.real.library < last.library
  return {
    state: snapshot.real.state,
    library: libraryReset ? snapshot.held : Math.max(snapshot.held, last.library),
    reset: snapshot.real.state < last.state || libraryReset
  }
}

/**
 * What one live connection is told, given what it was told last (or connected with). Its
 * library cursor never goes below what it has: it holds everything up to there already.
 * It resets only when the server's real cursors are below that.
 */
export const announceTo = (last: { readonly state: number; readonly library: number }) =>
  Effect.gen(function* () {
    const real = yield* latest
    const held = (yield* announce(real)).library
    return noticeFromSnapshot({ real, held }, last)
  })

type Listener = (snapshot: CursorSnapshot) => void

interface Broadcaster {
  readonly listeners: Set<Listener>
  timer: ReturnType<typeof setInterval> | null
  inFlight: boolean
  pending: boolean
  lastSnapshot: CursorSnapshot | undefined
}

const sameSnapshot = (a: CursorSnapshot, b: CursorSnapshot): boolean =>
  a.real.state === b.real.state && a.real.library === b.real.library && a.held === b.held

const broadcasters = new WeakMap<SqlClient.SqlClient, Broadcaster>()

const readSnapshot = (sql: SqlClient.SqlClient): Promise<CursorSnapshot> =>
  Effect.runPromise(snapshot.pipe(Effect.provideService(SqlClient.SqlClient, sql)))

const flushBroadcaster = (sql: SqlClient.SqlClient, b: Broadcaster): void => {
  if (b.listeners.size === 0) return
  if (b.inFlight) {
    b.pending = true
    return
  }
  b.inFlight = true
  b.pending = false
  void readSnapshot(sql)
    .then((current) => {
      if (b.lastSnapshot !== undefined && sameSnapshot(b.lastSnapshot, current)) return
      b.lastSnapshot = current
      for (const listener of b.listeners) listener(current)
    })
    .catch(() => undefined)
    .finally(() => {
      b.inFlight = false
      if (b.pending && b.listeners.size > 0) flushBroadcaster(sql, b)
    })
}

/** Wakes all live sockets attached to `sql` immediately after an in-process write. */
export const notify = (sql: SqlClient.SqlClient): void => {
  const b = broadcasters.get(sql)
  if (b !== undefined && b.listeners.size > 0) flushBroadcaster(sql, b)
}

/**
 * Subscribes a live connection to the shared per-database cursor broadcaster.
 * Writes push immediately via `notify(sql)`; a single shared fallback check catches
 * out-of-band SQLite writes while at least one socket is open.
 */
export const subscribe = (
  sql: SqlClient.SqlClient,
  listener: Listener,
  fallbackIntervalMs = 500,
  initialSnapshot?: CursorSnapshot
): (() => void) => {
  let b = broadcasters.get(sql)
  if (b === undefined) {
    b = {
      listeners: new Set(),
      timer: null,
      inFlight: false,
      pending: false,
      lastSnapshot: initialSnapshot
    }
    broadcasters.set(sql, b)
  } else if (b.lastSnapshot === undefined && initialSnapshot !== undefined) {
    b.lastSnapshot = initialSnapshot
  }
  b.listeners.add(listener)
  if (b.timer === null) {
    const ref = b
    b.timer = setInterval(() => flushBroadcaster(sql, ref), fallbackIntervalMs)
    b.timer.unref?.()
  }
  return () => {
    b.listeners.delete(listener)
    if (b.listeners.size === 0) {
      b.lastSnapshot = undefined
      if (b.timer !== null) {
        clearInterval(b.timer)
        b.timer = null
      }
    }
  }
}

/** Runs a feed check, holding the announced library cursor until it ends, however it ends. */
export const feedCheck = <A, E, R>(check: Effect.Effect<A, E, R>) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    return yield* Effect.acquireUseRelease(
      Effect.map(latest, (real) => {
        const hold = holds.get(sql)
        if (hold) hold.checks++
        else holds.set(sql, { checks: 1, library: real.library })
      }),
      () => check,
      () =>
        Effect.sync(() => {
          const hold = holds.get(sql)
          if (hold && --hold.checks === 0) {
            holds.delete(sql)
            notify(sql)
          }
        })
    )
  })

/** Announces a person-made Library change at once, even during a feed check, however it ends. */
export const personMade = <A, E, R>(change: Effect.Effect<A, E, R>) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    return yield* change.pipe(
      Effect.ensuring(
        Effect.map(latest, (real) => {
          const hold = holds.get(sql)
          if (hold) hold.library = Math.max(hold.library, real.library)
          notify(sql)
        }).pipe(Effect.provideService(SqlClient.SqlClient, sql))
      )
    )
  })
