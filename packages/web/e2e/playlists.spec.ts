import { expect, type Page, test } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the UI flow runs
import { startDemo } from "../ui-flows/demo.mjs"

// Playlists: create, settings, Trash and reordering (docs/design/ui-layout.md).

let demo: { base: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

const titles = (page: Page) =>
  page
    .locator("main [role=row]")
    .evaluateAll((rows) => rows.map((r) => r.querySelector("[data-cell=title]")?.textContent ?? ""))

test("creates, renames, deletes to the Trash and restores a Playlist", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists`)
  await page.getByRole("button", { name: "New Playlist" }).first().click()
  const dialog = page.getByRole("dialog", { name: "New Playlist" })
  await dialog.getByRole("button", { name: "Create" }).click()
  await expect(dialog.getByText("A Playlist needs a name.")).toBeVisible()
  await dialog.getByRole("textbox", { name: "Name" }).fill("Long drives")
  await dialog.getByRole("button", { name: "Create" }).click()
  await expect(page.getByRole("heading", { name: "Long drives", level: 1 })).toBeVisible()

  await page.getByRole("link", { name: "Playlist settings" }).click()
  await page.getByRole("button", { name: "Rename", exact: true }).click()
  const name = page.getByRole("textbox", { name: "Name" })
  await name.fill("Road trips")
  await page.getByRole("button", { name: "Save", exact: true }).click()
  const sidebar = page.getByRole("navigation", { name: "Library and lists" })
  await expect(sidebar.getByRole("link", { name: /^Road trips/ })).toBeVisible()
  const clear = page.getByRole("checkbox", { name: /Clear on Played/ })
  await clear.click()
  await expect(clear).toBeChecked()

  await page.getByRole("button", { name: "Delete Playlist" }).click()
  await expect(page).toHaveURL(/\/playlists$/)
  await expect(page.getByText("Playlist Road trips moved to Trash")).toBeVisible()
  await expect(sidebar.getByRole("link", { name: /^Road trips/ })).toHaveCount(0)
  await sidebar.getByRole("link", { name: /^Trash/ }).click()
  await page.getByRole("button", { name: "Restore Road trips" }).click()
  await expect(sidebar.getByRole("link", { name: /^Road trips/ })).toBeVisible()
})

test("the Default Playlist keeps its name and can't be deleted", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default/settings`)
  await expect(
    page
      .getByRole("main")
      .getByRole("paragraph")
      .filter({ hasText: /^Default$/ })
  ).toBeVisible()
  await expect(page.getByRole("button", { name: "Rename", exact: true })).toHaveCount(0)
  await expect(page.getByRole("button", { name: "Delete Playlist" })).toHaveCount(0)
})

test("reorders Entries with the keyboard", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  // Titles arrive with the catalogue; until then rows show placeholders.
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  const handle = page
    .locator("main [role=row]")
    .first()
    .locator('[aria-roledescription="sortable"]')
  await expect(handle).toHaveAccessibleName(`Move ${before[0]}`)
  await handle.focus()
  await page.keyboard.press("Space")
  await expect(handle).toHaveAttribute("aria-pressed", "true")
  // dnd-kit starts listening for arrows a moment after the pick-up (a timer), so an
  // arrow pressed at once can go unheard. Press again only if the move wasn't announced.
  const moved = page.getByText(`${before[0]} is at position 2 of`)
  await expect(async () => {
    if ((await moved.count()) === 0) await page.keyboard.press("ArrowDown")
    await expect(moved).toBeAttached({ timeout: 1000 })
  }).toPass()
  // The move animates; dropping before it lands keeps the old place.
  await page.waitForTimeout(400)
  await page.keyboard.press("Space")
  await expect.poll(() => titles(page)).toEqual([before[1], before[0], ...before.slice(2)])
  // It stays that way after a reload: the move was recorded.
  await page.reload()
  await page.locator("main [role=row]").first().waitFor()
  await expect.poll(() => titles(page)).toEqual([before[1], before[0], ...before.slice(2)])
})

test("the Listening Timeline rewinds to a moment, with Undo", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  const sections = page.getByRole("navigation", { name: "Entries, History and Listening Timeline" })
  await sections.getByRole("link", { name: "History" }).click()
  await expect(page).toHaveURL(/tab=history/)
  await expect(sections.getByRole("link", { name: "History" })).toHaveAttribute(
    "aria-current",
    "page"
  )
  await expect(sections.getByRole("link", { name: "Entries" })).not.toHaveAttribute(
    "aria-current",
    "page"
  )
  await sections.getByRole("link", { name: "Listening Timeline" }).click()
  await page.getByRole("button", { name: "Rewind to here" }).first().click()
  const dialog = page.getByRole("alertdialog", { name: /^Rewind Default to/ })
  await expect(dialog).toContainText("Kept: Entries you added or moved since")
  await dialog.getByRole("button", { name: "Rewind" }).click()
  await expect(page.getByText(/^Rewound Default to/)).toBeVisible()
  await expect(page.getByRole("button", { name: "Undo" })).toBeVisible()
})

test("right-click on an Entry moves it to the bottom, with Undo", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  await page.locator('main [data-row="0"]').click({ button: "right" })
  const menu = page.getByRole("menu")
  await expect(menu.getByRole("menuitem", { name: "Move to top" })).toHaveCount(0)
  await expect(menu.getByRole("menuitem", { name: "Copy link" })).toBeVisible()
  await menu.getByRole("menuitem", { name: "Move to bottom" }).click()
  await expect.poll(() => titles(page)).toEqual([...before.slice(1), before[0]])
  await expect(page.getByRole("button", { name: "Undo" })).toHaveCount(0)
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(() => titles(page)).toEqual(before)
})

