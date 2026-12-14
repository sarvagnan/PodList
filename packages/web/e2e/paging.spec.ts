import { expect, test } from "@playwright/test"
// @ts-expect-error: shared fixture helper
import { startDemo } from "../ui-flows/demo.mjs"

test("Down crosses a server page boundary without another scroll", async ({ page }) => {
  const demo = await startDemo({ large: true })
  const releasePage = Promise.withResolvers<void>()
  try {
    await page.setViewportSize({ width: 1440, height: 800 })
    let prefetched = false
    await page.route("**/api/reads/views/short?*", async (route) => {
      if (new URL(route.request().url()).searchParams.has("continuation")) {
        prefetched = true
        await releasePage.promise
      }
      await route.continue()
    })
    await page.goto(`${demo.base}/views/short`)
    const list = page.locator("[data-list-scroll]")
    const height = () => page.getByRole("grid").evaluate((element) => element.clientHeight)
    const more = page.getByRole("button", { name: "Load more" })
    await more.waitFor()
    const firstPageHeight = await height()
    const beforeBoundary = await list.evaluate(
      (element) => element.scrollHeight - element.clientHeight - 145
    )
    await list.evaluate((element, top) => element.scrollTo(0, top), beforeBoundary)
    await expect.poll(() => prefetched).toBe(true)
    const loading = page.getByRole("button", { name: "Loading…", exact: true })
    await expect(loading).toBeVisible()
    await expect(loading).not.toBeInViewport()
    releasePage.resolve()
    await expect.poll(height).toBeGreaterThan(firstPageHeight + 5000)

    const row = (index: number) => page.locator(`[data-row="${index}"]`)
    await row(98).getByRole("checkbox").click()
    for (const index of [99, 100, 101]) {
      await page.keyboard.press("ArrowDown")
      await expect(row(index).getByRole("checkbox")).toBeFocused()
    }
  } finally {
    releasePage.resolve()
    await page.unrouteAll({ behavior: "wait" })
    demo.stop()
  }
})

test("scroll keys reach wide lists from the page and the Subscription heading", async ({
  page
}) => {
  const demo = await startDemo({ large: true })
  try {
    await page.setViewportSize({ width: 1280, height: 800 })
    await page.goto(`${demo.base}/views/short`)
    const list = page.locator("[data-list-scroll]")
    const top = () => list.evaluate((element) => element.scrollTop)
    await expect(page.getByRole("grid")).toBeVisible()
    await page.keyboard.press("PageDown")
    await expect.poll(top).toBeGreaterThan(500)
    await page.keyboard.press("Home")
    await expect.poll(top).toBe(0)
    await list.hover()
    await page.mouse.wheel(0, 100)
    await expect.poll(top).toBeGreaterThanOrEqual(100)
    const afterWheel = await top()
    await page.keyboard.press("ArrowDown")
    await expect.poll(top).toBeGreaterThan(afterWheel)
    const afterDown = await top()
    await page.keyboard.press("End")
    await expect.poll(top).toBeGreaterThan(afterDown + 500)
    expect(await page.evaluate(() => scrollY)).toBe(0)

    await page
      .getByRole("navigation", { name: "Library and lists" })
      .getByRole("link", { name: "Library", exact: true })
      .click()
    await expect(page.getByRole("heading", { name: "Library", level: 1 })).toBeVisible()
    await page.getByRole("link", { name: "Long listening", exact: true }).click()
    const heading = page.getByRole("heading", { name: "Long listening", level: 1 })
    await expect(heading).toBeFocused()
    await page.keyboard.press("Space")
    await expect.poll(top).toBeGreaterThan(400)
    await expect(heading).toBeFocused()
    await page.keyboard.press("Home")
    await expect.poll(top).toBe(0)
    await page.reload()
    await expect(page.getByRole("grid")).toBeVisible()
    await page.keyboard.press("PageDown")
    await expect.poll(top).toBeGreaterThan(400)
    expect(await page.evaluate(() => scrollY)).toBe(0)
  } finally {
    demo.stop()
  }
})

