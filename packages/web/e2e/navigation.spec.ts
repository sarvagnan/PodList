import { expect, test } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the UI flow runs
import { startDemo } from "../ui-flows/demo.mjs"

// Back, relaunch and the shortcuts reference (docs/ui-grade/round-2.md: BROWSER-01,
// DATA-06, KEY-08).

let demo: { base: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

test.describe("phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

  test("Back closes the top layer first: drawer page, drawer, then the screen", async ({
    page
  }) => {
    await page.goto(`${demo.base}/playlists`)
    await page.goto(`${demo.base}/playlists/default`)
    await page.getByRole("button", { name: /^Open Now Playing/ }).click()
    const drawer = page.getByRole("dialog")
    await drawer.getByRole("button", { name: "Episode" }).click()
    await expect(
      drawer.getByRole("heading", { name: "Episode", level: 2, exact: true })
    ).toBeVisible()

    await page.goBack()
    await expect(drawer.getByRole("button", { name: "Episode" })).toBeVisible()
    await expect(
      drawer.getByRole("heading", { name: "Episode", level: 2, exact: true })
    ).toBeHidden()
    await expect(page).toHaveURL(/\/playlists\/default$/)
    await page.goBack()
    await expect(drawer).toBeHidden()
    await expect(page).toHaveURL(/\/playlists\/default$/)
    await page.goBack()
    // goBack awaited the document load. Read Chromium's committed URL directly;
    // renderer evaluation can stall during the document's execution-context swap.
    expect(page.url()).toMatch(/\/playlists$/)
  })

  test("Esc on a drawer page goes back one page, then closes the drawer", async ({ page }) => {
    await page.goto(`${demo.base}/playlists/default`)
    await page.getByRole("button", { name: /^Open Now Playing/ }).click()
    const drawer = page.getByRole("dialog")
    await drawer.getByRole("button", { name: "Episode" }).click()
    await expect(
      drawer.getByRole("heading", { name: "Episode", level: 2, exact: true })
    ).toBeVisible()
    // Every page names the dialog (AX-01).
    await expect(page.getByRole("dialog", { name: "Episode" })).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(drawer.getByRole("button", { name: "Episode" })).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(drawer).toBeHidden()
    await expect(page).toHaveURL(/\/playlists\/default$/)
  })

  test("a podcast link from Now Playing removes the drawer's Back steps", async ({ page }) => {
    await page.goto(`${demo.base}/library`)
    await page.getByRole("link", { name: "Deep Field", exact: true }).click()
    const deepFieldUrl = page.url()
    await page.getByRole("button", { name: /^Open Now Playing/ }).click()
    await page.getByRole("dialog").getByRole("button", { name: "Episode", exact: true }).click()
    const episode = page.getByRole("dialog", { name: "Episode" })
    await episode.getByRole("link", { name: "Market Hours", exact: true }).click()
    await expect(page.getByRole("heading", { level: 1, name: "Market Hours" })).toBeVisible()
    await expect(episode).toBeHidden()

    await page.goBack()
    await expect(page).toHaveURL(deepFieldUrl)
    await expect(page.getByRole("dialog")).toBeHidden()
    await page.goBack()
    await expect(page).toHaveURL(`${demo.base}/library`)
  })

  test("closing a sheet with its own controls leaves no extra Back step", async ({ page }) => {
    await page.goto(`${demo.base}/views`)
    await page.goto(`${demo.base}/views/short`)
    await page
      .getByRole("button", { name: /^Add .* to a Playlist$/ })
      .first()
      .click()
    await page.keyboard.press("Escape")
    await expect(page.getByRole("dialog")).toBeHidden()
    await page.goBack()
    await expect(page).toHaveURL(/\/views$/)
  })
})

test("relaunching reopens the last screen and the Next / Last choice", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/short`)
  await page.getByRole("combobox").selectOption({ label: "Commute" })
  await page.goto(`${demo.base}/playlists/commute`)
  await expect(page.getByRole("heading", { name: "Commute", level: 1 })).toBeVisible()
  await page.goto(`${demo.base}/`)
  await expect(page).toHaveURL(/\/playlists\/commute$/)
  await page.goto(`${demo.base}/views/short`)
  await expect(page.getByRole("combobox")).toHaveValue("commute")
})

test("single-key shortcuts can be turned off", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/settings?group=help`)
  await page.getByRole("checkbox", { name: /Single-key shortcuts/ }).uncheck()
  await page.getByRole("heading", { name: "Settings", level: 1 }).click()
  await page.keyboard.press("/")
  await expect(page).toHaveURL(/\/settings\?group=help$/)
  await page.getByRole("checkbox", { name: /Single-key shortcuts/ }).check()
  await page.getByRole("heading", { name: "Settings", level: 1 }).click()
  await page.keyboard.press("/")
  await expect(page).toHaveURL(/\/search/)
})

