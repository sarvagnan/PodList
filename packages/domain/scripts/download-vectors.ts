import { Schema } from "effect"
import { DownloadPlanner, Operation, Protocol, State, Units } from "../src/index.ts"
import { initialState } from "./protocol.ts"

export function buildDownloadVectors() {
  let state = initialState()
  for (const change of [
    { _tag: "CreatePlaylist", playlistId: "gone", name: "Gone", clearOnPlayed: true },
    { _tag: "AddEntry", playlistId: "gone", episodeId: "trash", placement: "last" },
    { _tag: "DeletePlaylist", playlistId: "gone" },
    ...["entry", "played"].map((episodeId) => ({
      _tag: "AddEntry",
      playlistId: "default",
      episodeId,
      placement: "last"
    }))
  ])
    state = State.apply(state, Schema.decodeUnknownSync(Operation.Change)(change), {
      at: Units.EpochMillis.make(1)
    })
  const entries = DownloadPlanner.activeEntries(state)
  function episode(
    id: string,
    published: number,
    flags: { played?: boolean; starred?: boolean } = {}
  ) {
    return {
      id,
      subscriptionId: "s",
      published,
      played: flags.played ?? false,
      starred: flags.starred ?? false
    }
  }
  const episodes = [
    episode("entry", 0),
    episode("old", 49),
    episode("since", 50),
    episode("new", 100),
    episode("played", 150, { played: true }),
    episode("trash", 1),
    episode("star", 1, { starred: true }),
    episode("manual", 1),
    episode("removed", 1)
  ]
  const stored = ["played", "trash", "star", "manual", "removed"].map((episodeId) => ({
    episodeId,
    manual: episodeId === "manual"
  }))
  const facts = episodes.map((e) => ({ ...e, entry: entries.has(e.id) }))
  function check(
    name: string,
    mode: DownloadPlanner.RuleFacts["mode"],
    keepAtMost: number | null = null,
    deviceId = "device"
  ) {
    const rule = { subscriptionId: "s", deviceId, mode, keepAtMost, since: 50 }
    return {
      name,
      rule,
      expected: DownloadPlanner.planDownloads(deviceId === "device" ? [rule] : [], facts, stored)
    }
  }
  const cases = [
    check("Stream cleanup", "never"),
    check("Entries exclude Trash", "onEntry"),
    check("All New capped plus Entries", "allNew", 1),
    check("All New includes activation boundary", "allNew"),
    check("Other Device", "onEntry", null, "another")
  ]
  return {
    protocolVersion: Protocol.version,
    deviceId: "device",
    state: Schema.encodeSync(State.State)(state),
    episodes,
    stored,
    cases
  }
}
