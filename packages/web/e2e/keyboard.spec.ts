import { expect, type Page, test } from "@playwright/test"
import { demoPerTest } from "./support/demo.ts"

// Keyboard and focus behaviour from the UI grade (docs/ui-grade/round-2.md).

const demo = demoPerTest()

const desktop = async (page: Page, path: string) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(demo.base + path)
  await page.locator('[role="grid"] [data-row="0"]').waitFor()
}

test("the Episode list is one Tab stop with arrow keys between rows and actions", async ({
  page
}) => {
  await desktop(page, "/views/short")
  const grid = page.getByRole("grid")
  const tabbable = grid.locator('[tabindex="0"]')
  await expect(tabbable).toHaveCount(1)
  await tabbable.focus()
  const focusedRow = () =>
    page.evaluate(() => document.activeElement?.closest("[data-row]")?.getAttribute("data-row"))
  expect(await focusedRow()).toBe("0")
  await page.keyboard.press("ArrowDown")
  await page.keyboard.press("ArrowDown")
  expect(await focusedRow()).toBe("2")
  await page.keyboard.press("ArrowRight")
  await expect(page.locator(":focus")).toHaveAttribute("href", /^\/library\//)
  await page.keyboard.press("ArrowRight")
  await expect(page.locator(":focus")).toHaveAccessibleName("Play Next")
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("ArrowLeft")
  await page.keyboard.press("Space")
  await expect(page.getByRole("row").nth(2)).toHaveAttribute("aria-selected", "true")
  await page.keyboard.press("Shift+ArrowDown")
  await expect(page.getByRole("row").nth(3)).toHaveAttribute("aria-selected", "true")
  // Still one Tab stop, wherever focus went.
  await expect(tabbable).toHaveCount(1)
  await page.keyboard.press("Escape")
  await expect(page.getByRole("row").nth(2)).toHaveAttribute("aria-selected", "false")
})

test("closing the Episode panel puts focus back on its row; modified clicks are links", async ({
  page
}) => {
  await desktop(page, "/views/short")
  const title = page.locator('[data-row="1"] [data-cell="title"]')
  await title.click()
  await expect(page).toHaveURL(/\?episode=/)
  await expect(page.getByRole("row").nth(1)).toHaveAttribute("aria-current", "true")
  await page.getByRole("button", { name: "Close Episode" }).click()
  await expect(title).toBeFocused()

  const popup = page.context().waitForEvent("page")
  await title.click({ modifiers: ["ControlOrMeta"] })
  expect((await popup).url()).toMatch(/\/episodes\//)
  await expect(page).not.toHaveURL(/\?episode=/)
})

test("Esc closes the Episode panel from the list; right-click offers Episode commands", async ({
  page
}) => {
  await desktop(page, "/views/short")
  await page.locator('[data-row="1"] [data-cell="title"]').click()
  await expect(page).toHaveURL(/\?episode=/)
  await page.locator('[data-row="2"] [data-cell="title"]').focus()
  await page.keyboard.press("Escape")
  await expect(page).not.toHaveURL(/\?episode=/)

  await page.locator('[data-row="0"]').click({ button: "right" })
  const menu = page.getByRole("menu")
  await expect(menu.getByRole("menuitem", { name: /^Play Next in/ })).toBeVisible()
  await menu.getByRole("menuitem", { name: "Star" }).click()
  await expect(page.getByText("Starred", { exact: true }).first()).toBeVisible()
})

test("Back returns a list to where it was scrolled", async ({ page }) => {
  await page.setViewportSize({ width: 412, height: 500 })
  // "Short" doesn't depend on today's date, unlike "New this week".
  await page.goto(`${demo.base}/views/short`)
  await page.locator('[data-row="4"]').waitFor()
  await page.evaluate(() => window.scrollTo(0, 150))
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(150)
  await page.locator('[data-row="3"] [data-cell="title"]').click()
  await expect(page).toHaveURL(/\/episodes\//)
  await page.goBack()
  // A transient match before virtual rows have been measured can hide a jump.
  await page.locator('[data-row="3"] [data-cell="title"]').waitFor()
  await page.evaluate(
    () =>
      new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())))
  )
  // Within a few pixels: the list may settle by a row's measured height difference.
  await expect
    .poll(async () => Math.abs((await page.evaluate(() => window.scrollY)) - 150))
    .toBeLessThanOrEqual(8)
})

test("a click on a row puts focus in it, and the arrows carry the open Episode", async ({
  page
}) => {
  await desktop(page, "/views/short")
  const row = page.locator('[data-row="1"]')
  const box = await row.boundingBox()
  // The row's empty space, away from its link and buttons.
  await page.mouse.click((box?.x ?? 0) + (box?.width ?? 0) * 0.55, (box?.y ?? 0) + 8)
  await expect(page).toHaveURL(/\?episode=/)
  await expect(page.locator('[data-row="1"] [data-cell="title"]')).toBeFocused()
  const first = new URL(page.url()).searchParams.get("episode")
  await page.keyboard.press("ArrowDown")
  await expect(page.locator('[data-row="2"] [data-cell="title"]')).toBeFocused()
  await expect.poll(() => new URL(page.url()).searchParams.get("episode")).not.toBe(first)
  await page.mouse.click((box?.x ?? 0) + (box?.width ?? 0) * 0.55, (box?.y ?? 0) + 8, {
    button: "right"
  })
  const menu = page.getByRole("menu")
  await expect(menu.getByRole("menuitem", { name: "Copy link" })).toBeVisible()
  await expect(menu.getByRole("menuitem", { name: "Open in New Tab" })).toHaveCount(0)
})

