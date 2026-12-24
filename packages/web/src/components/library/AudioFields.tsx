import { useAtomSet } from "@effect/atom-react"
import { type AudioSettings, Operation } from "@podlist/domain"
import { Schema } from "effect"
import { useId, useState } from "react"
import { recordAtom } from "../../app/runtime.ts"
import { supportsEffects } from "../../platform/Effects.ts"
import { fieldControl, SettingsRow } from "../lists/SettingsRow.tsx"

const switches = [
  ["false", "Off"],
  ["true", "On"]
] as const
const fields = [
  [
    "normalizeVolume",
    "Normalize volume",
    "Even out recordings. Volume boost pauses while this is on.",
    switches
  ],
  [
    "enhanceSpeech",
    "Enhance speech",
    "Bring voices forward and soften loud passages.",
    [
      ["off", "Off"],
      ["light", "Light"],
      ["strong", "Strong"]
    ]
  ],
  [
    "trimSilence",
    "Trim silence",
    "Speed through longer pauses while keeping the original Episode timeline.",
    [
      ["off", "Off"],
      ["gentle", "Gentle"],
      ["balanced", "Balanced"],
      ["aggressive", "Aggressive"]
    ]
  ],
  ["monoAudio", "Mono audio", "Hear both channels in either ear.", switches]
] as const

export function AudioFields({
  audio,
  subscriptionId = null
}: {
  readonly audio: AudioSettings.Settings | undefined
  readonly subscriptionId?: string | null
}) {
  const id = useId()
  const record = useAtomSet(recordAtom, { mode: "promise" })
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState(false)
  if (!supportsEffects()) return null
  const current =
    (subscriptionId === null ? audio?.defaults : audio?.subscriptions[subscriptionId]) ?? {}
  const update = async (key: keyof AudioSettings.Choices, value: string) => {
    const settings = { ...current }
    if (value === "") delete settings[key]
    else if (key === "enhanceSpeech" || key === "trimSilence")
      Object.assign(settings, { [key]: value })
    else Object.assign(settings, { [key]: value === "true" })
    setSaving(true)
    setError(false)
    try {
      await record(
        Schema.decodeUnknownSync(Operation.Change)({
          _tag: "SetAudioSettings",
          subscriptionId,
          settings
        })
      )
    } catch {
      setError(true)
    } finally {
      setSaving(false)
    }
  }
  return (
    <>
      {error && (
        <p className="px-4 py-2" role="alert">
          Couldn’t save audio effects. Check the connection and make sure the server supports
          protocol 12, then try again.
        </p>
      )}
      {fields.map(([key, label, help, options]) => {
        const inherited = String(audio?.defaults[key] ?? options[0][0])
        const value = String(current[key] ?? (subscriptionId === null ? options[0][0] : ""))
        return (
          <SettingsRow key={key} label={label} htmlFor={id + key} help={help}>
            <select
              className={fieldControl}
              id={id + key}
              aria-describedby={`${id}${key}-help`}
              value={value}
              disabled={saving}
              onChange={(e) => void update(key, e.target.value)}
            >
              {subscriptionId !== null && (
                <option value="">Default ({options.find(([v]) => v === inherited)?.[1]})</option>
              )}
              {options.map(([v, name]) => (
                <option key={v} value={v}>
                  {name}
                </option>
              ))}
            </select>
          </SettingsRow>
        )
      })}
    </>
  )
}
