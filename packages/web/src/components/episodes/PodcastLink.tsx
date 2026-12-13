import { Link } from "@tanstack/react-router"
import type { MouseEventHandler } from "react"

/** The Library's Subscription page is also the local destination in Electron. */
export function PodcastLink({
  podcast,
  subscriptionId,
  inRow = false,
  onClick
}: {
  readonly podcast: string
  readonly subscriptionId: string | undefined
  readonly inRow?: boolean
  readonly onClick?: MouseEventHandler<HTMLAnchorElement> | undefined
}) {
  if (subscriptionId === undefined) return podcast
  return (
    <Link
      to="/library/$subscriptionId"
      params={{ subscriptionId }}
      {...(inRow ? { "data-cell": "", tabIndex: -1 } : {})}
      onClick={onClick}
      className={`${inRow ? "relative z-10 " : ""}underline underline-offset-2`}
    >
      {podcast}
    </Link>
  )
}
