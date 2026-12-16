import { Effect, SubscriptionRef } from "effect"
import type { DataLayer } from "../data/DataLayer.ts"
import { pageControls } from "../data/PagedRead.ts"
import { feedRefreshMessage } from "../lib/feedRefreshMessage.ts"
import type { FeedRefreshResult, LibraryClient } from "../library/LibraryClient.ts"

const allSubscriptions = (data: Pick<DataLayer["Service"], "subscriptions">) =>
  Effect.gen(function* () {
    let subscriptions = yield* data.subscriptions
    for (;;) {
      const more = pageControls(subscriptions)?.more
      if (!more) return subscriptions
      subscriptions = yield* Effect.tryPromise(() => more())
    }
  })

// A removed podcast may still have a last-check time, or may never have been
// checked. A skipped or failed force-refresh alone cannot distinguish those cases.
export const checkPodcast = (
  data: Pick<DataLayer["Service"], "sync" | "subscription">,
  library: Pick<LibraryClient["Service"], "refreshSubscription">,
  id: string
) =>
  Effect.gen(function* () {
    const result = yield* Effect.result(library.refreshSubscription(id, { force: true }))
    if (result._tag === "Success" && result.success._tag === "Checked") return result.success
    yield* data.sync
    if (!(yield* data.subscription(id))?.subscribed) return null
    if (result._tag === "Failure") return yield* Effect.fail(result.failure)
    return result.success
  })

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
    const subscriptions = yield* allSubscriptions(data)

    let checked = 0
    const failures: string[] = []
    const skipped: { id: string; checkedAt: number }[] = []
    for (const [index, subscription] of subscriptions.entries()) {
      set({ kind: "running", checked: index, total: subscriptions.length })
      const result = yield* library.refreshSubscription(subscription.id).pipe(Effect.result)
      if (result._tag === "Failure") failures.push(subscription.id)
      else if (result.success._tag === "NotDue")
        skipped.push({ id: subscription.id, checkedAt: result.success.checkedAt })
      else checked++
    }
    set({ kind: "running", checked: subscriptions.length, total: subscriptions.length })
    yield* data.sync
    const current =
      !options.standalone && (skipped.length || failures.length)
        ? new Set((yield* allSubscriptions(data)).map((s) => s.id))
        : undefined
    const failed = failures.filter((id) => !current || current.has(id)).length
    const notDue = skipped.filter(({ id }) => !current || current.has(id)).map((s) => s.checkedAt)
    checked += failed
    set({
      kind: "finished",
      message:
        checked || notDue.length
          ? feedRefreshMessage({ checked, failed, notDue, now: Date.now() })
          : "No subscribed podcasts to refresh.",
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
