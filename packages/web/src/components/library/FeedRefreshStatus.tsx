import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { useEffect } from "react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"

/** "Checked 12 minutes ago" stops being true, so a result shows briefly. Errors stay. */
const resultMs = 8_000

/** How the feed check is going, and its result. */
export function FeedRefreshStatus({ className }: { readonly className: string }) {
  const status = useAtomValue(feedRefreshAtom)
  const dismiss = useAtomSet(feedRefreshAtom)
  const refresh = useAtomSet(refreshFeedsAtom)
  const running = status.kind === "running"
  useEffect(() => {
    if (status.kind !== "finished" || status.error) return
    const timer = setTimeout(() => dismiss({ kind: "idle" }), resultMs)
    return () => clearTimeout(timer)
  }, [status, dismiss])
  if (status.kind === "idle") return null
  const message =
    status.kind === "finished"
      ? status.message
      : status.podcast?.checked
        ? "Syncing Library…"
        : status.podcast
          ? `Refreshing ${status.podcast.title}…`
          : status.checked === status.total
            ? "Refreshing feeds…"
            : `Checking feed ${status.checked + 1} of ${status.total}…`
  const error = status.kind === "finished" && status.error
  const actionClass =
    "min-h-10 shrink-0 rounded-lg px-3 font-semibold text-[#9db4ff] hover:bg-white/10"
  return (
    <div className={className}>
      <p role={error ? "alert" : "status"} className="line-clamp-3 min-w-0 flex-1 wrap-anywhere">
        {message}
      </p>
      {running && (
        <button type="button" className={actionClass} onClick={() => refresh("cancel")}>
          Cancel Feed Refresh
        </button>
      )}
      {error && (
        <button
          type="button"
          className={actionClass}
          onClick={() => refresh(status.podcast ?? "start")}
        >
          Retry
        </button>
      )}
    </div>
  )
}
