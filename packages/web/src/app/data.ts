import type { State, ViewQuery } from "@podlist/domain"
import { Effect, Stream } from "effect"
import { AsyncResult, Atom } from "effect/reactivity"
import { localClient } from "#client"
import {
  catalogueKey,
  DataLayer,
  entryMembershipKey,
  episodeFactsKey,
  playedKey,
  progressMembershipKey,
  storedChaptersKey,
  type ViewEpisode,
  viewsKey
} from "../data/DataLayer.ts"
import { seedEpisodeSummaries } from "../playback/Playback.ts"
import { runtime, stateAtom } from "./runtime.ts"

// React bindings only. Storage, query compilation and sync live behind DataLayer.
export type {
  EpisodeDetail,
  EpisodeSummary,
  SubscriptionDetail,
  SubscriptionSummary,
  ViewEpisode
} from "../data/DataLayer.ts"

/** Membership is stable across Positions, cursors and reorders: avoid re-sorting,
 * stringifying, or re-querying 500 titles on every state update (pod-b90). */
const emptyEntryIds: ReadonlyArray<string> = []
const entryEpisodeIdsAtom = (() => {
  type Playlist = State.State["playlists"][number]
  type PlaylistSnapshot = {
    readonly id: string
    readonly entries: Playlist["entries"]
    readonly history: Playlist["history"]
    readonly timeline: Playlist["timeline"]
    readonly edits: Playlist["edits"]
    readonly ids: Set<string>
  }
  let prevPlaylists: State.State["playlists"] | null = null
  let prevById = new Map<string, PlaylistSnapshot>()
  let prevIdSet = new Set<string>()
  let prevIds: ReadonlyArray<string> = emptyEntryIds

  const samePlaylistArrays = (p: Playlist, snap: PlaylistSnapshot | undefined) =>
    snap !== undefined &&
    p.entries === snap.entries &&
    p.history === snap.history &&
    p.timeline === snap.timeline &&
    p.edits === snap.edits

  const collectPlaylistIds = (p: Playlist) => {
    const ids = new Set<string>()
    for (const e of p.entries) ids.add(e.episodeId)
    for (const h of p.history) ids.add(h.episodeId)
    for (const t of p.timeline) ids.add(t.episodeId)
    if (p.edits !== undefined) {
      for (const e of p.edits) ids.add(e.episodeId)
    }
    return ids
  }

  return Atom.make((get): ReadonlyArray<string> => {
    const state = get(stateAtom)
    if (!AsyncResult.isSuccess(state)) return emptyEntryIds
    const playlists = state.value.playlists
    if (playlists === prevPlaylists) return prevIds
    // Fast path for SetCursor / RenamePlaylist / ClearOnPlayed: array refs are unchanged.
    if (
      playlists.length === prevById.size &&
      playlists.every((p) => samePlaylistArrays(p, prevById.get(p.id)))
    ) {
      prevPlaylists = playlists
      return prevIds
    }
    const nextById = new Map<string, PlaylistSnapshot>()
    const nextIdSet = new Set<string>()
    for (const p of playlists) {
      const existing = prevById.get(p.id)
      const ids = samePlaylistArrays(p, existing) ? existing!.ids : collectPlaylistIds(p)
      nextById.set(p.id, {
        id: p.id,
        entries: p.entries,
        history: p.history,
        timeline: p.timeline,
        edits: p.edits,
        ids
      })
      for (const id of ids) nextIdSet.add(id)
    }
    prevPlaylists = playlists
    prevById = nextById
    if (nextIdSet.size === prevIdSet.size) {
      let unchanged = true
      for (const id of nextIdSet) {
        if (!prevIdSet.has(id)) {
          unchanged = false
          break
        }
      }
      if (unchanged) return prevIds
    }
    prevIdSet = nextIdSet
    prevIds = nextIdSet.size === 0 ? emptyEntryIds : [...nextIdSet]
    return prevIds
  })
})()

/** Titles and podcasts for every Episode that is an Entry in some Playlist. */
export const entryEpisodesAtom = runtime
  .atom((get) => {
    const ids = get(entryEpisodeIdsAtom)
    return Effect.flatMap(DataLayer, (data) =>
      data
        .entryEpisodes(ids)
        .pipe(Effect.tap((episodes) => Effect.sync(() => seedEpisodeSummaries(episodes))))
    )
  })
  .pipe(Atom.withReactivity([catalogueKey]))

// Subscriptions only depend on the catalogue and Played state (unplayed counts).
// Starring an episode or reordering a Playlist never re-fetches Subscriptions.
const subscriptionRows = [catalogueKey, playedKey]

export const subscriptionsAtom = runtime
  .atom(Effect.flatMap(DataLayer, (data) => data.subscriptions))
  .pipe(Atom.withReactivity(subscriptionRows))

/** One Subscription, with its overrides, for its settings screen. */
export const subscriptionAtom = Atom.family((subscriptionId: string) =>
  runtime
    .atom(Effect.flatMap(DataLayer, (data) => data.subscription(subscriptionId)))
    .pipe(Atom.withReactivity(subscriptionRows))
)

export const activePlaylist = (state: State.State) =>
  state.playlists.find((p) => p.id === state.activePlaylistId) ?? state.playlists[0]

