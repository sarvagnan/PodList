import { expect, test } from "@playwright/test"
// @ts-expect-error: shared fixture helper
import { startDemo } from "../ui-flows/demo.mjs"
import { heard, watchAudio } from "./support/recovery.ts"

let demo: { base: string; stop: () => void }
test.afterEach(() => demo?.stop())

test("real playback records a permanent listening total without counting a skip", async ({
  page
}) => {
  test.setTimeout(45_000)
  demo = await startDemo()
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.addInitScript(watchAudio)
  await page.goto(`${demo.base}/playlists/default`)
  await page.getByRole("button", { name: "Play Joinery without screws from here" }).click()
  const player = page.getByRole("region", { name: "Now playing" })
  await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
  // Pause appears while buffering. Wait for timeupdate samples before the seek flushes them.
  await expect
    .poll(async () => (await heard(page)).moved, { timeout: 15_000, intervals: [200] })
    .toBeGreaterThanOrEqual(2)
  await player.getByRole("button", { name: "Forward 30 seconds", exact: true }).click()
  await player.getByRole("button", { name: "Pause", exact: true }).click()
  await expect(player.getByRole("button", { name: "Play", exact: true })).toBeVisible()
  await page.getByRole("link", { name: "Settings", exact: true }).click()
  await page.getByRole("tab", { name: "Help" }).click()
  await page.getByRole("link", { name: "Listening stats", exact: true }).click()
  await expect(page.getByRole("region", { name: "All time", exact: true })).toContainText(
    "Less than 1 min"
  )
  await expect(page.getByText("Slow Build", { exact: true }).last()).toBeVisible()
  await page.getByText("Daily listening table", { exact: true }).click()
  const nonzero = page
    .getByRole("table")
    .getByRole("cell")
    .filter({ hasText: /^(?!0\.0$).+/ })
  await expect(nonzero).toHaveCount(1)
  // A 30-second jump would put this above 0.4 minutes.
  const value = await nonzero.textContent()
  expect(value === "<0.1" || Number(value) <= 0.2).toBe(true)
  await page.reload()
  await expect(page.getByRole("region", { name: "All time", exact: true })).toContainText(
    "Less than 1 min"
  )
})

test("stats wait for the first sync before claiming zero", async ({ page }) => {
  demo = await startDemo({ empty: true })
  let release = () => {}
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route("**/api/sync/pull**", async (route) => {
    await gate
    await route.continue()
  })
  await page.goto(`${demo.base}/listening-stats`)
  await expect(page.getByRole("status", { name: "Loading listening stats" })).toBeVisible()
  await expect(page.getByRole("region", { name: "All time", exact: true })).toHaveCount(0)
  release()
  await expect(page.getByText("No listening yet", { exact: true })).toBeVisible()
})
