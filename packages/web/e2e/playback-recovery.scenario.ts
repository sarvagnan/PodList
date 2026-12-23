import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test as base, expect } from "@playwright/test"
import { player, startRig, watchAudio } from "./support/recovery.ts"
import { scenarios } from "./support/recoveryScenarios.ts"

// Each test runs in Chromium, Firefox and WebKit (`playwright.recovery.config.ts`). They
// handle a bad connection very differently by themselves; the player must not.

// WebKit has no private file storage (OPFS) in the throwaway contexts Playwright makes, as in
// a private Safari window, and PodList doesn't open without it. It gets a profile on disk.
const test = base.extend({
  context: async ({ context, browserName, playwright, viewport }, use) => {
    if (browserName !== "webkit") return use(context)
    const profile = mkdtempSync(join(tmpdir(), "podlist-webkit-"))
    const persistent = await playwright.webkit.launchPersistentContext(profile, { viewport })
    try {
      await use(persistent)
    } finally {
      await persistent.close()
      rmSync(profile, { recursive: true, force: true })
    }
  }
})

const build = process.env.PODLIST_RECOVERY_BUILD ?? process.env.PODLIST_RECOVERY_OUTPUT ?? ""

for (const { name, options, hidden, run } of scenarios) {
  test(name, async ({ page }) => {
    const rig = await startRig(build, options)
    try {
      const restore = hidden ? rig.hide(hidden) : () => {}
      await page.addInitScript(watchAudio)
      await page.goto(`${rig.base}/playlists/default`)
      await expect(player(page).getByRole("button", { name: "Play", exact: true })).toBeVisible()
      await run({ page, rig, restore })
    } finally {
      await rig.close()
    }
  })
}
