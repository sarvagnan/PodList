import { Operation } from "@podlist/domain"
import { Effect, Schema, Semaphore, SubscriptionRef } from "effect"
import { AsyncResult, Atom } from "effect/reactivity"
import { desktopBuild } from "../components/shell/DesktopPanes.tsx"
import { DataLayer, recordBatch } from "../data/DataLayer.ts"
import {
  changesFor,
  confirmation,
  type EpisodeAction,
  type Outcome,
  undoFor
} from "../lib/episodeActions.ts"
import { playChoices } from "../lib/playChoices.ts"
import { nextLastTarget } from "../lib/remembered.ts"
import { Playback } from "../playback/Playback.ts"
import { entryEpisodesAtom } from "./data.ts"
import { restoredBetween } from "./restoredEntries.ts"
import { runtime } from "./runtime.ts"

/** Runs an action from an Episode row; answers with its confirmation and undo. Null when it was
 * to play here and doesn’t, because another Device goes on playing. */
export const episodeActionAtom = runtime.fn(
  (action: EpisodeAction, get) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      // Read the cached summary title before Remove removes the Entry from entryEpisodesAtom.
      const cachedTitle =
        action._tag === "Remove"
          ? AsyncResult.getOrElse(get(entryEpisodesAtom), () => undefined)?.get(action.episodeId)
              ?.title
          : undefined
      let before = yield* SubscriptionRef.get(engine.state)
      let after = before
      if (action._tag === "PlayNow" || action._tag === "PlayEntry") {
        const playback = yield* Playback
        // Recorded once it may play here.
        const picked = yield* playback.pick({
          playlistId: action._tag === "PlayEntry" ? action.playlistId : before.activePlaylistId,
          episodeId: action.episodeId,
          changes: (state) => {
            const { playPlacement, playlistPlay } = playChoices.now()
            return changesFor(action, state, playPlacement, playlistPlay)
          }
        })
        if (picked === null) return null
        ;({ before, after } = picked)
      } else {
        yield* recordBatch(engine, function* (state) {
          for (const c of changesFor(action, state)) yield c
        })
        after = yield* SubscriptionRef.get(engine.state)
      }
      const undo = undoFor(action, before, after, Date.now())
      // Adding what was already there changes nothing: say so rather than offer an Undo.
      const message =
        action._tag === "Add" && undo.length === 0
          ? confirmation(action, before).replace(/^Plays (next|last)/, (m) =>
              m === "Plays next" ? "Already next" : "Already last"
            )
          : confirmation(action, before)
      // A removal names what went, as a move does (one message form).
      if (action._tag === "Remove" && undo.length > 0) {
        const title =
          cachedTitle ??
          (yield* engine.episodeTitle(action.episodeId).pipe(Effect.orElseSucceed(() => undefined)))
        if (title)
          return {
            message: `Removed “${title}” from ${message.replace(/^Removed from /, "")}`,
            undo
          } satisfies Outcome
      }
      return { message, undo } satisfies Outcome
    }),
  // Actions on different rows must not cancel one another.
  { concurrent: true }
)

/**
 * Runs the same kind of action on several Episodes as one step, with one confirmation
 * and one Undo: each action's undo is worked out from the State just before it, and
 * they are taken back last first.
 */
export const bulkActionAtom = runtime.fn(
  (input: { readonly actions: ReadonlyArray<EpisodeAction>; readonly message: string }) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      return yield* recordBatch(engine, function* (state) {
        const undos: Array<ReadonlyArray<Operation.Change>> = []
        for (const action of input.actions) {
          const before = state
          for (const c of changesFor(action, before, playChoices.now().playPlacement))
            state = yield c
          undos.push(undoFor(action, before, state, Date.now()))
        }
        return { message: input.message, undo: undos.reverse().flat() } satisfies Outcome
      })
    }),
  { concurrent: true }
)

// Read and record each relative move together. React's last rendered row index can
// lag several arrow presses; the next intention must see the preceding optimistic edit.
const keyboardMoves = Semaphore.makeUnsafe(1)
export const moveUpcomingEntryAtom = runtime.fn(
  (input: {
    readonly playlistId: string
    readonly episodeId: string
    readonly currentEpisodeId: string | null
    readonly direction: -1 | 1
  }) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      const state = yield* SubscriptionRef.get(engine.state)
      const playlist = state.playlists.find((playlist) => playlist.id === input.playlistId)
      if (!playlist) return null
      const entries = playlist.entries
      const from = entries.findIndex((entry) => entry.episodeId === input.episodeId)
      const current =
        input.currentEpisodeId === null
          ? -1
          : entries.findIndex((entry) => entry.episodeId === input.currentEpisodeId)
      const to = from + input.direction
      if (from <= current || from < 0 || to <= current || to < 0 || to >= entries.length)
        return null
      const move = (after: string | null) =>
        Schema.decodeUnknownSync(Operation.Change)({
          _tag: "MoveEntry",
          playlistId: playlist.id,
          episodeId: input.episodeId,
          after
        })
      const undo = move(entries[from - 1]?.episodeId ?? null)
      const redo = move(entries[input.direction === -1 ? from - 2 : from + 1]?.episodeId ?? null)
      yield* engine.record(redo)
      return { undo: [undo], redo }
    }).pipe(keyboardMoves.withPermits(1)),
  { concurrent: true }
)

