import type { EpisodeId } from "./Ids.ts"
import type { Change } from "./Operation.ts"
import type { Playlist } from "./Playlist.ts"

/**
 * What playing an Episode from its row in a Playlist does to the order. Each Device keeps
 * its own choice; it isn’t synced. Play from Here, Up Next, and next and previous always
 * keep the order.
 */
export const choices = ["keep", "beforeCurrent", "top"] as const
export type PlaylistPlay = (typeof choices)[number]
export const defaultChoice: PlaylistPlay = "keep"

export const isPlaylistPlay = (value: unknown): value is PlaylistPlay =>
  choices.some((choice) => choice === value)

/**
 * What playing from a row records, once its Playlist is the Active one: a move if the
 * order changes, then the Cursor. The current Episode never moves, and with no current
 * Episode there is nothing to go before, so the order stays.
 *
 * Record these together. Only a move makes this a step to Undo.
 */
export const rowPlayChanges = (
  playlist: Playlist,
  episodeId: EpisodeId,
  play: PlaylistPlay
): ReadonlyArray<Change> => {
  const { id: playlistId, entries, cursor } = playlist
  const from = entries.findIndex((e) => e.episodeId === episodeId)
  if (from === -1 || cursor === episodeId) return []
  const current = entries.findIndex((e) => e.episodeId === cursor)
  // The Entry it goes after; first when null.
  const after = play === "beforeCurrent" ? (entries[current - 1]?.episodeId ?? null) : null
  const moves =
    play === "top" ? from > 0 : play === "beforeCurrent" && current !== -1 && from !== current - 1
  return [
    ...(moves ? [{ _tag: "MoveEntry", playlistId, episodeId, after } as const] : []),
    { _tag: "SetCursor", playlistId, episodeId }
  ]
}
