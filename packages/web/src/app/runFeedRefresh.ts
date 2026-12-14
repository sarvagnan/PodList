import { Effect, SubscriptionRef } from "effect"
import type { DataLayer } from "../data/DataLayer.ts"
import { pageControls } from "../data/PagedRead.ts"
import { feedRefreshMessage } from "../lib/feedRefreshMessage.ts"
import type { FeedRefreshResult, LibraryClient } from "../library/LibraryClient.ts"

export type PodcastRefresh = {
  readonly subscriptionId: string
  readonly title: string
  /** A failed sync can be retried without contacting the publisher a second time. */
  readonly checked?: Extract<FeedRefreshResult, { _tag: "Checked" }>
}

export type FeedRefresh =
  | { readonly kind: "idle" }
  | {
      readonly kind: "running"
      readonly checked: number
      readonly total: number
      readonly podcast?: PodcastRefresh
    }
  | {
      readonly kind: "finished"
      readonly message: string
      readonly error: boolean
      readonly podcast?: PodcastRefresh
    }

/**
 * Refresh Now and Check Podcast › Refresh All Feeds: asks for each podcast's feed to be
 * checked. Only feeds that are due are checked; the others say when they last were.
 */
export const runFeedRefresh = (
  data: Pick<DataLayer["Service"], "status" | "sync" | "subscriptions">,
  library: Pick<LibraryClient["Service"], "refreshSubscription">,
  set: (status: FeedRefresh) => void,
  options: { readonly standalone: boolean }
) =>
  Effect.gen(function* () {
    set({ kind: "running", checked: 0, total: 0 })
    const status = yield* SubscriptionRef.get(data.status)
    if (!status.ready) yield* data.sync
    // Send edits waiting to go first, such as a just-changed check interval, so the server
    // decides with the person's current setting. Standalone reads its own State directly.
    else if (status.pending > 0 && !options.standalone) yield* data.sync.pipe(Effect.ignore)
    let subscriptions = yield* data.subscriptions
    for (;;) {
      const more = pageControls(subscriptions)?.more
      if (!more) break
      subscriptions = yield* Effect.tryPromise(() => more())
    }

    let checked = 0
    let failed = 0
    const notDue: number[] = []
    for (const [index, subscription] of subscriptions.entries()) {
      set({ kind: "running", checked: index, total: subscriptions.length })
      const result = yield* library.refreshSubscription(subscription.id).pipe(Effect.result)
      if (result._tag === "Failure") failed++
      if (result._tag === "Success" && result.success._tag === "NotDue")
        notDue.push(result.success.checkedAt)
      else checked++
    }
    set({ kind: "running", checked: subscriptions.length, total: subscriptions.length })
    yield* data.sync
    set({
      kind: "finished",
      message: feedRefreshMessage({ checked, failed, notDue, now: Date.now() }),
      error: failed > 0
    })
  }).pipe(
    Effect.catch(() =>
      Effect.sync(() =>
        set({
          kind: "finished",
          message: "Could not refresh the feeds. Check your connection and try again.",
          error: true
        })
      )
    )
  )
