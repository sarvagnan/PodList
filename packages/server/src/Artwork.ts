import { createHash } from "node:crypto"
import { mkdir, readFile, rename, stat, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { Media as MediaContract } from "@podlist/api"
import { Effect } from "effect"
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import sharp from "sharp"
import { Upstream } from "./Media.ts"

// Podcast, Episode and Chapter images, resized and served from the app's own origin.
// Feed artwork is often 3000 px and sometimes plain http (blocked on an https page);
// the app asks for the size it draws at and gets a small WebP it can cache offline.
// Only images named in the catalogue are fetched, so this is not an open proxy.

/** The sizes served; a request is rounded up to the next one. */
export const sizes = [64, 128, 256, 512] as const
const largestDownload = 25 * 1024 * 1024
const userAgent = "PodList/0.1 (self-hosted podcast client)"

/** How long an image the publisher failed to serve is answered from that failure, rather
 * than asked for again: a broken image is not refetched on every request. A feed that fixes
 * it usually names a new URL, which is fetched at once. */
export const failureRetryMillis = 24 * 60 * 60 * 1000

const sizeFor = (requested: number) => sizes.find((s) => s >= requested) ?? 512

const webp = (bytes: Uint8Array) =>
  HttpServerResponse.uint8Array(bytes, {
    contentType: "image/webp",
    // A feed can change an image in place, so cache for a week rather than forever.
    headers: { "cache-control": "public, max-age=604800" }
  })

export const ArtworkRoute = (cacheDir: string) =>
  HttpRouter.use((router) =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const upstream = yield* Upstream
      yield* Effect.promise(() => mkdir(cacheDir, { recursive: true }))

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
      // Write then rename, so a concurrent reader never sees half a file.
      const save = async (file: string, bytes: Uint8Array) => {
        const partial = `${file}.${process.pid}.part`
        await writeFile(partial, bytes)
        await rename(partial, file)
      }

      // One publisher fetch per image makes every size, so later sizes come from disk.
      // Concurrent first requests share it; a publisher's refusal is remembered on disk.
      const inFlight = new Map<string, Promise<ReadonlyMap<number, Buffer>>>()
      const fetchAll = (url: string) => {
        const running = inFlight.get(url)
        if (running) return running
        const work = (async () => {
          // Only a publisher's answer is remembered: a network failure stays retryable.
          let answered = false
          try {
            const response = await upstream(
              new Request(url, { headers: { "user-agent": userAgent }, redirect: "follow" })
            )
            if (
              !response.ok ||
              Number(response.headers.get("content-length") ?? 0) > largestDownload
            ) {
              answered = true
              throw new Error(response.ok ? "image too large" : `upstream ${response.status}`)
            }
            const body = Buffer.from(await response.arrayBuffer())
            answered = true
            const original = sharp(body)
            const resized = new Map<number, Buffer>()
            for (const size of sizes) {
              const bytes = await original
                .clone()
                .resize(size, size, { fit: "cover" })
                .webp({ quality: 80 })
                .toBuffer()
              resized.set(size, bytes)
              await save(fileFor(url, `${size}.webp`), bytes).catch(() => undefined)
            }
            return resized
          } catch (error) {
            if (answered)
              await save(fileFor(url, "failed"), new Uint8Array()).catch(() => undefined)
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
          const cached = yield* Effect.tryPromise(() =>
            readFile(fileFor(url, `${size}.webp`))
          ).pipe(Effect.option)
          if (cached._tag === "Some") return webp(cached.value)
          if (yield* recentlyFailed(url)) return unavailable()

          if (!(yield* inCatalogue(url))) {
            return HttpServerResponse.text("Not a catalogue image", { status: 404 })
          }
          return yield* Effect.tryPromise(() => fetchAll(url)).pipe(
            Effect.map((resized) => {
              const bytes = resized.get(size)
              return bytes ? webp(bytes) : unavailable()
            }),
            Effect.catch(() => Effect.succeed(unavailable()))
          )
        })
      )
    })
  )
