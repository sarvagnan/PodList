import {
  ArrowDownToLine,
  Check,
  ListPlus,
  type LucideIcon,
  Play,
  Square,
  Star,
  StarOff,
  Undo2,
  X
} from "lucide-react"
import type { Ref } from "react"
import type { EpisodeAction } from "../../lib/episodeActions.ts"
import type { SwipeAction } from "../../lib/swipeActions.ts"
import type { RowCommand } from "../lists/RowMenu.tsx"

const effects = {
  play: ["play", Play],
  star: ["star", Star],
  unstar: ["star", StarOff],
  played: ["played", Check],
  unplayed: ["played", Undo2],
  add: ["add", ListPlus],
  download: ["download", ArrowDownToLine],
  stopDownload: ["download", Square],
  removeDownload: ["download", X]
} as const satisfies Record<string, readonly [SwipeAction, LucideIcon]>

export type SwipeEffect = keyof typeof effects

const rows = new WeakMap<HTMLElement, () => ReadonlyArray<RowCommand>>()

/** Row menus supply their latest commands through a ref. The gesture listeners are delegated. */
export function episodeSwipeRef(commands: () => ReadonlyArray<RowCommand>, ref?: Ref<HTMLElement>) {
  return {
    "data-episode-swipe-row": "",
    ref: (element: HTMLElement | null) => {
      if (element === null) return
      rows.set(element, commands)
      const cleanup = typeof ref === "function" ? ref(element) : undefined
      if (ref && typeof ref !== "function") ref.current = element
      return () => {
        rows.delete(element)
        if (typeof cleanup === "function") cleanup()
        else if (typeof ref === "function") ref(null)
        else if (ref) ref.current = null
      }
    }
  }
}

export function swipeCommands(row: HTMLElement) {
  if (isSwipeBlocked(row)) return []
  return rows.get(row)?.() ?? []
}

export const isSwipeBlocked = (row: HTMLElement) =>
  row.closest("[data-episode-swipe-disabled], [inert], fieldset[disabled]") !== null ||
  row.hasAttribute("data-popup-open")

export function resolveSwipeCommand(commands: ReadonlyArray<RowCommand>, action: SwipeAction) {
  if (action === "none") return
  for (const command of commands) {
    if ("separator" in command || command.swipe === undefined) continue
    const [choice, Icon] = effects[command.swipe]
    if (choice === action) return { label: command.label, Icon, run: command.run }
  }
}

/** The two Episode-level toggles are the same in a View and in a Playlist. */
export function episodeToggleCommands(
  episodeId: string,
  starred: boolean,
  played: boolean,
  act: (action: EpisodeAction) => Promise<void>
): ReadonlyArray<RowCommand> {
  return [
    {
      label: starred ? "Unstar" : "Star",
      swipe: starred ? "unstar" : "star",
      run: () => void act({ _tag: "Star", episodeId, starred: !starred })
    },
    {
      label: played ? "Mark Unplayed" : "Mark Played",
      swipe: played ? "unplayed" : "played",
      run: () => void act({ _tag: "Played", episodeId, played: !played })
    }
  ]
}
