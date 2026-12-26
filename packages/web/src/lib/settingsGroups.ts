// Settings groups, in the order every client shows them (docs/design/product-behaviour.md).

export const settingsGroups = {
  playback: "Playback",
  playlists: "Playlists and Podcasts",
  appearance: "Appearance",
  server: "Server",
  help: "Help"
} as const
export type SettingsGroup = keyof typeof settingsGroups

export const isSettingsGroup = (value: unknown): value is SettingsGroup =>
  typeof value === "string" && Object.hasOwn(settingsGroups, value)

/** The groups that hold something here: Appearance has only the swipes of a touch screen. */
export const availableGroups = (has: { readonly swipes: boolean }): ReadonlyArray<SettingsGroup> =>
  Object.keys(settingsGroups)
    .filter(isSettingsGroup)
    .filter((group) => group !== "appearance" || has.swipes)
