import { Operation, PlaybackSettings, State, Units } from "@podlist/domain"
import { Effect, Layer, Schema } from "effect"
import { AsyncResult, Atom, AtomRegistry } from "effect/reactivity"
import { expect, it, vi } from "vitest"
import { DataLayer } from "../data/DataLayer.ts"
import { testDataLayer } from "../playback/testData.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})
const stateAtom = Atom.make(AsyncResult.success(State.initial(defaults)))
const reads = vi.fn((ids: ReadonlyArray<string>) =>
  Effect.succeed({ podcasts: new Map<string, string>(), episodes: new Set(ids) })
)
const runtime = Atom.runtime(
  Layer.effect(
    DataLayer,
    Effect.map(DataLayer, (data) => ({ ...data, statsCatalogue: reads }))
  ).pipe(Layer.provide(testDataLayer({ defaults, chapters: () => Effect.succeed([]) })))
)
vi.mock("./runtime.ts", () => ({ runtime, stateAtom }))

it("refreshes stats for optimistic and remote Played membership, ignoring unrelated edits", async () => {
  const { statsCatalogueAtom } = await import("./data.ts")
  const registry = AtomRegistry.make()
  const release = registry.mount(statsCatalogueAtom)
  try {
    let state = State.initial(defaults)
    const apply = (input: unknown) => {
      state = State.apply(state, Schema.decodeUnknownSync(Operation.Change)(input), {
        at: Units.EpochMillis.make(1000)
      })
      registry.set(stateAtom, AsyncResult.success(state))
      registry.get(statsCatalogueAtom)
    }
    await vi.waitFor(() => expect(reads).toHaveBeenCalledWith([]))
    apply({
      _tag: "MarkPlayed",
      episodeId: "local",
      source: { _tag: "Playback", playlistId: "default" }
    })
    expect(reads).toHaveBeenLastCalledWith(["local"])
    apply({ _tag: "SetStar", episodeId: "other", starred: true })
    apply({ _tag: "MarkPlayed", episodeId: "local", source: { _tag: "User" } })
    expect(reads).toHaveBeenCalledTimes(2)
    apply({
      _tag: "MarkPlayed",
      episodeId: "remote",
      source: { _tag: "Playback", playlistId: "default" }
    })
    expect(reads).toHaveBeenLastCalledWith(["local", "remote"])
    apply({ _tag: "MarkUnplayed", episodeId: "local" })
    expect(reads).toHaveBeenLastCalledWith(["remote"])
  } finally {
    release()
    registry.dispose()
  }
})
