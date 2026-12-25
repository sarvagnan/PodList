import { Schema } from "effect"
import {
  Ids,
  Operation,
  PlaylistPlay,
  PlayPlacement,
  type Playlist,
  State,
  Units
} from "../src/index.ts"
import { initialState } from "./protocol.ts"

type Rule<Choice extends string> = {
  readonly choices: ReadonlyArray<Choice>
  readonly changes: (
    playlist: Playlist.Playlist,
    episodeId: Ids.EpisodeId,
    choice: Choice
  ) => ReadonlyArray<Operation.Change>
}

/** Runs a Play rule for every choice, from the Playlist before to the Playlist after. */
function checker<Choice extends string>(rule: Rule<Choice>) {
  const decode = Schema.decodeUnknownSync(Operation.Change)
  const playlistId = "default"
  return (name: string, order: ReadonlyArray<string>, cursor: string | null, episode: string) => {
    const before = [
      ...order.map((episodeId) => ({ _tag: "AddEntry", playlistId, episodeId, placement: "last" })),
      // Every Entry has its own Position, so a lost or swapped one shows.
      ...order.map((episodeId, i) => ({
        _tag: "ReportPosition",
        playlistId,
        episodeId,
        position: (i + 1) * 60,
        listenedAt: 1
      })),
      { _tag: "SetCursor", playlistId, episodeId: cursor }
    ].map((change) => decode(change))
    const at = Units.EpochMillis.make(1)
    const run = (state: State.State, changes: ReadonlyArray<Operation.Change>) =>
      changes.reduce((s, change) => State.apply(s, change, { at }), state)
    const start = run(initialState(), before)
    const show = (state: State.State) => {
      const playlist = state.playlists[0]!
      return {
        cursor: playlist.cursor,
        entries: playlist.entries.map((e) => ({ episodeId: e.episodeId, position: e.position }))
      }
    }
    return {
      name,
      episode,
      playlist: show(start),
      expected: Object.fromEntries(
        rule.choices.map((choice) => {
          const changes = rule.changes(start.playlists[0]!, Ids.EpisodeId.make(episode), choice)
          return [choice, { changes, ...show(run(start, changes)) }]
        })
      )
    }
  }
}

const five = ["1", "2", "3", "4", "5"]

/** Where Play puts an Episode that isn’t started from a Playlist row. */
export function buildPlayVectors() {
  const check = checker({ choices: PlayPlacement.choices, changes: PlayPlacement.playChanges })
  return {
    choices: PlayPlacement.choices,
    default: PlayPlacement.defaultChoice,
    cases: [
      check("New Episode while the third is current", five, "3", "6"),
      check("Entry after the Cursor", five, "3", "5"),
      check("Entry before the Cursor", five, "3", "2"),
      check("First Entry", five, "3", "1"),
      check("The current Entry stays where it is", five, "3", "3"),
      check("The first Entry is current", five, "1", "6"),
      check("Past the end", five, null, "6"),
      check("Empty Playlist", [], null, "6")
    ]
  }
}

/** What playing from a row of a Playlist does to its order. */
export function buildPlaylistPlayVectors() {
  const check = checker({ choices: PlaylistPlay.choices, changes: PlaylistPlay.rowPlayChanges })
  return {
    choices: PlaylistPlay.choices,
    default: PlaylistPlay.defaultChoice,
    cases: [
      check("Entry after the Cursor", five, "3", "5"),
      check("Entry just after the Cursor", five, "3", "4"),
      check("Entry just before the Cursor", five, "3", "2"),
      check("First Entry", five, "3", "1"),
      check("The current Entry stays where it is", five, "3", "3"),
      check("The first Entry is current", five, "1", "4"),
      check("Past the end", five, null, "4"),
      check("Not in the Playlist", five, "3", "6")
    ]
  }
}
