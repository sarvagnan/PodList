import { Library } from "@podlist/domain"
import { fromId3, id3ProbeBytes } from "@podlist/feeds/id3"
import { Effect, Schema } from "effect"
import { getCoreWasm } from "../platform/CoreWasm.ts"

const decode = Schema.decodeUnknownSync(Library.Chapter)

export function resolveLocalChapters<E>(options: {
  readonly cached: ReadonlyArray<Library.Chapter>
  readonly preferDownload: boolean
  readonly readPrefix: (bytes: number) => Effect.Effect<Uint8Array | null>
  readonly audioFallback?: Effect.Effect<ReadonlyArray<Library.Chapter>, E>
  readonly remote: Effect.Effect<ReadonlyArray<Library.Chapter>, E>
}) {
  return Effect.gen(function* () {
    if (options.cached.length) return options.cached
    let stored = false
    const downloaded = Effect.map(options.readPrefix(id3ProbeBytes), (bytes) => {
      if (bytes === null) return []
      stored = true
      const parsed = getCoreWasm()?.parseId3Chapters(bytes) ?? fromId3(bytes)
      return parsed.map(({ start, title }) => decode({ start, title, artwork: null, url: null }))
    })
    const remote = options.remote.pipe(Effect.orElseSucceed(() => []))
    // Prefer publisher JSON where the feed explicitly declares it. Otherwise a complete
    // local copy can answer immediately, including for a device that has gone offline.
    const [first, fallback] = options.preferDownload ? [downloaded, remote] : [remote, downloaded]
    const found = yield* first
    if (found.length) return found
    const alternative = yield* fallback
    // A stored file already answered for the audio: reading the publisher's copy would
    // fetch the same bytes again.
    if (alternative.length || stored || !options.audioFallback) return alternative
    return yield* options.audioFallback.pipe(Effect.orElseSucceed(() => []))
  })
}
