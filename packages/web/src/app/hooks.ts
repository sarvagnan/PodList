import { useAtomValue } from "@effect/atom-react"
import { State } from "@podlist/domain"
import { Option } from "effect"
import { AsyncResult, Atom } from "effect/reactivity"
import { nextLastTargetAtom } from "./episodeActions.ts"
import { shownAtom, workedAtom } from "./playing.ts"
import { stateAtom, syncStatusAtom } from "./runtime.ts"

/** The user State, or null until the local database has loaded. */
export const useAppState = () => AsyncResult.getOrElse(useAtomValue(stateAtom), () => null)

/** Subscribe to a narrow derived slice of State so unrelated edits do not re-render callers. */
export const useAppStateValue = <A>(select: (state: ReturnType<typeof useAppState>) => A) =>
  useAtomValue(stateAtom, (result) => select(AsyncResult.getOrElse(result, () => null)))

export interface SidebarState {
  readonly views: ReadonlyArray<{ readonly id: string; readonly name: string }>
  readonly playlists: ReadonlyArray<{
    readonly id: string
    readonly name: string
    readonly count: number
  }>
  readonly activePlaylistId: string | null
  readonly trashCount: number
}

// Registry-local projection via get.self() avoids cross-registry shared state.
export const sidebarStateAtom = Atom.make((get): SidebarState | null => {
  const prev = Option.getOrElse(get.self<SidebarState | null>(), () => null)
  const state = AsyncResult.getOrElse(get(stateAtom), () => null)
  if (state === null) return null
  const trashCount = State.trashOf(state).length
  if (
    prev !== null &&
    prev.activePlaylistId === state.activePlaylistId &&
    prev.trashCount === trashCount &&
    prev.views.length === state.views.length &&
    prev.playlists.length === state.playlists.length &&
    prev.views.every((v, i) => v.id === state.views[i]!.id && v.name === state.views[i]!.name) &&
    prev.playlists.every(
      (p, i) =>
        p.id === state.playlists[i]!.id &&
        p.name === state.playlists[i]!.name &&
        p.count === state.playlists[i]!.entries.length
    )
  ) {
    return prev
  }
  return {
    views: state.views.map((v) => ({ id: v.id, name: v.name })),
    playlists: state.playlists.map((p) => ({
      id: p.id,
      name: p.name,
      count: p.entries.length
    })),
    activePlaylistId: state.activePlaylistId,
    trashCount
  }
})

/** Narrow sidebar projection: ignores Positions, cursors, reorders, stars and played toggles. */
export const useSidebarState = () => useAtomValue(sidebarStateAtom)

/** False until this Device has synced once: empty lists then mean "not here yet". */
export const useLibraryReady = () =>
  AsyncResult.getOrElse(useAtomValue(syncStatusAtom), () => null)?.ready ?? false

/** The loaded Entry and whether it's playing, or null. While another Device is controlled from
 * here, that is its Entry. */
export const useNowPlaying = () => useAtomValue(workedAtom)

export const useNowPlayingValue = <A>(select: (now: ReturnType<typeof useNowPlaying>) => A) =>
  useAtomValue(workedAtom, select)

/** What the player shows, also while another Device plays and isn't controlled. */
export const useShown = () => useAtomValue(shownAtom)
export const useShownValue = <A>(select: (shown: ReturnType<typeof useShown>) => A) =>
  useAtomValue(shownAtom, select)

export const usePlayingPlaylistId = () =>
  useNowPlayingValue((now) => (now?.playing ? now.playlistId : null))

/** "Playing" or "Paused" for the Active Playlist; nothing for the others. */
export const usePlaylistStatus = (playlistId: string) => {
  const isActive = useAppStateValue((state) => state?.activePlaylistId === playlistId)
  const playingPlaylistId = usePlayingPlaylistId()
  if (!isActive) return null
  return playingPlaylistId === playlistId ? "Playing" : "Paused"
}

/** The Playlist that Next and Last add to: the one chosen, else the Active one. */
export function nextLastPlaylist(state: ReturnType<typeof useAppState>, chosen: string | null) {
  return (
    state?.playlists.find((p) => p.id === chosen) ??
    state?.playlists.find((p) => p.id === state.activePlaylistId)
  )
}

export function useNextLastTarget() {
  return nextLastPlaylist(useAppState(), useAtomValue(nextLastTargetAtom))
}

/** Local clients allow offline edits. Web waits for State and server reachability. */
export const useCanEdit = () => {
  const status = AsyncResult.getOrElse(useAtomValue(syncStatusAtom), () => null)
  return status?.writable === undefined ? true : status.ready && status.writable
}
