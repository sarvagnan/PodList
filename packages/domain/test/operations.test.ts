import { describe, expect, it } from "@effect/vitest"
import { Exit, Schema } from "effect"
import {
  Ids,
  Operation,
  PlaybackSettings,
  Playlist,
  State,
  TimelineRules,
  Units
} from "../src/index.ts"

const decode = Schema.decodeUnknownExit(Operation.Operation)
const envelope = (change: unknown) => ({
  id: "op-1",
  deviceId: "phone",
  sequence: 7,
  recordedAt: 1_793_750_400_000,
  change
})

describe("Operation", () => {
  it("round-trips every change through JSON", () => {
    const changes = [
      { _tag: "AddEntry", playlistId: "pl", episodeId: "ep", placement: "next" },
      { _tag: "MoveEntry", playlistId: "pl", episodeId: "ep", after: null },
      { _tag: "RemoveEntry", playlistId: "pl", episodeId: "ep" },
      { _tag: "SetCursor", playlistId: "pl", episodeId: null },
      { _tag: "ReportPosition", playlistId: "pl", episodeId: "ep", position: 12.5, listenedAt: 5 },
      { _tag: "MarkPlayed", episodeId: "ep", source: { _tag: "Playback", playlistId: "pl" } },
      { _tag: "MarkUnplayed", episodeId: "ep" },
      { _tag: "MarkSubscriptionPlayed", subscriptionId: "sub" },
      { _tag: "SetStar", episodeId: "ep", starred: true },
      { _tag: "CreatePlaylist", playlistId: "pl", name: "Replay", clearOnPlayed: false },
      { _tag: "RenamePlaylist", playlistId: "pl", name: "Re-listen" },
      { _tag: "SetClearOnPlayed", playlistId: "pl", clearOnPlayed: true },
      { _tag: "DeletePlaylist", playlistId: "pl" },
      { _tag: "SetActivePlaylist", playlistId: "pl" },
      { _tag: "Rewind", playlistId: "pl", to: 4 },
      {
        _tag: "SaveView",
        view: {
          id: "v",
          name: "Starred",
          filter: { starred: true },
          sort: "publishedDesc",
          limit: null
        }
      },
      { _tag: "DeleteView", viewId: "v" },
      {
        _tag: "SetDownloadRule",
        rule: { subscriptionId: "sub", deviceId: "phone", mode: "onEntry", keepAtMost: null }
      },
      {
        _tag: "SetPlaybackSettings",
        settings: { speed: 1.2, skipIntro: 0, skipOutro: 0, volumeBoost: false }
      },
      {
        _tag: "SetSubscriptionOverrides",
        subscriptionId: "sub",
        playbackSettings: { speed: 1.5 },
        playedThreshold: 45
      }
    ]
    for (const change of changes) {
      const exit = decode(envelope(change))
      expect(Exit.isSuccess(exit), JSON.stringify(change)).toBe(true)
      if (Exit.isSuccess(exit)) {
        const json = JSON.parse(JSON.stringify(Schema.encodeSync(Operation.Operation)(exit.value)))
        expect(json.change).toEqual(change)
      }
    }
  })

  it("rejects unknown changes, bad placements and negative sequence numbers", () => {
    expect(Exit.isSuccess(decode(envelope({ _tag: "Shuffle", playlistId: "pl" })))).toBe(false)
    expect(
      Exit.isSuccess(
        decode(
          envelope({ _tag: "AddEntry", playlistId: "pl", episodeId: "ep", placement: "middle" })
        )
      )
    ).toBe(false)
    expect(
      Exit.isSuccess(
        decode({ ...envelope({ _tag: "MarkUnplayed", episodeId: "ep" }), sequence: -1 })
      )
    ).toBe(false)
  })

  it("preserves State/Playlist prototypes and never mutates input State during batch applyOperations", () => {
    const initial = State.initial(
      new PlaybackSettings.PlaybackSettings({
        speed: 1,
        skipIntro: Units.Seconds.make(0),
        skipOutro: Units.Seconds.make(0),
        volumeBoost: false
      })
    )
    const decodeOp = Schema.decodeUnknownSync(Operation.Operation)
    const ops = [
      decodeOp({
        id: "b-1",
        deviceId: "phone",
        sequence: 1,
        recordedAt: 1000,
        change: { _tag: "AddEntry", playlistId: "default", episodeId: "ep1", placement: "last" }
      }),
      decodeOp({
        id: "b-2",
        deviceId: "phone",
        sequence: 2,
        recordedAt: 2000,
        change: { _tag: "SetStar", episodeId: "ep1", starred: true }
      }),
      decodeOp({
        id: "b-3",
        deviceId: "phone",
        sequence: 3,
        recordedAt: 3000,
        change: { _tag: "MarkPlayed", episodeId: "ep2", source: { _tag: "User" } }
      }),
      decodeOp({
        id: "b-4",
        deviceId: "phone",
        sequence: 4,
        recordedAt: 4000,
        change: { _tag: "MarkUnplayed", episodeId: "ep2" }
      })
    ]
    const replayed = State.applyOperations(initial, ops)
    expect(replayed.state).toBeInstanceOf(State.State)
    expect(replayed.state.playlists[0]).toBeInstanceOf(Playlist.Playlist)
    expect(initial.episodeStates).toEqual({})
    expect(initial.playlists[0]?.entries).toEqual([])
    expect(Object.keys(replayed.state.episodeStates)).toEqual(["ep1"])
    expect(replayed.state.episodeStates.ep1?.starred).toBe(true)
  })

  it("preserves __proto__ episode ID identically across apply, applyOperations, and serialization", () => {
    const defaults = new PlaybackSettings.PlaybackSettings({
      speed: 1,
      skipIntro: Units.Seconds.make(0),
      skipOutro: Units.Seconds.make(0),
      volumeBoost: false
    })
    const initial = State.initial(defaults)
    const starOp = Schema.decodeUnknownSync(Operation.Operation)({
      id: "op-proto-1",
      deviceId: "phone",
      sequence: 1,
      recordedAt: 1000,
      change: { _tag: "SetStar", episodeId: "__proto__", starred: true }
    })
    const unstarOp = Schema.decodeUnknownSync(Operation.Operation)({
      id: "op-proto-2",
      deviceId: "phone",
      sequence: 2,
      recordedAt: 2000,
      change: { _tag: "SetStar", episodeId: "__proto__", starred: false }
    })

    const single = State.apply(initial, starOp.change, { at: starOp.recordedAt })
    const batched = State.applyOperations(initial, [starOp]).state

    expect(Object.hasOwn(single.episodeStates, "__proto__")).toBe(true)
    expect(Object.hasOwn(batched.episodeStates, "__proto__")).toBe(true)
    expect(Object.keys(single.episodeStates)).toEqual(["__proto__"])
    expect(Object.keys(batched.episodeStates)).toEqual(["__proto__"])
    expect(JSON.stringify(Schema.encodeSync(State.State)(batched))).toBe(
      JSON.stringify(Schema.encodeSync(State.State)(single))
    )

    const cleared = State.applyOperations(batched, [unstarOp]).state
    expect(Object.hasOwn(cleared.episodeStates, "__proto__")).toBe(false)
    expect(Object.keys(cleared.episodeStates)).toEqual([])
  })

  it("sorts unsorted stored timelines and edits instead of taking sorted fast paths", () => {
    const ep = Ids.EpisodeId.make("ep-1")
    const unsorted = new Playlist.Playlist({
      id: Playlist.DefaultPlaylistId,
      name: "Default",
      isDefault: true,
      clearOnPlayed: true,
      entries: [],
      cursor: null,
      history: [],
      timeline: [
        new Playlist.TimelinePoint({
          at: Units.EpochMillis.make(300_000),
          episodeId: ep,
          position: Units.Seconds.make(30)
        }),
        new Playlist.TimelinePoint({
          at: Units.EpochMillis.make(100_000),
          episodeId: ep,
          position: Units.Seconds.make(10)
        })
      ],
      edits: [
        new Playlist.PlaylistEdit({
          at: Units.EpochMillis.make(300_000),
          kind: "added",
          episodeId: ep
        }),
        new Playlist.PlaylistEdit({
          at: Units.EpochMillis.make(100_000),
          kind: "moved",
          episodeId: ep
        })
      ]
    })

    const afterPoint = TimelineRules.record(
      unsorted,
      ep,
      Units.Seconds.make(20),
      Units.EpochMillis.make(200_000)
    )
    expect(afterPoint.timeline.map((t) => t.at)).toEqual([100_000, 200_000, 300_000])

    const afterEdit = TimelineRules.recordEdit(
      unsorted,
      "removed",
      ep,
      Units.EpochMillis.make(200_000)
    )
    expect(afterEdit.edits?.map((e) => e.at)).toEqual([100_000, 200_000, 300_000])
  })
})
