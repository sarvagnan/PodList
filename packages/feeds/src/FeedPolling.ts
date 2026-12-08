/** The shortest and default interval between checks of one feed (the synced setting's default). */
export const pollIntervalMillis = 30 * 60_000
const dayMillis = 24 * 60 * 60_000

export const backoffMillis = (failures: number) =>
  failures <= 0 ? 0 : Math.min(pollIntervalMillis * 2 ** (failures - 1), dayMillis)

export interface FeedValidators {
  readonly etag: string | null
  readonly lastModified: string | null
}

export function conditionalFeedHeaders(validators?: FeedValidators): Record<string, string> {
  const headers: Record<string, string> = {}
  if (validators?.etag) headers["if-none-match"] = validators.etag
  if (validators?.lastModified) headers["if-modified-since"] = validators.lastModified
  return headers
}

/**
 * Whether a feed may be checked now. Every check obeys this: scheduled sweeps, a sweep at
 * start, Refresh All, pull to refresh and refreshing one podcast. Only a feed never checked
 * (a new Subscription's first fetch) is due regardless. Failure backoff applies on top of
 * the interval, which is never shorter than 30 minutes.
 */
export function feedPollDecision({
  checkedAt,
  failures,
  now,
  intervalMillis = pollIntervalMillis
}: {
  readonly checkedAt: number | null
  readonly failures: number
  readonly now: number
  /** The Library's synced feed check interval. */
  readonly intervalMillis?: number
}) {
  const interval = Math.max(intervalMillis, pollIntervalMillis)
  const nextCheckAt =
    checkedAt === null ? null : checkedAt + Math.max(interval, backoffMillis(failures))
  return { due: nextCheckAt === null || now >= nextCheckAt, nextCheckAt }
}
