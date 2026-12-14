import { useAtomSet, useAtomValue } from "@effect/atom-react"
import type { Units } from "@podlist/domain"
import { useEffect } from "react"
import { feedRefreshAtom, refreshFeedsAtom } from "../../app/feedRefresh.ts"
import { desktopBuild } from "../shell/DesktopPanes.tsx"
import { FeedRefreshInterval } from "./FeedRefreshInterval.tsx"

const buttonClass =
  "rounded-md px-2 py-1 text-row font-medium text-primary hover:bg-secondary disabled:opacity-60"

/** "Checked 12 minutes ago" stops being true, so a result shows briefly. Errors stay. */
const resultMs = 8_000

/** The Library-wide feed check interval, and Refresh Now on the desktop. */
export function FeedRefreshSettings({
  heading,
  minutes,
  onChange
}: {
  readonly heading: string
  readonly minutes: Units.FeedRefreshMinutes
  readonly onChange: (minutes: Units.FeedRefreshMinutes) => void
}) {
  const refresh = useAtomSet(refreshFeedsAtom)
  const running = useAtomValue(feedRefreshAtom).kind === "running"
  return (
    <section aria-labelledby="publisher-feeds-title">
      <h2 id="publisher-feeds-title" className={heading}>
        Publisher Feeds
      </h2>
      <div className="rounded-xl border bg-card">
        <FeedRefreshInterval minutes={minutes} onChange={onChange} />
        {desktopBuild && (
          <div className="border-b p-3 last:border-b-0">
            <button
              type="button"
              className={buttonClass}
              disabled={running}
              onClick={() => refresh("start")}
            >
              Refresh Now
            </button>
          </div>
        )}
      </div>
    </section>
  )
}

export function FeedRefreshStatus({ className }: { readonly className?: string }) {
  const status = useAtomValue(feedRefreshAtom)
  const dismiss = useAtomSet(feedRefreshAtom)
  const refresh = useAtomSet(refreshFeedsAtom)
  const running = status.kind === "running"
  useEffect(() => {
    window.podlistApp?.setFeedRefreshMenu?.(running)
    const command = (event: Event) => {
      if (!(event instanceof CustomEvent)) return
      if (!running && event.detail === "refreshFeeds") refresh("start")
      if (running && event.detail === "cancelFeedRefresh") refresh("cancel")
    }
    document.addEventListener("podlist:command", command)
    return () => document.removeEventListener("podlist:command", command)
  }, [refresh, running])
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
  const actionClass = desktopBuild
    ? buttonClass
    : "min-h-10 shrink-0 rounded-lg px-3 font-semibold text-[#9db4ff] hover:bg-white/10"
  return (
    <div className={className ?? "flex items-center justify-end gap-2 px-5 py-1 md:px-8"}>
      <p
        role={error ? "alert" : "status"}
        className={
          desktopBuild
            ? `text-row ${error ? "text-destructive" : "text-muted-foreground"}`
            : "line-clamp-3 min-w-0 flex-1 wrap-anywhere"
        }
      >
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
