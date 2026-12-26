import { expect, type Page, test } from "@playwright/test"
import { Protocol } from "@podlist/domain"
// @ts-expect-error: a plain .mjs helper shared with the UI flow runs
import { startDemo } from "../ui-flows/demo.mjs"

// Settings groups, the same names and order on every client, and where Play puts an Episode.

let demo: { base: string; stop: () => void }
test.beforeEach(async () => {
  demo = await startDemo()
})
test.afterEach(() => demo.stop())

const groups = ["Playback", "Playlists and Podcasts", "Server", "Help"]
const labels = (page: Page) => page.locator("main label").allInnerTexts()

test("a wide screen shows one pane per group and opens the last one again", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/settings`)
  await expect(page.getByRole("tab")).toHaveText(groups)
  await expect(page.getByRole("heading", { name: "Sound" })).toBeVisible()
  expect(await labels(page)).toEqual([
    "Play puts an Episode",
    "Playing from a Playlist",
    "Speed",
    "Skip intro",
    "Skip outro",
    "Resume with context",
    "Volume boost",
    "Normalize volume",
    "Enhance speech",
    "Trim silence",
    "Mono audio"
  ])
  await page.getByRole("tab", { name: "Server" }).click()
  await expect(page.getByRole("link", { name: "Manage devices and server access" })).toBeVisible()
  await page.goto(`${demo.base}/library`)
  await page.getByRole("link", { name: "Settings", exact: true }).click()
  await expect(page.getByRole("tab", { name: "Server" })).toHaveAttribute("aria-selected", "true")
})

test("a phone lists the groups and opens a page for each", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto(`${demo.base}/settings`)
  const list = page.getByRole("navigation", { name: "Settings" })
  await expect(list.getByRole("link")).toHaveText(groups)
  await list.getByRole("link", { name: "Help" }).click()
  await expect(page.getByRole("heading", { name: "Help", level: 1 })).toBeVisible()
  await page.getByRole("link", { name: "Listening stats" }).click()
  await page.getByRole("link", { name: "Settings", exact: true }).click()
  await expect(page.getByRole("heading", { name: "Help", level: 1 })).toBeVisible()
  await page.getByRole("link", { name: "Settings", exact: true }).click()
  await expect(list).toBeVisible()
})

// As a client of today. An older one is refused once a Play choice is saved.
const headers = { [Protocol.versionHeader]: String(Protocol.version) }

const active = async () => {
  const { snapshot } = (await (
    await fetch(`${demo.base}/api/sync/pull?since=0`, { headers })
  ).json()) as {
    snapshot: {
      activePlaylistId: string
      playlists: Array<{ id: string; cursor: string; entries: Array<{ episodeId: string }> }>
    }
  }
  const playlist = snapshot.playlists.find((p) => p.id === snapshot.activePlaylistId)
  if (!playlist) throw new Error("Expected an Active Playlist")
  return { cursor: playlist.cursor, order: playlist.entries.map((e) => e.episodeId) }
}

test("Play puts an Episode at the top of the Playlist when Settings says so", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const before = await active()
  await page.goto(`${demo.base}/settings?group=playback`)
  await page.getByRole("combobox", { name: "Play puts an Episode" }).selectOption("top")
  await page.goto(`${demo.base}/views/short`)
  await page
    .locator("main [role=row]")
    .first()
    .getByRole("button", { name: /^Play / })
    .last()
    .click()
  await expect.poll(async () => (await active()).cursor).not.toBe(before.cursor)
  const played = await active()
  expect(played.order[0]).toBe(played.cursor)
  expect(played.order.slice(1)).toEqual(before.order.filter((id) => id !== played.cursor))
  // One Undo puts everything back.
  await page.locator("body").click({ position: { x: 5, y: 5 } })
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(active).toEqual(before)
})

test("a Play choice made on another Device counts for the rows already on screen", async ({
  browser,
  page
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/playlists/default`)
  const play = page
    .locator("main [role=row]")
    .last()
    .getByRole("button", { name: /^Play / })
  await expect(play).toHaveAccessibleName(/ from here$/)
  const other = await browser.newContext({ viewport: { width: 1440, height: 900 } })
  try {
    const settings = await other.newPage()
    await settings.goto(`${demo.base}/settings?group=playback`)
    const setting = settings.getByRole("combobox", { name: "Playing from a Playlist" })
    await expect(setting).toHaveValue("keep")
    await setting.selectOption("top")
    await expect(play).not.toHaveAccessibleName(/ from here$/)
    await setting.selectOption("keep")
    await expect(play).toHaveAccessibleName(/ from here$/)
  } finally {
    await other.close()
  }
})

test("Playing from a Playlist row moves the Entry when Settings says so", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.goto(`${demo.base}/settings?group=playback`)
  const setting = page.getByRole("combobox", { name: "Playing from a Playlist" })
  await expect(setting).toHaveValue("keep")
  await setting.selectOption("top")
  const before = await active()
  const played = before.order.at(-1)
  await page.goto(`${demo.base}/playlists/default`)
  const row = page.locator("main [role=row]").last()
  // Playing without a move keeps a name and a place of its own.
  await row.click({ button: "right" })
  await expect(page.getByRole("menuitem", { name: "Play from here" })).toBeVisible()
  await page.keyboard.press("Escape")
  await row.getByRole("button", { name: /^Play / }).click()
  await expect
    .poll(active)
    .toEqual({ cursor: played, order: [played, ...before.order.filter((id) => id !== played)] })
  // One Undo puts everything back.
  await page.locator("body").click({ position: { x: 5, y: 5 } })
  await page.keyboard.press("ControlOrMeta+z")
  await expect.poll(active).toEqual(before)
})
