import type { Playlist } from "@podlist/domain"
import type { RowCommand } from "../lists/RowMenu.tsx"

/** Every move a drag makes, without a drag (AX-04). */
export function moveCommands(
  entries: readonly Playlist.Entry[],
  index: number,
  move: (after: string | null) => void
): RowCommand[] {
  const commands: RowCommand[] = []
  if (index > 0) {
    commands.push(
      { label: "Move to top", run: () => move(null) },
      { label: "Move up", run: () => move(entries[index - 2]?.episodeId ?? null) }
    )
  }
  if (index >= 0 && index < entries.length - 1) {
    commands.push(
      { label: "Move down", run: () => move(entries[index + 1]?.episodeId ?? null) },
      { label: "Move to bottom", run: () => move(entries.at(-1)?.episodeId ?? null) }
    )
  }
  return commands
}
