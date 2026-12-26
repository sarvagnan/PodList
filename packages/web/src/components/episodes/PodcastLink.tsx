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
  // Each click is a step of its own in the history, also on the podcast’s own page.
  state: (previous: HistoryState) => ({ podcastLink: (previous.podcastLink ?? 0) + 1 })
})

/** A podcast’s name, leading to its Subscription page. */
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
      // In a row: a separate touch target above the stretched Episode link, including short names.
      className={`${inRow ? "relative z-10 hover:underline focus-visible:underline max-md:inline-flex max-md:min-h-11 max-md:min-w-11 max-md:max-w-full max-md:items-center max-md:align-middle" : "underline"} underline-offset-2`}
    >
      {inRow ? <span className="max-md:truncate">{podcast}</span> : podcast}
    </Link>
  )
}