test("a View scrolls virtual rows into keyboard focus, loads more, and restores on Back", async ({
  page
}) => {
  const demo = await startDemo({ large: true })
  try {
    // The sidebar is visible, and opening an Episode still leads to its own page here.
    await page.setViewportSize({ width: 900, height: 700 })
    await page.goto(`${demo.base}/views/short`)
    const list = page.locator("[data-list-scroll]")
    const grid = page.getByRole("grid")
    const title = (row: number) => grid.locator(`[data-row="${row}"] [data-cell="title"]`)
    await title(0).focus()
    await page.keyboard.press("PageDown")
    await expect(title(10)).toBeFocused()
    await page.keyboard.press("PageDown")
    await expect(title(20)).toBeFocused()
    await expect(title(20)).toBeInViewport()
    const top = () => list.evaluate((element) => element.scrollTop)
    expect(await top()).toBeGreaterThan(500)
    expect(await page.evaluate(() => scrollY)).toBe(0)
    const save = await top()
    await page.keyboard.press("Enter")
    await expect(page).toHaveURL(/\/episodes\//)
    await page.goBack()
    await expect.poll(async () => Math.abs((await top()) - save)).toBeLessThanOrEqual(8)
    await expect(title(20)).toBeFocused()

    const initialHeight = await grid.evaluate((element) => element.clientHeight)
    await list.evaluate((element) => element.scrollTo(0, element.scrollHeight))
    await expect
      .poll(() => grid.evaluate((element) => element.clientHeight))
      .toBeGreaterThan(initialHeight + 5000)
    const sidebar = page.getByRole("navigation", { name: "Library and lists" })
    await sidebar.getByRole("link", { name: "New this week" }).click()
    await expect.poll(top).toBe(0)
    expect(await page.evaluate(() => scrollY)).toBe(0)
  } finally {
    demo.stop()
  }
})

test("scrolling continues server pages and 409 restarts preserve selection and scroll", async ({
  page
}) => {
  test.setTimeout(60_000)
  const demo = await startDemo({ large: true })
  try {
    await page.setViewportSize({ width: 1440, height: 900 })
    let changed = false
    let restarted = false
    await page.route("**/api/reads/filter", async (route) => {
      const body = route.request().postDataJSON()
      if (body.continuation && !changed) {
        changed = true
        return route.fulfill({
          status: 409,
          contentType: "application/json",
          body: JSON.stringify({ _tag: "ReadChanged" })
        })
      }
      if (changed && !body.continuation) restarted = true
      return route.continue()
    })
    await page.goto(`${demo.base}/search?q=Long`)
    const grid = page.getByRole("grid", { name: "Search results" })
    await expect(grid).toHaveAttribute("aria-rowcount", "501")
    await expect(page.getByText("501 Episodes ·", { exact: false }).first()).toBeVisible()
    expect(await grid.evaluate((element) => element.getBoundingClientRect().height)).toBeLessThan(
      20000
    )
    await page.evaluate(() => window.scrollTo(0, document.body.scrollHeight))
    await expect
      .poll(() => grid.evaluate((element) => element.getBoundingClientRect().height))
      .toBeGreaterThan(14000)
    expect(restarted).toBe(true)
    await page.evaluate(() => window.scrollTo(0, 9500))
    const row = page.locator('main [data-index="125"]')
    await row.getByRole("checkbox").check()
    await expect(page.getByRole("toolbar", { name: "1 Episode selected" })).toBeVisible()
    const selectedTitle = await row.locator("[data-episode-title]").textContent()
    const before = await page.evaluate(() => window.scrollY)
    // A native edit invalidates both cursors; already-loaded depth remains available.
    await fetch(`${demo.base}/api/sync/push`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        operations: [
          {
            id: crypto.randomUUID(),
            deviceId: "native",
            sequence: 0,
            recordedAt: Date.now(),
            change: { _tag: "RenamePlaylist", playlistId: "commute", name: "Changed elsewhere" }
          }
        ]
      })
    })
    await expect(page.getByRole("link", { name: /^Changed elsewhere/ })).toBeVisible()
    await expect(page.getByRole("toolbar", { name: "1 Episode selected" })).toBeVisible()
    await expect(row).toContainText(selectedTitle ?? "")
    expect(Math.abs((await page.evaluate(() => window.scrollY)) - before)).toBeLessThan(100)
  } finally {
    demo.stop()
  }
})

test("Mark all Played includes Episodes beyond the first server page", async ({ page }) => {
  test.setTimeout(60_000)
  const demo = await startDemo({ large: true })
  try {
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.goto(`${demo.base}/library`)
    await page.getByRole("link", { name: "Long listening", exact: true }).click()
    const mark = page.getByRole("button", { name: "Mark all Played" })
    await expect(mark).toBeEnabled()
    await mark.click()
    await expect
      .poll(
        async () => {
          const response = await fetch(`${demo.base}/api/sync/pull?since=0`)
          const { snapshot } = await response.json()
          return snapshot.playlists
            .find((playlist: { id: string }) => playlist.id === "large")
            .entries.filter(
              (entry: { episodeId: string }) =>
                snapshot.episodeStates[entry.episodeId]?.played != null
            ).length
        },
        { timeout: 30_000 }
      )
      .toBe(500)
    await expect(page.getByText("0 unplayed", { exact: false }).first()).toBeVisible()
  } finally {
    demo.stop()
  }
})

test("opening and closing a View episode keeps the list at the same position", async ({ page }) => {
  const demo = await startDemo({ large: true })
  try {
    await page.setViewportSize({ width: 1440, height: 800 })
    await page.goto(`${demo.base}/views/short`)
    await expect(page.getByRole("button", { name: "Load more" })).toBeVisible()
    const list = page.locator("[data-list-scroll]")
    await list.evaluate((element) => element.scrollTo(0, 3000))
    const row = list.locator('[data-row="39"] [data-cell="title"]')
    await expect(row).toBeInViewport()
    const top = () => list.evaluate((element) => element.scrollTop)
    const before = await top()
    await row.click()
    const close = page.getByRole("button", { name: "Close Episode" })
    await expect(close).toBeVisible()
    expect(await top()).toBe(before)
    await close.click()
    await expect(row).toBeFocused()
    expect(await top()).toBe(before)
  } finally {
    demo.stop()
  }
})
