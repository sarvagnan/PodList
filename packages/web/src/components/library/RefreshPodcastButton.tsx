import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Atom } from "effect/reactivity"
import { RefreshCw } from "lucide-react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"
import { useCanEdit } from "../../app/hooks.ts"
import { Tip } from "../feedback/Tip.tsx"

// Share one busy flag across the Library. Progress belongs to the status message.
const refreshBusyAtom = Atom.make(
  (get) => get(feedRefreshAtom).kind === "running" || get(refreshFeedsAtom).waiting
)

export function RefreshPodcastButton({
  id,
  title,
  compact = false
}: {
  readonly id: string
  readonly title: string
  readonly compact?: boolean
}) {
  const refresh = useAtomSet(refreshFeedsAtom)
  const busy = useAtomValue(refreshBusyAtom)
  const canEdit = useCanEdit()
  const disabled = busy || !canEdit
  const label = `Refresh ${title}`
  const button = (
    <button
      type="button"
      aria-label={compact ? label : undefined}
      aria-disabled={disabled}
      onClick={() => {
        if (!disabled) refresh({ subscriptionId: id, title })
      }}
      className={`relative z-1 inline-flex h-10 shrink-0 items-center justify-center gap-2 rounded-full hover:bg-secondary aria-disabled:opacity-60 ${compact ? "w-10 text-muted-foreground hover:text-foreground" : "bg-secondary px-4 text-row font-medium hover:bg-input"}`}
    >
      <RefreshCw aria-hidden="true" className="size-4" />
      {!compact && "Refresh"}
    </button>
  )
  return compact ? <Tip label={label}>{button}</Tip> : button
}
