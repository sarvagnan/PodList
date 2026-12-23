import { expect, type Page } from "@playwright/test"
import {
  expectNoDuplicates,
  heard,
  player,
  pressPause,
  pressPlay,
  reaches,
  type Rig,
  type RigOptions
} from "./recovery.ts"

// What the player has to do on a bad connection, the same in every browser and in Electron.
// They handle one very differently by themselves.

interface Scenario {
  readonly name: string
  readonly options?: RigOptions
  /** A built file that is missing when the app starts, until `restore`. */
  readonly hidden?: "core"
  readonly run: (context: {
    readonly page: Page
    readonly rig: Rig
    readonly restore: () => void
  }) => Promise<void>
}

const forward = (page: Page) =>
  player(page).getByRole("button", { name: "Forward 30 seconds" }).click()
const title = (page: Page, name: string) =>
  expect(player(page).getByRole("button", { name: `Open Now Playing: ${name}` })).toBeVisible()
/** Pauses, so that everything heard is reported, and checks it. */
const finish = async (page: Page, rig: Rig, played: ReadonlyArray<string> = []) => {
  await pressPause(page)
  await expectNoDuplicates(page, rig, played)
}
/** Waits until the audio has run out of bytes. */
const stuck = async (page: Page) => {
  await reaches(page, 2)
  await expect
    .poll(
      async () => {
        const before = (await heard(page)).at
        await page.waitForTimeout(700)
        return (await heard(page)).at === before
      },
      { intervals: [100], timeout: 15_000 }
    )
    .toBe(true)
}

/** The title changes before the audio of the last Episode is let go. */
const nextPlays = (page: Page) =>
  expect
    .poll(async () => {
      const { at } = await heard(page)
      return at !== null && at > 1 && at < 30
    })
    .toBe(true)

export const scenarios: ReadonlyArray<Scenario> = [
  {
    name: "goes on by itself when a stalled stream sends again",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await stuck(page)
      rig.host.release()
      await reaches(page, 9)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "asks again when a stalled stream stays silent",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await stuck(page)
      // The host is fine again, but the open connection never says another word.
      rig.host.set("ok")
      await reaches(page, 9, 20_000)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "carries on after a dropped connection instead of finishing the Episode",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await reaches(page, 2)
      rig.host.drop("ok")
      await reaches(page, 9, 20_000)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "carries on when the network comes back after an outage",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await reaches(page, 2)
      rig.host.drop("offline")
      await stuck(page)
      await page.waitForTimeout(9_000)
      rig.host.set("ok")
      await reaches(page, 9, 20_000)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "fails once in an outage that lasts, and Try again resumes there",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await reaches(page, 2)
      rig.host.drop("offline")
      await stuck(page)
      const { moved } = await heard(page)
      const retry = player(page).getByRole("button", { name: /Try again|Retry/ })
      await expect(retry).toBeVisible({ timeout: 60_000 })
      await title(page, "First signal")
      expect((await heard(page)).at).toBeNull()
      await expectNoDuplicates(page, rig)
      rig.host.set("ok")
      await retry.click()
      await reaches(page, moved + 1)
      expect((await heard(page)).moved).toBeLessThan(moved + 5)
      await finish(page, rig)
    }
  },
  {
    name: "plays through the server when the host never answers",
    run: async ({ page, rig }) => {
      rig.host.set("mute")
      await pressPlay(page)
      await reaches(page, 2, 25_000)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "seeks out of a stall without counting what it skipped",
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await stuck(page)
      // The bytes there are held back too, until the player asks again.
      await forward(page)
      await page.waitForTimeout(1_000)
      rig.host.set("ok")
      await reaches(page, 37, 25_000)
      expect((await heard(page)).at).toBeLessThan(45)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "moves to audio that the feed replaced",
    run: async ({ page, rig }) => {
      await pressPlay(page)
      await reaches(page, 3)
      rig.host.replaceFirstAudio()
      await rig.refresh()
      // The desktop app may only look once a minute.
      await page.evaluate(() => window.dispatchEvent(new Event("online")))
      await expect
        .poll(() => rig.host.requests.some((r) => r.direct && r.path === "/0-new.mp3"))
        .toBe(true)
      await reaches(page, 6)
      expect((await heard(page)).at).toBeLessThan(20)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "explains a player whose WASM didn't load, and plays once it does",
    hidden: "core",
    run: async ({ page, rig, restore }) => {
      await pressPlay(page)
      const retry = player(page).getByRole("button", { name: /Try again|Retry/ })
      await expect(retry).toBeVisible()
      expect((await heard(page)).moved).toBe(0)
      restore()
      await retry.click()
      await reaches(page, 2)
      await finish(page, rig)
    }
  },
  {
    name: "plays without effects when the worklet is blocked",
    options: { effects: true },
    run: async ({ page, rig }) => {
      rig.hide("effects-worklet")
      await pressPlay(page)
      await reaches(page, 3)
      await expect(page.getByText("Playing without audio effects.").first()).toBeVisible()
      await finish(page, rig)
    }
  },
  {
    name: "recovers with effects on",
    options: { effects: true },
    run: async ({ page, rig }) => {
      rig.host.set("stall")
      await pressPlay(page)
      await reaches(page, 2)
      rig.host.drop("ok")
      await reaches(page, 9, 25_000)
      await title(page, "First signal")
      await finish(page, rig)
    }
  },
  {
    name: "finishes an Episode once and goes on to the next",
    run: async ({ page, rig }) => {
      await pressPlay(page)
      await reaches(page, 1)
      for (let i = 0; i < 3; i++) await forward(page)
      await expect(
        player(page).getByRole("button", { name: "Open Now Playing: Second signal" })
      ).toBeVisible({ timeout: 45_000 })
      await nextPlays(page)
      await finish(page, rig, [rig.episodes[0] ?? ""])
    }
  },
  {
    name: "accepts the end of audio shorter than it claims",
    options: { misdeclared: true },
    run: async ({ page, rig }) => {
      await pressPlay(page)
      await reaches(page, 1)
      await forward(page)
      await reaches(page, 50, 25_000)
      await expect(
        player(page).getByRole("button", { name: "Open Now Playing: Second signal" })
      ).toBeVisible({ timeout: 40_000 })
      await nextPlays(page)
      await finish(page, rig, [rig.episodes[0] ?? ""])
    }
  }
]
