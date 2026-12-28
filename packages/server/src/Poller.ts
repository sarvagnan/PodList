import { StateStore } from "@podlist/domain"
import { feedPollDecision, pollIntervalMillis } from "@podlist/feeds/polling"
import { Context, Duration, Effect, Exit, Layer, Schedule } from "effect"
import { SqlClient } from "effect/sql"
import { type FeedError, Library, type RefreshResult, SubscriptionNotFound } from "./Library.ts"
import * as LibraryCursor from "./LibraryCursor.ts"

/**
 * How often the scheduled sweep wakes. Every interval choice is a multiple of the shortest
 * (30 minutes), and a sweep starts this long after the last one ended, so each feed is
 * checked at the first wake after its own interval has passed (Q26).
 */
export const pollInterval = Duration.millis(pollIntervalMillis)
/** At most this many feeds are fetched at once. */
export const concurrency = 5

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

/** One Subscription's refresh: checked now, or skipped when no check is needed. */
export type RefreshOneResult =
  | RefreshResult
  | { readonly _tag: "NotDue"; readonly checkedAt: number }

type FeedRow = { id: string; failures: number | null; checked_at: number | null }

export class Poller extends Context.Service<
  Poller,
  {
    /** Checks every active Subscription that is due under the Library's interval and backoff. */
    readonly refreshAll: Effect.Effect<RefreshSummary>
    /** An explicit single-feed request can bypass scheduling for an active Subscription. */
    readonly refreshOne: (
      subscriptionId: string,
      options?: { readonly force: boolean }
    ) => Effect.Effect<RefreshOneResult, FeedError | SubscriptionNotFound>
  }
>()("@podlist/server/Poller") {
  static readonly layer = Layer.effect(
    Poller,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const library = yield* Library

      // For scheduled checks, only a feed never checked (a new Subscription's first fetch) is due regardless.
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

      /**
       * One check of one feed: under the feed's lock, decide from fresh state and the current
       * setting, then fetch. An ordinary check that overlaps another of the same feed waits for it and
       * then finds the feed not due, so a feed is never fetched twice at once.
       */
      const check = (
        subscriptionId: string,
        fetch: Effect.Effect<RefreshResult, FeedError | SubscriptionNotFound>,
        force = false
      ) =>
        library.exclusive(subscriptionId)(
          Effect.gen(function* () {
            const interval = yield* intervalMillis
            const [row] = yield* sql<FeedRow & { unsubscribed_at: number | null }>`
              SELECT s.id, s.unsubscribed_at, f.failures, f.checked_at
              FROM subscription s LEFT JOIN feed_state f ON f.subscription_id = s.id
              WHERE s.id = ${subscriptionId}`.pipe(Effect.orDie)
            if (row === undefined) return yield* new SubscriptionNotFound({ subscriptionId })
            if (
              row.checked_at !== null &&
              (row.unsubscribed_at !== null || (!force && !isDue(row, interval, Date.now())))
            )
              return { _tag: "NotDue", checkedAt: row.checked_at } as const
            // There is no earlier check to report for an imported, unfollowed feed.
            // Use the existing missing-subscription response instead of claiming a fetch.
            if (row.unsubscribed_at !== null)
              return yield* new SubscriptionNotFound({ subscriptionId })
            return yield* fetch
          })
        )

      const refreshAll = Effect.gen(function* () {
        const interval = yield* intervalMillis
        const now = Date.now()
        // Snapshot first fetches before reading the catalogue, but let unrelated checks
        // proceed while those fetches finish.
        const pending = library.pendingSubscriptions()
        const rows = yield* sql<FeedRow>`
            SELECT s.id, f.failures, f.checked_at
            FROM subscription s LEFT JOIN feed_state f ON f.subscription_id = s.id
            WHERE s.unsubscribed_at IS NULL`.pipe(Effect.orDie)
        // Feeds not due now stay so for this pass; each due one is decided again at its turn.
        const skipped: SkippedFeed[] = rows.flatMap((row) =>
          row.checked_at === null || isDue(row, interval, now)
            ? []
            : [{ subscriptionId: row.id, checkedAt: row.checked_at }]
        )
        const due = rows.filter((row) => isDue(row, interval, now))
        const results = yield* Effect.forEach(
          due,
          // The user may have removed an unchecked feed while we waited for the lock.
          (r) =>
            Effect.exit(
              check(r.id, library.refresh(r.id)).pipe(
                Effect.catchTag("SubscriptionNotFound", () => Effect.succeed(null))
              )
            ),
          { concurrency }
        )
        const ok: RefreshResult[] = []
        let failed = 0
        for (const [i, exit] of results.entries()) {
          if (Exit.isFailure(exit)) failed++
          else if (exit.value === null) continue
          else if (exit.value._tag !== "NotDue") ok.push(exit.value)
          else skipped.push({ subscriptionId: due[i]?.id ?? "", checkedAt: exit.value.checkedAt })
        }
        if (pending.length > 0) {
          const seen = new Set(rows.map((row) => row.id))
          for (const follow of pending) {
            const result = yield* Effect.exit(follow)
            if (Exit.isFailure(result)) continue
            const { subscriptionId, checkedAt } = result.value
            if (checkedAt !== null && !seen.has(subscriptionId))
              skipped.push({ subscriptionId, checkedAt })
          }
        }
        return {
          checked: ok.length + failed,
          updated: ok.filter((r) => r._tag === "Updated").length,
          notModified: ok.filter((r) => r._tag === "NotModified").length,
          failed,
          skipped
        }
      }).pipe(LibraryCursor.feedCheck, Effect.provideService(SqlClient.SqlClient, sql))

      // Refreshing one Subscription is a person-made change: announced at once.
      const refreshOne: Poller["Service"]["refreshOne"] = (subscriptionId, options) =>
        check(
          subscriptionId,
          library
            .refresh(subscriptionId)
            .pipe(LibraryCursor.personMade, Effect.provideService(SqlClient.SqlClient, sql)),
          options?.force
        )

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
