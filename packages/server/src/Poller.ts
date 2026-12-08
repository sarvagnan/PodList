import { StateStore } from "@podlist/domain"
import { feedPollDecision, pollIntervalMillis } from "@podlist/feeds/polling"
import { Context, Duration, Effect, Exit, Layer, Schedule } from "effect"
import { SqlClient } from "effect/sql"
import {
  type FeedError,
  Library,
  type RefreshResult,
  type SubscriptionNotFound
} from "./Library.ts"
import * as LibraryCursor from "./LibraryCursor.ts"

/**
 * How often the scheduled sweep wakes. Every interval choice is a multiple of the shortest
 * (30 minutes), and a sweep starts this long after the last one ended, so each feed is
 * checked at the first wake after its own interval has passed (Q26).
 */
export const pollInterval = Duration.millis(pollIntervalMillis)
/** At most this many feeds are fetched at once. */
export const concurrency = 5

export { backoffMillis } from "@podlist/feeds/polling"

/** A feed a refresh left alone because its interval (or backoff) hasn't passed yet. */
export interface SkippedFeed {
  readonly subscriptionId: string
  readonly checkedAt: number
}

export interface RefreshSummary {
  readonly checked: number
  readonly updated: number
  readonly notModified: number
  readonly failed: number
  readonly skipped: ReadonlyArray<SkippedFeed>
}

/** One Subscription's refresh: checked now, or skipped because it isn't due. */
export type RefreshOneResult =
  | RefreshResult
  | { readonly _tag: "NotDue"; readonly checkedAt: number }

type FeedRow = { id: string; failures: number | null; checked_at: number | null }

export class Poller extends Context.Service<
  Poller,
  {
    /** Checks every active Subscription that is due under the Library's interval and backoff. */
    readonly refreshAll: Effect.Effect<RefreshSummary>
    /** Checks one Subscription if it is due; otherwise says when it was last checked. */
    readonly refreshOne: (
      subscriptionId: string
    ) => Effect.Effect<RefreshOneResult, FeedError | SubscriptionNotFound>
  }
>()("@podlist/server/Poller") {
  static readonly layer = Layer.effect(
    Poller,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const library = yield* Library

      // Only a feed never checked (a new Subscription's first fetch) is due regardless.
      const isDue = (row: FeedRow, intervalMillis: number, now: number) =>
        feedPollDecision({
          checkedAt: row.checked_at,
          failures: row.failures ?? 0,
          now,
          intervalMillis
        }).due
      const intervalMillis = StateStore.feedRefreshMinutes.pipe(
        Effect.map((minutes) => minutes * 60_000),
        Effect.provideService(SqlClient.SqlClient, sql),
        Effect.orDie
      )

      const refreshAll = Effect.gen(function* () {
        const interval = yield* intervalMillis
        const now = Date.now()
        const rows = yield* sql<FeedRow>`
            SELECT s.id, f.failures, f.checked_at
            FROM subscription s LEFT JOIN feed_state f ON f.subscription_id = s.id
            WHERE s.unsubscribed_at IS NULL`.pipe(Effect.orDie)
        const due = rows.filter((row) => isDue(row, interval, now))
        const skipped = rows.flatMap((row) =>
          row.checked_at === null || isDue(row, interval, now)
            ? []
            : [{ subscriptionId: row.id, checkedAt: row.checked_at }]
        )
        const results = yield* Effect.forEach(due, (r) => Effect.exit(library.refresh(r.id)), {
          concurrency
        })
        const ok = results.flatMap((e) => (Exit.isSuccess(e) ? [e.value as RefreshResult] : []))
        return {
          checked: results.length,
          updated: ok.filter((r) => r._tag === "Updated").length,
          notModified: ok.filter((r) => r._tag === "NotModified").length,
          failed: results.length - ok.length,
          skipped
        }
      }).pipe(LibraryCursor.feedCheck, Effect.provideService(SqlClient.SqlClient, sql))

      // Refreshing one Subscription is a person-made change: announced at once.
      const refreshOne = (subscriptionId: string) =>
        Effect.gen(function* () {
          const interval = yield* intervalMillis
          const [row] = yield* sql<FeedRow>`
            SELECT subscription_id AS id, failures, checked_at FROM feed_state
            WHERE subscription_id = ${subscriptionId}`.pipe(Effect.orDie)
          if (row?.checked_at != null && !isDue(row, interval, Date.now()))
            return { _tag: "NotDue", checkedAt: row.checked_at } as const
          return yield* library
            .refresh(subscriptionId)
            .pipe(LibraryCursor.personMade, Effect.provideService(SqlClient.SqlClient, sql))
        })

      return Poller.of({ refreshAll, refreshOne })
    })
  )

  /** Polls in the background for as long as the server runs. */
  static readonly background = Layer.effectDiscard(
    Effect.gen(function* () {
      const poller = yield* Poller
      // The first sweep runs at start; it skips every feed checked within the interval.
      yield* poller.refreshAll.pipe(
        Effect.tap((s) => Effect.log("feeds polled", { ...s, skipped: s.skipped.length })),
        Effect.repeat(Schedule.spaced(pollInterval)),
        Effect.forkScoped
      )
    })
  )
}
