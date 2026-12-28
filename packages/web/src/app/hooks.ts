import { useAtomValue } from "@effect/atom-react"
import { State } from "@podlist/domain"
import { Option } from "effect"
import { AsyncResult, Atom } from "effect/reactivity"
import { useMemo } from "react"
import { nextLastTargetAtom } from "./episodeActions.ts"
import { shownAtom, workedAtom } from "./playing.ts"
import { stateAtom, syncStatusAtom } from "./runtime.ts"

/** The user State, or null until it has loaded. */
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

/** Edits wait for State and a reachable server. */
export const useCanEdit = () => {
  const status = AsyncResult.getOrElse(useAtomValue(syncStatusAtom), () => null)
  return status?.writable === undefined ? true : status.ready && status.writable
}

export function useShownQueue(current: ReturnType<typeof useShown>) {
  const currentPlaylistId = current?.playlistId
  const currentEpisodeId = current?.episodeId
  const playlistName = useAppStateValue((state) =>
    currentPlaylistId === undefined
      ? null
      : (state?.playlists.find((p) => p.id === currentPlaylistId)?.name ?? null)
  )
  const playlistEntries = useAppStateValue((state) =>
    currentPlaylistId === undefined
      ? undefined
      : state?.playlists.find((item) => item.id === currentPlaylistId)?.entries
  )
  const queued = useMemo(() => {
    if (playlistEntries === undefined || currentEpisodeId === undefined) return 0
    return (
      playlistEntries.length -
      1 -
      playlistEntries.findIndex((e) => e.episodeId === currentEpisodeId)
    )
  }, [playlistEntries, currentEpisodeId])
  return { playlistName, queued }
}
