import { expect, test } from "@playwright/test"
// @ts-expect-error: shared demo server fixture
import { startDemo } from "../ui-flows/demo.mjs"

let demo: { base: string; stop: () => void }
test.beforeEach(async ({ page }) => {
  demo = await startDemo()
  await page.setViewportSize({ width: 1600, height: 1000 })
})
test.afterEach(async ({ page }) => {
  // Drain HTTP mock callbacks before Playwright disposes their request responses.
  await page.unrouteAll({ behavior: "wait" })
  demo?.stop()
})

test("shows row facts while the detail response is held", async ({ page }) => {
  let release!: () => void
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route("**/api/reads/episodes/*", async (route) => {
    await held
    await route.continue()
  })
  try {
    await page.goto(`${demo.base}/views/new-this-week`)
    const title = page.locator('[data-row="0"] [data-cell="title"]')
    await expect(title).toBeVisible()
    const name = (await title.textContent()) ?? ""
    const facts = (await title.locator("..").locator("p").textContent()) ?? ""
    await title.click()
    const panel = page.getByRole("complementary", { name: "Episode", exact: true })
    await expect(panel.getByRole("heading", { name, exact: true })).toBeVisible({
      timeout: 500
    })
    for (const fact of facts.split(" · ")) await expect(panel).toContainText(fact.trim())
    await expect(panel.locator("img")).toBeVisible()
    await expect(panel.getByRole("status")).toHaveText("Loading Episode details…")
    await expect(panel.getByRole("heading", { name: "Show notes", exact: true })).toHaveCount(0)
    // Moving the open selection cannot leave facts from the previous Episode behind.
    const second = page.locator('[data-row="1"] [data-cell="title"]')
    await second.click()
    await expect(
      panel.getByRole("heading", { name: (await second.textContent()) ?? "", exact: true })
    ).toBeVisible({ timeout: 500 })
    await expect(panel.getByRole("heading", { name, exact: true })).toHaveCount(0)
    release()
    await expect(panel.getByRole("heading", { name: "Show notes", exact: true })).toBeVisible()
    await expect(panel.getByRole("status")).toHaveCount(0)
  } finally {
    release()
  }
})

test("show note links open safely by mouse and keyboard", async ({ page }) => {
  await page.route("**/api/reads/episodes/*", async (route) => {
    const response = await route.fetch()
    await route.fulfill({
      response,
      json: {
        ...(await response.json()),
        description:
          '<p>Read <a href="https://notes.example.test/episode" onclick="alert(1)">Episode website</a>. <a href="jav&#x61;script:alert(2)">Unsafe</a></p><script>alert(3)</script>'
      }
    })
  })
  await page
    .context()
    .route("https://notes.example.test/**", (route) =>
      route.fulfill({ contentType: "text/html", body: "Episode website" })
    )
  await page.goto(`${demo.base}/views/new-this-week`)
  await page.locator('[data-row="0"] [data-cell="title"]').click()
  const panel = page.getByRole("complementary", { name: "Episode", exact: true })
  const link = panel.getByRole("link", { name: "Episode website" })
  await expect(link).toHaveAttribute("target", "_blank")
  await expect(link).toHaveAttribute("rel", "noopener noreferrer")
  await expect(panel.getByRole("link", { name: "Unsafe" })).toHaveCount(0)
  for (const keyboard of [false, true]) {
    if (keyboard) {
      await link.focus()
      await expect(link).toBeFocused()
    }
    const popup = page.waitForEvent("popup")
    if (keyboard) await page.keyboard.press("Enter")
    else await link.click()
    const opened = await popup
    await expect(opened).toHaveURL("https://notes.example.test/episode")
    await opened.close()
  }
})

test("an open Episode becomes a reachable sheet at narrow widths", async ({ page }) => {
  await page.goto(`${demo.base}/views/short`)
  await page.locator('[data-row="0"] [data-cell="title"]').click()
  for (const width of [720, 390]) {
    await page.setViewportSize({ width, height: 700 })
    const sheet = page.getByRole("dialog", { name: "Episode", exact: true })
    await expect(sheet).toBeVisible()
    await expect(sheet.getByRole("button", { name: "Close Episode" })).toBeInViewport()
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  }
  await page.keyboard.press("Escape")
  await expect(page.getByRole("dialog", { name: "Episode", exact: true })).toHaveCount(0)
  await expect(page).not.toHaveURL(/episode=/)
})

test("Playlist panel follows the Cursor unless an Episode is explicitly opened", async ({
  page
}) => {
  await page.goto(`${demo.base}/playlists/default`)
  const rows = page.locator("main [data-row]")
  const panel = page.getByRole("complementary", { name: "Episode", exact: true })
  await expect(panel).toContainText("The long life of a shipping container")
  await expect(panel.getByRole("button", { name: "Close Episode" })).toHaveCount(0)
  await expect(page.locator('main [aria-selected="true"]')).toHaveCount(0)
  await rows.first().locator('[data-cell="title"]').click()
  await expect(panel).toContainText("The quiet edge of the solar system")
  await expect(rows.first()).toHaveAttribute("aria-selected", "true")
  await page.emulateMedia({ forcedColors: "active" })
  await page.keyboard.press("Escape")
  await expect(rows.first().locator('[data-cell="title"]')).toBeFocused()
  await expect(panel).toContainText("The long life of a shipping container")
  await expect(page.locator('main [aria-selected="true"]')).toHaveCount(0)
  await page.addStyleTag({ content: "html { font-size: 200% !important }" })
  await expect
    .poll(() => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth))
    .toBe(true)
  await expect(panel.getByRole("button", { name: "Star", exact: true })).toBeInViewport()
  await page.getByRole("link", { name: "History", exact: true }).click()
  await expect(panel).toHaveCount(0)
})
