import { createHash } from "node:crypto"
import { mkdir, readFile, rename, stat, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { Media as MediaContract } from "@podlist/api"
import { Effect } from "effect"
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

interface EncodedVariants {
  readonly webp: ReadonlyMap<number, Buffer>
  readonly avif: ReadonlyMap<number, Buffer>
}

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
          UNION ALL SELECT 1 FROM episode WHERE instr(chapters, ${JSON.stringify(url)}) > 0
          LIMIT 1`.pipe(
          Effect.map((rows) => rows.length > 0),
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

      // One publisher fetch per image makes every size and format, so later requests come
      // from disk. Concurrent first requests share it; a publisher's refusal is remembered.
      const inFlight = new Map<string, Promise<EncodedVariants>>()
      const fetchAll = (url: string) => {
        const running = inFlight.get(url)
        if (running) return running
        const work = (async () => {
          // Only a publisher's answer is remembered: a network failure stays retryable.
          let answered = false
          const controller = new AbortController()
          try {
            const response = await upstream(
              new Request(url, {
                headers: {
                  "user-agent": userAgent,
                  accept: upstreamAccept
                },
                redirect: "follow",
                signal: controller.signal
              })
            )
            const declaredLength = Number(response.headers.get("content-length") ?? 0)
            if (
              !response.ok ||
              (Number.isFinite(declaredLength) && declaredLength > largestDownload)
            ) {
              controller.abort()
              answered = true
              throw new Error(response.ok ? "image too large" : `upstream ${response.status}`)
            }
            const body = await readBounded(response, largestDownload, controller)
            answered = true
            const original = sharp(body)
            const webp = new Map<number, Buffer>()
            const avif = new Map<number, Buffer>()
            for (const size of sizes) {
              const resized = original
                .clone()
                .resize(size, size, { fit: "cover", withoutEnlargement: true })
              const webpBytes = await resized
                .clone()
                .webp({
                  quality: size <= 128 ? 70 : 75,
                  effort: 6,
                  smartSubsample: true
                })
                .toBuffer()
              webp.set(size, webpBytes)
              await save(fileFor(url, `${size}.webp`), webpBytes).catch(() => undefined)

              const avifBytes = await resized.clone().avif({ quality: 55, effort: 4 }).toBuffer()
              avif.set(size, avifBytes)
              await save(fileFor(url, `${size}.avif`), avifBytes).catch(() => undefined)
            }
            return { webp, avif }
          } catch (error) {
            if (answered || error instanceof ImageTooLargeError) {
              await save(fileFor(url, "failed"), new Uint8Array()).catch(() => undefined)
            }
            throw error
          } finally {
            inFlight.delete(url)
          }
        })()
        inFlight.set(url, work)
        return work
      }

      const recentlyFailed = (url: string) =>
        Effect.tryPromise(() => stat(fileFor(url, "failed"))).pipe(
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
          return yield* Effect.tryPromise(() => fetchAll(url)).pipe(
            Effect.map((variants) => {
              const bytes = variants[format].get(size)
              if (bytes === undefined) return unavailable()
              const data = new Uint8Array(bytes)
              return imageResponse(data, format, etagFor(data, format), ifNoneMatch)
            }),
            Effect.catch(() => Effect.succeed(unavailable()))
          )
        })
      )
    })
  )
