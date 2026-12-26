import { Device, DownloadPlanner, State } from "../src/index.ts"
import { Schema } from "effect"
import { expect, it } from "vitest"
import fixture from "../protocol/downloads.json" with { type: "json" }

it.each(fixture.cases)("$name", ({ rule, expected }) => {
  const entries = DownloadPlanner.activeEntries(
    Schema.decodeUnknownSync(State.State)(fixture.state)
  )
  const decoded = Schema.decodeUnknownSync(Device.DownloadRule)(rule)
  const rules =
    decoded.deviceId === fixture.deviceId ? [{ ...decoded, since: decoded.since ?? 0 }] : []
  expect(
    DownloadPlanner.planDownloads(
      rules,
      fixture.episodes.map((e) => ({ ...e, entry: entries.has(e.id) })),
      fixture.stored
    )
  ).toEqual(expected)
})
