import { expect, test } from "@playwright/test"

test("a failed core download still leaves saved edits behind the upgrade gate", async ({
  page
}) => {
  const journal = JSON.stringify([
    { id: "unsent", change: { _tag: "SetStar", episodeId: "episode", starred: true } }
  ])
  await page.addInitScript((value) => localStorage.setItem("podlist:journal", value), journal)
  const core = /\/core-[^/]+\.wasm$/
  await page.route(core, (route) => route.abort())
  const failed = page.waitForEvent("requestfailed", (request) => core.test(request.url()))
  await page.goto("/")
  await failed
  await expect(page.getByText(/previous database could not be found/)).toBeVisible()
  await expect(page.getByRole("navigation")).toHaveCount(0)
  expect(await page.evaluate(() => localStorage.getItem("podlist:journal"))).toBe(journal)

  // Simulate recovery of the orphaned journal, then retry without WASM.
  await page.evaluate(() => localStorage.removeItem("podlist:journal"))
  await page.getByRole("button", { name: "Retry" }).click()
  await expect(page.getByRole("navigation").first()).toBeVisible()
})

test("a returning browser unregisters its worker and clears old app caches", async ({ page }) => {
  await page.goto("/")
  // Finish this page's own startup cleanup before seeding the previous version.
  await expect(page.getByRole("navigation").first()).toBeVisible()
  await page.evaluate(async () => {
    await caches.open("workbox-precache-v2-old")
    await caches.open("artwork")
    await navigator.serviceWorker.register("/sw.js")
    await navigator.serviceWorker.ready
  })
  // Activation must leave caches and live old pages alone. Retirement belongs
  // to the next new page, after its legacy data has been acknowledged.
  expect(await page.evaluate(() => caches.keys())).toContain("workbox-precache-v2-old")
  await page.reload()
  await expect
    .poll(() =>
      page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length)
    )
    .toBe(0)
  await expect.poll(() => page.evaluate(() => caches.keys())).toEqual([])
})

test("a retirement worker waits for controlled old pages to close before activating", async ({
  page
}) => {
  await page.goto("/")
  await expect(page.getByRole("navigation").first()).toBeVisible()
  await page.evaluate(async () => {
    await navigator.serviceWorker.register("/sw.js?previous")
    await navigator.serviceWorker.ready
    await caches.open("workbox-precache-live-old-page")
  })
  await expect
    .poll(() => page.evaluate(() => navigator.serviceWorker.controller?.scriptURL))
    .toContain("?previous")
  await page.evaluate(async () => {
    await navigator.serviceWorker.register("/sw.js?retirement")
  })
  await expect
    .poll(() =>
      page.evaluate(async () => {
        const registration = await navigator.serviceWorker.getRegistration()
        return {
          active: registration?.active?.scriptURL,
          waiting: registration?.waiting?.scriptURL
        }
      })
    )
    .toEqual({
      active: `${new URL(page.url()).origin}/sw.js?previous`,
      waiting: `${new URL(page.url()).origin}/sw.js?retirement`
    })
  expect(await page.evaluate(() => caches.keys())).toContain("workbox-precache-live-old-page")
})
