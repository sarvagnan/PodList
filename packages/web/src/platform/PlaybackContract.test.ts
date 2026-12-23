import { describe, expect, it } from "vitest"
import fixture from "../../../core/tests/fixtures/playback-contract.json"
import { initCoreWasm } from "./CoreWasm.ts"
import {
  createPlaybackContract,
  type PlaybackEffect,
  type PlaybackInput,
  type PlaybackStatus,
  type PrefetchInput
} from "./PlaybackContract.ts"

type Step =
  | {
      readonly at: number
      readonly input: PlaybackInput
      readonly effects: ReadonlyArray<PlaybackEffect>
      /** Only the fields that matter here. Null when nothing is loaded. */
      readonly status?: Partial<PlaybackStatus> | null
    }
  | { readonly at: number; readonly prefetch: PrefetchInput; readonly decision: string }

const cases = fixture.cases as ReadonlyArray<{
  readonly name: string
  readonly steps: ReadonlyArray<Step>
}>

// Also run by `packages/core/tests/playback_contract.rs`.
describe("the playback contract in core.wasm", () => {
  it.each(cases)("$name", async ({ steps }) => {
    const contract = createPlaybackContract(await initCoreWasm())
    for (const [index, step] of steps.entries()) {
      if ("prefetch" in step) {
        expect(contract.prefetch(step.at, step.prefetch), `step ${index}`).toBe(step.decision)
        continue
      }
      const { effects, status } = contract.apply(step.at, step.input)
      expect(effects, `step ${index}`).toEqual(step.effects)
      if (step.status === null) expect(status, `step ${index}`).toBeNull()
      else if (step.status) expect(status, `step ${index}`).toMatchObject(step.status)
    }
    contract.dispose()
  })

  it("keeps contracts apart and refuses one that was disposed", async () => {
    const core = await initCoreWasm()
    const [one, two] = [createPlaybackContract(core), createPlaybackContract(core)]
    const load: PlaybackInput = {
      _tag: "Load",
      episodeId: "a",
      playlistId: "q",
      position: 20,
      speed: 1,
      // What an <audio> element says before it knows.
      duration: Number.NaN,
      playedThreshold: null,
      play: true
    }
    expect(one.apply(Date.now(), load).status).toMatchObject({ position: 20, duration: null })
    expect(two.apply(0, { _tag: "Play" })).toEqual({ effects: [], status: null })
    one.dispose()
    expect(() => one.apply(0, load)).toThrow("Unknown playback handle")
    expect(two.apply(0, load).effects).toHaveLength(1)
    two.dispose()
  })
})
