import { expect, type Page, test } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the UI flow runs
import { startDemo } from "../ui-flows/demo.mjs"

// Entries can be removed, and every step can be taken back after its toast has gone
// (DATA-04, WDATA-04 in docs/ui-grade/round-2.md).

let demo: { base: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

const titles = (page: Page) =>
  page
    .locator("main [role=row]")
    .evaluateAll((items) =>
      items.map((li) => li.querySelector("[data-cell=title], .line-clamp-2")?.textContent ?? "")
    )

test("removes an Entry, and Cmd/Ctrl-Z puts it back after the toast", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/commute`)
  // Titles arrive with the catalogue; until then rows show placeholders.
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  const victim = before[1] ?? ""
  await page.getByRole("button", { name: `Remove ${victim} from Commute` }).click()
  await expect(page.getByText(`Removed “${victim}” from Commute`)).toBeVisible()
  await expect.poll(() => titles(page)).not.toContain(victim)

  // A second step hides the first toast; the shortcut walks back through both.
  const other = before[0] ?? ""
  await page.getByRole("button", { name: `Remove ${other} from Commute` }).click()
  await expect.poll(() => titles(page)).toEqual(before.filter((t) => t !== victim && t !== other))
  await page.locator("body").click({ position: { x: 5, y: 5 } })
  await page.keyboard.press("ControlOrMeta+z")
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(() => titles(page)).toEqual(before)
  await page.keyboard.press("ControlOrMeta+z")
  await expect(page.getByText("Nothing to undo")).toBeVisible()
})

test("the toast's Undo takes back its own step", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto(`${demo.base}/playlists/commute`)
  // Titles arrive with the catalogue; until then rows show placeholders.
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  // On the phone, Remove is in the row's More menu.
  await page.getByRole("button", { name: `More actions for ${before[0]}` }).click()
  await page.getByRole("menuitem", { name: "Remove from Commute" }).click()
  await page.getByRole("button", { name: "Undo" }).click()
  await expect.poll(() => titles(page)).toEqual(before)
})

test("Cmd/Ctrl-Shift-Z does an undone step again", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/commute`)
  // Titles arrive with the catalogue; until then rows show placeholders.
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  const victim = before[0] ?? ""
  await page.getByRole("button", { name: `Remove ${victim} from Commute` }).click()
  await expect.poll(() => titles(page)).not.toContain(victim)
  await page.locator("body").click({ position: { x: 5, y: 5 } })
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(() => titles(page)).toEqual(before)
  await page.keyboard.press("ControlOrMeta+Shift+z")
  await expect.poll(() => titles(page)).not.toContain(victim)
  await expect(page.getByText(/^Redone: Removed “.+” from Commute/)).toBeVisible()
})

const unsubscribe = async (page: Page) => {
  await page.getByRole("button", { name: "Subscribed to Slow Build" }).click()
  await page.getByRole("button", { name: "Unsubscribe", exact: true }).click()
  await expect(page.getByRole("button", { name: "Subscribe to Slow Build" })).toBeVisible()
  await expect(page).toHaveURL(/\/library\/[^/]+$/)
}

test("Unsubscribe offers toast and keyboard Undo, retries offline, and supports Redo", async ({
  page
}) => {
  await page.setViewportSize({ width: 1600, height: 1000 })
  await page.goto(`${demo.base}/library`)
  const podcast = page.getByRole("link", { name: "Slow Build", exact: true })
  await podcast.click()
  await page.getByRole("combobox", { name: "Speed", exact: true }).selectOption("1.5")
  await unsubscribe(page)
  await expect(page.getByRole("button", { name: "Subscribe to Slow Build" })).toBeVisible()
  await expect(page.getByRole("button", { name: "Undo", exact: true })).toBeVisible()
  // A failed request must leave both the original step and its retry action available.
  await page.route("**/api/subscriptions", (route) => route.abort())
  await page.getByRole("button", { name: "Undo", exact: true }).click()
  const retry = page.getByRole("dialog", { name: /Undo is still available/ })
  await expect(retry).toBeVisible()
  await expect(retry.getByRole("button", { name: "Undo", exact: true })).toBeVisible()
  await expect(page.getByRole("button", { name: "Subscribe to Slow Build" })).toBeVisible()
  await page.unroute("**/api/subscriptions")
  await page.locator("main h1").click()
  await page.keyboard.press("ControlOrMeta+z")
  await expect(page.getByRole("button", { name: "Subscribed to Slow Build" })).toBeVisible()
  await page.route("**/api/subscriptions/*", (route) => route.abort())
  await page.keyboard.press("ControlOrMeta+Shift+z")
  await expect(page.getByText(/Redo is still available/)).toBeVisible()
  await expect(page.getByRole("button", { name: "Subscribed to Slow Build" })).toBeVisible()
  await page.unroute("**/api/subscriptions/*")
  await page.getByRole("button", { name: "Redo", exact: true }).click()
  await expect(page.getByRole("button", { name: "Subscribe to Slow Build" })).toBeVisible()
  await expect(page.getByText("Redone: Unsubscribed from Slow Build")).toBeVisible()
  await page.keyboard.press("ControlOrMeta+z")
  await expect(page.getByRole("button", { name: "Subscribed to Slow Build" })).toBeVisible()
  await expect(page.getByRole("combobox", { name: "Speed", exact: true })).toHaveValue("1.5")
  await unsubscribe(page)
  await page.getByRole("button", { name: "Undo", exact: true }).click()
  await expect(page.getByRole("button", { name: "Subscribed to Slow Build" })).toBeVisible()
})
