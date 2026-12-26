import { expect, test } from "@playwright/test"
// @ts-expect-error: shared fixture helper
import { startDemo } from "../ui-flows/demo.mjs"

let demo: { base: string; fixtures: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

test("the playlist opens while core.wasm is pending and Play uses that same load", async ({
  page
}) => {
  const core = /\/core-[^/]+\.wasm$/
  const pending = Promise.withResolvers<void>()
  let requests = 0
  await page.route(core, async (route) => {
    requests++
    await pending.promise
    await route.continue()
  })
  try {
    await page.goto(`${demo.base}/playlists/default`)
    const play = page.getByRole("button", { name: "Play Joinery without screws from here" })
    await expect(play).toBeVisible()
    expect(requests).toBe(1)
    await play.click()
  } finally {
    pending.resolve()
  }
  const player = page.getByRole("region", { name: "Now playing" })
  await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
  expect(requests).toBe(1)
})

test("streams with the server unreachable and explains what still works", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  await expect(
    page.getByRole("button", { name: "Play Joinery without screws from here" })
  ).toBeVisible()
  await page.getByRole("button", { name: "Play Joinery without screws from here" }).click()
  const player = page.getByRole("region", { name: "Now playing" })
  await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
  await page.route(`${demo.base}/api/**`, (route) => route.abort())
  await page.evaluate(() => window.dispatchEvent(new Event("online")))
  await expect(
    page.getByRole("status").filter({ hasText: "Can’t reach your PodList server" })
  ).toContainText("New edits need a connection")
  await player.getByRole("button", { name: "Pause", exact: true }).click()
  await player.getByRole("button", { name: "Play", exact: true }).click()
  await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
})

test("uses the proxy if the host fails", async ({ page }) => {
  await page.goto(`${demo.base}/playlists/default`)
  await expect(
    page.getByRole("button", { name: "Play Joinery without screws from here" })
  ).toBeVisible()
  await page.route(`${demo.fixtures}/audio/**`, (route) => route.abort())
  const proxy = page.waitForRequest(/\/api\/episodes\/.+\/audio/)
  await page.getByRole("button", { name: "Play Joinery without screws from here" }).click()
  await proxy
  await expect(
    page
      .getByRole("region", { name: "Now playing" })
      .getByRole("button", { name: "Pause", exact: true })
  ).toBeVisible()
})
