// What Refresh Now says when it finishes. Feeds are checked at most as often as the
// Library's interval allows, so a manual refresh skips the feeds that aren't due and
// says when they were last checked.

const span = (millis: number, round: (n: number) => number) => {
  const minutes = round(Math.max(0, millis) / 60_000)
  const [count, unit] =
    minutes < 60
      ? [minutes, "minute"]
      : minutes < 24 * 60
        ? [round(minutes / 60), "hour"]
        : [round(minutes / (24 * 60)), "day"]
  return `${count} ${unit}${count === 1 ? "" : "s"}`
}

/** "Checked 12 minutes ago": when a feed that wasn't due was last checked. */
export const checkedAgo = (checkedAt: number, now: number) =>
  now - checkedAt < 60_000 ? "Checked just now" : `Checked ${span(now - checkedAt, Math.floor)} ago`

/** What a finished Refresh Now says. `notDue` holds when each skipped feed was last checked. */
export const feedRefreshMessage = ({
  checked,
  failed,
  notDue,
  now
}: {
  readonly checked: number
  readonly failed: number
  readonly notDue: ReadonlyArray<number>
  readonly now: number
}) => {
  if (failed)
    return `Could not refresh ${failed} of ${checked} ${checked === 1 ? "feed" : "feeds"}. Try again.`
  if (notDue.length === 0) return "Feeds refreshed."
  if (checked === 0 && notDue.length === 1) return `${checkedAgo(notDue[0] ?? now, now)}.`
  const oldest = now - Math.min(...notDue)
  const within =
    oldest < 60_000 ? "within the last minute" : `within the last ${span(oldest, Math.ceil)}`
  if (checked === 0) return `All feeds were checked ${within}.`
  return `Refreshed ${checked} ${checked === 1 ? "feed" : "feeds"}. The other ${notDue.length} ${
    notDue.length === 1 ? "was" : "were"
  } checked ${within}.`
}
