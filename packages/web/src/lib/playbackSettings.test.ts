import { expect, it } from "vitest"
import { speedOptions } from "./playbackSettings.ts"

it("keeps a synced speed selectable between presets without changing other scopes", () => {
  expect(speedOptions(1.25)).toEqual([0.8, 1, 1.2, 1.25, 1.5, 1.75, 2, 2.5, 3])
  expect(speedOptions(1.5)).toEqual(speedOptions(undefined))
  expect(speedOptions(undefined)).not.toContain(1.25)
})
