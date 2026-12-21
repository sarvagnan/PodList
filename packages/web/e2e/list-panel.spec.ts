import { expect, test } from "@playwright/test"
import { Protocol } from "@podlist/domain"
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

for (const width of [1600, 390]) {
  test(`a View row's podcast link opens the Library at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 })
    await page.goto(`${demo.base}/views/short`)
    const row = page.locator('[data-row="0"]')
    const podcast = row.locator('a[href^="/library/"]')
    await expect(podcast).toHaveCSS("text-decoration-line", "none")
    const name = (await podcast.textContent()) ?? ""
    if (width === 390) {
      const box = (await podcast.boundingBox())!
      expect(box.height).toBeGreaterThanOrEqual(44)
      expect(box.width).toBeGreaterThanOrEqual(44)
      // The padding at the edge must activate the podcast, not the episode behind it.
      await podcast.click({ position: { x: 3, y: box.height - 3 } })
    } else await podcast.click()
    await expect(page).toHaveURL(/\/library\/[^/?]+$/)
    await expect(page.getByRole("heading", { level: 1, name, exact: true })).toBeVisible()
    await expect(page.getByRole("grid", { name: `${name} Episodes` })).toBeVisible()
    await expect(page.getByRole("button", { name: "Close Episode" })).toHaveCount(0)
    await page.goBack()
    await expect(page).toHaveURL(`${demo.base}/views/short`)
  })
}

test("the Episode panel's podcast link opens the same Library page as its row", async ({
  page
}) => {
  await page.goto(`${demo.base}/views/short`)
  const row = page.locator('[data-row="0"]')
  const podcast = row.locator('a[href^="/library/"]')
  const href = await podcast.getAttribute("href")
  const name = (await podcast.textContent()) ?? ""
  await row.locator('[data-cell="title"]').click()
  await expect(page).toHaveURL(/\?episode=/)
  const panel = page.getByRole("complementary", { name: "Episode", exact: true })
  const link = panel.getByRole("link", { name, exact: true })
  await expect(link).toHaveAttribute("href", href ?? "")
  await link.click()
  await expect(page).toHaveURL(demo.base + href)
  await expect(page.getByRole("heading", { name, level: 1, exact: true })).toBeVisible()
  await expect(panel).toHaveCount(0)
})

test("a Subscription opens an Episode beside the list and keeps it open when narrowed", async ({
  page
}) => {
  await page.goto(`${demo.base}/library`)
  await page.getByRole("link", { name: "Deep Field", exact: true }).click()
  const subscriptionUrl = page.url()
  const title = page.locator('[data-row="0"] [data-cell="title"]')
  const name = (await title.textContent()) ?? ""
  await title.click()
  const panel = page.getByRole("complementary", { name: "Episode", exact: true })
  await expect(panel.getByRole("heading", { name, exact: true })).toBeVisible()
  await expect(panel.getByText("Deep Field", { exact: true })).toBeVisible()
  await expect(panel.getByRole("link", { name: "Deep Field", exact: true })).toHaveCount(0)
  await expect(page).toHaveURL((url) => {
    const subscription = new URL(subscriptionUrl)
    return url.pathname === subscription.pathname && url.searchParams.has("episode")
  })

  await page.setViewportSize({ width: 390, height: 900 })
  const sheet = page.getByRole("dialog", { name: "Episode", exact: true })
  await expect(sheet.getByRole("heading", { name, exact: true })).toBeVisible()
  await expect(sheet.getByText("Deep Field", { exact: true })).toBeVisible()
  await expect(sheet.getByRole("link", { name: "Deep Field", exact: true })).toHaveCount(0)
  await sheet.getByRole("button", { name: "Close Episode" }).click()
  await expect(sheet).toHaveCount(0)
  await expect(page).toHaveURL(subscriptionUrl)
  await expect(title).toBeFocused()
})

test("a narrow Subscription opens an Episode on its own page", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 })
  await page.goto(`${demo.base}/library`)
  await page.getByRole("link", { name: "Deep Field", exact: true }).click()
  const subscriptionUrl = page.url()
  const title = page.locator('[data-row="0"] [data-cell="title"]')
  const name = (await title.textContent()) ?? ""
  await title.click()
  await expect(page).toHaveURL(/\/episodes\/[^/?]+$/)
  await expect(page.getByRole("heading", { level: 1, name, exact: true })).toBeVisible()
  await expect(page.getByRole("dialog", { name: "Episode", exact: true })).toHaveCount(0)
  await page.goBack()
  await expect(page).toHaveURL(subscriptionUrl)
})

test("a v8 server leaves the row podcast name as text", async ({ page }) => {
  const header = Protocol.versionHeader
  await page.route("**/api/health", (route) =>
    route.fulfill({ json: { status: "ok", protocolVersion: 8 } })
  )
  await page.route("**/api/reads/views/short?**", async (route) => {
    const headers = route.request().headers()
    expect(headers[header]).toBe(String(Protocol.version))
    const response = await route.fetch({ headers: { ...headers, [header]: "8" } })
    await route.fulfill({ response })
  })
  await page.goto(`${demo.base}/views/short`)
  const row = page.getByRole("row").filter({ hasText: "Inflation, explained with sandwiches" })
  await expect(row.getByText(/Market Hours/)).toBeVisible()
  await expect(row.getByRole("link", { name: "Market Hours" })).toHaveCount(0)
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

test("Escape clears Subscription ticks before closing the open episode", async ({ page }) => {
  await page.goto(`${demo.base}/library`)
  await page.getByRole("link", { name: "Deep Field", exact: true }).click()
  const title = page.locator('[data-row="0"] [data-cell="title"]')
  const tick = page.locator('[data-row="1"]').getByRole("checkbox")
  const panel = page.getByRole("complementary", { name: "Episode", exact: true })
  await title.click()
  await expect(panel).toBeVisible()
  await tick.check()
  await page.keyboard.press("Escape")
  await expect(tick).not.toBeChecked()
  await expect(panel).toBeVisible()
  await page.keyboard.press("Escape")
  await expect(panel).toHaveCount(0)
  await expect(title).toBeFocused()
  await tick.check()
  await page.keyboard.press("Escape")
  await expect(tick).not.toBeChecked()
})

for (const width of [390, 1440]) {
  test(`Playlist podcast links open the correct Library page at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 })
    await page.goto(`${demo.base}/playlists/default`)
    const row = page.locator('main [data-row="0"]')
    const podcast = row.getByRole("link", { name: "Deep Field", exact: true })
    await expect(podcast).toBeInViewport()
    if (width === 390) {
      expect((await podcast.boundingBox())!.height).toBeGreaterThanOrEqual(44)
      await podcast.click()
    } else {
      await row.locator('[data-cell="title"]').focus()
      await page.keyboard.press("ArrowRight")
      await expect(podcast).toBeFocused()
      await page.keyboard.press("Enter")
    }
    await expect(page).toHaveURL(/\/library\/[^/?]+$/)
    await expect(page.getByRole("heading", { level: 1, name: "Deep Field" })).toBeVisible()
  })
}

test("older servers leave the Playlist podcast name as text", async ({ page }) => {
  await page.route("**/api/reads/episodes", async (route) => {
    const header = Protocol.versionHeader
    const headers = route.request().headers()
    expect(headers[header]).toBe(String(Protocol.version))
    const response = await route.fetch({ headers: { ...headers, [header]: "10" } })
    await route.fulfill({ response })
  })
  await page.goto(`${demo.base}/playlists/default`)
  const row = page.locator('main [data-row="0"]')
  await expect(row.getByText("Deep Field", { exact: true })).toBeVisible()
  await expect(row.locator('a[href^="/library/"]')).toHaveCount(0)
})
