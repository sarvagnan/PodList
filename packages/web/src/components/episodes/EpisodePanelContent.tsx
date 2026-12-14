import { X } from "lucide-react"
import type { ViewEpisode } from "../../app/data.ts"
import { EpisodeDetail } from "./EpisodeDetail.tsx"

export function focusEpisodeRow(episodeId: string | undefined) {
  if (episodeId === undefined) return
  document.querySelector<HTMLElement>(`[data-episode-title="${CSS.escape(episodeId)}"]`)?.focus()
}

export function EpisodePanelContent({
  episodeId,
  summary,
  currentSubscriptionId,
  onClose
}: {
  readonly episodeId: string
  readonly summary: ViewEpisode | undefined
  readonly currentSubscriptionId?: string
  readonly onClose: () => void
}) {
  return (
    <>
      <div className="flex justify-end px-3">
        <button
          type="button"
          aria-label="Close Episode"
          onClick={onClose}
          className="grid size-10 place-items-center rounded-full text-muted-foreground hover:bg-secondary active:bg-input"
        >
          <X aria-hidden="true" className="size-5" />
        </button>
      </div>
      <EpisodeDetail
        episodeId={episodeId}
        summary={summary}
        currentSubscriptionId={currentSubscriptionId}
      />
    </>
  )
}
