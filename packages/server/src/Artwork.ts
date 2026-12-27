import { createHash } from "node:crypto"
import { mkdir, readFile, rename, stat, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { Media as MediaContract } from "@podlist/api"
import { normalizeAppleDirectoryResults } from "@podlist/feeds/directory"
import { Config, Effect } from "effect"
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import sharp from "sharp"
import { matchesIfNoneMatch } from "./ConditionalGet.ts"
import { Upstream } from "./Media.ts"

// Podcast, Episode and Chapter images, resized and served from the app's own origin.
// Feed artwork is often 3000 px and sometimes plain http (blocked on an https page);
// the app asks for the size it draws at and gets a small AVIF or WebP it can cache offline.
// Only images named in the catalogue are fetched, so this is not an open proxy.

/** The sizes served; a request is rounded up to the next one. */
export const sizes = [64, 96, 128, 192, 256, 384, 512] as const
export const largestDownload = 25 * 1024 * 1024
const userAgent = "PodList/0.1 (self-hosted podcast client)"
const upstreamAccept = "image/avif,image/webp,image/*,*/*;q=0.8"
// A feed can change an image in place, so cache for a week with stale-while-revalidate.
const artworkCacheControl = "public, max-age=604800, stale-while-revalidate=2592000"

/** How long an image the publisher failed to serve is answered from that failure, rather
 * than asked for again: a broken image is not refetched on every request. A feed that fixes
 * it usually names a new URL, which is fetched at once. */
export const failureRetryMillis = 24 * 60 * 60 * 1000

type ArtworkFormat = "avif" | "webp"

interface CachedEtag {
  readonly size: bigint
  readonly mtimeNs: bigint
  readonly etag: string
}

const maxCachedEtags = 2048

const sizeFor = (requested: number) => sizes.find((s) => s >= requested) ?? 512

/** Returns true when Accept explicitly negotiates image/avif with q > 0. */
export const acceptsAvif = (header: string | undefined): boolean => {
  if (!header) return false
  for (const part of header.split(",")) {
    const segments = part.split(";")
    const mediaType = segments[0]?.trim().toLowerCase()
    if (mediaType !== "image/avif") continue
    let quality = 1
    for (let i = 1; i < segments.length; i++) {
      const param = segments[i]?.trim()
      if (!param) continue
      const eq = param.indexOf("=")
      if (eq === -1) continue
      if (param.slice(0, eq).trim().toLowerCase() === "q") {
        const parsed = Number(param.slice(eq + 1).trim())
        if (Number.isFinite(parsed)) quality = parsed
      }
    }
    return quality > 0
  }
  return false
}

const etagFor = (bytes: Uint8Array, format: ArtworkFormat): string =>
  `"${createHash("sha256").update(bytes).digest("hex").slice(0, 16)}-${format}"`

const imageResponse = (
  bytes: Uint8Array,
  format: ArtworkFormat,
  etag: string,
  ifNoneMatch: string | undefined
) => {
  if (matchesIfNoneMatch(ifNoneMatch, etag)) {
    return HttpServerResponse.empty({
      status: 304,
      headers: {
        etag,
        "cache-control": artworkCacheControl,
        vary: "Accept"
      }
    })
  }
  return HttpServerResponse.uint8Array(bytes, {
    contentType: format === "avif" ? "image/avif" : "image/webp",
    headers: {
      etag,
      "cache-control": artworkCacheControl,
      vary: "Accept"
    }
  })
}

class ImageTooLargeError extends Error {
  constructor() {
    super("image too large")
  }
}

const canonicalFeedUrl = (raw: string): string => {
  try {
    const parsed = new URL(raw.trim())
    const path = parsed.pathname.replace(/\/+$/, "")
    return `${parsed.hostname.toLowerCase()}${parsed.port ? `:${parsed.port}` : ""}${path}${parsed.search}`
  } catch {
    return raw.trim().toLowerCase().replace(/\/+$/, "")
  }
}

const isAppleArtworkCdn = (raw: string): boolean => {
  try {
    const parsed = new URL(raw)
    const host = parsed.hostname.toLowerCase()
    return (
      (parsed.protocol === "https:" || parsed.protocol === "http:") &&
      (host === "mzstatic.com" || host.endsWith(".mzstatic.com"))
    )
  } catch {
    return false
  }
}

const failedMarkerSuffix = "failed-v2"

const readBounded = async (
  response: Response,
  limit: number,
  controller: AbortController
): Promise<Buffer> => {
  if (response.body === null) return Buffer.alloc(0)
  const reader = response.body.getReader()
  const chunks: Array<Uint8Array> = []
  let total = 0
  try {
    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      total += value.byteLength
      if (total > limit) {
        controller.abort()
        await reader.cancel().catch(() => undefined)
        throw new ImageTooLargeError()
      }
      chunks.push(value)
    }
  } finally {
    reader.releaseLock()
  }
  return Buffer.concat(chunks, total)
}

