import { readdirSync, readFileSync } from "node:fs"
import { describe, expect, it } from "@effect/vitest"
import { Schema } from "effect"
import { buildArtworkVectors } from "../scripts/artwork-vectors.ts"
import { operationCoverage } from "../scripts/coverage.ts"
import { buildDeviceVectors } from "../scripts/device-vectors.ts"
import { buildDirectoryVectors } from "../scripts/directory-search-vectors.ts"
import { buildDownloadVectors } from "../scripts/download-vectors.ts"
import { buildIdentityVectors } from "../scripts/episode-identity-vectors.ts"
import { buildPollingVectors } from "../scripts/feed-polling-vectors.ts"
import { buildId3Vectors } from "../scripts/id3-chapters-vectors.ts"
import { buildMigrationVectors } from "../scripts/migration-vectors.ts"
import { buildOpmlVectors } from "../scripts/opml-vectors.ts"
import { buildPlayChoicesVectors } from "../scripts/play-choices-vectors.ts"
import { buildPlaylistPlayVectors, buildPlayVectors } from "../scripts/play-placement-vectors.ts"
import { buildPlaybackVectors } from "../scripts/playback-vectors.ts"
import { buildPlayingDeviceVectors } from "../scripts/playing-device-vectors.ts"
import { buildVectors, operationJsonSchema } from "../scripts/protocol.ts"
import { sharedRuleCoverage } from "../scripts/shared-rules.ts"
import { buildStatsVectors } from "../scripts/stats-vectors.ts"
import {
  compatibilityVectors,
  dutiesVersion,
  kotlinProtocol,
  swiftProtocol,
  versionTable
} from "../scripts/sync-compatibility.ts"
import { buildSyncEngineVectors } from "../scripts/sync-engine-vectors.ts"
import { Device, Operation, PlayChoices, Protocol, State } from "../src/index.ts"

const protocolDir = new URL("../protocol/", import.meta.url)
const read = (path: string) => JSON.parse(readFileSync(new URL(path, protocolDir), "utf8"))
const files = readdirSync(new URL("vectors/", protocolDir)).filter((f) => f.endsWith(".json"))

describe("Sync protocol conformance vectors (ADR 0007)", () => {
  it.each(files)("%s replays to its expected State", (file) => {
    const vector = read(`vectors/${file}`)
    const initial = Schema.decodeUnknownSync(State.State)(vector.initial)
    const operations = vector.operations.map((o: unknown) =>
      Schema.decodeUnknownSync(Operation.Operation)(o)
    )
    const result = State.applyOperations(initial, operations).state
    expect(Schema.encodeSync(State.State)(result)).toEqual(vector.expected)
    if (vector.checkpoints) {
      expect(vector.checkpoints).toHaveLength(operations.length)
      for (let index = 0; index < operations.length; index++) {
        expect(
          Schema.encodeSync(State.State)(
            State.applyOperations(initial, operations.slice(0, index + 1)).state
          )
        ).toEqual(vector.checkpoints[index])
      }
    }
  })

  it("committed vectors and JSON Schema match the code (run `pnpm --filter @podlist/domain protocol`)", () => {
    expect(
      readFileSync(new URL("../../../docs/protocol/operation-coverage.md", import.meta.url), "utf8")
    ).toBe(operationCoverage())
    expect(read("operation.schema.json")).toEqual(operationJsonSchema())
    const generated = buildVectors()
    expect(files.sort()).toEqual(generated.map((v) => `${v.name}.json`).sort())
    for (const vector of generated) expect(read(`vectors/${vector.name}.json`)).toEqual(vector)
  })

  it("every Operation.Change variant has a committed replay vector", () => {
    // Read the schema members, not a second hand-maintained list of change names.
    const kinds = Operation.Change.members.map((member) => {
      const ast = member.fields._tag.ast
      if (ast._tag !== "Literal") throw new Error("Expected literal discriminator")
      return ast.literal
    })
    const covered = new Set(
      files.flatMap((file) =>
        read(`vectors/${file}`).operations.map((o: { change: { _tag: string } }) => o.change._tag)
      )
    )
    expect(kinds.filter((kind) => !covered.has(kind))).toEqual([])
  })
})

it("Device registration vectors cover every kind and round-trip", () => {
  const vectors = read("devices.json")
  expect(vectors).toEqual(buildDeviceVectors())
  for (const device of vectors.devices) {
    expect(
      Schema.encodeSync(Device.Device)(Schema.decodeUnknownSync(Device.Device)(device))
    ).toEqual(device)
  }
})

