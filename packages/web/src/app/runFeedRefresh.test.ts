import { expect, it } from "@effect/vitest"
import { Effect, SubscriptionRef } from "effect"
import type { DataStatus, SubscriptionSummary } from "../data/DataLayer.ts"
import { type FeedRefreshResult, LibraryError } from "../library/LibraryClient.ts"
import { checkPodcast, type FeedRefresh, runFeedRefresh } from "./runFeedRefresh.ts"

const podcast = (id: string): SubscriptionSummary => ({
  id,
  feedUrl: `https://example.test/${id}.xml`,
  title: id,
  author: null,
  artworkUrl: null,
  unplayed: 0,
  speed: null,
  customSettings: 0
})

/** A Library of one podcast whose server checks it only after any waiting edits arrive. */
const setup = (status: Pick<DataStatus, "ready" | "pending">) =>
  Effect.gen(function* () {
    const events: string[] = []
    const statusRef = yield* SubscriptionRef.make<DataStatus>({
      ...status,
      lastSyncedAt: null,
      error: null
    })
    const data = {
      status: statusRef,
      sync: Effect.gen(function* () {
        const { pending } = yield* SubscriptionRef.get(statusRef)
        events.push(pending > 0 ? "send waiting edits" : "sync")
        yield* SubscriptionRef.update(statusRef, (s) => ({ ...s, pending: 0, ready: true }))
      }),
      subscriptions: Effect.succeed([podcast("a")])
    }
    const library = {
      refreshSubscription: (id: string) =>
        Effect.sync((): FeedRefreshResult => {
          events.push(`refresh ${id}`)
          return { _tag: "Checked" }
        })
    }
    const states: FeedRefresh[] = []
    return { data, library, events, states, set: (s: FeedRefresh) => states.push(s) }
  })

it.effect("Refresh Now sends a just-changed setting before asking the server to check", () =>
  Effect.gen(function* () {
    const { data, library, events, states, set } = yield* setup({ ready: true, pending: 1 })
    yield* runFeedRefresh(data, library, set, { standalone: false })
    expect(events).toEqual(["send waiting edits", "refresh a", "sync"])
    expect(states.at(-1)).toEqual({ kind: "finished", message: "Feeds refreshed.", error: false })
  })
)

it.effect("Refresh Now with nothing waiting goes straight to the checks", () =>
  Effect.gen(function* () {
    const { data, library, events, set } = yield* setup({ ready: true, pending: 0 })
    yield* runFeedRefresh(data, library, set, { standalone: false })
    expect(events).toEqual(["refresh a", "sync"])
  })
)

it.effect("Refresh Now loads the Library first when it hasn't loaded yet", () =>
  Effect.gen(function* () {
    const { data, library, events, set } = yield* setup({ ready: false, pending: 0 })
    yield* runFeedRefresh(data, library, set, { standalone: false })
    expect(events).toEqual(["sync", "refresh a", "sync"])
  })
)

it.effect("Standalone reads its own setting, so waiting edits don't hold Refresh Now", () =>
  Effect.gen(function* () {
    const { data, library, events, set } = yield* setup({ ready: true, pending: 2 })
    yield* runFeedRefresh(data, library, set, { standalone: true })
    expect(events).toEqual(["refresh a", "send waiting edits"])
  })
)

it.effect("a force-refresh reconciles skipped and failed requests with the synced Library", () =>
  Effect.gen(function* () {
    const { data, events } = yield* setup({ ready: true, pending: 0 })
    const removed = { ...data, subscription: () => Effect.succeed(null) }
    const skipped = {
      refreshSubscription: () => Effect.succeed({ _tag: "NotDue" as const, checkedAt: 1 })
    }
    const missing = { refreshSubscription: () => Effect.fail(new LibraryError("missing")) }
    expect(yield* checkPodcast(removed, skipped, "a")).toBeNull()
    expect(yield* checkPodcast(removed, missing, "a")).toBeNull()
    expect(events).toEqual(["sync", "sync"])
  })
)

it.effect("Refresh All drops removed feeds but still reports failures of active feeds", () =>
  Effect.gen(function* () {
    const { data, events, set, states } = yield* setup({ ready: true, pending: 0 })
    const subscriptions = Effect.sync(() =>
      (events.length ? ["active", "broken"] : ["active", "broken", "stale", "missing"]).map(podcast)
    )
    const refreshSubscription = (id: string) => {
      if (id === "broken" || id === "missing") return Effect.fail(new LibraryError("feed failure"))
      if (id === "stale") return Effect.succeed({ _tag: "NotDue" as const, checkedAt: 1 })
      return Effect.succeed({ _tag: "Checked" as const })
    }
    yield* runFeedRefresh({ ...data, subscriptions }, { refreshSubscription }, set, {
      standalone: false
    })
    expect(states.at(-1)).toEqual({
      kind: "finished",
      message: "Could not refresh 1 of 2 feeds. Try again.",
      error: true
    })
  })
)

it.effect("Refresh All avoids quoting the last check of the last removed feed", () =>
  Effect.gen(function* () {
    const { data, events, set, states } = yield* setup({ ready: true, pending: 0 })
    const subscriptions = Effect.sync(() => (events.length ? [] : [podcast("a")]))
    const refreshSubscription = () => Effect.succeed({ _tag: "NotDue" as const, checkedAt: 1 })
    yield* runFeedRefresh({ ...data, subscriptions }, { refreshSubscription }, set, {
      standalone: false
    })
    expect(states.at(-1)).toEqual({
      kind: "finished",
      message: "No subscribed podcasts to refresh.",
      error: false
    })
  })
)