const viewAtom = Atom.family((id: string) =>
  Atom.make((get) =>
    AsyncResult.getOrElse(get(stateAtom), () => null)?.views.find((v) => v.id === id)
  )
)
const viewInProgressAtom = Atom.family((id: string) =>
  Atom.make((get) => get(viewAtom(id))?.filter.played === "inProgress")
)
const viewRelativeDateAtom = Atom.family((id: string) =>
  Atom.make((get) => get(viewAtom(id))?.filter.published?._tag === "LastDays")
)
const viewsAtom = Atom.make((get) => AsyncResult.getOrElse(get(stateAtom), () => null)?.views)
const anyViewInProgressAtom = Atom.make(
  (get) => get(viewsAtom)?.some((view) => view.filter.played === "inProgress") ?? false
)
const anyViewRelativeDateAtom = Atom.make(
  (get) => get(viewsAtom)?.some((view) => view.filter.published?._tag === "LastDays") ?? false
)
const stateReadyAtom = Atom.make((get) => AsyncResult.isSuccess(get(stateAtom)))

// Every query includes orphaned Entries and reports Played and Starred facts.
// Only in-progress membership depends on the Position crossing zero.
const libraryRows = [catalogueKey, entryMembershipKey, episodeFactsKey]
const viewRows = localClient ? libraryRows : [...libraryRows, viewsKey]
const progressRevision = runtime
  .atom(Effect.flatMap(DataLayer, () => Effect.sync(() => ({}))))
  .pipe(Atom.withReactivity([progressMembershipKey]))

// Relative Views can change even when the Library does not. This clock is
// mounted only while a reader needs one of those date windows.
const relativeDateRevision = runtime.atom(Stream.tick("15 seconds").pipe(Stream.drop(1)))

/** The Episodes a View matches right now, in its order. */
export const viewEpisodesAtom = Atom.family((viewId: string) =>
  runtime
    .atom((get) => {
      if (localClient) {
        const view = get(viewAtom(viewId))
        if (view?.filter.played === "inProgress") get(progressRevision)
        if (view?.filter.published?._tag === "LastDays") get(relativeDateRevision)
        return view
          ? Effect.flatMap(DataLayer, (data) => data.viewEpisodes(viewId))
          : Effect.succeed([])
      }
      if (get(viewInProgressAtom(viewId))) get(progressRevision)
      if (get(viewRelativeDateAtom(viewId))) get(relativeDateRevision)
      return get(stateReadyAtom)
        ? Effect.flatMap(DataLayer, (data) => data.viewEpisodes(viewId))
        : Effect.succeed([])
    })
    .pipe(Atom.withReactivity(viewRows))
)

const emptyFilterResult: Atom.Atom<AsyncResult.AsyncResult<ReadonlyArray<ViewEpisode>, unknown>> =
  Atom.readable(() => AsyncResult.success<ReadonlyArray<ViewEpisode>>([]))

/** Unsaved Search, keyed by the JSON of `{ filter, sort, limit }`, or `""` when empty. */
export const filterEpisodesAtom = Atom.family(
  (key: string): Atom.Atom<AsyncResult.AsyncResult<ReadonlyArray<ViewEpisode>, unknown>> => {
    if (key === "") return emptyFilterResult
    const input = JSON.parse(key) as ViewQuery.ViewQueryInput
    return runtime
      .atom((get) => {
        if (input.filter.played === "inProgress") get(progressRevision)
        if (input.filter.published?._tag === "LastDays") get(relativeDateRevision)
        return Effect.flatMap(DataLayer, (data) => data.filterEpisodes(input))
      })
      .pipe(Atom.withReactivity(libraryRows))
  }
)

/** How many Episodes each View matches, including its limit. */
export const viewCountsAtom = runtime
  .atom((get) => {
    if (localClient) {
      const views = get(viewsAtom)
      if (views?.some((view) => view.filter.played === "inProgress")) get(progressRevision)
      if (views?.some((view) => view.filter.published?._tag === "LastDays"))
        get(relativeDateRevision)
      return views
        ? Effect.flatMap(DataLayer, (data) => data.viewCounts)
        : Effect.succeed(new Map<string, number>())
    }
    if (get(anyViewInProgressAtom)) get(progressRevision)
    if (get(anyViewRelativeDateAtom)) get(relativeDateRevision)
    return get(stateReadyAtom)
      ? Effect.flatMap(DataLayer, (data) => data.viewCounts)
      : Effect.succeed(new Map<string, number>())
  })
  .pipe(Atom.withReactivity(viewRows))

export const episodeDetailAtom = Atom.family((episodeId: string) =>
  runtime
    .atom(Effect.flatMap(DataLayer, (data) => data.episodeDetail(episodeId)))
    // Hover/focus warms this same atom. Keep it briefly after leaving the row so the
    // panel reuses the pending request or result, without retaining the whole Library.
    // Chapters found by playback, or from a landed download, refresh it.
    .pipe(
      Atom.withReactivity([catalogueKey, storedChaptersKey(episodeId)]),
      Atom.setIdleTTL("30 seconds")
    )
)

/** Stats include stored Episodes and names of former Subscriptions. */
export const statsCatalogueAtom = runtime
  .atom(Effect.flatMap(DataLayer, (data) => data.statsCatalogue))
  .pipe(Atom.withReactivity([catalogueKey]))

const emptyContextualMatches: Atom.Atom<AsyncResult.AsyncResult<Set<string>, unknown>> =
  Atom.readable(() => AsyncResult.success(new Set<string>()))

/** A contextual filter intersects its result with the list, retaining order and View limit. */
export const contextualEpisodesAtom = Atom.family(
  (text: string): Atom.Atom<AsyncResult.AsyncResult<Set<string>, unknown>> =>
    text
      ? runtime
          .atom(
            Effect.flatMap(DataLayer, (data) =>
              data
                .filterEpisodes({ filter: { text }, limit: null, sort: "publishedDesc" })
                .pipe(Effect.map((rows) => new Set(rows.map((row) => row.id))))
            )
          )
          .pipe(Atom.withReactivity([catalogueKey]), Atom.setIdleTTL("10 seconds"))
      : emptyContextualMatches
)
