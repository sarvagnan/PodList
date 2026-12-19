import type { Units } from "@podlist/domain"
import { useId } from "react"
import { fieldControl, SettingsRow } from "../lists/SettingsRow.tsx"

export const feedRefreshIntervals: ReadonlyArray<readonly [Units.FeedRefreshMinutes, string]> = [
  [30, "Every 30 minutes"],
  [60, "Every hour"],
  [120, "Every 2 hours"],
  [360, "Every 6 hours"],
  [720, "Every 12 hours"],
  [1440, "Once a day"]
]

/** The Library-wide, synced feed check interval: applies to scheduled checks and Refresh All. */
export function FeedRefreshInterval({
  minutes,
  onChange
}: {
  readonly minutes: Units.FeedRefreshMinutes
  readonly onChange: (minutes: Units.FeedRefreshMinutes) => void
}) {
  const id = useId()
  return (
    <SettingsRow
      label="Check feeds"
      htmlFor={id}
      help="Applies to automatic checks and Refresh All on every Device"
    >
      <select
        id={id}
        aria-describedby={`${id}-help`}
        value={String(minutes)}
        onChange={(event) => {
          const chosen = feedRefreshIntervals.find(([m]) => String(m) === event.target.value)
          if (chosen) onChange(chosen[0])
        }}
        className={fieldControl}
      >
        {feedRefreshIntervals.map(([m, label]) => (
          <option key={m} value={m}>
            {label}
          </option>
        ))}
      </select>
    </SettingsRow>
  )
}
