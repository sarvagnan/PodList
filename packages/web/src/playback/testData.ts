import {
  ArtworkRules,
  type Library,
  type Operation,
  type PlaybackSettings,
  State,
  Units
} from "@podlist/domain"
import { Context, Effect, Layer, Semaphore, SubscriptionRef } from "effect"
import { DataLayer, type DataStatus, type RecordBatch, recordSteps } from "../data/DataLayer.ts"
import { toPlayerChapter } from "../lib/chapters.ts"
import type { Offline } from "../sync/Transport.ts"

/** The server's Library and State, in memory. Tests change the Library as a feed or another
 * Device would, and then invalidate what a pull would. */
export class TestData extends Context.Service<
  TestData,
  {
    readonly state: SubscriptionRef.SubscriptionRef<State.State>
    readonly record: (change: Operation.Change) => Effect.Effect<void>
    /** Every change that was recorded, in order. */
    readonly changes: ReadonlyArray<Operation.Change>
    readonly episodes: Map<string, Library.Episode>
    readonly subscriptions: Map<string, Library.Subscription>
    readonly setEpisode: (id: string, patch: Partial<Library.Episode>) => void
    /** Every podcast, or none while the Library hasn't arrived. */
    readonly setSubscriptions: (patch: Partial<Library.Subscription>) => void
  }
>()("@podlist/web/TestData") {}

export const testDataLayer = (options: {
  readonly defaults: PlaybackSettings.PlaybackSettings
  readonly chapters: (id: string) => Effect.Effect<ReadonlyArray<Library.Chapter>, Offline>
}) => {
  const testData = Layer.effect(
    TestData,
    Effect.gen(function* () {
      const state = yield* SubscriptionRef.make(State.initial(options.defaults))
      const changes: Array<Operation.Change> = []
      const episodes = new Map<string, Library.Episode>()
      const subscriptions = new Map<string, Library.Subscription>()
      const patch = <A extends object>(items: Map<string, A>, id: string, next: Partial<A>) => {
        const item = items.get(id)
        if (item) items.set(id, { ...item, ...next })
      }
      const lock = yield* Semaphore.make(1)
      const record = (change: Operation.Change) =>
        Effect.suspend(() => {
          changes.push(change)
          if (change._tag === "SetSubscriptionOverrides")
            patch(subscriptions, change.subscriptionId, {
              playbackSettings: change.playbackSettings,
              playedThreshold: change.playedThreshold
            })
          const at = Units.EpochMillis.make(Date.now())
          return SubscriptionRef.update(state, (s) => State.apply(s, change, { at }))
        }).pipe(Effect.uninterruptible, lock.withPermits(1))
      return TestData.of({
        state,
        record,
        changes,
        episodes,
        subscriptions,
        setEpisode: (id, next) => patch(episodes, id, next),
        setSubscriptions: (next) => {
          for (const id of subscriptions.keys()) patch(subscriptions, id, next)
        }
      })
    })
  )
  const data = Layer.effect(
    DataLayer,
    Effect.gen(function* () {
      const { state, record, episodes, subscriptions, setEpisode } = yield* TestData
      const unused = Effect.die(new Error("The player doesn't read this"))
      /** The State the plan sees has its earlier changes; others see them as they are made. */
      const recordBatch: RecordBatch = (plan) =>
        Effect.gen(function* () {
          const steps = recordSteps(plan(yield* SubscriptionRef.get(state)))
          let step = steps.next()
          while (!step.done) {
            yield* record(step.value)
            step = steps.next(yield* SubscriptionRef.get(state))
          }
          return step.value
        }).pipe(Effect.uninterruptible)
      return DataLayer.of({
        state,
        status: yield* SubscriptionRef.make<DataStatus>({
          pending: 0,
          lastSyncedAt: null,
          error: null,
          ready: true
        }),
        deviceId: "test",
        record,
        recordBatch,
        sync: Effect.void,
        runInBackground: Effect.never,
        entryEpisodes: () => unused,
        subscriptions: unused,
        subscription: () => unused,
        viewEpisodes: () => unused,
        filterEpisodes: () => unused,
        viewCounts: unused,
        episodeDetail: () => unused,
        statsCatalogue: () => unused,
        episodeTitle: () => unused,
        playbackEpisode: (id) =>
          Effect.sync(() => {
            const episode = episodes.get(id)
            const podcast = subscriptions.get(episode?.subscriptionId ?? "")
            const known = podcast && episode
            return {
              title: known?.title ?? "",
              audioUrl: known?.audioUrl ?? null,
              podcast: podcast?.title ?? "",
              artworkUrl: ArtworkRules.resolveLevels(
                null,
                known?.artwork?.url,
                podcast?.artwork?.url
              ).artwork,
              duration: known?.duration ?? null,
              threshold: podcast?.playedThreshold ?? null,
              subscriptionId: podcast?.id ?? null,
              override: podcast?.playbackSettings ?? {},
              chapters: known?.chapters.map(toPlayerChapter) ?? []
            }
          }),
        chapters: (id) =>
          Effect.suspend(() => {
            const known = episodes.get(id)
            if (!known) return Effect.succeed([])
            if (known.chapters.length > 0) return Effect.succeed(known.chapters)
            return Effect.tap(options.chapters(id), (chapters) =>
              Effect.sync(() => {
                // The server keeps what it found, unless the audio was replaced meanwhile.
                if (episodes.get(id)?.audioUrl === known.audioUrl) setEpisode(id, { chapters })
              })
            )
          })
      })
    })
  )
  return Layer.provideMerge(data, testData)
}
