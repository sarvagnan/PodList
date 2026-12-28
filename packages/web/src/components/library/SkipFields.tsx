import type { PlaybackSettings } from "@podlist/domain"
import { useId } from "react"
import { skips } from "../../lib/playbackSettings.ts"
import { fieldControl, SettingsRow } from "../lists/SettingsRow.tsx"

type Field = "skipIntro" | "skipOutro"
type Seconds = PlaybackSettings.PlaybackSettings["skipIntro"]
type Props =
  | {
      readonly override?: false
      readonly settings: PlaybackSettings.PlaybackSettings
      readonly onChange: (field: Field, value: Seconds) => void
    }
  | {
      readonly override: true
      readonly settings: PlaybackSettings.PlaybackSettingsOverride
      readonly onChange: (field: Field, value: Seconds | undefined) => void
    }

export function SkipFields(props: Props) {
  const id = useId()
  return (["skipIntro", "skipOutro"] as const).map((field) => (
    <SettingsRow
      key={field}
      label={field === "skipIntro" ? "Skip intro" : "Skip outro"}
      htmlFor={id + field}
    >
      <select
        id={id + field}
        value={props.settings[field] ?? ""}
        onChange={(event) => {
          const value = event.target.value
          if (props.override && value === "") props.onChange(field, undefined)
          else props.onChange(field, Number(value) as Seconds)
        }}
        className={fieldControl}
      >
        {props.override && <option value="">Default</option>}
        {skips.map((s) => (
          <option key={s} value={s}>
            {s === 0 ? "Off" : `${s} seconds`}
          </option>
        ))}
      </select>
    </SettingsRow>
  ))
}
