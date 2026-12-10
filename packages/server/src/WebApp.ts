import { createHash } from "node:crypto"
import { readFile, stat } from "node:fs/promises"
import { extname, join, normalize, sep } from "node:path"
import { Effect } from "effect"
import { HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http"
import { matchesIfNoneMatch } from "./ConditionalGet.ts"

// Serves the built web app from the same origin as the API, so the PWA, its service
// worker, the API and the audio proxy share one address on the tailnet (no CORS).

const types: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".wasm": "application/wasm",
  ".woff2": "font/woff2"
}

/** Formats that are already compressed and must not be served from .br/.gz sidecars. */
const incompressible = new Set([
  ".png",
  ".jpg",
  ".jpeg",
  ".webp",
  ".avif",
  ".gif",
  ".ico",
  ".woff2",
  ".woff",
  ".br",
  ".gz",
  ".zip",
  ".mp3",
  ".m4a",
  ".ogg",
  ".opus"
])

type ContentEncoding = "br" | "gzip"

interface CachedEtag {
  readonly size: bigint
  readonly mtimeNs: bigint
  readonly etag: string
}

const maxCachedEtags = 1024

/** Returns true when Accept-Encoding allows `encoding` (respecting ;q=0 exclusions). */
const acceptsEncoding = (header: string | undefined, encoding: ContentEncoding): boolean => {
  if (!header) return false
  for (const part of header.split(",")) {
    const segments = part.split(";")
    const token = segments[0]?.trim().toLowerCase()
    if (token !== encoding) continue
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

/** Hashed build assets never change; the shell and service worker must always be fresh. */
const cacheControl = (path: string) =>
  path.startsWith(`assets${sep}`) ? "public, max-age=31536000, immutable" : "no-cache"

const computeEtag = (bytes: Uint8Array, encoding: ContentEncoding | undefined): string => {
  const hash = createHash("sha256").update(bytes).digest("hex").slice(0, 16)
  return encoding === undefined ? `"${hash}"` : `"${hash}-${encoding}"`
}

export const route = (root: string) => {
  const etagCache = new Map<string, CachedEtag>()

  const rememberEtag = (fullPath: string, entry: CachedEtag) => {
    if (etagCache.size >= maxCachedEtags && !etagCache.has(fullPath)) {
      const oldest = etagCache.keys().next().value
      if (oldest !== undefined) etagCache.delete(oldest)
    }
    etagCache.set(fullPath, entry)
  }

  const findVariant = async (
    logicalPath: string,
    compressible: boolean,
    acceptEncoding: string | undefined
  ): Promise<
    | {
        readonly fullPath: string
        readonly encoding: ContentEncoding | undefined
        readonly size: bigint
        readonly mtimeNs: bigint
      }
    | undefined
  > => {
    const candidates: Array<{
      readonly filePath: string
      readonly encoding: ContentEncoding | undefined
    }> = []
    if (compressible) {
      if (acceptsEncoding(acceptEncoding, "br")) {
        candidates.push({ filePath: `${logicalPath}.br`, encoding: "br" })
      }
      if (acceptsEncoding(acceptEncoding, "gzip")) {
        candidates.push({ filePath: `${logicalPath}.gz`, encoding: "gzip" })
      }
    }
    candidates.push({ filePath: logicalPath, encoding: undefined })

    for (const candidate of candidates) {
      const fullPath = join(root, candidate.filePath)
      try {
        const info = await stat(fullPath, { bigint: true })
        if (info.isFile()) {
          return {
            fullPath,
            encoding: candidate.encoding,
            size: info.size,
            mtimeNs: info.mtimeNs
          }
        }
      } catch {
        // Sidecar or file missing: try next candidate.
      }
    }
    return undefined
  }

  const serve = (
    logicalPath: string,
    acceptEncoding: string | undefined,
    ifNoneMatch: string | undefined
  ) =>
    Effect.tryPromise(async () => {
      const ext = extname(logicalPath).toLowerCase()
      const compressible = !incompressible.has(ext)
      const variant = await findVariant(logicalPath, compressible, acceptEncoding)
      if (variant === undefined) throw new Error("Not found")

      const control = cacheControl(logicalPath)
      const cached = etagCache.get(variant.fullPath)
      if (
        cached !== undefined &&
        cached.size === variant.size &&
        cached.mtimeNs === variant.mtimeNs
      ) {
        if (matchesIfNoneMatch(ifNoneMatch, cached.etag)) {
          return HttpServerResponse.empty({
            status: 304,
            headers: {
              etag: cached.etag,
              "cache-control": control,
              ...(compressible ? { vary: "Accept-Encoding" } : {})
            }
          })
        }
        const bytes = await readFile(variant.fullPath)
        return HttpServerResponse.uint8Array(new Uint8Array(bytes), {
          contentType: types[ext] ?? "application/octet-stream",
          headers: {
            etag: cached.etag,
            "cache-control": control,
            ...(variant.encoding === undefined ? {} : { "content-encoding": variant.encoding }),
            ...(compressible ? { vary: "Accept-Encoding" } : {})
          }
        })
      }

      const bytes = await readFile(variant.fullPath)
      const data = new Uint8Array(bytes)
      const etag = computeEtag(data, variant.encoding)
      rememberEtag(variant.fullPath, { size: variant.size, mtimeNs: variant.mtimeNs, etag })

      if (matchesIfNoneMatch(ifNoneMatch, etag)) {
        return HttpServerResponse.empty({
          status: 304,
          headers: {
            etag,
            "cache-control": control,
            ...(compressible ? { vary: "Accept-Encoding" } : {})
          }
        })
      }

      return HttpServerResponse.uint8Array(data, {
        contentType: types[ext] ?? "application/octet-stream",
        headers: {
          etag,
          "cache-control": control,
          ...(variant.encoding === undefined ? {} : { "content-encoding": variant.encoding }),
          ...(compressible ? { vary: "Accept-Encoding" } : {})
        }
      })
    })

  return HttpRouter.add(
    "GET",
    "/*",
    Effect.gen(function* () {
      const request = yield* HttpServerRequest.HttpServerRequest
      let pathname: string
      try {
        pathname = decodeURIComponent(new URL(request.url, "http://local").pathname)
      } catch {
        return HttpServerResponse.text("Bad request", { status: 400 })
      }
      const acceptEncoding = request.headers["accept-encoding"]
      const ifNoneMatch = request.headers["if-none-match"]
      const relative = normalize(pathname.replace(/^([/\\])+/, ""))
      if (relative === "." || relative === "") {
        return yield* serve("index.html", acceptEncoding, ifNoneMatch).pipe(
          Effect.orElseSucceed(() => HttpServerResponse.text("Web app not built", { status: 404 }))
        )
      }
      if (relative.startsWith("..") || relative.startsWith("api")) {
        return HttpServerResponse.text("Not found", { status: 404 })
      }
      // Unknown paths are client-side routes: answer with the app shell.
      return yield* serve(relative, acceptEncoding, ifNoneMatch).pipe(
        Effect.catch(() => serve("index.html", acceptEncoding, ifNoneMatch)),
        Effect.orElseSucceed(() => HttpServerResponse.text("Web app not built", { status: 404 }))
      )
    })
  )
}
