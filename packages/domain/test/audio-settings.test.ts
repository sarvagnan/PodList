import { expect, it } from "vitest"
import { Schema } from "effect"
import { AudioSettings, Operation, PlaybackSettings, Sql, State } from "../src/index.ts"

const saved = Schema.decodeUnknownSync(PlaybackSettings.PlaybackSettings)({
  speed: 1.2,
  skipIntro: 12,
  skipOutro: 5,
  volumeBoost: true
})
const defaults = {
  trimSilence: "balanced",
  normalizeVolume: true,
  enhanceSpeech: "light",
  monoAudio: true
} as const

it("keeps explicit Off, inherits each missing field and never combines gain stages", () => {
  const legacy = State.initial(saved)
  expect(AudioSettings.resolve(legacy.audioSettings, "a", saved.volumeBoost)).toEqual({
    trimSilence: "off",
    normalizeVolume: false,
    enhanceSpeech: "off",
    monoAudio: false,
    volumeBoost: true
  })
  const library = AudioSettings.update(undefined, null, defaults)
  const audio = AudioSettings.update(library, "a", {
    trimSilence: "off",
    normalizeVolume: false,
    monoAudio: false
  })
  const state = Sql.rowsToState(Sql.stateToRows(State.cloneState(legacy, { audioSettings: audio })))
  expect(state.playbackSettings).toEqual(saved)
  expect(AudioSettings.resolve(state.audioSettings, "a", true)).toEqual({
    trimSilence: "off",
    normalizeVolume: false,
    enhanceSpeech: "light",
    monoAudio: false,
    volumeBoost: true
  })
  expect(AudioSettings.resolve(state.audioSettings, "b", true)).toEqual({
    ...defaults,
    volumeBoost: false
  })
  const changed = AudioSettings.update(state.audioSettings, null, {
    ...defaults,
    enhanceSpeech: "strong"
  })
  expect(AudioSettings.resolve(changed, "a", true).enhanceSpeech).toBe("strong")
  const reset = AudioSettings.update(changed, "a", {})
  expect(reset.subscriptions).toEqual({})
  expect(AudioSettings.resolve(reset, "a", true)).toEqual(AudioSettings.resolve(reset, "b", true))
  expect(state.audioSettings).toEqual(audio)
})

it("rejects invalid audio choices and missing scope before replay", () => {
  const decode = Schema.decodeUnknownSync(Operation.Change)
  const change = { _tag: "SetAudioSettings", subscriptionId: "a" }
  for (const settings of [
    { trimSilence: "fast" },
    { normalizeVolume: 1 },
    { enhanceSpeech: "gentle" },
    { monoAudio: null }
  ]) {
    expect(() => decode({ ...change, settings })).toThrow()
  }
  expect(() => decode({ _tag: "SetAudioSettings", settings: defaults })).toThrow()
})
