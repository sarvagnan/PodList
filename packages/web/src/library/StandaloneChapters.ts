import { Library } from "@podlist/domain"
import { Effect, Schema, Semaphore } from "effect"
import { SqlClient } from "effect/sql"
import { Offline } from "../sync/Transport.ts"
import { desktopPublisher } from "./DesktopPublisher.ts"
import { resolveLocalChapters } from "./DownloadedChapters.ts"

const decode = Schema.decodeUnknownSync(Schema.Array(Library.Chapter))

export const makeStandaloneChapters = (
  readPrefix: (id: string, bytes: number) => Effect.Effect<Uint8Array | null>
) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    const requests = yield* Semaphore.make(1)
    return (id: string) =>
      Effect.gen(function* () {
        const [row] = yield* sql<{
          chapters: string
          chapters_url: string | null
          chapters_fetched_at: number | null
          audio_url: string
        }>`SELECT chapters, chapters_url, chapters_fetched_at, audio_url FROM episode WHERE id = ${id}`
        if (!row) return []
        const cached = yield* Effect.try(() => decode(JSON.parse(row.chapters))).pipe(
          Effect.orElseSucceed(() => [])
        )
        if (row.chapters_fetched_at !== null && cached.length) return cached
        const chaptersUrl = row.chapters_url
        let failed = false
        let probedAudio = false
        let readStored = false
        const publisher = (read: (signal: AbortSignal) => Promise<unknown>) =>
          Effect.tryPromise(async (signal) => decode(await read(signal))).pipe(
            Effect.tapError(() =>
              Effect.sync(() => {
                failed = true
              })
            )
          )
        const chapters = yield* resolveLocalChapters({
          // Chapters kept from an incomplete lookup don't stop it being retried.
          cached: row.chapters_fetched_at === null ? [] : cached,
          preferDownload: chaptersUrl === null,
          readPrefix: (bytes) =>
            readPrefix(id, bytes).pipe(
              Effect.tap((found) =>
                Effect.sync(() => {
                  readStored ||= found !== null
                })
              )
            ),
          remote:
            chaptersUrl && row.chapters_fetched_at === null
              ? publisher((signal) => desktopPublisher.chapters(chaptersUrl, signal))
              : Effect.succeed([]),
          ...(row.chapters_fetched_at !== null
            ? {}
            : {
                audioFallback: publisher((signal) => {
                  probedAudio = true
                  return desktopPublisher.audioChapters(row.audio_url, signal)
                })
              })
        })
        // Chapters kept from an earlier, incomplete lookup stand until one finds others.
        const found = chapters.length ? chapters : cached
        // A network failure stays retryable, until the next play or download; Chapters found
        // despite it are kept meanwhile. Having read the audio, from the publisher or a stored
        // file, an empty answer is final. A refresh can replace either source while a read is
        // in flight.
        // Nothing found because the publisher couldn't be asked is not an answer.
        if (failed && !chapters.length)
          return yield* Effect.fail(new Offline("Could not read Chapters. Try again."))
        if (!failed && !found.length && !probedAudio && !readStored) return found
        const saved = yield* sql<{ id: string }>`UPDATE episode SET
          chapters = ${JSON.stringify(found)}, chapters_fetched_at = ${failed ? null : Date.now()}
          WHERE id = ${id} AND chapters_url IS ${chaptersUrl} AND audio_url = ${row.audio_url}
          RETURNING id`
        return saved.length ? found : []
      }).pipe(
        requests.withPermits(1),
        Effect.mapError(() => new Offline("Could not read Chapters. Try again."))
      )
  })
