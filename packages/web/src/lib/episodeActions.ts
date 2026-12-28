import { Ids, Operation, PlaylistPlay, PlayPlacement, State, Units } from "@podlist/domain"
import { Schema } from "effect"
import type { PlannedChange, RecordPlan } from "../data/DataLayer.ts"

// What can be done to an Episode from a list, and how to take it back. Each action
// records its operations and answers with a confirmation and the operations that undo
// it, worked out from the State just before the change.

export type EpisodeAction =
  | {
      readonly _tag: "Add"
      readonly episodeId: string
      readonly playlistId: string
      readonly placement: "next" | "last"
    }
  | { readonly _tag: "PlayNow"; readonly episodeId: string; readonly seconds?: number }
  // From the Episode's row in that Playlist's own list.
  | { readonly _tag: "PlayEntry"; readonly episodeId: string; readonly playlistId: string }
  | { readonly _tag: "Star"; readonly episodeId: string; readonly starred: boolean }
  | { readonly _tag: "Played"; readonly episodeId: string; readonly played: boolean }
  | { readonly _tag: "Remove"; readonly episodeId: string; readonly playlistId: string }

export interface Outcome {
  readonly message: string
  readonly undo: ReadonlyArray<PlannedChange>
  /** Server work runs before local restoration; a failure leaves the step available. */
  readonly undoAsync?: () => Promise<void>
}

const change = Schema.decodeUnknownSync(Operation.Change)

/** Star and Played only need the initial facts for distinct Episodes. Clear on Played
 * can change another Entry's predecessor or Cursor, so keep those Undos sequential. */
const independent = (actions: ReadonlyArray<EpisodeAction>, state: State.State) => {
  const seen = new Set<string>()
  const markingPlayed = new Set<string>()
  for (const action of actions) {
    if (action._tag !== "Star" && action._tag !== "Played") return false
    if (seen.has(action.episodeId)) return false
    seen.add(action.episodeId)
    if (action._tag === "Played" && action.played) markingPlayed.add(action.episodeId)
  }
  if (markingPlayed.size === 0) return true
  return !state.playlists.some(
    (p) => p.clearOnPlayed && p.entries.some((e) => markingPlayed.has(e.episodeId))
  )
}

function* sequential(
  actions: ReadonlyArray<EpisodeAction>,
  place: PlayPlacement.PlayPlacement,
  state: State.State
): Generator<Operation.Change, ReadonlyArray<Operation.Change>, State.State> {
  const undos: Array<ReadonlyArray<Operation.Change>> = []
  for (const action of actions) {
    const before = state
    for (const c of changesFor(action, before, place)) state = yield c
    undos.push(undoFor(action, before, state, Date.now()))
  }
  return undos.reverse().flat()
}

export const bulkPlan =
  (
    actions: ReadonlyArray<EpisodeAction>,
    place: PlayPlacement.PlayPlacement
  ): RecordPlan<ReadonlyArray<Operation.Change>> =>
  (state) => {
    if (!independent(actions, state)) return sequential(actions, place, state)
    const changes: Array<Operation.Change> = []
    const undos: Array<ReadonlyArray<Operation.Change>> = []
    for (const action of actions) {
      changes.push(...changesFor(action, state, place))
      undos.push(undoFor(action, state, state, Date.now()))
    }
    return { changes, result: undos.reverse().flat() }
  }

/** Puts the Episode back where it was in each Playlist, Position and Cursor included. */
const restoreEntries = (before: State.State, after: State.State, episodeId: string, at: number) =>
  before.playlists.flatMap((p) => {
    const index = p.entries.findIndex((e) => e.episodeId === episodeId)
    const entry = p.entries[index]
    if (entry === undefined) return []
    const now = after.playlists.find((q) => q.id === p.id)
    const nowIndex = now?.entries.findIndex((e) => e.episodeId === episodeId) ?? -1
    const previous = p.entries[index - 1]?.episodeId ?? null
    const unchanged =
      nowIndex !== -1 &&
      (now?.entries[nowIndex - 1]?.episodeId ?? null) === previous &&
      now?.entries[nowIndex]?.position === entry.position &&
      (now?.cursor === episodeId) === (p.cursor === episodeId)
    if (unchanged) return []
    return [
      ...(nowIndex === -1
        ? [change({ _tag: "AddEntry", playlistId: p.id, episodeId, placement: "last" })]
        : []),
      change({ _tag: "MoveEntry", playlistId: p.id, episodeId, after: previous }),
      ...(entry.position > 0
        ? [
            change({
              _tag: "ReportPosition",
              playlistId: p.id,
              episodeId,
              position: entry.position,
              listenedAt: at
            })
          ]
        : []),
      ...(p.cursor === episodeId
        ? [change({ _tag: "SetCursor", playlistId: p.id, episodeId })]
        : [])
    ]
  })

