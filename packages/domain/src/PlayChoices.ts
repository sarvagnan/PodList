import { Schema } from "effect"
import * as PlaylistPlay from "./PlaylistPlay.ts"
import * as PlayPlacement from "./PlayPlacement.ts"

/**
 * How Play behaves, the same on every Device (protocol v13). A missing field was never
 * chosen, which differs from a chosen default: only a field that is missing takes over
 * what a Device had before the choices were shared.
 */
export const PlayChoices = Schema.Struct({
  playPlacement: Schema.optionalKey(Schema.Literals(PlayPlacement.choices)),
  playlistPlay: Schema.optionalKey(Schema.Literals(PlaylistPlay.choices)),
  /** Resume with context: go back a little when playing again after a pause. */
  resumeContext: Schema.optionalKey(Schema.Boolean)
})
export type PlayChoices = typeof PlayChoices.Type

export const defaults = {
  playPlacement: PlayPlacement.defaultChoice,
  playlistPlay: PlaylistPlay.defaultChoice,
  resumeContext: false
} as const satisfies Required<PlayChoices>

const keys = ["playPlacement", "playlistPlay", "resumeContext"] as const

/** Set the fields given. With `ifUnset`, only those that nobody has chosen yet. */
export function update(
  current: PlayChoices | undefined,
  choices: PlayChoices,
  ifUnset: boolean
): PlayChoices | undefined {
  const next = ifUnset ? { ...choices, ...current } : { ...current, ...choices }
  return keys.some((key) => next[key] !== undefined) ? next : current
}

/** What to go by now: the shared choice, else this Device's own, else the default. */
export const resolve = (
  shared: PlayChoices | undefined,
  own: PlayChoices = {}
): Required<PlayChoices> => ({ ...defaults, ...own, ...shared })

export interface Replaced {
  readonly setting: (typeof keys)[number]
  readonly from: string | boolean
  readonly to: string | boolean
}

/**
 * What becomes of the choices a person had changed on this Device before they were shared.
 * `own` holds only those, never a default nobody touched. Call it with a State from the
 * server (or a Standalone Device's own) that has no carry waiting to be sent.
 *
 * Record `carry` with `ifUnset` when it isn't null, and keep `own` until a later call, after
 * that was sent, answers with `carry` null. Then forget `own`, and say what was `replaced`.
 */
export function settle(
  shared: PlayChoices | undefined,
  own: PlayChoices
): { readonly carry: PlayChoices | null; readonly replaced: ReadonlyArray<Replaced> } {
  const carry: Record<string, unknown> = {}
  const replaced: Array<Replaced> = []
  for (const setting of keys) {
    const from = own[setting]
    const to = shared?.[setting]
    if (from === undefined) continue
    if (to === undefined) carry[setting] = from
    else if (to !== from) replaced.push({ setting, from, to })
  }
  return { carry: Object.keys(carry).length > 0 ? carry : null, replaced }
}
