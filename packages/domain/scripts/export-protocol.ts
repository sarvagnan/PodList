// Regenerates the language-neutral client contract and its operation coverage table.
// Run with: pnpm --filter @podlist/domain protocol

import { readFileSync, writeFileSync } from "node:fs"
import { openApiDocument } from "../../api/src/OpenApi.ts"
import { buildArtworkVectors } from "./artwork-vectors.ts"
import { operationCoverage } from "./coverage.ts"
import { buildDeviceVectors } from "./device-vectors.ts"
import { buildDirectoryVectors } from "./directory-search-vectors.ts"
import { buildDownloadVectors } from "./download-vectors.ts"
import { buildIdentityVectors } from "./episode-identity-vectors.ts"
import { Protocol } from "../src/index.ts"
import { buildPollingVectors } from "./feed-polling-vectors.ts"
import { buildFeedVectors } from "./feed-vectors.ts"
import { buildId3Vectors } from "./id3-chapters-vectors.ts"
import { buildListeningVectors } from "./listening-vectors.ts"
import { buildMigrationVectors } from "./migration-vectors.ts"
import { buildOpmlVectors } from "./opml-vectors.ts"
import { buildPlayChoicesVectors } from "./play-choices-vectors.ts"
import { buildPlaylistPlayVectors, buildPlayVectors } from "./play-placement-vectors.ts"
import { buildPlaybackVectors } from "./playback-vectors.ts"
import { buildPlayingDeviceVectors } from "./playing-device-vectors.ts"
import { buildVectors, operationJsonSchema } from "./protocol.ts"
import { buildServerVectors } from "./server-vectors.ts"
import { sharedRuleCoverage } from "./shared-rules.ts"
import { buildStatsVectors } from "./stats-vectors.ts"
import {
  compatibilityVectors,
  dutiesVersion,
  kotlinProtocol,
  nativeVersion,
  swiftProtocol,
  versionTable
} from "./sync-compatibility.ts"
import { buildSyncEngineVectors } from "./sync-engine-vectors.ts"
import { buildViewVectors } from "./view-vectors.ts"

const root = new URL("../protocol/", import.meta.url)
writeFileSync(
  new URL("operation.schema.json", root),
  `${JSON.stringify(operationJsonSchema(), null, 2)}\n`
)
for (const vector of buildVectors()) {
  writeFileSync(
    new URL(`vectors/${vector.name}.json`, root),
    `${JSON.stringify(vector, null, 2)}\n`
  )
}

for (const [file, value] of Object.entries({
  "sync-compatibility.json": compatibilityVectors(),
  "sync-engine.json": buildSyncEngineVectors(),
  "downloads.json": buildDownloadVectors(),
  "play-placement.json": buildPlayVectors(),
  "playlist-play.json": buildPlaylistPlayVectors(),
  "play-choices.json": buildPlayChoicesVectors(),
  "playing-device.json": buildPlayingDeviceVectors(),
  "playback-sessions.json": buildPlaybackVectors(),
  "migrations.json": buildMigrationVectors(),
  "listening-stats.json": buildStatsVectors(),
  "opml.json": buildOpmlVectors(),
  "episode-identity.json": buildIdentityVectors(),
  "feed-polling.json": buildPollingVectors(),
  "id3-chapters.json": buildId3Vectors(),
  "directory-search.json": buildDirectoryVectors(),
  "artwork.json": buildArtworkVectors(),
  "devices.json": buildDeviceVectors(),
  "openapi.json": openApiDocument(),
  "views.json": buildViewVectors(),
  "listening.json": buildListeningVectors(),
  "server.json": buildServerVectors(),
  "feeds.json": buildFeedVectors()
})) {
  writeFileSync(new URL(file, root), `${JSON.stringify(value, null, 2)}\n`)
}

writeFileSync(
  new URL("../../../docs/protocol/shared-rule-coverage.md", import.meta.url),
  sharedRuleCoverage()
)
writeFileSync(
  new URL("../../../docs/protocol/operation-coverage.md", import.meta.url),
  operationCoverage()
)
writeFileSync(
  new URL("../../../apps/apple/Sources/PodListDomain/SyncProtocol.swift", import.meta.url),
  swiftProtocol()
)
writeFileSync(
  new URL(
    "../../../apps/android/domain/src/main/kotlin/app/podlist/domain/SyncProtocol.kt",
    import.meta.url
  ),
  kotlinProtocol()
)
// Docs use the same frozen version table as the server and native clients.
const duties = new URL("../../../docs/protocol/client-duties.md", import.meta.url)
writeFileSync(
  duties,
  readFileSync(duties, "utf8").replace(
    /<!-- BEGIN GENERATED CLIENT VERSION -->.*?<!-- END GENERATED CLIENT VERSION -->/,
    dutiesVersion()
  )
)
const spec = new URL("../../../docs/protocol/README.md", import.meta.url)
writeFileSync(
  spec,
  readFileSync(spec, "utf8").replace(
    /<!-- BEGIN GENERATED SYNC VERSIONS -->[\s\S]*?<!-- END GENERATED SYNC VERSIONS -->/,
    versionTable()
  )
)
// The Apple bundle's copy follows the version the native clients implement.
if (nativeVersion === Protocol.version)
  writeFileSync(
    new URL(
      "../../../apps/apple/Sources/PodListDomain/Resources/operation.schema.json",
      import.meta.url
    ),
    `${JSON.stringify(operationJsonSchema(), null, 2)}\n`
  )
console.log("protocol exported")