/** The operations that take an action back, given the State before and after it. */
export const undoFor = (
  action: EpisodeAction,
  before: State.State,
  after: State.State,
  at: number
): ReadonlyArray<Operation.Change> => {
  switch (action._tag) {
    case "Add": {
      const playlist = before.playlists.find((p) => p.id === action.playlistId)
      const wasThere = playlist?.entries.some((e) => e.episodeId === action.episodeId) ?? false
      if (!wasThere) {
        return [
          change({
            _tag: "RemoveEntry",
            playlistId: action.playlistId,
            episodeId: action.episodeId
          })
        ]
      }
      return restoreEntries(before, after, action.episodeId, at)
    }
    case "Star":
      return [
        change({
          _tag: "SetStar",
          episodeId: action.episodeId,
          starred: before.episodeStates[action.episodeId]?.starred === true
        })
      ]
    case "Played": {
      const played = before.episodeStates[action.episodeId]?.played
      const episodeId = action.episodeId
      if (played == null)
        return [
          change({ _tag: "MarkUnplayed", episodeId }),
          ...restoreEntries(before, after, episodeId, at)
        ]
      // A deliberate re-add must survive Undo. Take it out of the source Playlist
      // while restoring its Played fact so it cannot create a second finish.
      const source = played.source
      const steps: Array<PlannedChange> = []
      if (
        source._tag === "Playback" &&
        after.playlists.some(
          (p) => p.id === source.playlistId && p.entries.some((e) => e.episodeId === episodeId)
        )
      ) {
        steps.push(change({ _tag: "RemoveEntry", playlistId: source.playlistId, episodeId }))
      }
      const mark =
        source._tag === "Playback"
          ? change({ _tag: "FinishEntry", episodeId, playlistId: source.playlistId })
          : change({ _tag: "MarkPlayed", episodeId, source })
      steps.push({ ...mark, restoreAt: played.at })
      if (!before.playlists.some((p) => p.entries.some((e) => e.episodeId === episodeId)))
        return steps
      const restored = steps.reduce(
        (s, c) => State.apply(s, c, { at: Units.EpochMillis.make(c.restoreAt ?? at) }),
        after
      )
      return [...steps, ...restoreEntries(before, restored, episodeId, at)]
    }
    case "Remove":
      // Back in its place, with its Position and Cursor.
      return restoreEntries(before, after, action.episodeId, at)
    case "PlayNow": {
      const p = before.playlists.find((p) => p.id === before.activePlaylistId)
      if (!p) return []
      return [
        ...(!p.entries.some((e) => e.episodeId === action.episodeId)
          ? [change({ _tag: "RemoveEntry", playlistId: p.id, episodeId: action.episodeId })]
          : restoreEntries(before, after, action.episodeId, at)),
        change({ _tag: "SetCursor", playlistId: p.id, episodeId: p.cursor })
      ]
    }
    case "PlayEntry": {
      const p = before.playlists.find((p) => p.id === action.playlistId)
      const index = p?.entries.findIndex((e) => e.episodeId === action.episodeId) ?? -1
      const now = after.playlists.find((q) => q.id === p?.id)
      // Playing without a move only moves the Cursor, which isn't a step to Undo.
      if (!p || index === -1 || now?.entries[index]?.episodeId === action.episodeId) return []
      return [
        change({
          _tag: "MoveEntry",
          playlistId: p.id,
          episodeId: action.episodeId,
          after: p.entries[index - 1]?.episodeId ?? null
        }),
        change({ _tag: "SetCursor", playlistId: p.id, episodeId: p.cursor }),
        ...(before.activePlaylistId === p.id
          ? []
          : [change({ _tag: "SetActivePlaylist", playlistId: before.activePlaylistId })])
      ]
    }
  }
}

export const confirmation = (action: EpisodeAction, state: State.State) => {
  const name = (id: string) => state.playlists.find((p) => p.id === id)?.name ?? "Playlist"
  switch (action._tag) {
    case "Add":
      return `${action.placement === "next" ? "Plays next" : "Plays last"} in ${name(action.playlistId)}`
    case "PlayNow":
      return `Playing in ${name(state.activePlaylistId)}`
    case "PlayEntry":
      return `Playing in ${name(action.playlistId)}`
    case "Star":
      return action.starred ? "Starred" : "Unstarred"
    case "Played":
      return action.played ? "Marked Played" : "Marked Unplayed"
    case "Remove":
      return `Removed from ${name(action.playlistId)}`
  }
}

/** Playing follows the two Play settings; the other actions ignore them. */
export const changesFor = (
  action: EpisodeAction,
  state: State.State,
  place: PlayPlacement.PlayPlacement = PlayPlacement.defaultChoice,
  row: PlaylistPlay.PlaylistPlay = PlaylistPlay.defaultChoice
): ReadonlyArray<Operation.Change> => {
  switch (action._tag) {
    case "Add":
      return [
        change({
          _tag: "AddEntry",
          playlistId: action.playlistId,
          episodeId: action.episodeId,
          placement: action.placement
        })
      ]
    case "PlayNow": {
      const active = state.playlists.find((p) => p.id === state.activePlaylistId)
      return active
        ? PlayPlacement.playChanges(active, Ids.EpisodeId.make(action.episodeId), place)
        : []
    }
    case "PlayEntry": {
      const playlist = state.playlists.find((p) => p.id === action.playlistId)
      if (!playlist) return []
      return [
        ...(state.activePlaylistId === playlist.id
          ? []
          : [change({ _tag: "SetActivePlaylist", playlistId: playlist.id })]),
        ...PlaylistPlay.rowPlayChanges(playlist, Ids.EpisodeId.make(action.episodeId), row)
      ]
    }
    case "Star":
      return [change({ _tag: "SetStar", episodeId: action.episodeId, starred: action.starred })]
    case "Played":
      return [
        action.played
          ? change({ _tag: "MarkPlayed", episodeId: action.episodeId, source: { _tag: "User" } })
          : change({ _tag: "MarkUnplayed", episodeId: action.episodeId })
      ]
    case "Remove":
      return [
        change({ _tag: "RemoveEntry", playlistId: action.playlistId, episodeId: action.episodeId })
      ]
  }
}
