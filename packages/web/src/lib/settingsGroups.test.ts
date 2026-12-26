import { expect, it } from "vitest"
import { availableGroups, isSettingsGroup, settingsGroups } from "./settingsGroups.ts"

const names = (has: Parameters<typeof availableGroups>[0]) =>
  availableGroups(has).map((group) => settingsGroups[group])

it("keeps one order, and leaves out groups with nothing in them", () => {
  expect(names({ swipes: true })).toEqual([
    "Playback",
    "Playlists and Podcasts",
    "Appearance",
    "Server",
    "Help"
  ])
  // A browser with a mouse has no swipes to set.
  expect(names({ swipes: false })).toEqual(["Playback", "Playlists and Podcasts", "Server", "Help"])
})

it("knows a group from an address", () => {
  expect(isSettingsGroup("help")).toBe(true)
  expect(isSettingsGroup("general")).toBe(false)
  expect(isSettingsGroup("toString")).toBe(false)
  expect(isSettingsGroup(undefined)).toBe(false)
})
