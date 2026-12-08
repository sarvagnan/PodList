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
    return (id: string, options?: { readonly landed?: boolean }) =>
      Effect.gen(function* () {
        const [row] = yield* sql<{
          chapters: string
          chapters_url: string | null
          chapters_fetched_at: number | null
          audio_url: string
          audio_updated_at: number | null
        }>`SELECT chapters, chapters_url, chapters_fetched_at, audio_url, audio_updated_at
          FROM episode WHERE id = ${id}`
        if (!row) return []
        const cached = yield* Effect.try(() => decode(JSON.parse(row.chapters))).pipe(
          Effect.orElseSucceed(() => [])
        )
        // A complete lookup's answer is final, a definite "none" included: it read the audio,
        // from the publisher or a stored file, or the publisher's JSON. A refresh that replaces
        // either source clears chapters_fetched_at.
        if (row.chapters_fetched_at !== null) {
          // Except that a landed file answers for the audio it holds: a publisher can re-upload
          // at the same address with Chapters, which a refresh can't see. A saved "none" is
          // read again from the file alone, never the network.
          if (!options?.landed || cached.length) return cached
          const fromFile = yield* resolveLocalChapters({
            cached: [],
            preferDownload: true,
            readPrefix: (bytes) => readPrefix(id, bytes),
            remote: Effect.succeed([])
          })
          if (!fromFile.length) return cached
          const saved = yield* sql<{ id: string }>`UPDATE episode SET
            chapters = ${JSON.stringify(fromFile)}, chapters_fetched_at = ${Date.now()}
            WHERE id = ${id} AND chapters_url IS ${row.chapters_url} AND audio_url = ${row.audio_url}
              AND audio_updated_at IS ${row.audio_updated_at}
            RETURNING id`
          return saved.length ? fromFile : cached
        }
        const chaptersUrl = row.chapters_url
        let failed = false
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
          cached: [],
          preferDownload: chaptersUrl === null,
          readPrefix: (bytes) => readPrefix(id, bytes),
          remote: chaptersUrl
            ? publisher((signal) => desktopPublisher.chapters(chaptersUrl, signal))
            : Effect.succeed([]),
          audioFallback: publisher((signal) =>
            desktopPublisher.audioChapters(row.audio_url, signal)
          )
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
        const saved = yield* sql<{ id: string }>`UPDATE episode SET
          chapters = ${JSON.stringify(found)}, chapters_fetched_at = ${failed ? null : Date.now()}
          WHERE id = ${id} AND chapters_url IS ${chaptersUrl} AND audio_url = ${row.audio_url}
            AND audio_updated_at IS ${row.audio_updated_at}
          RETURNING id`
        return saved.length ? found : []
      }).pipe(
        requests.withPermits(1),
        Effect.mapError(() => new Offline("Could not read Chapters. Try again."))
      )
  })
