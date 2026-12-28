import type { PlaybackSettings } from "@podlist/domain"

export interface EffectiveSettings {
  readonly speed: number
  readonly skipIntro: number
  readonly skipOutro: number
  readonly volumeBoost: boolean
}

/** The global Playback Settings with a Subscription's overrides on top (CONTEXT.md). */
export const effectiveSettings = (
  global: PlaybackSettings.PlaybackSettings,
  override: PlaybackSettings.PlaybackSettingsOverride
): EffectiveSettings => ({
  speed: override.speed ?? global.speed,
  skipIntro: override.skipIntro ?? global.skipIntro,
  skipOutro: override.skipOutro ?? global.skipOutro,
  volumeBoost: override.volumeBoost ?? global.volumeBoost
})

const speeds = [0.8, 1, 1.2, 1.5, 1.75, 2, 2.5, 3]
export const skips = [0, 15, 30, 45, 60, 90, 120]

/** Other clients can save a speed between the web presets. */
export const speedOptions = (current: number | undefined): ReadonlyArray<number> =>
  current === undefined || speeds.includes(current)
    ? speeds
    : [...speeds, current].sort((a, b) => a - b)