it("version boundaries, native constants, docs and compatibility vectors share one source", () => {
  expect([...Protocol.supportedOperations].sort()).toEqual(Protocol.schemaOperations().sort())
  expect(Protocol.minimumVersion("PurgePlaylist")).toBe(5)
  expect(read("sync-compatibility.json")).toEqual(compatibilityVectors())
  for (const scenario of compatibilityVectors().cases) {
    const minimum = Protocol.requiredVersion(scenario.operations)
    expect(minimum).toBe(scenario.minimumProtocolVersion)
    expect((scenario.clientVersion ?? Protocol.legacyVersion) >= minimum).toBe(scenario.allowed)
  }
  const source = (path: string) => readFileSync(new URL(path, import.meta.url), "utf8")
  expect(source("../../../apps/apple/Sources/PodListDomain/SyncProtocol.swift")).toBe(
    swiftProtocol()
  )
  expect(
    source("../../../apps/android/domain/src/main/kotlin/app/podlist/domain/SyncProtocol.kt")
  ).toBe(kotlinProtocol())
  expect(source("../../../docs/protocol/client-duties.md")).toContain(dutiesVersion())
  expect(source("../../../docs/protocol/README.md")).toContain(versionTable())
})

it("audits shared rule fixtures and their coverage table", () => {
  expect(
    readFileSync(new URL("../../../docs/protocol/shared-rule-coverage.md", import.meta.url), "utf8")
  ).toBe(sharedRuleCoverage())
})

it("sync-engine.json matches the reference", () => {
  expect(read("sync-engine.json")).toEqual(JSON.parse(JSON.stringify(buildSyncEngineVectors())))
})

it("downloads.json matches the reference", () => {
  expect(read("downloads.json")).toEqual(JSON.parse(JSON.stringify(buildDownloadVectors())))
})

it("playback-sessions.json matches the reference", () => {
  expect(read("playback-sessions.json")).toEqual(JSON.parse(JSON.stringify(buildPlaybackVectors())))
})

it("migrations.json matches the reference", () => {
  expect(read("migrations.json")).toEqual(JSON.parse(JSON.stringify(buildMigrationVectors())))
})

it("listening-stats.json matches the reference", () => {
  expect(read("listening-stats.json")).toEqual(JSON.parse(JSON.stringify(buildStatsVectors())))
})

it("artwork.json matches the reference", () => {
  expect(read("artwork.json")).toEqual(JSON.parse(JSON.stringify(buildArtworkVectors())))
})

it("play-placement.json matches the reference", () => {
  expect(read("play-placement.json")).toEqual(JSON.parse(JSON.stringify(buildPlayVectors())))
})

it("playlist-play.json matches the reference", () => {
  expect(read("playlist-play.json")).toEqual(JSON.parse(JSON.stringify(buildPlaylistPlayVectors())))
})

it("play-choices.json matches the reference and the rule", () => {
  const vectors = buildPlayChoicesVectors()
  expect(read("play-choices.json")).toEqual(JSON.parse(JSON.stringify(vectors)))
  for (const { name, shared, own, expected } of vectors.cases) {
    const { now, ...settled } = expected
    expect(PlayChoices.settle(shared ?? undefined, own), name).toEqual(settled)
    expect(PlayChoices.resolve(shared ?? undefined, own), name).toEqual(now)
  }
})

it("playing-device.json matches the reference", () => {
  expect(read("playing-device.json")).toEqual(buildPlayingDeviceVectors())
})

it("opml.json matches the reference", () => {
  expect(read("opml.json")).toEqual(buildOpmlVectors())
})

it("episode-identity.json matches the reference", () => {
  expect(read("episode-identity.json")).toEqual(JSON.parse(JSON.stringify(buildIdentityVectors())))
})

it("feed-polling.json matches the reference", () => {
  expect(read("feed-polling.json")).toEqual(JSON.parse(JSON.stringify(buildPollingVectors())))
})

it("id3-chapters.json matches the reference", () => {
  expect(read("id3-chapters.json")).toEqual(JSON.parse(JSON.stringify(buildId3Vectors())))
})

it("directory-search.json matches the reference", () => {
  expect(read("directory-search.json")).toEqual(JSON.parse(JSON.stringify(buildDirectoryVectors())))
})
