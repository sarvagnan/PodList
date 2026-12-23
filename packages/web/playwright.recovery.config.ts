import { createHash } from "node:crypto"
import { mkdirSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { defineConfig, devices } from "@playwright/test"

// How the player gets through bad connections, in every browser engine that Playwright has.
// Apart from the normal suite, which needs Chromium only: install the others first with
// `playwright install firefox webkit`. Choose one with `--project`.

const checkout = createHash("sha256")
  .update(import.meta.dirname)
  .digest("hex")
  .slice(0, 8)
const output = join(tmpdir(), `podlist-playwright-${checkout}`)

// Its own build, so that another suite can't replace it halfway. An existing one can be given.
process.env.PODLIST_RECOVERY_OUTPUT = join(output, "recovery-web")

// Firefox reads its profile list from the home folder, also when it is given a profile.
const home = join(output, "firefox-home")
mkdirSync(join(home, "Library/Application Support"), { recursive: true })

export default defineConfig({
  testDir: "e2e",
  testMatch: "playback-recovery.scenario.ts",
  globalSetup: "./e2e/support/recoveryBuild.ts",
  outputDir: join(output, "recovery-results"),
  reporter: [["list"]],
  fullyParallel: true,
  workers: process.env.CI ? 2 : 3,
  timeout: 150_000,
  expect: { timeout: 10_000 },
  use: { trace: "retain-on-failure", actionTimeout: 15_000 },
  projects: [
    { name: "chromium", use: { ...devices["Desktop Chrome"] } },
    {
      name: "firefox",
      use: {
        ...devices["Desktop Firefox"],
        launchOptions: {
          env: { ...(process.env as Record<string, string>), HOME: home, CFFIXED_USER_HOME: home }
        }
      }
    },
    { name: "webkit", use: { ...devices["Desktop Safari"] } }
  ]
})
