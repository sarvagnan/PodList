// Settings groups, in the order every client shows them (docs/design/product-behaviour.md).

export const settingsGroups = {
  playback: "Playback",
  playlists: "Playlists and Podcasts",
  appearance: "Appearance",
  server: "Server",
  automation: "Automation",
  help: "Help"
} as const
export type SettingsGroup = keyof typeof settingsGroups

export const isSettingsGroup = (value: unknown): value is SettingsGroup =>
  typeof value === "string" && Object.hasOwn(settingsGroups, value)

/** The groups that hold something here: a browser has no theme or automation of its own. */
export const availableGroups = (has: {
  readonly theme: boolean
  readonly swipes: boolean
  readonly automation: boolean
}): ReadonlyArray<SettingsGroup> =>
  Object.keys(settingsGroups)
    .filter(isSettingsGroup)
    .filter((group) => {
      if (group === "appearance") return has.theme || has.swipes
      return group !== "automation" || has.automation
    })
