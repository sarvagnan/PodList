import { Schema } from "effect"

/** Missing fields inherit. Explicit false and "off" are saved choices. */
export const Choices = Schema.Struct({
  trimSilence: Schema.optionalKey(Schema.Literals(["off", "gentle", "balanced", "aggressive"])),
  normalizeVolume: Schema.optionalKey(Schema.Boolean),
  enhanceSpeech: Schema.optionalKey(Schema.Literals(["off", "light", "strong"])),
  monoAudio: Schema.optionalKey(Schema.Boolean)
})
export type Choices = typeof Choices.Type

export const Settings = Schema.Struct({
  defaults: Choices,
  subscriptions: Schema.Record(Schema.String, Choices)
})
export type Settings = typeof Settings.Type

/** Replace just one scope. Empty Subscription choices restore inheritance. */
export function update(
  current: Settings | undefined,
  id: string | null,
  choices: Choices
): Settings {
  const { defaults, subscriptions } = current ?? { defaults: {}, subscriptions: {} }
  if (id === null) return { defaults: choices, subscriptions }
  if (Object.keys(choices).length > 0)
    return { defaults, subscriptions: { ...subscriptions, [id]: choices } }
  const next = { ...subscriptions }
  delete next[id]
  return { defaults, subscriptions: next }
}

/** Resolve for this Episode only. Never combine automatic and legacy fixed gain. */
export function resolve(current: Settings | undefined, id: string, legacyBoost: boolean) {
  const defaults = current?.defaults ?? {}
  const local =
    current && Object.hasOwn(current.subscriptions, id) ? current.subscriptions[id] : undefined
  const normalizeVolume = local?.normalizeVolume ?? defaults.normalizeVolume ?? false
  return {
    trimSilence: local?.trimSilence ?? defaults.trimSilence ?? "off",
    normalizeVolume,
    enhanceSpeech: local?.enhanceSpeech ?? defaults.enhanceSpeech ?? "off",
    monoAudio: local?.monoAudio ?? defaults.monoAudio ?? false,
    volumeBoost: legacyBoost && !normalizeVolume
  }
}
