import { expect, type Page, test } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the UI flow runs
import { startDemo } from "../ui-flows/demo.mjs"

// The View editor and Search (docs/design/ui-layout.md › View editor and Search).

let demo: { base: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

const rows = (page: Page) => page.locator("main [role=row]")

test("edits a View in the side panel; changes apply at once and Undo takes one back", async ({
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/new-this-week`)
  await rows(page).first().waitFor()
  const before = await rows(page).count()
  await page.getByRole("button", { name: "Edit View" }).click()
  const panel = page.getByRole("complementary", { name: "Edit View" })
  await panel.getByRole("combobox", { name: "At most" }).selectOption("30")
  await expect.poll(() => rows(page).count()).toBeLessThan(before)
  await page.locator("body").click({ position: { x: 5, y: 5 } })
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(() => rows(page).count()).toBe(before)
  await panel.getByRole("button", { name: "Done" }).click()
  await expect(page.getByRole("button", { name: "Edit View" })).toBeFocused()
})

test("New View opens its editor; Delete View offers Undo", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/short`)
  await page.getByRole("button", { name: "New View" }).click()
  await expect(page).toHaveURL(/\/views\/[^/?]+\?edit=true/)
  await page.getByRole("button", { name: "Rename", exact: true }).click()
  await page.getByRole("textbox", { name: "Name" }).fill("Long ones")
  await page.getByRole("button", { name: "Save", exact: true }).click()
  await page.getByRole("combobox", { name: "At least" }).selectOption("30")
  const sidebar = page.getByRole("navigation", { name: "Library and lists" })
  await expect(sidebar.getByRole("link", { name: "Long ones" })).toBeVisible()
  await page.getByRole("button", { name: "Delete View" }).click()
  await expect(page).toHaveURL(/\/views$|\/views\/[^/]+$/)
  await expect(sidebar.getByRole("link", { name: "Long ones" })).toHaveCount(0)
  await page.getByRole("button", { name: "Undo" }).click()
  await expect(sidebar.getByRole("link", { name: "Long ones" })).toBeVisible()
})

test.describe("phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

  test("Edit is a screen of its own with a live count", async ({ page }) => {
    await page.goto(`${demo.base}/views/new-this-week`)
    await page.getByRole("button", { name: /^Edit/ }).click()
    await expect(page.getByRole("heading", { name: "Edit View", level: 1 })).toBeVisible()
    await expect(page.getByText(/^Matches \d+ Episodes? now$/)).toBeVisible()
    await page.getByRole("button", { name: "Done" }).click()
    await expect(page.getByRole("heading", { name: "New this week", level: 1 })).toBeVisible()
  })
})

test("Search finds by words and saves as a named View", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/short`)
  await rows(page).first().waitFor()
  // ⌘K, on every OS here: Ctrl+K belongs to the browser outside a Mac (BROWSER-05).
  await page.keyboard.press("Meta+k")
  const field = page.getByRole("searchbox", { name: "Search the Library" })
  await expect(field).toBeFocused()
  await field.fill("market")
  await expect.poll(() => rows(page).count()).toBeGreaterThan(0)
  await expect(page).toHaveURL(/q=market/)
  await page.reload()
  await expect(field).toHaveValue("market")
  await expect.poll(() => rows(page).count()).toBeGreaterThan(0)
  await page.getByRole("button", { name: "Save as View" }).click()
  const dialog = page.getByRole("dialog", { name: "Save as a View" })
  await dialog.getByRole("button", { name: "Save View" }).click()
  await expect(dialog.getByText("A View needs a name.")).toBeVisible()
  await dialog.getByRole("textbox", { name: "Name" }).fill("Markets")
  await dialog.getByRole("button", { name: "Save View" }).click()
  await expect(page.getByRole("heading", { name: "Markets", level: 1 })).toBeVisible()
})

test("a View that isn't there says so, names the tab and leads back", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/nope`)
  await expect(page.getByRole("heading", { name: "View not found", level: 1 })).toBeVisible()
  await expect(page).toHaveTitle("View not found · PodList")
  await page.getByRole("main").getByRole("link", { name: "See your Views" }).click()
  // Views, or (on desktop) straight on to one of them.
  await expect(page).toHaveURL(/\/views(\/(?!nope)|$)/)
})

