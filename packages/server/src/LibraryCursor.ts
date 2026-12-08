import { Reads as Api } from "@podlist/api"
import { Effect } from "effect"
import { SqlClient } from "effect/sql"

// Clients redo their Library reads whenever the announced library cursor moves. A feed
// check updates feeds one by one, so while one runs the server keeps announcing the
// cursor from before the check, and announces the real one when the check ends: one
// refresh per check instead of one per updated feed.
//
// Person-made changes (Subscribe, Unsubscribe, OPML import, one Subscription's refresh,
// Subscription overrides) are announced at once: the announced cursor moves up to the real
// cursor after that change. Catalogue change numbers rise in commit order, so every check
// change below that number is already visible to reads, and the check's later changes
// arrive when it ends. Every place a client learns the library cursor (live socket, the
// cursors read, read responses, catalogue changes) uses the announced value, so no client
// sees a number above it and the cursor never goes backwards.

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

/** The highest catalogue change number clients may see now. */
export const ceiling = Effect.gen(function* () {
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
          if (hold && --hold.checks === 0) holds.delete(sql)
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
        }).pipe(Effect.provideService(SqlClient.SqlClient, sql))
      )
    )
  })
