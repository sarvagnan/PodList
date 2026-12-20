import { mkdtempSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { expect } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the web flow runs
import { startDemo } from "../../web/ui-flows/demo.mjs"
import { appDir, test } from "./electron-fixture.ts"

// CGScrollPhase and CGMomentumScrollPhase from CoreGraphics.
const phase = { none: 0, began: 1, changed: 2, ended: 4 }
const momentum = { began: 1, changed: 2, ended: 3 }
type Sample = readonly [dx: number, dy: number, phase: number, momentum?: number]

test("phased trackpad swipes play or star a row, with Undo and no momentum action", async ({
  desktop: { launch, close }
}) => {
  test.skip(process.platform !== "darwin", "Uses the macOS AppKit scroll monitor")
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-trackpad-"))
  try {
    const app = await launch({
      PODLIST_URL: demo.base,
      PODLIST_USER_DATA: profile,
      PODLIST_TEST_TRACKPAD: "1"
    })
    const page = await app.firstWindow()
    await page.goto("app://podlist/views/short")
    const rows = page.locator("[data-episode-swipe-row]")
    const starred = page.getByLabel("Starred", { exact: true })
    const first = rows.filter({ hasNot: starred }).first().locator("[data-cell=title]")
    await expect(first).toBeVisible()
    const title = (await first.innerText()).trim()
    const row = rows.filter({ has: page.getByRole("link", { name: title, exact: true }) })
    const titleLink = row.getByRole("link", { name: title, exact: true })
    await expect(titleLink).toHaveAttribute("draggable", "true")
    const hint = page.locator("[data-episode-swipe-hint]")
    const armed = page.locator("[data-episode-swipe-hint][data-armed]")
    const player = page.getByRole("region", { name: "Now playing" })
    const playing = player.getByRole("button", { name: `Open Now Playing: ${title}`, exact: true })
    const addon = join(appDir, "build/podlist-trackpad.node")
    let origin: { x: number; y: number } | undefined
    const send = async (...samples: Sample[]) => {
      if (samples[0]?.[2] === phase.began) {
        await titleLink.scrollIntoViewIfNeeded()
        origin = await titleLink.evaluate((link) => {
          const box = link.getBoundingClientRect()
          const x = box.left + Math.min(18, box.width / 2)
          const y = box.top + box.height / 2
          if (!link.contains(document.elementFromPoint(x, y))) {
            throw new Error("The swipe must start on the Episode title link")
          }
          return { x, y }
        })
      }
      if (!origin) throw new Error("No test gesture has started")
      await app.evaluate(
        ({ BrowserWindow }, { addon, x, y, samples }) => {
          const loader = process.getBuiltinModule("module").createRequire(addon)
          const nativeAddon = loader(addon) as {
            sendTestScroll(
              x: number,
              y: number,
              dx: number,
              dy: number,
              phase: number,
              momentum: number
            ): void
          }
          const zoom = BrowserWindow.getAllWindows()[0]!.webContents.getZoomFactor()
          for (const [dx, dy, phase, momentum = 0] of samples)
            nativeAddon.sendTestScroll(x * zoom, y * zoom, dx * zoom, dy * zoom, phase, momentum)
        },
        { addon, ...origin, samples }
      )
    }

    await send(
      [0, 0, phase.began],
      [-20, 0, phase.changed],
      [-120, 0, phase.none],
      [0, 0, phase.ended]
    )
    await send(
      [-110, 0, phase.none, momentum.began],
      [-110, 0, phase.none, momentum.changed],
      [0, 0, phase.none, momentum.ended]
    )
    await send([0, -20, phase.began], [-7, -100, phase.changed], [0, 0, phase.ended])
    await expect(hint).toHaveCount(0)
    await expect(row.getByLabel("Starred", { exact: true })).toHaveCount(0)
    await expect(playing).toHaveCount(0)
    await send([0, 0, phase.began], [-1, 0, phase.changed])
    // A pause below the intent threshold must still belong to this physical gesture.
    await page.waitForTimeout(300)
    await send(...Array.from({ length: 12 }, (): Sample => [-2, 0, phase.changed]))
    await expect(hint).toHaveText("Star")
    await expect(armed).toHaveCount(0)
    await send([-80, 0, phase.changed])
    await expect(armed).toHaveText("Star")
    await expect(row.getByLabel("Starred", { exact: true })).toHaveCount(0)
    await send([0, 0, phase.ended])
    await expect(row.getByLabel("Starred", { exact: true })).toBeVisible()
    // A second pause before momentum used to allow it to toggle Star a second time.
    await page.waitForTimeout(300)
    await send(
      [-110, 0, phase.none, momentum.began],
      [-110, 0, phase.none, momentum.changed],
      [0, 0, phase.none, momentum.ended]
    )
    await expect(hint).toHaveCount(0)
    await expect(row.getByLabel("Starred", { exact: true })).toBeVisible()

    const undoLabel = () =>
      app.evaluate(({ Menu }) => Menu.getApplicationMenu()?.getMenuItemById("undo")?.label)
    // Row commands name their Undo step with the confirmation text, as touch swipes and row menus do.
    await expect.poll(undoLabel).toBe("Undo “Starred”")
    await app.evaluate(({ Menu }) => Menu.getApplicationMenu()?.getMenuItemById("undo")?.click())
    await expect(row.getByLabel("Starred", { exact: true })).toHaveCount(0)

    await send([0, 0, phase.began], [50, 0, phase.changed], [60, 0, phase.changed])
    await expect(armed).toHaveText("Play Now")
    await send([10, 120, phase.changed])
    await expect(hint).toHaveText("Play Now")
    await expect(armed).toHaveCount(0)
    await send([0, -120, phase.changed])
    await expect(armed).toHaveText("Play Now")
    await expect(playing).toHaveCount(0)
    await send([0, 0, phase.ended])
    await expect(playing).toBeVisible()
    await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
    await expect(page).toHaveURL(/\/views\/short$/)
    await close(app)
  } finally {
    demo.stop()
  }
})
