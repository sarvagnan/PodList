import type { EpisodeId } from "./Ids.ts"
import type { Change } from "./Operation.ts"
import type { Playlist } from "./Playlist.ts"
import { addEntry } from "./PlaylistRules.ts"
import { EpochMillis } from "./Units.ts"

/** Where Play puts an Episode. Each Device keeps its own choice; it isn’t synced. */
export const choices = ["beforeCurrent", "top"] as const
export type PlayPlacement = (typeof choices)[number]
export const defaultChoice: PlayPlacement = "beforeCurrent"

export const isPlayPlacement = (value: unknown): value is PlayPlacement =>
  choices.some((choice) => choice === value)

/**
 * What Play records for an Episode that isn’t started from a Playlist row. The Episode
 * becomes the Cursor either way. Playing the current Episode again leaves it where it is.
 *
 * Record these together, as one step to Undo.
 */
export const playChanges = (
  playlist: Playlist,
  episodeId: EpisodeId,
  place: PlayPlacement
): ReadonlyArray<Change> => {
  const playlistId = playlist.id
  const add: Change = { _tag: "AddEntry", playlistId, episodeId, placement: "now" }
  if (place === "beforeCurrent" || playlist.cursor === episodeId) return [add]
  // Moving an Entry that is first already would only add a line to the Listening Timeline.
  const added = addEntry(playlist, episodeId, "now", EpochMillis.make(0))
  return added.entries[0]?.episodeId === episodeId
    ? [add]
    : [add, { _tag: "MoveEntry", playlistId, episodeId, after: null }]
}
