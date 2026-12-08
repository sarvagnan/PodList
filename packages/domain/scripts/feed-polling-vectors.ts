import {
  backoffMillis,
  conditionalFeedHeaders,
  feedPollDecision,
  pollIntervalMillis
} from "../../feeds/src/FeedPolling.ts"
import { State, Units } from "../src/index.ts"

const minute = 60_000
const hour = 60 * minute
const day = 24 * hour

type Trigger = "subscribe" | "scheduled" | "manual"

/**
 * One feed's checks under the shared rule. Every trigger obeys the Library's interval and
 * failure backoff; only the first fetch of a new Subscription is due regardless.
 */
function steps() {
  let now = 1000
  let checkedAt: number | null = null
  let failures = 0
  let validators: { etag: string | null; lastModified: string | null } = {
    etag: null,
    lastModified: null
  }
  const step = (
    advance: number,
    trigger: Trigger,
    intervalMinutes: number,
    status: number,
    etag: string | null = null,
    lastModified: string | null = null
  ) => {
    now += advance
    const intervalMillis = intervalMinutes * minute
    const decision = feedPollDecision({ checkedAt, failures, now, intervalMillis })
    const headers = conditionalFeedHeaders(validators)
    if (decision.due) {
      checkedAt = now
      failures = status >= 400 ? failures + 1 : 0
      if (status === 200) validators = { etag, lastModified }
    }
    return {
      now,
      trigger,
      intervalMinutes,
      status,
      etag,
      lastModified,
      due: decision.due,
      headers,
      expected: {
        checkedAt,
        failures,
        ...validators,
        backoff: backoffMillis(failures),
        nextCheckAt: feedPollDecision({ checkedAt, failures, now, intervalMillis }).nextCheckAt
      }
    }
  }
  return [
    step(0, "subscribe", 30, 200, '"v1"', "Mon, 09 Nov 2026 10:00:00 GMT"),
    // A manual refresh obeys the interval too.
    step(30 * minute - 1, "manual", 30, 304),
    step(1, "scheduled", 30, 304),
    step(30 * minute, "scheduled", 30, 503),
    step(30 * minute - 1, "manual", 30, 503),
    step(1, "scheduled", 30, 503),
    // Backoff doubles from 30 minutes up to a day.
    step(hour, "scheduled", 30, 503),
    step(2 * hour, "scheduled", 30, 503),
    step(4 * hour, "scheduled", 30, 503),
    step(8 * hour, "scheduled", 30, 503),
    step(16 * hour, "scheduled", 30, 503),
    step(day, "scheduled", 30, 503),
    step(day - 1, "manual", 30, 304),
    step(1, "scheduled", 30, 304),
    // A longer interval holds every trigger until it has passed.
    step(30 * minute, "scheduled", 360, 304),
    step(5.5 * hour - 1, "manual", 360, 304),
    step(1, "manual", 360, 200),
    // The interval dominates a shorter backoff.
    step(day, "scheduled", 1440, 503),
    step(30 * minute, "scheduled", 1440, 503),
    // The current setting applies, not the one in force at the last check.
    step(0, "scheduled", 30, 200)
  ]
}

/** The decision alone, including a defensive floor for an interval below 30 minutes. */
function decisions() {
  const cases: Array<{
    name: string
    checkedAt: number | null
    failures: number
    now: number
    intervalMinutes: number
  }> = [
    { name: "never checked is due", checkedAt: null, failures: 0, now: 0, intervalMinutes: 1440 },
    {
      name: "never checked after failures is due",
      checkedAt: null,
      failures: 3,
      now: 0,
      intervalMinutes: 30
    },
    {
      name: "just before the interval",
      checkedAt: 0,
      failures: 0,
      now: hour - 1,
      intervalMinutes: 60
    },
    { name: "exactly the interval", checkedAt: 0, failures: 0, now: hour, intervalMinutes: 60 },
    { name: "daily", checkedAt: 0, failures: 0, now: day - 1, intervalMinutes: 1440 },
    {
      name: "backoff longer than the interval",
      checkedAt: 0,
      failures: 3,
      now: hour,
      intervalMinutes: 60
    },
    {
      name: "interval longer than the backoff",
      checkedAt: 0,
      failures: 2,
      now: 2 * hour,
      intervalMinutes: 360
    },
    {
      name: "below 30 minutes is treated as 30",
      checkedAt: 0,
      failures: 0,
      now: 10 * minute,
      intervalMinutes: 10
    }
  ]
  return cases.map((c) => ({
    ...c,
    ...feedPollDecision({ ...c, intervalMillis: c.intervalMinutes * minute })
  }))
}

export function buildPollingVectors() {
  return {
    choicesMinutes: Units.feedRefreshChoices,
    defaultMinutes: State.defaultFeedRefreshMinutes,
    minimumMinutes: pollIntervalMillis / minute,
    decisions: decisions(),
    steps: steps()
  }
}
