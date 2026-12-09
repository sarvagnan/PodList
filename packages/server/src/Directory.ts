import { createHash } from "node:crypto"
import { feedSizeLimit } from "@podlist/feeds"
import { normalizeAppleDirectoryResults } from "@podlist/feeds/directory"
import {
  Config,
  Context,
  Duration,
  Effect,
  Layer,
  Option,
  Pull,
  Redacted,
  Schema,
  Stream
} from "effect"
import { HttpClient, HttpClientRequest, HttpClientResponse } from "effect/http"
import { parseFeed } from "./FeedParser.ts"

// Finding podcasts to subscribe to (Q38): Podcast Index when the server has an API key,
// iTunes Search otherwise or when Podcast Index fails. Results share one shape. A feed
// address is read directly, with no directory: its result is the podcast it names, or
// none when it isn't a podcast feed.

export interface DirectoryResult {
  readonly title: string
  readonly author: string | null
  readonly feedUrl: string
  readonly artworkUrl: string | null
  readonly source: "podcastindex" | "itunes" | "feed"
}

export const DirectoryConfig = Config.all({
  podcastIndexKey: Config.option(Config.String("PODCASTINDEX_KEY")),
  podcastIndexSecret: Config.option(Config.Redacted("PODCASTINDEX_SECRET")),
  /** The iTunes Search API, or a stand-in with its shape (the demo's fixture host). */
  itunesSearchUrl: Config.String("ITUNES_SEARCH_URL").pipe(
    Config.withDefault("https://itunes.apple.com/search")
  )
})

const userAgent = "PodList/0.1 (self-hosted podcast client)"
const timeout = Duration.seconds(10)
const directorySizeLimit = 2 * 1024 * 1024
const searchCacheTtlMs = 5 * 60_000
const searchCacheMaxEntries = 64

const PodcastIndexResponse = Schema.Struct({
  feeds: Schema.Array(
    Schema.Struct({
      title: Schema.String,
      author: Schema.optionalKey(Schema.NullOr(Schema.String)),
      url: Schema.String,
      artwork: Schema.optionalKey(Schema.NullOr(Schema.String)),
      image: Schema.optionalKey(Schema.NullOr(Schema.String))
    })
  )
})

const ITunesResponse = Schema.Struct({
  results: Schema.Array(
    Schema.Struct({
      collectionName: Schema.optionalKey(Schema.String),
      artistName: Schema.optionalKey(Schema.String),
      feedUrl: Schema.optionalKey(Schema.String),
      artworkUrl600: Schema.optionalKey(Schema.String),
      artworkUrl100: Schema.optionalKey(Schema.String)
    })
  )
})

const nonEmpty = (s: string | null | undefined) =>
  s === undefined || s === null || s === "" ? null : s

const cancelBody = (response: HttpClientResponse.HttpClientResponse) => {
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) void web.value.body?.cancel().catch(() => undefined)
}

const readWebBoundedText = async (
  body: ReadableStream<Uint8Array>,
  limit: number,
  signal: AbortSignal
): Promise<string> => {
  const reader = body.getReader()
  const onAbort = () => {
    void reader.cancel().catch(() => undefined)
  }
  signal.addEventListener("abort", onAbort, { once: true })
  const decoder = new TextDecoder("utf-8")
  const chunks: Array<string> = []
  let size = 0
  let complete = false
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > limit) throw new Error("Response is too large")
      chunks.push(decoder.decode(value, { stream: true }))
    }
    chunks.push(decoder.decode())
    complete = true
    return chunks.join("")
  } finally {
    signal.removeEventListener("abort", onAbort)
    if (!complete) await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
}

const readBoundedText = (
  response: HttpClientResponse.HttpClientResponse,
  limit: number
): Effect.Effect<string, unknown> => {
  const contentLength = Number(response.headers["content-length"])
  if (Number.isFinite(contentLength) && contentLength > limit) {
    cancelBody(response)
    return Effect.fail(new Error("Response is too large"))
  }
  const web = HttpClientResponse.toWeb(response)
  if (Option.isSome(web)) {
    const body = web.value.body
    if (body === null) return Effect.succeed("")
    return Effect.tryPromise((signal) => readWebBoundedText(body, limit, signal))
  }
  return Effect.scoped(
    Effect.gen(function* () {
      const pull = yield* Stream.toPull(response.stream)
      const decoder = new TextDecoder("utf-8")
      const chunks: Array<string> = []
      let size = 0
      for (;;) {
        const batch = yield* Pull.catchDone(pull, () => Effect.succeed(undefined)).pipe(
          Effect.catch((e) =>
            e.reason._tag === "EmptyBodyError" ? Effect.succeed(undefined) : Effect.fail(e)
          )
        )
        if (batch === undefined) break
        for (const chunk of batch) {
          size += chunk.byteLength
          if (size > limit) return yield* Effect.fail(new Error("Response is too large"))
          chunks.push(decoder.decode(chunk, { stream: true }))
        }
      }
      chunks.push(decoder.decode())
      return chunks.join("")
    })
  )
}

