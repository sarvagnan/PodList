import { Operation, PlayChoices } from "@podlist/domain"
import { Effect, Schema, Stream, SubscriptionRef } from "effect"
import { useSyncExternalStore } from "react"
import type { DataLayer } from "../data/DataLayer.ts"
import { ownPlayChoices } from "./remembered.ts"

// How Play behaves is the same on every Device: it comes from the State (protocol v13). With an
// older server, and in the desktop app, this Device's own choice counts, as it did before.
// `docs/protocol/client-duties.md` has the steps for taking over a choice made here earlier.

type Choices = Required<PlayChoices.PlayChoices>

let shared: PlayChoices.PlayChoices | undefined
let sharing = false
/** Chosen before the server has said whether it shares them. Not from an earlier time, so they
 * don't give way to what is shared. */
let early: PlayChoices.PlayChoices | null = {}
let current: Choices | null = null
const listeners = new Set<() => void>()
const changed = () => {
  current = null
  for (const listener of listeners) listener()
}
// Another tab may choose one too.
if (typeof window !== "undefined") window.addEventListener("storage", changed)
const now = (): Choices => (current ??= PlayChoices.resolve(shared, ownPlayChoices.get()))

const operation = (choices: PlayChoices.PlayChoices, ifUnset: boolean) =>
  Schema.decodeUnknownSync(Operation.Change)({ _tag: "SetPlayChoices", choices, ifUnset })

export const playChoices = {
  now,
  /** They are the same on every Device, rather than this one's own. */
  shared: () => sharing,
  onChange: (listener: () => void) => {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  },
  /** Chooses one of them. Answers with what to record, if anything. */
  set: (choice: PlayChoices.PlayChoices): Operation.Change | null => {
    if (!sharing) {
      if (early !== null) early = { ...early, ...choice }
      ownPlayChoices.set(choice)
    } else {
      // It takes the place of what was chosen here before.
      ownPlayChoices.set(Object.fromEntries(Object.keys(choice).map((key) => [key, undefined])))
      shared = { ...shared, ...choice }
    }
    changed()
    return sharing ? operation(choice, false) : null
  }
}

/** Follows the State, and carries over what was chosen here before. `replaced` hears once of the
 * choices that another Device's took the place of. */
export const keepPlayChoices = (
  data: DataLayer["Service"],
  replaced: (choices: ReadonlyArray<PlayChoices.Replaced>) => void
) =>
  Effect.gen(function* () {
    const { serverVersion } = data
    if (serverVersion === undefined) return
    let carried = false
    let askedAt = 0
    const look = Effect.gen(function* () {
      const status = yield* SubscriptionRef.get(data.status)
      if (!status.ready) return
      if (!sharing) {
        // The server may be updated while this is open.
        if (Date.now() - askedAt < 60_000) return
        const version = yield* serverVersion
        askedAt = Date.now()
        const chosen = early ?? {}
        early = null
        if (version < 13) return
        sharing = true
        if (Object.keys(chosen).length > 0) {
          const change = playChoices.set(chosen)
          const saved =
            change === null ||
            (yield* data.record(change).pipe(
              Effect.as(true),
              Effect.catchCause(() => Effect.succeed(false))
            ))
          if (!saved) {
            // The connection broke just now. It stays a choice of this moment for the next time.
            sharing = false
            askedAt = 0
            playChoices.set((early = chosen))
            return
          }
        }
      }
      const state = yield* SubscriptionRef.get(data.state)
      if (JSON.stringify(state.playChoices) !== JSON.stringify(shared)) {
        shared = state.playChoices
        changed()
      }
      if (status.pending > 0 || status.error !== null) return
      const own = ownPlayChoices.get()
      if (Object.keys(own).length === 0) return
      const settled = PlayChoices.settle(shared, own)
      if (settled.carry !== null) {
        if (carried) return
        carried = true
        yield* data.record(operation(settled.carry, true)).pipe(
          Effect.catchCause(() =>
            Effect.sync(() => {
              carried = false
            })
          )
        )
        return
      }
      ownPlayChoices.set({
        playPlacement: undefined,
        playlistPlay: undefined,
        resumeContext: undefined
      })
      changed()
      if (settled.replaced.length > 0) replaced(settled.replaced)
    })
    yield* Stream.merge(
      SubscriptionRef.changes(data.state),
      SubscriptionRef.changes(data.status)
    ).pipe(Stream.runForEach(() => Effect.ignore(look)))
  })

const says = {
  beforeCurrent: "Before the current Episode",
  top: "At the top of the Playlist"
} as const
const rowSays = {
  keep: "Keeps the order",
  beforeCurrent: "Moves it before the current Episode",
  top: "Moves it to the top"
} as const

export const replacedMessage = (choices: ReadonlyArray<PlayChoices.Replaced>) => {
  const all = choices.map(({ setting, to }) => {
    switch (setting) {
      case "playPlacement":
        return `Play puts an Episode is now “${says[to as keyof typeof says]}”`
      case "playlistPlay":
        return `Playing from a Playlist is now “${rowSays[to as keyof typeof rowSays]}”`
      case "resumeContext":
        return `Resume with context is now ${to === true ? "on" : "off"}`
    }
  })
  return all.length > 1
    ? "Your Play settings are now those of your other devices."
    : `${all.join("")}, as on your other devices.`
}

export const usePlayChoices = () => useSyncExternalStore(playChoices.onChange, now)