test("on the phone, Entries move without a drag, from their More menu (AX-04)", async ({
  page
}) => {
  await page.setViewportSize({ width: 412, height: 915 })
  await page.goto(`${demo.base}/playlists/commute`)
  await page.locator("main [role=row] [data-cell=title]").first().waitFor()
  const before = await titles(page)
  const second = before[1] ?? ""
  await page.getByRole("button", { name: `More actions for ${second}` }).click()
  await page.getByRole("menuitem", { name: "Move up" }).click()
  await expect.poll(async () => (await titles(page))[0]).toBe(second)
  // Remove is there too.
  await page.getByRole("button", { name: `More actions for ${second}` }).click()
  await expect(page.getByRole("menuitem", { name: "Remove from Commute" })).toBeVisible()
  await page.keyboard.press("Escape")
  // Closing the menu takes its Back step off the history; let that land before leaving.
  await expect(page.getByRole("menu")).toBeHidden()
  await page.waitForTimeout(150)

  // Up next in the drawer: the same menu.
  await page.goto(`${demo.base}/playlists/default`)
  await page.getByRole("button", { name: /^Open Now Playing/ }).click()
  const drawer = page.getByRole("dialog")
  await drawer.getByRole("button", { name: /^Up next/ }).click()
  const more = drawer.getByRole("button", { name: /^More actions for / })
  await expect(more.first()).toBeVisible()
  const lastName = ((await more.last().getAttribute("aria-label")) ?? "").replace(
    "More actions for ",
    ""
  )
  await more.last().click()
  await page.getByRole("menuitem", { name: "Move to top" }).click()
  await expect(more.first()).toHaveAttribute("aria-label", `More actions for ${lastName}`)
})

for (const kind of ["View", "Playlist"] as const) {
  const route = kind === "View" ? "/views/short?edit=true" : "/playlists/commute/settings"
  const original = kind === "View" ? "Under 30 minutes" : "Commute"
  const taken = kind === "View" ? "Starred" : "Default"

  test(`${kind} renames require Save, validate, discard with Cancel or Escape and offer named Undo`, async ({
    page
  }) => {
    await page.setViewportSize({ width: 1440, height: 900 })
    await page.goto(`${demo.base}${route}`)
    const rename = page.getByRole("button", { name: "Rename", exact: true })
    const field = page.getByRole("textbox", { name: "Name", exact: true })
    const save = page.getByRole("button", { name: "Save", exact: true })
    const sidebar = page.getByRole("navigation", { name: "Library and lists" })
    const savedLink = sidebar.getByRole("link", { name: new RegExp(`^${original}`) })
    await expect(field).toHaveCount(0)
    await rename.click()
    await expect(field).toBeFocused()
    await expect(save).toBeDisabled()
    await field.fill(`  ${original}  `)
    await expect(save).toBeDisabled()
    await field.fill("")
    await expect(save).toBeDisabled()
    await expect(page.getByText(`A ${kind} needs a name.`, { exact: true })).toBeVisible()
    await field.fill(`  ${taken.toUpperCase()}  `)
    await expect(save).toBeDisabled()
    await expect(
      page.getByText(`There’s already a ${kind} called “${taken}”.`, { exact: true })
    ).toBeVisible()
    await field.press("Enter")
    await expect(field).toBeVisible()
    await expect(savedLink).toBeVisible()
    await field.fill("Discard this")
    await page.getByRole("button", { name: "Cancel", exact: true }).click()
    await expect(rename).toBeFocused()
    await expect(savedLink).toBeVisible()
    await rename.click()
    await expect(field).toHaveValue(original)
    await field.fill("Discard with Escape")
    await field.press("Escape")
    await expect(rename).toBeFocused()
    await expect(savedLink).toBeVisible()
    await rename.click()
    await expect(field).toHaveValue(original)
    await field.fill("  Weekend listening  ")
    await field.press("Enter")
    await expect(field).toHaveCount(0)
    await expect(sidebar.getByRole("link", { name: /^Weekend listening/ })).toBeVisible()
    const toast = page.getByRole("dialog", {
      name: `Renamed ${kind} “${original}” to “Weekend listening”`,
      exact: true
    })
    await toast.getByRole("button", { name: "Undo", exact: true }).click()
    await expect(savedLink).toBeVisible()
    await rename.click()
    await expect(field).toHaveValue(original)
    await field.fill("Save with button")
    await save.click()
    await expect(sidebar.getByRole("link", { name: /^Save with button/ })).toBeVisible()
    await page.reload()
    await expect(field).toHaveCount(0)
    await rename.click()
    await expect(field).toHaveValue("Save with button")
  })
}

test("known offline disables new edits", async ({ page, context }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/commute`)
  const remove = page.getByRole("button", { name: /^Remove .* from Commute$/ }).first()
  await expect(remove).toBeEnabled()
  await context.setOffline(true)
  await expect(remove).toBeDisabled()
  await expect(page.getByRole("status").filter({ hasText: "Offline" }).first()).toContainText(
    "New edits need a connection"
  )
  await context.setOffline(false)
  await expect(remove).toBeEnabled()
})