for (const lateTitles of [false, true]) {
  test(`Up next in the drawer reorders with the keyboard, with Undo, late titles=${lateTitles}`, async ({
    page
  }) => {
    let releaseTitles = () => {}
    const titles = new Promise<void>((resolve) => {
      releaseTitles = resolve
    })
    if (lateTitles)
      await page.route("**/api/reads/episodes", async (route) => {
        await titles
        await route.continue()
      })
    try {
      await page.setViewportSize({ width: 412, height: 915 })
      await page.goto(`${demo.base}/playlists/default`)
      await page.getByRole("button", { name: /^Open Now Playing/ }).click()
      const drawer = page.getByRole("dialog")
      await drawer.getByRole("button", { name: /^Up next/ }).click()
      const list = drawer.getByRole("list", { name: /^Up next in/ })
      const order = () =>
        list
          .getByRole("button", { name: /from here$/ })
          .evaluateAll((buttons) =>
            buttons.map((b) => b.closest("[data-entry-id]")?.getAttribute("data-entry-id") ?? "")
          )
      // Summaries may still say “Entry”: compare stable row identities, not loading labels.
      const before = await order()
      expect(before.length).toBeGreaterThan(1)
      // Its handle takes the arrows: down moves it one place.
      const handle = list.getByRole("button", { name: /^Move / }).first()
      await handle.focus()
      await page.keyboard.press("ArrowDown")
      releaseTitles()
      await expect(
        list.getByRole("button", { name: "Play Joinery without screws from here", exact: true })
      ).toBeVisible()
      await expect.poll(order).toEqual([before[1], before[0], ...before.slice(2)])
      // Reordering records Undo silently without popping a toast; Cmd/Ctrl-Z still undoes it.
      await expect(drawer.getByRole("button", { name: "Undo" })).toHaveCount(0)
      await page.keyboard.press("ControlOrMeta+z")
      await expect.poll(order).toEqual(before)
    } finally {
      releaseTitles()
    }
  })
}

test("Up next leaves room for the View controls at the three-column breakpoint", async ({
  page
}) => {
  await page.goto(`${demo.base}/views/short`)
  const edit = page.getByRole("button", { name: "Edit View" })
  for (const width of [1024, 1080, 1280]) {
    await page.setViewportSize({ width, height: 760 })
    await expect(edit).toBeInViewport({ ratio: 1 })
  }
})

test("the two-row player leaves the sidebar shortcuts reachable in short windows", async ({
  page
}) => {
  await page.setViewportSize({ width: 704, height: 740 })
  await page.goto(`${demo.base}/views/short`)
  const sidebar = page.getByRole("navigation", { name: "Library and lists" })
  const shortcuts = sidebar.getByRole("button", { name: /Keyboard shortcuts/ })
  const bar = page.getByRole("region", { name: "Now playing" })
  await expect(bar.getByRole("slider", { name: "Position" })).toBeVisible()
  for (const height of [740, 560]) {
    await page.setViewportSize({ width: 704, height })
    if (height === 560) await shortcuts.scrollIntoViewIfNeeded()
    await expect
      .poll(async () => {
        const button = (await shortcuts.boundingBox())!
        return (await bar.boundingBox())!.y - (button.y + button.height)
      })
      .toBeGreaterThanOrEqual(4)
  }
})

test("desktop player floats with transport left, a centred flexible seek area and queue right", async ({
  page
}) => {
  await page.goto(`${demo.base}/playlists/default`)
  const bar = page.getByRole("region", { name: "Now playing" })
  await expect(bar.getByRole("button", { name: /^Open Now Playing/ })).toBeVisible()
  for (const width of [704, 834, 1280, 1800]) {
    await page.setViewportSize({ width, height: 800 })
    const seek = bar.getByRole("slider", { name: "Position" })
    const back = bar.getByRole("button", { name: /^Back 15/ })
    const sleep = bar.getByRole("button", { name: /^Sleep timer/ })
    const queue = bar.getByRole("button", { name: /^Up next/ })
    await expect(queue).toBeVisible()
    const frame = (await bar.boundingBox())!
    const track = (await seek.boundingBox())!
    expect(frame.x).toBeGreaterThan(0)
    expect(frame.y + frame.height).toBeCloseTo(788, 0)
    expect((await back.boundingBox())!.x).toBeLessThan(track.x)
    expect((await sleep.boundingBox())!.x).toBeLessThan((await queue.boundingBox())!.x)
    expect(await bar.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
    if (width >= 834) {
      expect(Math.abs(track.x + track.width / 2 - width / 2)).toBeLessThan(8)
      expect(track.width).toBeGreaterThan(width - 730)
    }
  }
  await bar.getByRole("button", { name: /^Speed:/ }).click()
  await expect(page.getByRole("menu")).toBeVisible()
  await page.keyboard.press("Escape")
  await bar.getByRole("button", { name: /^Up next/ }).click()
  await expect(page.getByRole("dialog")).toBeVisible()
})