interface CachedSearch {
  readonly results: ReadonlyArray<DirectoryResult>
  readonly cachedAt: number
}

export class Directory extends Context.Service<
  Directory,
  { readonly search: (query: string) => Effect.Effect<ReadonlyArray<DirectoryResult>> }
>()("@podlist/server/Directory") {
  static readonly layer = Layer.effect(
    Directory,
    Effect.gen(function* () {
      const http = yield* HttpClient.HttpClient
      const config = yield* DirectoryConfig
      const searchCache = new Map<string, CachedSearch>()

      const getCached = (key: string): ReadonlyArray<DirectoryResult> | undefined => {
        const entry = searchCache.get(key)
        if (entry === undefined) return undefined
        const now = Date.now()
        if (now < entry.cachedAt || now - entry.cachedAt >= searchCacheTtlMs) {
          searchCache.delete(key)
          return undefined
        }
        searchCache.delete(key)
        searchCache.set(key, entry)
        return entry.results
      }

      const putCached = (key: string, results: ReadonlyArray<DirectoryResult>) => {
        searchCache.delete(key)
        if (searchCache.size >= searchCacheMaxEntries) {
          const oldest = searchCache.keys().next().value
          if (oldest !== undefined) searchCache.delete(oldest)
        }
        searchCache.set(key, { results, cachedAt: Date.now() })
      }

      const getJson = <S extends Schema.Top>(
        request: HttpClientRequest.HttpClientRequest,
        schema: S
      ) => {
        const decode = Schema.decodeUnknownEffect(schema as never)
        return http.execute(HttpClientRequest.setHeader(request, "user-agent", userAgent)).pipe(
          Effect.flatMap(HttpClientResponse.filterStatusOk),
          Effect.flatMap((response) => readBoundedText(response, directorySizeLimit)),
          Effect.flatMap((text) => Effect.try(() => JSON.parse(text) as unknown)),
          Effect.flatMap(decode),
          Effect.timeout(timeout)
        ) as Effect.Effect<S["Type"], unknown>
      }

      const podcastIndex = (key: string, secret: Redacted.Redacted<string>, query: string) => {
        const date = String(Math.floor(Date.now() / 1000))
        const authorization = createHash("sha1")
          .update(key + Redacted.value(secret) + date)
          .digest("hex")
        const request = HttpClientRequest.get(
          "https://api.podcastindex.org/api/1.0/search/byterm",
          {
            urlParams: { q: query, max: "30" }
          }
        ).pipe(
          HttpClientRequest.setHeaders({
            "x-auth-key": key,
            "x-auth-date": date,
            authorization
          })
        )
        return getJson(request, PodcastIndexResponse).pipe(
          Effect.map((body) =>
            body.feeds.map((f): DirectoryResult => ({
              title: f.title,
              author: nonEmpty(f.author),
              feedUrl: f.url,
              artworkUrl: nonEmpty(f.artwork) ?? nonEmpty(f.image),
              source: "podcastindex"
            }))
          )
        )
      }

      const itunes = (query: string) =>
        getJson(
          HttpClientRequest.get(config.itunesSearchUrl, {
            urlParams: { media: "podcast", entity: "podcast", limit: "30", term: query }
          }),
          ITunesResponse
        ).pipe(Effect.map((body) => normalizeAppleDirectoryResults(body.results, "server")))

      const feed = (url: string) =>
        http
          .execute(
            HttpClientRequest.get(url).pipe(
              HttpClientRequest.setHeader("user-agent", userAgent),
              HttpClientRequest.setHeader(
                "accept",
                "application/rss+xml, application/xml, text/xml"
              )
            )
          )
          .pipe(
            Effect.flatMap(HttpClientResponse.filterStatusOk),
            Effect.flatMap((response) => readBoundedText(response, feedSizeLimit)),
            Effect.timeout(timeout),
            Effect.flatMap((body) => Effect.try(() => parseFeed(body))),
            Effect.map((parsed): ReadonlyArray<DirectoryResult> => [
              {
                title: parsed.title,
                author: parsed.author,
                feedUrl: url,
                artworkUrl: parsed.artworkUrl,
                source: "feed"
              }
            ])
          )

      const search = (query: string) =>
        Effect.suspend(() => {
          const trimmed = query.trim()
          const isUrl = /^https?:\/\/\S+$/.test(trimmed)
          const cacheKey = isUrl ? trimmed : trimmed.toLowerCase()
          const cached = getCached(cacheKey)
          if (cached !== undefined) return Effect.succeed(cached)

          const fetchResults = isUrl
            ? feed(trimmed)
            : Option.isSome(config.podcastIndexKey) && Option.isSome(config.podcastIndexSecret)
              ? podcastIndex(
                  config.podcastIndexKey.value,
                  config.podcastIndexSecret.value,
                  query
                ).pipe(Effect.catch(() => itunes(query)))
              : itunes(query)

          return fetchResults.pipe(
            Effect.tap((results) => Effect.sync(() => putCached(cacheKey, results))),
            Effect.orElseSucceed((): ReadonlyArray<DirectoryResult> => [])
          )
        })

      return Directory.of({ search })
    })
  )
}
