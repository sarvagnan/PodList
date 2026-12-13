import { type HistoryState, Link } from "@tanstack/react-router"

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
      className={`${inRow ? "relative z-10 " : ""}underline underline-offset-2`}
    >
      {podcast}
    </Link>
  )
}
