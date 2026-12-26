import { Library as Domain } from "@podlist/domain"
import {
  type ChapterData,
  fromId3,
  id3TagByteLength,
  initialProbeBytes,
  maxTagBytes
} from "@podlist/feeds/id3"
import {
  Context,
  Data,
  Deferred,
  Duration,
  Effect,
  Layer,
  Option,
  Pull,
  Schema,
  Stream
} from "effect"
import { HttpClient, HttpClientRequest, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"

// Chapters (Q35) are resolved when an Episode is first opened or played rather than for
// a whole Back Catalogue at once. Podcasting 2.0 JSON chapters are preferred; otherwise
// ID3 CHAP frames are read from the start of the MP3 using a two-stage adaptive Range
// probe. The result is stored on the Episode, so clients receive it through catalogue sync.

export { type ChapterData, fromId3, id3TagByteLength, initialProbeBytes } from "@podlist/feeds/id3"

export class EpisodeNotFound extends Data.TaggedError("EpisodeNotFound")<{ readonly id: string }> {}

/** Its audio couldn't be read. */
export class ChaptersUnavailable extends Data.TaggedError("ChaptersUnavailable") {}

const timeout = Duration.seconds(15)
const jsonChaptersSizeLimit = 2 * 1024 * 1024

const JsonChapters = Schema.Struct({
  chapters: Schema.Array(
    Schema.Struct({
      startTime: Schema.Finite,
      title: Schema.optionalKey(Schema.String),
      img: Schema.optionalKey(Schema.String),
      url: Schema.optionalKey(Schema.String),
      toc: Schema.optionalKey(Schema.Boolean)
    })
  )
})

/** Podcasting 2.0 JSON chapters, without the entries marked as hidden (`toc: false`). */
export const fromJsonChapters = (json: typeof JsonChapters.Type): ReadonlyArray<ChapterData> =>
  json.chapters
    .filter((c) => c.toc !== false)
    .map((c) => ({
      start: Math.max(0, c.startTime),
      title: c.title ?? "",
      artworkUrl: c.img ?? null,
      url: c.url ?? null
    }))
    .sort((a, b) => a.start - b.start)

const toDomain = (chapters: ReadonlyArray<ChapterData>) =>
  chapters.map((c) =>
    Schema.decodeUnknownSync(Domain.Chapter)({
      start: c.start,
      title: c.title,
      artwork: c.artworkUrl === null ? null : { url: c.artworkUrl },
      url: c.url
    })
  )

// A length-tracking view grows with the response in place, so a full probe
// never needs a second buffer to join its chunks.
const makePrefix = (limit: number) => {
  const buffer = new ArrayBuffer(0, { maxByteLength: limit })
  const bytes = new Uint8Array(buffer)
  const append = (chunk: Uint8Array) => {
    const offset = bytes.length
    const slice = chunk.subarray(0, limit - offset)
    buffer.resize(offset + slice.length)
    bytes.set(slice, offset)
  }
  return { bytes, append }
}

const readWebPrefix = async (
  body: ReadableStream<Uint8Array>,
  limit: number,
  signal: AbortSignal
): Promise<Uint8Array> => {
  const prefix = makePrefix(limit)
  const reader = body.getReader()
  const onAbort = () => {
    void reader.cancel().catch(() => undefined)
  }
  signal.addEventListener("abort", onAbort, { once: true })
  try {
    while (prefix.bytes.length < limit) {
      const { value, done } = await reader.read()
      if (done) break
      prefix.append(value)
    }
  } finally {
    signal.removeEventListener("abort", onAbort)
    await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
  return prefix.bytes
}

export const readPrefix = (
  response: HttpClientResponse.HttpClientResponse,
  limit: number
): Effect.Effect<Uint8Array, unknown> => {
  if (limit <= 0) {
    const web = HttpClientResponse.toWeb(response)
    if (Option.isSome(web)) void web.value.body?.cancel().catch(() => undefined)
    return Effect.succeed(new Uint8Array(0))
  }
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) {
    const body = web.value.body
    if (body === null) return Effect.succeed(new Uint8Array(0))
    return Effect.tryPromise((signal) => readWebPrefix(body, limit, signal))
  }
  return Effect.scoped(
    Effect.gen(function* () {
      const pull = yield* Stream.toPull(response.stream)
      const prefix = makePrefix(limit)
      while (prefix.bytes.length < limit) {
        const batch = yield* Pull.catchDone(pull, () => Effect.succeed(undefined))
        if (batch === undefined) break
        for (const chunk of batch) {
          prefix.append(chunk)
          if (prefix.bytes.length >= limit) break
        }
      }
      return prefix.bytes
    })
  )
}

const cancelBody = (response: HttpClientResponse.HttpClientResponse) => {
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) void web.value.body?.cancel().catch(() => undefined)
}

const readBoundedJsonText = (
  response: HttpClientResponse.HttpClientResponse,
  limit: number
): Effect.Effect<string, unknown> => {
  const contentLength = Number(response.headers["content-length"])
  if (Number.isFinite(contentLength) && contentLength > limit) {
    cancelBody(response)
    return Effect.fail(new Error("Chapters response is too large"))
  }
  return readPrefix(response, limit + 1).pipe(
    Effect.flatMap((bytes) =>
      bytes.byteLength > limit
        ? Effect.fail(new Error("Chapters response is too large"))
        : Effect.succeed(new TextDecoder().decode(bytes))
    )
  )
}

export class Chapters extends Context.Service<
  Chapters,
  {
    /** The Episode's Chapters, fetched and stored on first request. */
    readonly forEpisode: (
      episodeId: string
    ) => Effect.Effect<ReadonlyArray<Domain.Chapter>, EpisodeNotFound | ChaptersUnavailable>
  }
