import type { Library, Operation, PlaybackSettings, State, ViewQuery } from "@podlist/domain"
import { Context, Effect, SubscriptionRef } from "effect"
import type { PlayerChapter } from "../lib/chapters.ts"
import type { PlayingLink } from "../platform/Playing.ts"
import type { Offline } from "../sync/Transport.ts"

/** Invalidated after Library metadata changes. */
export const catalogueKey = "catalogue"
export const playedKey = "local:played"
export const episodeFactsKey = "local:episode-facts"
/** Invalidated when an Episode's Chapters are found by playback: its own
 * key refreshes its detail, and the shared key tells the player. */
export const chaptersKey = "chapters"
export const storedChaptersKey = (episodeId: string) => `${chaptersKey}:${episodeId}`
export const chaptersFound = (episodeId: string) => ({ [chaptersKey]: [episodeId] })
export const entryMembershipKey = "local:entry-membership"
export const progressMembershipKey = "local:progress-membership"
/** Invalidated when saved View definitions change on the server. */
export const viewsKey = "views"

type Batch<A> =
  | { readonly changes: ReadonlyArray<Operation.Change>; readonly result: A }
  | Generator<Operation.Change, A, State.State>

/** Prepare independent edits from the locked starting State, or yield edits one at a
 * time when the next edit or Undo needs an immutable intermediate State. */
export type RecordPlan<A> = (state: State.State) => Batch<A>
export type RecordBatch = <A>(plan: RecordPlan<A>) => Effect.Effect<A>

export function* recordSteps<A>(batch: Batch<A>): Generator<Operation.Change, A, State.State> {
  if (!("changes" in batch)) return yield* batch
  yield* batch.changes
  return batch.result
}

export const recordBatch = <A>(
  data: Pick<DataLayer["Service"], "state" | "record" | "recordBatch">,
  plan: RecordPlan<A>
) =>
  data.recordBatch
    ? data.recordBatch(plan)
    : Effect.gen(function* () {
        const iterator = recordSteps(plan(yield* SubscriptionRef.get(data.state)))
        let step = iterator.next()
        while (!step.done) {
          yield* data.record(step.value)
          step = iterator.next(yield* SubscriptionRef.get(data.state))
        }
        return step.value
      })

export interface EpisodeSummary {
  readonly subscriptionId?: string
  readonly id: string
  readonly title: string
  readonly podcast: string
  readonly duration: number | null
  readonly artworkUrl: string | null
}

export interface SubscriptionSummary {
  readonly id: string
  readonly feedUrl: string
  readonly title: string
  readonly author: string | null
  readonly artworkUrl: string | null
  readonly unplayed: number
  /** This podcast's own speed, or null for the default. */
  readonly speed: number | null
  /** How many settings differ from the defaults (overrides and the Played threshold). */
  readonly customSettings: number
}

export interface SubscriptionDetail {
  readonly websiteUrl?: string
  readonly id: string
  readonly feedUrl: string
  readonly title: string
  readonly author: string | null
  readonly description: string | null
  readonly artworkUrl: string | null
  readonly subscribed: boolean
  /** Seconds before the end that count as finished; null for the default. */
  readonly playedThreshold: number | null
  readonly playbackSettings: PlaybackSettings.PlaybackSettingsOverride
  readonly episodes: number
  readonly unplayed: number
}

export interface ViewEpisode {
  readonly id: string
  readonly title: string
  readonly podcast: string
  readonly subscriptionId?: string
  readonly published: number
  readonly duration: number | null
  readonly artworkUrl: string | null
  readonly played: boolean
  readonly starred: boolean
}

export interface EpisodeDetail {
  readonly websiteUrl?: string
  readonly id: string
  readonly title: string
  readonly podcast: string
  readonly subscriptionId: string
  readonly published: number
  readonly duration: number | null
  readonly description: string
  readonly artworkUrl: string | null
  /** Chapters the Library already holds, possibly none yet. They hold the Chapters section's
   * place while the open pane asks `chapters` for the current ones. */
  readonly storedChapters: ReadonlyArray<PlayerChapter>
}

export interface StatsCatalogue {
  readonly podcasts: Map<string, string>
  /** Storage membership is guaranteed only for the requested Played IDs. */
  readonly episodes: ReadonlySet<string>
}

export interface PlaybackEpisode {
  readonly title: string
  readonly audioUrl: string | null
  readonly podcast: string
  readonly artworkUrl: string | null
  readonly duration: number | null
  readonly threshold: number | null
  readonly subscriptionId: string | null
  readonly override: PlaybackSettings.PlaybackSettingsOverride
  readonly chapters: ReadonlyArray<PlayerChapter>
}

export interface DataStatus {
  readonly syncBlocked?: "UpdateRequired" | "UnsupportedOperation" | undefined
  readonly pending: number
  readonly lastSyncedAt: number | null
  readonly error: string | null
  /** State and Library have loaded at least once, including in an earlier session. */
  readonly ready: boolean
  /** Edits need a reachable server. */
  readonly writable?: boolean
}

/** The screens and player depend on this service, never on SQL or sync bookkeeping. */
export class DataLayer extends Context.Service<
  DataLayer,
  {
    readonly state: SubscriptionRef.SubscriptionRef<State.State>
    readonly status: SubscriptionRef.SubscriptionRef<DataStatus>
    readonly deviceId: string
    /** Accepts an edit. */
    readonly record: (change: Operation.Change) => Effect.Effect<void>
    readonly recordBatch?: RecordBatch
    readonly sync: Effect.Effect<void, Offline>
    /** Lets one Device play at a time, over the live connection. Without it, the feature hides. */
    readonly connectPlaying?: (link: PlayingLink) => void
    /** The server's protocol, where the Play choices are those of its State. */
    readonly serverVersion?: Effect.Effect<number, Offline>
    readonly runInBackground: Effect.Effect<never>
    readonly entryEpisodes: (
      ids: ReadonlyArray<string>
    ) => Effect.Effect<Map<string, EpisodeSummary>, unknown>
    readonly subscriptions: Effect.Effect<ReadonlyArray<SubscriptionSummary>, unknown>
    readonly subscription: (id: string) => Effect.Effect<SubscriptionDetail | null, unknown>
    readonly viewEpisodes: (id: string) => Effect.Effect<ReadonlyArray<ViewEpisode>, unknown>
    readonly filterEpisodes: (
      input: ViewQuery.ViewQueryInput
    ) => Effect.Effect<ReadonlyArray<ViewEpisode>, unknown>
    readonly viewCounts: Effect.Effect<Map<string, number>, unknown>
    /** The Episode alone: what a row's hover warms and the pane shows first. */
    readonly episodeDetail: (id: string) => Effect.Effect<EpisodeDetail | null, unknown>
    readonly statsCatalogue: (
      playedIds: ReadonlyArray<string>
    ) => Effect.Effect<StatsCatalogue, unknown>
    readonly episodeTitle: (id: string) => Effect.Effect<string | undefined, unknown>
    readonly playbackEpisode: (id: string) => Effect.Effect<PlaybackEpisode>
    /** Resolve Chapters for the open pane and the player, apart from the Episode read. They
     * may need a publisher fetch, so nothing else waits for them. */
    readonly chapters: (id: string) => Effect.Effect<ReadonlyArray<Library.Chapter>, Offline>
  }
>()("@podlist/web/DataLayer") {}
