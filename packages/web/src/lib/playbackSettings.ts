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
