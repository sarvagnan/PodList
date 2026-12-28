import { useAtomSet } from "@effect/atom-react"
import { Operation, type Playlist } from "@podlist/domain"
import { Schema } from "effect"
import type { KeyboardEvent } from "react"
import { moveUpcomingEntryAtom } from "../../app/episodeActions.ts"
import { recordAtom } from "../../app/runtime.ts"
import { useConfirm } from "../feedback/useConfirm.ts"

const decodeChange = Schema.decodeUnknownSync(Operation.Change)

/** The first upcoming Entry belongs immediately after the current one. */
export function useUpcomingMoves(
  playlist: Playlist.Playlist | undefined,
  currentEpisodeId: string | null,
  canEdit: boolean,
  titleOf: (id: string) => string
) {
  const record = useAtomSet(recordAtom)
  const moveUpcoming = useAtomSet(moveUpcomingEntryAtom, { mode: "promise" })
  const confirm = useConfirm()
  const confirmMove = (
    episodeId: string,
    undo: readonly Operation.Change[],
    redo: Operation.Change
  ) => {
    const step = { message: `Moved “${titleOf(episodeId)}”`, undo }
    confirm(
      step,
      async () => {
        record(redo)
        return step
      },
      undefined,
      { toast: false }
    )
  }
  const moveEntry = (episodeId: string, to: string | null) => {
    if (!canEdit || !playlist) return
    const index = playlist.entries.findIndex((e) => e.episodeId === episodeId)
    if (index < 0) return
    const move = (after: string | null) =>
      decodeChange({ _tag: "MoveEntry", playlistId: playlist.id, episodeId, after })
    const undo = move(playlist.entries[index - 1]?.episodeId ?? null)
    const redo = move(to ?? currentEpisodeId)
    record(redo)
    confirmMove(episodeId, [undo], redo)
  }
  const moveOnArrow = (event: KeyboardEvent, episodeId: string) => {
    if (!canEdit || !playlist || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return
    event.preventDefault()
    void moveUpcoming({
      playlistId: playlist.id,
      episodeId,
      currentEpisodeId,
      direction: event.key === "ArrowUp" ? -1 : 1
    })
      .then((move) => {
        if (move !== null) confirmMove(episodeId, move.undo, move.redo)
      })
      .catch(() => {
        const step = {
          message: "This move couldn’t be made. Try again when your server is reachable.",
          undo: []
        }
        confirm(step, async () => step)
      })
  }
  return { moveEntry, moveOnArrow }
}