test("Search narrows with the View form, and saves its conditions", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/search?q=market`)
  const refine = page.getByRole("complementary", { name: "Refine" })
  await refine.getByRole("combobox", { name: "Played" }).selectOption("unplayed")
  // In plain words: ?q=market&played=unplayed.
  await expect(page).toHaveURL(/[?&]played=unplayed(&|$)/)
  // Kept in the address: a reload keeps the condition.
  await page.reload()
  await expect(
    page.getByRole("complementary", { name: "Refine" }).getByRole("combobox", { name: "Played" })
  ).toHaveValue("unplayed")
  await page.getByRole("button", { name: "Save as View" }).click()
  const dialog = page.getByRole("dialog", { name: "Save as a View" })
  await dialog.getByRole("textbox", { name: "Name" }).fill("Unplayed markets")
  await dialog.getByRole("button", { name: "Save View" }).click()
  await expect(page.getByRole("heading", { name: "Unplayed markets", level: 1 })).toBeVisible()
  await expect(page.getByText(/Unplayed/).first()).toBeVisible()
})

test("Search reads its conditions from plain words in the address", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/search?q=market&max=30&sort=shortest`)
  const refine = page.getByRole("complementary", { name: "Refine" })
  await expect(refine.getByRole("combobox", { name: "Sort" })).toHaveValue("durationAsc")
  await expect(page).toHaveURL(/max=30/)
  await expect(page).not.toHaveURL(/%7B/)
})

test("New View twice leaves one View; an untouched one goes, with Undo", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/views/short`)
  const sidebar = page.getByRole("navigation", { name: "Library and lists" })
  const newView = sidebar.getByRole("button", { name: "New View" })
  await newView.click()
  await expect(page).toHaveURL(/edit=true/)
  await newView.click()
  await expect(page.getByText(/^Discarded empty View/)).toBeVisible()
  await expect(sidebar.getByRole("link", { name: /^New View/ })).toHaveCount(1)
  // Leaving the second untouched takes it away too; Undo brings it back.
  await sidebar.getByRole("link", { name: "Under 30 minutes" }).click()
  await expect(sidebar.getByRole("link", { name: /^New View/ })).toHaveCount(0)
  await page.getByRole("button", { name: "Undo" }).last().click()
  await expect(sidebar.getByRole("link", { name: /^New View/ })).toHaveCount(1)
})

for (const route of ["views/starred?edit=true", "search?q=market"]) {
  test(`${route} retains invalid bounds without saving them (CTRL-04)`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.goto(`${demo.base}/${route}`)
    const min = page.getByRole("combobox", { name: "At least", exact: true })
    const max = page.getByRole("combobox", { name: "At most", exact: true })
    // A saved View is held in this tab until server acknowledgement. A real reload
    // warns while pending; Playwright's automatic dialog handling is not a save boundary.
    const saved = async (edit: () => Promise<unknown>) => {
      const delivered = route.startsWith("views/")
        ? page.waitForResponse(
            (response) =>
              response.url().endsWith("/api/sync/push") &&
              response.ok() &&
              response
                .request()
                .postDataJSON()
                .operations.some(
                  (operation: { change: { _tag: string } }) => operation.change._tag === "SaveView"
                )
          )
        : null
      await edit()
      await delivered
    }
    await saved(() => min.selectOption("60"))
    await max.selectOption("10")
    await expect(max).toHaveValue("10")
    await expect(max).toHaveAttribute("aria-invalid", "true")
    await expect(min).toHaveAccessibleDescription("At most must be 60 minutes or more.")
    await max.focus()
    await page.emulateMedia({ forcedColors: "active" })
    await expect(max).toBeFocused()
    await page.reload()
    await expect(min).toHaveValue("60")
    await expect(max).toHaveValue("")
    await max.selectOption("10")
    await saved(() => max.selectOption("90"))
    await expect(max).toHaveAttribute("aria-invalid", "false")
    await page.reload()
    await expect(max).toHaveValue("90")
    await saved(() =>
      page.getByRole("combobox", { name: "Published", exact: true }).selectOption("between")
    )
    const from = page.getByLabel("From", { exact: true })
    const to = page.getByLabel("To", { exact: true })
    await saved(() => from.fill("2026-10-20"))
    await to.fill("2026-10-10")
    await expect(to).toHaveValue("2026-10-10")
    await expect(to).toHaveAttribute("aria-invalid", "true")
    await expect(from).toHaveAccessibleDescription("To must be on or after From.")
    await page.reload()
    await expect(from).toHaveValue("2026-10-20")
    await expect(to).toHaveValue("")
    await saved(() => to.fill("2026-10-20"))
    await expect(to).toHaveAttribute("aria-invalid", "false")
    await page.reload()
    await expect(to).toHaveValue("2026-10-20")
  })
}