export const ArtworkRoute = (cacheDir: string) =>
  HttpRouter.use((router) =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const upstream = yield* Upstream
      const itunesSearchUrl = yield* Config.String("ITUNES_SEARCH_URL").pipe(
        Config.withDefault("https://itunes.apple.com/search")
      )
      yield* Effect.promise(() => mkdir(cacheDir, { recursive: true }))

      const etagCache = new Map<string, CachedEtag>()
      const rememberEtag = (file: string, entry: CachedEtag) => {
        if (etagCache.size >= maxCachedEtags && !etagCache.has(file)) {
          const oldest = etagCache.keys().next().value
          if (oldest !== undefined) etagCache.delete(oldest)
        }
        etagCache.set(file, entry)
      }

      const inCatalogue = (url: string) =>
        sql<{ found: number }>`
          SELECT 1 AS found FROM subscription WHERE artwork_url = ${url}
          UNION ALL SELECT 1 FROM episode WHERE artwork_url = ${url}
          UNION ALL SELECT 1 FROM episode WHERE chapters <> '[]' AND instr(chapters, ${JSON.stringify(url)}) > 0
          LIMIT 1`.pipe(
          Effect.map((rows) => rows.length > 0),
          Effect.orDie
        )

      const subscriptionForArtwork = (url: string) =>
        sql<{ title: string; feed_url: string }>`
          SELECT title, feed_url FROM subscription WHERE artwork_url = ${url} LIMIT 1`.pipe(
          Effect.map((rows) => rows[0] ?? null),
          Effect.orDie
        )

      const fileFor = (url: string, suffix: string) =>
        join(cacheDir, `${createHash("sha256").update(url).digest("hex").slice(0, 32)}-${suffix}`)

      let partSeq = 0
      // Write then rename, so a concurrent reader never sees half a file.
      const save = async (file: string, bytes: Uint8Array) => {
        const partial = `${file}.${process.pid}.${++partSeq}.part`
        await writeFile(partial, bytes)
        await rename(partial, file)
      }

      const fetchImageBytes = async (
        targetUrl: string
      ): Promise<{ readonly bytes: Buffer; readonly answered: true }> => {
        const controller = new AbortController()
        const response = await upstream(
          new Request(targetUrl, {
            headers: {
              "user-agent": userAgent,
              accept: upstreamAccept
            },
            redirect: "follow",
            signal: controller.signal
          })
        )
        const declaredLength = Number(response.headers.get("content-length") ?? 0)
        if (!response.ok || (Number.isFinite(declaredLength) && declaredLength > largestDownload)) {
          controller.abort()
          const error = new Error(response.ok ? "image too large" : `upstream ${response.status}`)
          ;(error as { answered?: boolean }).answered = true
          throw error
        }
        const body = await readBounded(response, largestDownload, controller)
        try {
          // Validate decodability before caching so corrupt/HTML responses fail cleanly.
          await sharp(body).metadata()
        } catch (decodeError) {
          const error =
            decodeError instanceof Error ? decodeError : new Error("invalid image payload")
          ;(error as { answered?: boolean }).answered = true
          throw error
        }
        return { bytes: body, answered: true }
      }

      const lookupAppleFallbackArtwork = async (sub: {
        readonly title: string
        readonly feed_url: string
      }): Promise<string | null> => {
        const trimmedTitle = sub.title.trim()
        if (!trimmedTitle) return null
        try {
          const searchUrl = new URL(itunesSearchUrl)
          searchUrl.searchParams.set("media", "podcast")
          searchUrl.searchParams.set("entity", "podcast")
          searchUrl.searchParams.set("limit", "10")
          searchUrl.searchParams.set("term", trimmedTitle)
          const response = await upstream(
            new Request(searchUrl.toString(), {
              headers: {
                "user-agent": userAgent,
                accept: "application/json"
              },
              redirect: "follow",
              signal: AbortSignal.timeout(10_000)
            })
          )
          if (!response.ok) return null
          const parsed: unknown = await response.json()
          if (
            typeof parsed !== "object" ||
            parsed === null ||
            !("results" in parsed) ||
            !Array.isArray(parsed.results)
          ) {
            return null
          }
          const normalized = normalizeAppleDirectoryResults(parsed.results, "server")
          const targetFeed = canonicalFeedUrl(sub.feed_url)
          const byFeed = normalized.find(
            (item) =>
              item.artworkUrl !== null &&
              isAppleArtworkCdn(item.artworkUrl) &&
              canonicalFeedUrl(item.feedUrl) === targetFeed
          )
          if (byFeed?.artworkUrl) return byFeed.artworkUrl
          const targetTitle = trimmedTitle.toLowerCase()
          const byTitle = normalized.find(
            (item) =>
              item.artworkUrl !== null &&
              isAppleArtworkCdn(item.artworkUrl) &&
              item.title.trim().toLowerCase() === targetTitle
          )
          return byTitle?.artworkUrl ?? null
        } catch {
          return null
        }
      }

      // One publisher fetch per image caches the original bytes on disk, then each requested
      // (size, format) variant is encoded lazily on first demand and cached on disk. Concurrent
      // first requests share both the upstream download and any identical variant encode.
      const inFlightOriginal = new Map<string, Promise<Buffer>>()
      const inFlightVariant = new Map<string, Promise<Buffer>>()

      const fetchOriginal = (
        url: string,
        fallbackSubscription: { readonly title: string; readonly feed_url: string } | null
      ): Promise<Buffer> => {
        const running = inFlightOriginal.get(url)
        if (running) return running
        const work = (async () => {
          const origFile = fileFor(url, "orig")
          try {
            return await readFile(origFile)
          } catch {
            // Original not cached on disk yet: fetch once from publisher.
          }
          // Only a publisher's answer is remembered: a network failure stays retryable.
          let answered = false
          try {
            const { bytes } = await fetchImageBytes(url)
            await save(origFile, bytes).catch(() => undefined)
            return bytes
          } catch (error) {
            answered =
              error instanceof ImageTooLargeError ||
              (typeof error === "object" &&
                error !== null &&
                "answered" in error &&
                (error as { answered?: unknown }).answered === true)
            if (answered && !(error instanceof ImageTooLargeError) && fallbackSubscription) {
              const fallbackUrl = await lookupAppleFallbackArtwork(fallbackSubscription)
              if (fallbackUrl && fallbackUrl !== url) {
                try {
                  const { bytes } = await fetchImageBytes(fallbackUrl)
                  await save(origFile, bytes).catch(() => undefined)
                  return bytes
                } catch {
                  // Fall through and record the publisher failure below.
                }
              }
            }
            if (answered) {
              await save(fileFor(url, failedMarkerSuffix), new Uint8Array()).catch(() => undefined)
            }
            throw error
          }
        })().finally(() => {
          inFlightOriginal.delete(url)
        })
        inFlightOriginal.set(url, work)
        return work
      }

      const encodeVariant = (
        url: string,
        size: number,
        format: ArtworkFormat,
        fallbackSubscription: { readonly title: string; readonly feed_url: string } | null
      ): Promise<Buffer> => {
        const key = `${url}#${size}.${format}`
        const running = inFlightVariant.get(key)
        if (running) return running
        const work = (async () => {
          try {
            const body = await fetchOriginal(url, fallbackSubscription)
            const resized = sharp(body).resize(size, size, {
              fit: "cover",
              withoutEnlargement: true
            })
            const encoded =
              format === "avif"
                ? await resized.avif({ quality: 55, effort: 4 }).toBuffer()
                : await resized
                    .webp({
                      quality: size <= 128 ? 70 : 75,
                      effort: 4,
                      smartSubsample: true
                    })
                    .toBuffer()
            await save(fileFor(url, `${size}.${format}`), encoded).catch(() => undefined)
            return encoded
          } finally {
            inFlightVariant.delete(key)
          }
        })()
        inFlightVariant.set(key, work)
        return work
      }

      const recentlyFailed = (url: string) =>
        Effect.tryPromise(() => stat(fileFor(url, failedMarkerSuffix))).pipe(
          Effect.map((failed) => Date.now() - failed.mtimeMs < failureRetryMillis),
          Effect.orElseSucceed(() => false)
        )

      const serveCached = (file: string, format: ArtworkFormat, ifNoneMatch: string | undefined) =>
        Effect.tryPromise(async () => {
          const info = await stat(file, { bigint: true })
          const cached = etagCache.get(file)
          if (
            cached !== undefined &&
            cached.size === info.size &&
            cached.mtimeNs === info.mtimeNs
          ) {
            if (matchesIfNoneMatch(ifNoneMatch, cached.etag)) {
              return HttpServerResponse.empty({
                status: 304,
                headers: {
                  etag: cached.etag,
                  "cache-control": artworkCacheControl,
                  vary: "Accept"
                }
              })
            }
            const bytes = new Uint8Array(await readFile(file))
            return imageResponse(bytes, format, cached.etag, ifNoneMatch)
          }
          const bytes = new Uint8Array(await readFile(file))
          const etag = etagFor(bytes, format)
          rememberEtag(file, { size: info.size, mtimeNs: info.mtimeNs, etag })
          return imageResponse(bytes, format, etag, ifNoneMatch)
        }).pipe(Effect.option)

      const unavailable = () => HttpServerResponse.text("Image unavailable", { status: 502 })

      yield* router.add(
        "GET",
        MediaContract.artworkPath,
        Effect.gen(function* () {
          const request = yield* HttpServerRequest.HttpServerRequest
          const query = new URL(request.url, "http://local").searchParams
          const url = query.get("url")
          if (url === null || !/^https?:\/\//.test(url)) {
            return HttpServerResponse.text("Missing image url", { status: 400 })
          }
          const size = sizeFor(Number(query.get("size") ?? 512))
          const format: ArtworkFormat = acceptsAvif(request.headers.accept) ? "avif" : "webp"
          const ifNoneMatch = request.headers["if-none-match"]
          const cacheFile = fileFor(url, `${size}.${format}`)

          const cached = yield* serveCached(cacheFile, format, ifNoneMatch)
          if (cached._tag === "Some") return cached.value
          if (yield* recentlyFailed(url)) return unavailable()

          if (!(yield* inCatalogue(url))) {
            return HttpServerResponse.text("Not a catalogue image", { status: 404 })
          }
          const fallbackSubscription = yield* subscriptionForArtwork(url)
          return yield* Effect.tryPromise(() =>
            encodeVariant(url, size, format, fallbackSubscription)
          ).pipe(
            Effect.map((bytes) => {
              const data = new Uint8Array(bytes)
              return imageResponse(data, format, etagFor(data, format), ifNoneMatch)
            }),
            Effect.catch(() => Effect.succeed(unavailable()))
          )
        })
      )
    })
  )
