import { expect, type Page, test } from "@playwright/test"
// @ts-expect-error: shared fixture helper
import { startDemo } from "../ui-flows/demo.mjs"

// The player from docs/performance/browser-renderer.md in the built app: only when asked for, and
// never at the cost of an Episode that plays without it.

let demo: { base: string; fixtures: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

const allowCors = (page: Page) =>
  page.route(`${demo.fixtures}/audio/**`, async (route) => {
    const response = await route.fetch()
    await route.fulfill({
      response,
      headers: {
        ...response.headers(),
        "access-control-allow-origin": "*",
        "access-control-expose-headers": "content-range"
      }
    })
  })
const play = async (page: Page) => {
  const requests: Array<string> = []
  page.on("request", (request) =>
    requests.push(`${request.resourceType()} ${new URL(request.url()).pathname}`)
  )
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  await page.getByRole("button", { name: "Play Joinery without screws from here" }).click()
  const player = page.getByRole("region", { name: "Now playing" })
  await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
  const position = player.getByRole("slider", { name: "Position" })
  const start = Number(await position.inputValue())
  await expect
    .poll(async () => Number(await position.inputValue()), { timeout: 15_000 })
    .toBeGreaterThan(start + 1)
  return {
    module: requests.some((r) => /\/render-[^/]*\.wasm$/.test(r)),
    media: requests.some((r) => r.startsWith("media /audio/"))
  }
}
const optIn = (page: Page) =>
  page.addInitScript(() => localStorage.setItem("podlist:experimental-renderer", "on"))

test("plays with the media element unless the renderer was asked for", async ({ page }) => {
  await allowCors(page)
  expect(await play(page)).toEqual({ module: false, media: true })
})

test("plays through the renderer from a host that allows it", async ({ page }) => {
  await optIn(page)
  await allowCors(page)
  expect(await play(page)).toEqual({ module: true, media: false })
})

test("plays with the media element from a host without CORS", async ({ page }) => {
  await optIn(page)
  expect((await play(page)).media).toBe(true)
})
