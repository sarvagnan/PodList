import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { RefreshCw } from "lucide-react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"
import { useCanEdit } from "../../app/hooks.ts"
import { Tip } from "../feedback/Tip.tsx"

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
  const pending = useAtomValue(refreshFeedsAtom).waiting
  const running = useAtomValue(feedRefreshAtom).kind === "running"
  const canEdit = useCanEdit()
  const disabled = pending || running || !canEdit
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
