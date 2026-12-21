import { type HistoryState, Link } from "@tanstack/react-router"
import { desktopBuild } from "../shell/DesktopPanes.tsx"

declare module "@tanstack/react-router" {
  interface HistoryState {
    podcastLink?: number
  }
}

export const podcastLocation = (subscriptionId: string) => ({
  to: "/library/$subscriptionId" as const,
  params: { subscriptionId },
  search: {},
  // A second click on the same podcast still clears a new contextual search.
  state: (previous: HistoryState) => ({ podcastLink: (previous.podcastLink ?? 0) + 1 })
})

/** The Library's Subscription page is also the local destination in Electron. */
export function PodcastLink({
  podcast,
  subscriptionId,
  inRow = false,
  onOpen
}: {
  readonly podcast: string
  readonly subscriptionId: string | undefined
  readonly inRow?: boolean
  readonly onOpen?: ((subscriptionId: string) => void) | undefined
}) {
  if (subscriptionId === undefined) return podcast
  // A separate touch target above the stretched episode link, including short names.
  const touchTarget = inRow && !desktopBuild
  return (
    <Link
      {...podcastLocation(subscriptionId)}
      {...(inRow ? { "data-cell": "", tabIndex: -1 } : {})}
      onClick={(event) => {
        if (
          !onOpen ||
          event.button !== 0 ||
          event.metaKey ||
          event.ctrlKey ||
          event.shiftKey ||
          event.altKey
        ) {
          return
        }
        event.preventDefault()
        onOpen(subscriptionId)
      }}
      className={`${inRow ? "relative z-10 " : ""}${touchTarget ? "max-md:inline-flex max-md:min-h-11 max-md:min-w-11 max-md:max-w-full max-md:items-center max-md:align-middle " : ""}${inRow ? "hover:underline focus-visible:underline" : "underline"} underline-offset-2`}
    >
      {touchTarget ? <span className="max-md:truncate">{podcast}</span> : podcast}
    </Link>
  )
}