>()("@podlist/server/Chapters") {
  static readonly layer = Layer.effect(
    Chapters,
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const http = yield* HttpClient.HttpClient
      const scope = yield* Effect.scope
      const inFlight = new Map<
        string,
        Deferred.Deferred<ReadonlyArray<Domain.Chapter>, EpisodeNotFound | ChaptersUnavailable>
      >()

      const decodeJsonChapters = Schema.decodeUnknownEffect(JsonChapters)

      const fetchJson = (url: string) =>
        http.execute(HttpClientRequest.get(url)).pipe(
          Effect.flatMap(HttpClientResponse.filterStatusOk),
          Effect.flatMap((response) => readBoundedJsonText(response, jsonChaptersSizeLimit)),
          Effect.flatMap((text) => Effect.try(() => JSON.parse(text) as unknown)),
          Effect.flatMap(decodeJsonChapters),
          Effect.map(fromJsonChapters),
          Effect.timeout(timeout)
        )

      const fetchId3 = (audioUrl: string) =>
        Effect.gen(function* () {
          const stage1Response = yield* http.execute(
            HttpClientRequest.get(audioUrl).pipe(
              HttpClientRequest.setHeader("range", `bytes=0-${initialProbeBytes - 1}`)
            )
          )
          if (stage1Response.status < 200 || stage1Response.status >= 300) {
            cancelBody(stage1Response)
            return null
          }
          const stage1 = yield* readPrefix(stage1Response, initialProbeBytes)
          const tagLength = id3TagByteLength(stage1)
          if (tagLength === null || tagLength <= stage1.length || ((stage1[5] ?? 0) & 0xc0) !== 0) {
            return fromId3(stage1)
          }
          if (stage1.length < initialProbeBytes) return null

          // Part of a tag must never pass for all of its chapters.
          if (tagLength > maxTagBytes) return null
          const targetLength = tagLength
          const stage2Response = yield* http.execute(
            HttpClientRequest.get(audioUrl).pipe(
              HttpClientRequest.setHeader("range", `bytes=${stage1.length}-${targetLength - 1}`)
            )
          )
          if (stage2Response.status < 200 || stage2Response.status >= 300) {
            cancelBody(stage2Response)
            return null
          }
          if (stage2Response.status === 206) {
            const rest = yield* readPrefix(stage2Response, targetLength - stage1.length)
            if (stage1.length + rest.length < targetLength) return null
            const combined = new Uint8Array(targetLength)
            combined.set(stage1, 0)
            combined.set(rest, stage1.length)
            return fromId3(combined)
          }
          // Server ignored Range on Stage 2 and returned 200 OK from byte 0.
          const full = yield* readPrefix(stage2Response, targetLength)
          return full.length === targetLength ? fromId3(full) : null
        }).pipe(Effect.timeout(timeout))

      const resolveEpisode = (episodeId: string) =>
        Effect.gen(function* () {
          const [row] = yield* sql<{
            audio_url: string
            audio_updated_at: number | null
            chapters: string
            chapters_url: string | null
            chapters_fetched_at: number | null
          }>`SELECT audio_url, audio_updated_at, chapters, chapters_url, chapters_fetched_at
            FROM episode WHERE id = ${episodeId}`.pipe(Effect.orDie)
          if (row === undefined) return yield* new EpisodeNotFound({ id: episodeId })
          if (row.chapters_fetched_at !== null) {
            return Schema.decodeUnknownSync(Schema.Array(Domain.Chapter))(JSON.parse(row.chapters))
          }
          const fromJson =
            row.chapters_url === null
              ? Effect.succeed<ReadonlyArray<ChapterData>>([])
              : fetchJson(row.chapters_url).pipe(Effect.orElseSucceed(() => []))
          const found = yield* fromJson.pipe(
            Effect.flatMap((chapters) =>
              chapters.length > 0
                ? Effect.succeed(chapters)
                : fetchId3(row.audio_url).pipe(Effect.orElseSucceed(() => null))
            )
          )
          // An empty list would say that there are none, and clients keep that.
          if (found === null) return yield* new ChaptersUnavailable()
          const chapters = toDomain(found)
          yield* sql`UPDATE episode SET
              chapters = ${JSON.stringify(Schema.encodeSync(Schema.Array(Domain.Chapter))(chapters))},
              chapters_fetched_at = ${Date.now()}
            WHERE id = ${episodeId} AND audio_url = ${row.audio_url}
              AND chapters_url IS ${row.chapters_url} AND audio_updated_at IS ${row.audio_updated_at}`.pipe(
            Effect.orDie
          )
          return chapters
        })

      const forEpisode = (episodeId: string) =>
        Effect.uninterruptibleMask((restore) =>
          Effect.gen(function* () {
            const existing = inFlight.get(episodeId)
            if (existing !== undefined) return yield* restore(Deferred.await(existing))
            const deferred = Deferred.makeUnsafe<
              ReadonlyArray<Domain.Chapter>,
              EpisodeNotFound | ChaptersUnavailable
            >()
            inFlight.set(episodeId, deferred)
            // The chapter service owns the probe. Interrupting any one request only stops its wait.
            yield* resolveEpisode(episodeId).pipe(
              Effect.onExit((exit) => {
                inFlight.delete(episodeId)
                return Deferred.done(deferred, exit)
              }),
              Effect.forkIn(scope, { uninterruptible: false })
            )
            return yield* restore(Deferred.await(deferred))
          })
        )

      return Chapters.of({ forEpisode })
    })
  )
}