test("Shift-click starts a new range after changing Search results", async ({ page }) => {
  await desktop(page, "/search?q=market")
  const boxes = page.getByRole("grid", { name: "Search results" }).getByRole("checkbox")
  await boxes.first().check()
  await page.getByRole("searchbox", { name: "Search the Library" }).fill("the")
  await expect(page.locator('[data-search-results-query="the"]')).toBeVisible()
  await boxes.nth(2).click({ modifiers: ["Shift"] })
  await expect(page.getByRole("toolbar", { name: "1 Episode selected" })).toBeVisible()
  await expect(boxes.nth(2)).toBeChecked()
  await boxes.first().click({ modifiers: ["Shift"] })
  await expect(page.getByRole("toolbar", { name: "3 Episodes selected" })).toBeVisible()
})

for (const route of ["views/new-this-week", "search?q=the"]) {
  test(`Copy includes every ticked Episode on ${route} (EDIT-02)`, async ({ page, context }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await context.grantPermissions(["clipboard-read", "clipboard-write"])
    await page.goto(`${demo.base}/${route}`)
    const rows = page.locator("main [data-row]")
    await expect(rows.nth(2)).toBeVisible()
    const links = await rows
      .locator('[data-cell="title"]')
      .evaluateAll((els) => els.slice(0, 3).map((el) => (el as HTMLAnchorElement).href))
    for (let i = 0; i < 3; i++) await rows.nth(i).getByRole("checkbox").check()
    await rows.first().locator('[data-cell="title"]').focus()
    await page.keyboard.press("ControlOrMeta+c")
    await expect
      .poll(() => page.evaluate(() => navigator.clipboard.readText()))
      .toBe(links.join("\n"))
    // A real text selection retains ordinary Copy semantics.
    await rows
      .first()
      .locator('[data-cell="title"]')
      .evaluate((el) => {
        const selection = getSelection()
        const range = document.createRange()
        range.selectNodeContents(el)
        selection?.removeAllRanges()
        selection?.addRange(range)
      })
    await page.keyboard.press("ControlOrMeta+c")
    await expect
      .poll(() => page.evaluate(() => navigator.clipboard.readText()))
      .toBe(await rows.first().locator('[data-cell="title"]').textContent())
  })
}
test("the Now Playing drawer keeps focus inside it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  await page.getByRole("button", { name: /^Open Now Playing/ }).click()
  const drawer = page.getByRole("dialog")
  await expect(drawer).toBeVisible()
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press("Tab")
    const inside = await page.evaluate(
      () => document.activeElement?.closest('[role="dialog"]') !== null
    )
    expect(inside, `Tab ${i + 1} stays in the drawer`).toBe(true)
  }
})

test("with a toast showing, the drawer keeps focus and the toast covers none of it", async ({
  page
}) => {
  await page.setViewportSize({ width: 412, height: 915 })
  await page.goto(`${demo.base}/playlists/default`)
  await page.getByRole("button", { name: /^Open Now Playing/ }).click()
  const drawer = page.getByRole("dialog")
  await drawer.getByRole("button", { name: "Episode" }).click()
  await drawer.getByRole("button", { name: "Star", exact: true }).click()
  const undo = drawer.getByRole("button", { name: "Undo" })
  await expect(undo).toBeVisible()
  await drawer.getByRole("button", { name: /^Back/ }).first().click()
  // The toast sits in the drawer's free strip, over none of its controls.
  const overlaps = await page.evaluate(() => {
    const sheet = document.querySelector('[data-sheet="drawer"]')
    const toast = sheet?.querySelector(
      '[data-base-ui-toast-root], [role="dialog"] li, [aria-live] > div'
    )
    const undoButton = [...(sheet?.querySelectorAll("button") ?? [])].find(
      (b) => b.textContent === "Undo"
    )
    const box = (toast ?? undoButton?.parentElement)?.getBoundingClientRect()
    if (!box) return ["no toast"]
    return [...(sheet?.querySelectorAll("button") ?? [])]
      .filter((b) => !b.closest("[aria-live], [data-base-ui-toast-viewport]") && b !== undoButton)
      .filter((b) => {
        const r = b.getBoundingClientRect()
        return (
          r.width > 0 &&
          r.left < box.right &&
          box.left < r.right &&
          r.top < box.bottom &&
          box.top < r.bottom
        )
      })
      .map((b) => b.getAttribute("aria-label") ?? b.textContent)
  })
  expect(overlaps).toEqual([])
  for (let i = 0; i < 30; i++) {
    await page.keyboard.press("Tab")
    const inside = await page.evaluate(
      () => document.activeElement?.closest('[data-sheet="drawer"]') !== null
    )
    expect(inside, `Tab ${i + 1} stays in the drawer`).toBe(true)
  }
})
