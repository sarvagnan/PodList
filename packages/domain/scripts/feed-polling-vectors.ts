import {
  backoffMillis,
  conditionalFeedHeaders,
  feedPollDecision,
  pollIntervalMillis
} from "../../feeds/src/FeedPolling.ts"

export function buildPollingVectors() {
  function run(successInterval: number) {
    let now = 1000
    let checkedAt: number | null = null
    let failures = 0
    let validators: { etag: string | null; lastModified: string | null } = {
      etag: null,
      lastModified: null
    }
    const step = (
      advance: number,
      status: number,
      automatic = true,
      etag: string | null = null,
      lastModified: string | null = null
    ) => {
      now += advance
      const decision = feedPollDecision({ checkedAt, failures, now, automatic, successInterval })
      const headers = conditionalFeedHeaders(validators)
      if (decision.due) {
        checkedAt = now
        failures = status >= 400 ? failures + 1 : 0
        if (status === 200) validators = { etag, lastModified }
      }
      return {
        now,
        status,
        automatic,
        etag,
        lastModified,
        due: decision.due,
        headers,
        expected: {
          checkedAt,
          failures,
          ...validators,
          backoff: backoffMillis(failures),
          nextCheckAt: feedPollDecision({ checkedAt, failures, now, successInterval }).nextCheckAt
        }
      }
    }
    return [
      step(0, 200, true, '"v1"', "Mon, 09 Nov 2026 10:00:00 GMT"),
      step(pollIntervalMillis - 1, 304),
      step(1, 304),
      step(pollIntervalMillis, 503),
      step(pollIntervalMillis - 1, 503),
      step(1, 503),
      ...Array.from({ length: 6 }, () => step(1, 503, false)),
      step(86400000 - 1, 304),
      step(1, 304),
      step(1, 200, false)
    ]
  }
  return { standalone: run(pollIntervalMillis), server: run(0) }
}
