import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the web flow runs
import { startDemo } from "../../web/ui-flows/demo.mjs"
import { test } from "./electron-fixture.ts"

test("refreshes publisher feeds from Settings and the Podcast menu", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-refresh-"))
  try {
    const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const page = await app.firstWindow()
    await page
      .getByRole("navigation", { name: "Library and lists" })
      .getByRole("link", { name: "Settings", exact: true })
      .click()
    await page.getByRole("tab", { name: "Playlists and Podcasts" }).click()
    await page.getByRole("button", { name: "Refresh Now" }).click()
    // The demo server checked every feed when it started, so none is due yet.
    await expect(page.getByText(/^All feeds were checked within the last /)).toBeVisible()
    const menuState = () =>
      app.evaluate(({ Menu }) =>
        Menu.getApplicationMenu()
          ?.items.find(({ label }) => label === "Podcast")
          ?.submenu?.items.map(({ label, enabled }) => ({ label, enabled }))
      )
    await expect.poll(menuState).toEqual([
      { label: "Refresh All Feeds", enabled: true },
      { label: "Cancel Feed Refresh", enabled: false }
    ])
    await close(app)
  } finally {
    demo.stop()
  }
})

test("a trackpad pull at the top of the list refreshes the feeds, and a mouse wheel does not", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-pull-"))
  try {
    const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const page = await app.firstWindow()
    await page
      .getByRole("navigation", { name: "Library and lists" })
      .getByRole("link", { name: "Library", exact: true })
      .click()
    const podcast = page.getByRole("main").getByRole("link", { name: "Deep Field", exact: true })
    const result = page.getByRole("status").filter({ hasText: /All feeds were checked/ })

    // On the Mac, Chromium reports a trackpad's movement as one tick for every 40 pixels,
    // and a mouse wheel's as one tick for every notch, whatever distance that covers.
    const wheel = async (zoom: number, movement: { deltaY: number; wheelTicksY: number }[]) => {
      const box = await podcast.boundingBox()
      if (!box) throw new Error("The podcast list is not on screen")
      await app.evaluate(
        ({ BrowserWindow }, { x, y, movement }) => {
          const contents = BrowserWindow.getAllWindows()[0]!.webContents
          for (const event of movement)
            contents.sendInputEvent({
              type: "mouseWheel",
              x,
              y,
              deltaX: 0,
              hasPreciseScrollingDeltas: !Number.isInteger(event.wheelTicksY),
              ...event
            })
        },
        {
          x: Math.round((box.x + box.width / 2) * zoom),
          y: Math.round((box.y + box.height / 2) * zoom),
          movement
        }
      )
    }
    const trackpad = Array.from({ length: 10 }, () => ({ deltaY: 15, wheelTicksY: 15 / 40 }))
    const mouse = [12, 48, 90, 130].map((deltaY) => ({ deltaY, wheelTicksY: 1 }))

    await expect(podcast).toBeVisible()
    await wheel(1, mouse)
    // Long enough for a refresh to have answered, and for the next gesture to count as new.
    await page.waitForTimeout(1500)
    await expect(result).toHaveCount(0)

    for (const zoom of [1, 1.25]) {
      await app.evaluate(
        ({ BrowserWindow }, zoom) =>
          BrowserWindow.getAllWindows()[0]!.webContents.setZoomFactor(zoom),
        zoom
      )
      await wheel(zoom, trackpad)
      await expect(result.first()).toBeVisible()
      await expect(result).toHaveCount(0, { timeout: 15_000 })
    }
    await close(app)
  } finally {
    demo.stop()
  }
})
