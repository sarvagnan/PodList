import { mkdtempSync } from "node:fs"
import { rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { type ElectronApplication, expect } from "@playwright/test"
import {
  heard,
  player,
  pressPause,
  reaches,
  type Rig,
  startRig,
  watchAudio
} from "../../web/e2e/support/recovery.ts"
import { scenarios } from "../../web/e2e/support/recoveryScenarios.ts"
import { test } from "./electron-fixture.ts"

// The browsers' recovery scenarios in the real app, each with a fresh profile and no window
// on screen. Connected to a server it streams from the host as a browser does; a Standalone
// Library streams through the main process.

const build = process.env.PODLIST_WEB_ROOT ?? join(import.meta.dirname, "../../web/dist-desktop")
test.describe.configure({ timeout: 150_000 })

/** Under Playwright's debugger the main process can stay after it has quit. Everything was
 * checked by then, so it isn't waited for. */
const quit = async (
  app: ElectronApplication,
  close: (app: ElectronApplication) => Promise<void>
) => {
  const process = app.process()
  const timer = setTimeout(() => process.kill("SIGKILL"), 10_000)
  try {
    await close(app)
  } finally {
    clearTimeout(timer)
  }
}

for (const { name, options, hidden, run } of scenarios) {
  test(`connected: ${name}`, async ({ desktop: { launch, close } }) => {
    const rig = await startRig(build, options)
    const profile = mkdtempSync(join(tmpdir(), "podlist-recovery-profile-"))
    let app: ElectronApplication | undefined
    try {
      const restore = hidden ? rig.hide(hidden) : () => {}
      app = await launch({
        PODLIST_URL: rig.base,
        PODLIST_USER_DATA: profile,
        PODLIST_WEB_ROOT: rig.root,
        PODLIST_HIDDEN_WINDOW: "1"
      })
      const page = await app.firstWindow()
      await page.addInitScript(watchAudio)
      await page.reload()
      await expect(player(page).getByRole("button", { name: "Play", exact: true })).toBeVisible()
      await run({ page, rig, restore })
    } finally {
      if (app) await quit(app, close)
      await rig.close()
      await rm(profile, { recursive: true, force: true, maxRetries: 5 })
    }
  })
}

for (const [name, lose] of [
  ["a silent stall", () => {}],
  ["a dropped connection", (rig: Rig) => rig.host.drop("ok")],
  ["an outage", (rig: Rig) => rig.host.drop("offline")]
] as const) {
  test(`standalone: carries on after ${name}`, async ({ desktop: { launch, close } }) => {
    const rig = await startRig(build)
    const profile = mkdtempSync(join(tmpdir(), "podlist-recovery-profile-"))
    let app: ElectronApplication | undefined
    try {
      app = await launch({
        PODLIST_USER_DATA: profile,
        PODLIST_WEB_ROOT: rig.root,
        PODLIST_HIDDEN_WINDOW: "1"
      })
      const welcome = await app.firstWindow()
      const library = app.waitForEvent("window")
      await welcome.getByRole("button", { name: /Start on This (Mac|Computer)/ }).click()
      const page = await library
      await page.addInitScript(watchAudio)
      await page.reload()
      await page
        .getByRole("navigation", { name: "Library and lists" })
        .getByRole("link", { name: "Library", exact: true })
        .click()
      await page.getByRole("button", { name: "Add podcasts" }).click()
      const sheet = page.getByRole("dialog", { name: "Add podcasts" })
      await sheet
        .getByRole("searchbox", { name: "Podcast Name or Feed Address" })
        .fill(`${rig.host.origin}/feed.xml`)
      await sheet.getByRole("link", { name: "Signal Test" }).click()
      rig.host.set("stall")
      await page
        .getByRole("group", { name: "First signal" })
        .getByRole("button", { name: "Play Now" })
        .click()
      await reaches(page, 2)
      lose(rig)
      await page.waitForTimeout(6_000)
      rig.host.set("ok")
      await reaches(page, 9, 25_000)
      await expect(
        player(page).getByRole("button", { name: "Open Now Playing: First signal" })
      ).toBeVisible()
      await pressPause(page)
      const { at, moved, sounding } = await heard(page)
      expect(sounding).toBeLessThanOrEqual(1)
      // It went on where it was: nothing was heard twice and nothing was left out.
      expect(Math.abs((at ?? 0) - moved)).toBeLessThan(1.5)
    } finally {
      if (app) await quit(app, close)
      await rig.close()
      await rm(profile, { recursive: true, force: true, maxRetries: 5 })
    }
  })
}
