import { expect, it } from "vitest"
import { availableGroups, isSettingsGroup, settingsGroups } from "./settingsGroups.ts"

const names = (has: Parameters<typeof availableGroups>[0]) =>
  availableGroups(has).map((group) => settingsGroups[group])

it("keeps one order, and leaves out groups with nothing in them", () => {
  expect(names({ theme: true, swipes: true, automation: true })).toEqual([
    "Playback",
    "Playlists and Podcasts",
    "Appearance",
    "Server",
    "Automation",
    "Help"
  ])
  // A browser with a mouse, then one with touch. Neither has automation (ADR 0011).
  expect(names({ theme: false, swipes: false, automation: false })).toEqual([
    "Playback",
    "Playlists and Podcasts",
    "Server",
    "Help"
  ])
  expect(names({ theme: false, swipes: true, automation: false })).toContain("Appearance")
})

it("knows a group from an address", () => {
  expect(isSettingsGroup("help")).toBe(true)
  expect(isSettingsGroup("general")).toBe(false)
  expect(isSettingsGroup("toString")).toBe(false)
  expect(isSettingsGroup(undefined)).toBe(false)
})
