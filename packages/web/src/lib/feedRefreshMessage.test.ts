import { expect, it } from "vitest"
import { checkedAgo, feedRefreshMessage } from "./feedRefreshMessage.ts"

const minute = 60_000
const now = 1_000 * 60 * minute

it("says plainly when a feed that wasn't due was last checked", () => {
  expect(checkedAgo(now - 30_000, now)).toBe("Checked just now")
  expect(checkedAgo(now - minute, now)).toBe("Checked 1 minute ago")
  expect(checkedAgo(now - 12 * minute - 59_000, now)).toBe("Checked 12 minutes ago")
  expect(checkedAgo(now - 90 * minute, now)).toBe("Checked 1 hour ago")
  expect(checkedAgo(now - 5 * 60 * minute, now)).toBe("Checked 5 hours ago")
  expect(checkedAgo(now - 49 * 60 * minute, now)).toBe("Checked 2 days ago")
})

it("Refresh Now reports checked feeds, failures and the feeds that weren't due", () => {
  const message = (checked: number, failed: number, notDue: number[]) =>
    feedRefreshMessage({ checked, failed, notDue, now })
  expect(message(3, 0, [])).toBe("Feeds refreshed.")
  expect(message(3, 1, [now])).toBe("Could not refresh 1 of 3 feeds. Try again.")
  expect(message(0, 0, [now - 12 * minute])).toBe("Checked 12 minutes ago.")
  expect(message(0, 0, [now - 2 * minute, now - 27 * minute - 1])).toBe(
    "All feeds were checked within the last 28 minutes."
  )
  expect(message(2, 0, [now - 10_000])).toBe(
    "Refreshed 2 feeds. The other 1 was checked within the last minute."
  )
  expect(message(1, 0, [now - 3 * 60 * minute, now - minute])).toBe(
    "Refreshed 1 feed. The other 2 were checked within the last 3 hours."
  )
})
