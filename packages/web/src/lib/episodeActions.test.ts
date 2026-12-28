import { Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { Schema } from "effect"
import { describe, expect, it } from "vitest"
import { recordSteps } from "../data/DataLayer.ts"
import { bulkPlan, changesFor, type EpisodeAction, undoFor } from "./episodeActions.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})
const change = Schema.decodeUnknownSync(Operation.Change)
let clock = 1_000
const apply = (state: State.State, changes: ReadonlyArray<Operation.Change>) =>
  changes.reduce((s, c) => State.apply(s, c, { at: Units.EpochMillis.make(++clock) }), state)

/** Default [e1, e2, e3] with the Cursor on e2 at 5:00; Commute [e2]. */
const start = apply(State.initial(defaults), [
  ...["e1", "e2", "e3"].map((episodeId) =>
    change({ _tag: "AddEntry", playlistId: "default", episodeId, placement: "last" })
  ),
  change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" }),
  change({
    _tag: "ReportPosition",
    playlistId: "default",
    episodeId: "e2",
    position: 300,
    listenedAt: 500
  }),
  change({ _tag: "CreatePlaylist", playlistId: "commute", name: "Commute", clearOnPlayed: false }),
  change({ _tag: "AddEntry", playlistId: "commute", episodeId: "e2", placement: "last" })
])

/** Runs an action and then its undo; returns the State after each. */
const roundTrip = (action: EpisodeAction) => {
  const after = apply(start, changesFor(action, start))
  const undone = apply(after, undoFor(action, start, after, ++clock))
  return { after, undone }
}

const shape = (s: State.State) =>
  s.playlists.map((p) => ({
    id: p.id,
    cursor: p.cursor,
    entries: p.entries.map((e) => [e.episodeId, e.position])
  }))

describe("Episode actions and their undo", () => {
  it("restores a playback mark with a finish when undoing Mark Unplayed", () => {
    const finish = change({ _tag: "FinishEntry", episodeId: "e2", playlistId: "default" })
    const before = apply(start, [finish])
    const action = { _tag: "Played", episodeId: "e2", played: false } as const
    const after = apply(before, changesFor(action, before))
    expect(undoFor(action, before, after, ++clock)).toEqual([
      { ...finish, restoreAt: before.episodeStates.e2?.played?.at }
    ])
  })

  it("undoing Mark Unplayed preserves a deliberate re-add without duplicating History", () => {
    const before = apply(start, [
      change({ _tag: "FinishEntry", episodeId: "e2", playlistId: "default" }),
      change({ _tag: "AddEntry", playlistId: "default", episodeId: "e2", placement: "last" })
    ])
    const action = { _tag: "Played", episodeId: "e2", played: false } as const
    const after = apply(before, changesFor(action, before))
    const back = apply(after, undoFor(action, before, after, ++clock))
    expect(shape(back)).toEqual(shape(before))
    expect(back.playlists[0]?.history).toEqual(before.playlists[0]?.history)
  })

  it("plans independent Star and Played changes without intermediate snapshots", () => {
    const plan = bulkPlan(
      [
        { _tag: "Star", episodeId: "e2", starred: true },
        { _tag: "Played", episodeId: "e4", played: true }
      ],
      "beforeCurrent"
    )(start)
    if (!("changes" in plan)) throw new Error("Expected a prepared batch")
    const after = apply(start, plan.changes)
    expect(after.episodeStates.e2?.starred).toBe(true)
    expect(after.episodeStates.e4?.played?.source._tag).toBe("User")
    expect(apply(after, plan.result).episodeStates).toEqual(start.episodeStates)
  })

  const runBulk = (actions: ReadonlyArray<EpisodeAction>) => {
    const steps = recordSteps(bulkPlan(actions, "beforeCurrent")(start))
    let current = start
    let step = steps.next()
    while (!step.done) {
      current = apply(current, [step.value])
      step = steps.next(current)
    }
    return { undo: step.value, undone: apply(current, step.value) }
  }

  it("uses the preceding Star value when an Episode occurs twice", () => {
    const { undo } = runBulk([
      { _tag: "Star", episodeId: "e1", starred: true },
      { _tag: "Star", episodeId: "e1", starred: false }
    ])
    expect(undo).toEqual([
      { _tag: "SetStar", episodeId: "e1", starred: true },
      { _tag: "SetStar", episodeId: "e1", starred: false }
    ])
  })

  it("restores adjacent Clear on Played removals with the original Cursor", () => {
    const { undone } = runBulk([
      { _tag: "Played", episodeId: "e2", played: true },
      { _tag: "Played", episodeId: "e3", played: true }
    ])
    expect(shape(undone)).toEqual(shape(start))
    expect(undone.episodeStates).toEqual(start.episodeStates)
  })

  it("takes back adding a new Entry", () => {
    const { after, undone } = roundTrip({
      _tag: "Add",
      episodeId: "e9",
      playlistId: "commute",
      placement: "last"
    })
    expect(after.playlists[1]?.entries.map((e) => e.episodeId)).toEqual(["e2", "e9"])
    expect(shape(undone)).toEqual(shape(start))
  })

  it("puts a moved Entry back in its place with its Position", () => {
    const { after, undone } = roundTrip({
      _tag: "Add",
      episodeId: "e3",
      playlistId: "default",
      placement: "next"
    })
    expect(after.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e1", "e2", "e3"])
    const { after: moved, undone: back } = roundTrip({
      _tag: "Add",
      episodeId: "e1",
      playlistId: "default",
      placement: "last"
    })
    expect(moved.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e2", "e3", "e1"])
    expect(shape(back)).toEqual(shape(start))
    expect(shape(undone)).toEqual(shape(start))
  })

  it("puts a removed Entry back in its place, with its Position and the Cursor", () => {
    const { after, undone } = roundTrip({ _tag: "Remove", episodeId: "e2", playlistId: "default" })
    expect(after.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e1", "e3"])
    expect(after.playlists[1]?.entries.map((e) => e.episodeId)).toEqual(["e2"])
    expect(shape(undone)).toEqual(shape(start))
  })

  it("Marking Played and taking it back restores Entries that Clear on Played removed", () => {
    const { after, undone } = roundTrip({ _tag: "Played", episodeId: "e2", played: true })
    expect(after.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e1", "e3"])
    expect(after.episodeStates.e2?.played).not.toBeNull()
    expect(shape(undone)).toEqual(shape(start))
    expect(undone.episodeStates.e2?.played ?? null).toBeNull()
  })

  it("takes back a batch: each undo from just before its action, last first", () => {
    const actions: ReadonlyArray<EpisodeAction> = [
      { _tag: "Add", episodeId: "e9", playlistId: "default", placement: "next" },
      { _tag: "Add", episodeId: "e1", playlistId: "default", placement: "next" },
      { _tag: "Played", episodeId: "e2", played: true }
    ]
    let current = start
    const undos: Array<ReadonlyArray<Operation.Change>> = []
    for (const action of actions) {
      const after = apply(current, changesFor(action, current))
      undos.push(undoFor(action, current, after, ++clock))
      current = after
    }
    const undone = apply(current, undos.reverse().flat())
    expect(shape(undone)).toEqual(shape(start))
  })

  it("Play puts an Episode before the current one, or at the top when the setting says so", () => {
    const order = (s: State.State) => s.playlists[0]?.entries.map((e) => e.episodeId)
    const heard = apply(start, [
      change({
        _tag: "ReportPosition",
        playlistId: "default",
        episodeId: "e2",
        position: 300,
        listenedAt: ++clock
      })
    ])
    for (const [episodeId, place, expected] of [
      ["e9", undefined, ["e1", "e9", "e2", "e3"]],
      ["e9", "beforeCurrent", ["e1", "e9", "e2", "e3"]],
      ["e9", "top", ["e9", "e1", "e2", "e3"]],
      // An Entry moves, and the current one keeps its place.
      ["e3", "top", ["e3", "e1", "e2"]],
      ["e2", "top", ["e1", "e2", "e3"]]
    ] as const) {
      const action = { _tag: "PlayNow", episodeId } as const
      const after = apply(heard, changesFor(action, heard, place))
      expect(order(after)).toEqual(expected)
      expect(after.playlists[0]?.cursor).toBe(episodeId)
      expect(after.playlists[0]?.entries.find((e) => e.episodeId === "e2")?.position).toBe(300)
      expect(shape(apply(after, undoFor(action, heard, after, ++clock)))).toEqual(shape(heard))
    }
  })

  it("Playing from a Playlist row follows its own setting and takes a move back", () => {
    const order = (s: State.State) => s.playlists[0]?.entries.map((e) => e.episodeId)
    for (const [episodeId, row, expected, steps] of [
      ["e3", undefined, ["e1", "e2", "e3"], 0],
      ["e3", "keep", ["e1", "e2", "e3"], 0],
      ["e3", "beforeCurrent", ["e1", "e3", "e2"], 2],
      ["e3", "top", ["e3", "e1", "e2"], 2],
      // Already just before the current one, already first, and the current one itself.
      ["e1", "beforeCurrent", ["e1", "e2", "e3"], 0],
      ["e1", "top", ["e1", "e2", "e3"], 0],
      ["e2", "top", ["e1", "e2", "e3"], 0]
    ] as const) {
      const action = { _tag: "PlayEntry", episodeId, playlistId: "default" } as const
      // The other setting doesn't matter here.
      const after = apply(start, changesFor(action, start, "top", row))
      expect(order(after)).toEqual(expected)
      expect(after.playlists[0]?.cursor).toBe(episodeId)
      const undo = undoFor(action, start, after, ++clock)
      expect(undo).toHaveLength(steps)
      if (steps) expect(shape(apply(after, undo))).toEqual(shape(start))
    }
  })

  it("Playing from another Playlist's row makes it the Active one, and Undo goes back", () => {
    const action = { _tag: "PlayEntry", episodeId: "e9", playlistId: "commute" } as const
    const two = apply(start, [
      change({ _tag: "AddEntry", playlistId: "commute", episodeId: "e9", placement: "last" })
    ])
    const after = apply(two, changesFor(action, two, undefined, "top"))
    expect(after.activePlaylistId).toBe("commute")
    expect(after.playlists[1]?.entries[0]?.episodeId).toBe("e9")
    const undone = apply(after, undoFor(action, two, after, ++clock))
    expect(undone.activePlaylistId).toBe(two.activePlaylistId)
    expect(shape(undone)).toEqual(shape(two))
  })

  it("Play next and Play last ignore the Play settings", () => {
    for (const placement of ["next", "last"] as const) {
      const action = { _tag: "Add", episodeId: "e9", playlistId: "default", placement } as const
      expect(changesFor(action, start, "top", "top")).toEqual(changesFor(action, start))
    }
  })

  it("takes back a Star", () => {
    const { after, undone } = roundTrip({ _tag: "Star", episodeId: "e1", starred: true })
    expect(after.episodeStates.e1?.starred).toBe(true)
    expect(undone.episodeStates.e1?.starred ?? false).toBe(false)
  })
})