/** Records the operations that take an action back. */
export const undoAtom = runtime.fn(
  (changes: ReadonlyArray<Operation.Change>) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      return yield* recordBatch(engine, function* (state) {
        const before = state
        for (const change of changes) state = yield change
        return desktopBuild ? restoredBetween(before, state) : []
      })
    }),
  // Two undos in quick succession both happen.
  { concurrent: true }
)

/** One step that can be taken back: what it said, and the operations that undo it. */
export interface Undoable extends Outcome {
  readonly id: number
  /** Does the step again, for Redo; answers with the new way to take it back. */
  readonly again: () => Promise<Outcome>
}

/**
 * This session's steps that can be taken back, newest last (DATA-04). Cmd/Ctrl-Z walks
 * it; a toast's Undo takes back its own step wherever it is in the stack.
 */
export const undoStackAtom = Atom.make<ReadonlyArray<Undoable>>([]).pipe(Atom.keepAlive)

/** Steps taken back, newest last; Cmd/Ctrl-Shift-Z does them again. A new step clears it. */
export const redoStackAtom = Atom.make<ReadonlyArray<Undoable>>([]).pipe(Atom.keepAlive)

/** Desktop: the Playlist that Play Next and Play Last go to; the Active one when unset. */
export const nextLastTargetAtom = Atom.make<string | null>(nextLastTarget.get()).pipe(
  Atom.keepAlive
)

/** Creating and filling a Playlist is one user step, including Undo (pod-1jt). */
export const createAndAddAtom = runtime.fn(
  (input: {
    readonly name: string
    readonly episodeIds: ReadonlyArray<string>
    readonly placement: "next" | "last"
  }) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      const state = yield* SubscriptionRef.get(engine.state)
      const name = input.name.trim()
      if (!name || state.playlists.some((p) => p.name.toLowerCase() === name.toLowerCase())) {
        return {
          message: !name
            ? "A Playlist needs a name."
            : `There’s already a Playlist called “${name}”.`,
          undo: []
        } satisfies Outcome
      }
      const change = Schema.decodeUnknownSync(Operation.Change)
      const playlistId = crypto.randomUUID()
      yield* recordBatch(engine, function* () {
        yield change({ _tag: "CreatePlaylist", playlistId, name, clearOnPlayed: false })
        // A new Playlist has no previous Cursor. Both choices keep the View’s order;
        // inserting Next repeatedly would reverse it around the first Entry (pod-1jt).
        for (const episodeId of input.episodeIds) {
          yield change({ _tag: "AddEntry", playlistId, episodeId, placement: "last" })
        }
      })
      return {
        message: `Created “${name}” with ${input.episodeIds.length} ${input.episodeIds.length === 1 ? "Episode" : "Episodes"}`,
        undo: [change({ _tag: "DeletePlaylist", playlistId })]
      } satisfies Outcome
    }),
  { concurrent: true }
)

const episodeDrops = Semaphore.makeUnsafe(1)

export const addDroppedEpisodesAtom = runtime.fn(
  ({
    playlistId,
    episodeIds
  }: {
    readonly playlistId: string
    readonly episodeIds: ReadonlyArray<string>
  }) =>
    Effect.gen(function* () {
      const data = yield* DataLayer
      const initial = (yield* SubscriptionRef.get(data.state)).playlists.find(
        (p) => p.id === playlistId
      )
      if (!initial)
        return { message: "This Playlist is no longer available.", undo: [] } satisfies Outcome
      const undo: Operation.Change[] = []
      let failed = 0
      for (const episodeId of new Set(episodeIds)) {
        const before = yield* SubscriptionRef.get(data.state)
        const playlist = before.playlists.find((p) => p.id === playlistId)
        if (!playlist || playlist.entries.some((e) => e.episodeId === episodeId)) continue
        const action = { _tag: "Add", episodeId, playlistId, placement: "last" } as const
        const recorded = yield* Effect.forEach(changesFor(action, before), data.record).pipe(
          Effect.result
        )
        if (recorded._tag === "Failure") {
          failed++
          continue
        }
        const after = yield* SubscriptionRef.get(data.state)
        if (
          after.playlists.some(
            (p) => p.id === playlistId && p.entries.some((e) => e.episodeId === episodeId)
          )
        )
          undo.unshift(...undoFor(action, before, after, Date.now()))
      }
      const message = undo.length
        ? `Added ${undo.length === 1 ? "1 Episode" : `${undo.length} Episodes`} to ${initial.name}`
        : failed
          ? "Could not add Episodes"
          : `Already in ${initial.name}`
      return {
        message: failed ? `${message}. ${failed} to retry.` : message,
        undo
      } satisfies Outcome
    }).pipe(episodeDrops.withPermits(1)),
  { concurrent: true }
)
