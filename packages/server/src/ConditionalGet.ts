import { createHash } from "node:crypto"
import { Protocol, StateStore } from "@podlist/domain"
import { Effect, Layer, Option } from "effect"
import { type HttpBody, HttpRouter, HttpServerRequest, HttpServerResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import * as LibraryCursor from "./LibraryCursor.ts"
import * as Reads from "./Reads.ts"

// Conditional GET (ETag / If-None-Match -> 304 Not Modified) and Cache-Control
// for read-only API endpoints. Only clients that send a matching If-None-Match
// header ever receive 304; all other requests receive the normal 200 response
// with ETag and Cache-Control headers attached.

interface ParsedIfNoneMatch {
  readonly wildcard: boolean
  readonly opaqueTags: ReadonlyArray<string>
}

const stripWeak = (tag: string): string => (tag.startsWith("W/") ? tag.slice(2) : tag)

/** Parses an RFC 9110 If-None-Match header into wildcard flag and quoted opaque-tags. */
const parseIfNoneMatch = (header: string | undefined): ParsedIfNoneMatch => {
  if (!header) return { wildcard: false, opaqueTags: [] }
  const trimmed = header.trim()
  if (trimmed === "") return { wildcard: false, opaqueTags: [] }
  if (trimmed === "*") return { wildcard: true, opaqueTags: [] }

  const opaqueTags: Array<string> = []
  let wildcard = false
  let i = 0
  while (i < trimmed.length) {
    while (
      i < trimmed.length &&
      (trimmed[i] === " " || trimmed[i] === "\t" || trimmed[i] === ",")
    ) {
      i++
    }
    if (i >= trimmed.length) break
    if (trimmed[i] === "*") {
      const next = i + 1
      if (
        next === trimmed.length ||
        trimmed[next] === "," ||
        trimmed[next] === " " ||
        trimmed[next] === "\t"
      ) {
        wildcard = true
        i = next
        continue
      }
    }
    let start = i
    if (trimmed[i] === "W" && trimmed[i + 1] === "/") {
      start = i + 2
      i += 2
    }
    if (trimmed[i] === '"') {
      const end = trimmed.indexOf('"', i + 1)
      if (end === -1) break
      opaqueTags.push(trimmed.slice(start, end + 1))
      i = end + 1
    } else {
      const comma = trimmed.indexOf(",", i)
      if (comma === -1) break
      i = comma + 1
    }
  }
  return { wildcard, opaqueTags }
}

/** RFC 9110 §13.1.2 / §8.8.3.2 weak comparison for If-None-Match. */
export const matchesIfNoneMatch = (header: string | undefined, etag: string): boolean => {
  const parsed = parseIfNoneMatch(header)
  if (parsed.wildcard) return true
  if (parsed.opaqueTags.length === 0) return false
  const target = stripWeak(etag.trim())
  return parsed.opaqueTags.includes(target)
}

const weakHash = (parts: ReadonlyArray<string>, prefix = ""): string => {
  const hash = createHash("sha256")
  for (const part of parts) {
    hash.update(part)
    hash.update("\0")
  }
  return `W/"${prefix}${hash.digest("hex").slice(0, 16)}"`
}

const hashBody = (body: HttpBody.HttpBody): string | undefined => {
  if (body._tag === "Uint8Array") {
    return createHash("sha256").update(body.body).digest("hex").slice(0, 16)
  }
  if (body._tag === "Empty") {
    return createHash("sha256").digest("hex").slice(0, 16)
  }
  if (body._tag === "Raw") {
    if (typeof body.body === "string" || body.body instanceof Uint8Array) {
      return createHash("sha256").update(body.body).digest("hex").slice(0, 16)
    }
  }
  return undefined
}

const safeDecode = (segment: string): string | undefined => {
  try {
    return decodeURIComponent(segment)
  } catch {
    return undefined
  }
}

type RouteSpec =
  | { readonly kind: "episode"; readonly id: string; readonly cacheControl: string }
  | { readonly kind: "chapters"; readonly id: string; readonly cacheControl: string }
  | { readonly kind: "viewCounts"; readonly cacheControl: string }
  | { readonly kind: "view"; readonly id: string; readonly cacheControl: string }
  | { readonly kind: "subscription"; readonly id: string; readonly cacheControl: string }
  | { readonly kind: "reads"; readonly cacheControl: string }
  | { readonly kind: "pagedReads"; readonly cacheControl: string }
  | { readonly kind: "syncPull"; readonly cacheControl: string; readonly vary: string }
  | { readonly kind: "libraryChanges"; readonly cacheControl: string; readonly vary: string }
  | { readonly kind: "subscriptions"; readonly cacheControl: string; readonly vary: string }
  | { readonly kind: "openapi"; readonly cacheControl: string }
  | { readonly kind: "directorySearch"; readonly cacheControl: string }

const episodePattern = /^\/api\/reads\/episodes\/([^/]+)$/
const chaptersPattern = /^\/api\/episodes\/([^/]+)\/chapters$/
const subscriptionPattern = /^\/api\/reads\/subscriptions\/([^/]+)$/
const viewPattern = /^\/api\/reads\/views\/([^/]+)$/
const statsPattern = /^\/api\/reads\/stats\/(podcasts|episodes)$/

const classifyRoute = (pathname: string): RouteSpec | undefined => {
  if (pathname === "/api/openapi.json") {
    return { kind: "openapi", cacheControl: "public, max-age=3600" }
  }
  if (pathname === "/api/directory/search") {
    return { kind: "directorySearch", cacheControl: "private, max-age=300" }
  }
  if (pathname === "/api/sync/pull") {
    return {
      kind: "syncPull",
      cacheControl: "private, no-cache",
      vary: Protocol.versionHeader
    }
  }
  if (pathname === "/api/library/changes") {
    return {
      kind: "libraryChanges",
      cacheControl: "private, no-cache",
      vary: Protocol.versionHeader
    }
  }
  if (pathname === "/api/subscriptions") {
    return {
      kind: "subscriptions",
      cacheControl: "private, no-cache",
      vary: Protocol.versionHeader
    }
  }
  if (pathname === "/api/live/cursors") {
    return { kind: "reads", cacheControl: "private, no-cache" }
  }
  if (pathname === "/api/reads/views/counts") {
    return { kind: "viewCounts", cacheControl: "private, no-cache" }
  }
  if (pathname === "/api/reads/subscriptions" || statsPattern.test(pathname)) {
    return { kind: "pagedReads", cacheControl: "private, no-cache" }
  }

  const episodeMatch = episodePattern.exec(pathname)
  if (episodeMatch?.[1] !== undefined) {
    const id = safeDecode(episodeMatch[1])
    if (id !== undefined) return { kind: "episode", id, cacheControl: "private, no-cache" }
  }

  const chaptersMatch = chaptersPattern.exec(pathname)
  if (chaptersMatch?.[1] !== undefined) {
    const id = safeDecode(chaptersMatch[1])
    if (id !== undefined) {
      return { kind: "chapters", id, cacheControl: "private, max-age=3600, must-revalidate" }
    }
  }

  const subscriptionMatch = subscriptionPattern.exec(pathname)
  if (subscriptionMatch?.[1] !== undefined) {
    const id = safeDecode(subscriptionMatch[1])
    if (id !== undefined) return { kind: "subscription", id, cacheControl: "private, no-cache" }
  }

  const viewMatch = viewPattern.exec(pathname)
  if (viewMatch?.[1] !== undefined) {
    const id = safeDecode(viewMatch[1])
    if (id !== undefined) return { kind: "view", id, cacheControl: "private, no-cache" }
  }

  return undefined
}

const notModified = (
  etag: string,
  cacheControl: string,
  vary?: string
): HttpServerResponse.HttpServerResponse =>
  HttpServerResponse.empty({
    status: 304,
    headers: {
      etag,
      "cache-control": cacheControl,
      ...(vary === undefined ? {} : { vary })
    }
  })

const withCaching = (
  response: HttpServerResponse.HttpServerResponse,
  etag: string,
  cacheControl: string,
  vary?: string
): HttpServerResponse.HttpServerResponse => {
  let out = response.pipe(
    HttpServerResponse.setHeader("etag", etag),
    HttpServerResponse.setHeader("cache-control", cacheControl)
  )
  if (vary !== undefined) {
    const existing = out.headers.vary
    const next = existing
      ? existing
          .split(",")
          .map((value) => value.trim().toLowerCase())
          .includes(vary.toLowerCase())
        ? existing
        : `${existing}, ${vary}`
      : vary
    out = HttpServerResponse.setHeader(out, "vary", next)
  }
  return out
}

const minuteBucket = (now: () => number) => String(Math.floor(now() / 60_000))

const makeConditionalGet = Effect.gen(function* () {
  const sql = yield* SqlClient.SqlClient
  const now = yield* Reads.ReadTime
  const { continuationKeyId } = yield* Reads.Reader
  const provideSql = Effect.provideService(SqlClient.SqlClient, sql)
  let openApiEtag: string | undefined
  let lastDaysCache:
    | {
        readonly state: number
        readonly writeVer: number
        readonly dataVersion: number
        readonly hasLastDays: boolean
      }
    | undefined

  const readDataVersion = sql.unsafe<{ data_version: number }>("PRAGMA data_version").pipe(
    Effect.map((rows) => rows[0]?.data_version ?? 0),
    Effect.orDie
  )

  const getHasLastDays = (state: number, dataVersion: number, allowCache: boolean) =>
    Effect.gen(function* () {
      const writeVer = StateStore.writeVersion(sql)
      if (
        allowCache &&
        lastDaysCache !== undefined &&
        lastDaysCache.state === state &&
        lastDaysCache.writeVer === writeVer &&
        lastDaysCache.dataVersion === dataVersion
      ) {
        return lastDaysCache.hasLastDays
      }
      const [row] = yield* sql<{ found: number }>`
        SELECT 1 AS found FROM view WHERE instr(doc, '"LastDays"') > 0 LIMIT 1`.pipe(Effect.orDie)
      const hasLastDays = row !== undefined
      if (allowCache) lastDaysCache = { state, writeVer, dataVersion, hasLastDays }
      return hasLastDays
    })

  interface RevisionStamp {
    readonly state: number
    readonly library: number
    readonly announcedLibrary: number
    readonly writeVer: number
    readonly dataVersion: number
    readonly bucket: string | null
  }

  const getCursors = Effect.gen(function* () {
    const real = yield* LibraryCursor.latest
    const announced = yield* LibraryCursor.announce(real)
    return { real, announced }
  }).pipe(provideSql)

  const readStamp = (includeBucket: boolean, now: () => number) =>
    Effect.gen(function* () {
      const { real, announced } = yield* getCursors
      const dataVersion = yield* readDataVersion
      return {
        state: real.state,
        library: real.library,
        announcedLibrary: announced.library,
        writeVer: StateStore.writeVersion(sql),
        dataVersion,
        bucket: includeBucket ? minuteBucket(now) : null
      } satisfies RevisionStamp
    })

  const sameStamp = (a: RevisionStamp, b: RevisionStamp): boolean =>
    a.state === b.state &&
    a.library === b.library &&
    a.announcedLibrary === b.announcedLibrary &&
    a.writeVer === b.writeVer &&
    a.dataVersion === b.dataVersion &&
    a.bucket === b.bucket

  const computeEtag = (
    spec: RouteSpec,
    url: URL,
    protocolVersion: number,
    now: () => number
  ): Effect.Effect<{ readonly etag: string | undefined; readonly stamp?: RevisionStamp }> => {
    const urlKey = `${url.pathname}${url.search}`
    const pv = String(protocolVersion)
    const serverVersion = String(Protocol.version)

    switch (spec.kind) {
      case "openapi":
        return Effect.succeed({ etag: openApiEtag })
      case "directorySearch":
        return Effect.succeed({ etag: undefined })
      case "chapters":
        return sql<{ chapters_fetched_at: number | null; chapters: string }>`
          SELECT chapters_fetched_at, chapters FROM episode WHERE id = ${spec.id}`.pipe(
          Effect.map(([row]) => ({
            etag:
              row === undefined || row.chapters_fetched_at === null
                ? undefined
                : weakHash([
                    "chapters",
                    spec.id,
                    String(row.chapters_fetched_at),
                    row.chapters,
                    serverVersion
                  ])
          })),
          Effect.orDie
        )
      case "episode":
        return Effect.gen(function* () {
          const [row] = yield* sql<{ chapters_fetched_at: number | null; chapters: string }>`
            SELECT e.chapters_fetched_at, e.chapters
            FROM episode e JOIN subscription s ON s.id = e.subscription_id
            WHERE e.id = ${spec.id}`.pipe(Effect.orDie)
          if (row === undefined) return { etag: undefined }
          const { real } = yield* getCursors
          return {
            etag: weakHash([
              "episode",
              spec.id,
              String(real.library),
              String(row.chapters_fetched_at ?? ""),
              row.chapters,
              serverVersion
            ])
          }
        })
      case "subscription":
        return Effect.gen(function* () {
          const [row] = yield* sql<{ found: number }>`
            SELECT 1 AS found FROM subscription WHERE id = ${spec.id}`.pipe(Effect.orDie)
          if (row === undefined) return { etag: undefined }
          const stamp = yield* readStamp(false, now)
          return {
            etag: weakHash([
              "subscription",
              spec.id,
              String(stamp.state),
              String(stamp.library),
              String(stamp.announcedLibrary),
              urlKey,
              pv,
              serverVersion
            ]),
            stamp
          }
        })
      case "view":
        return Effect.gen(function* () {
          const [row] = yield* sql<{ doc: string }>`
            SELECT doc FROM view WHERE id = ${spec.id}`.pipe(Effect.orDie)
          if (row === undefined) return { etag: undefined }
          const hasLastDays = row.doc.includes('"LastDays"')
          const stamp = yield* readStamp(hasLastDays, now)
          return {
            etag: weakHash([
              "view",
              continuationKeyId,
              spec.id,
              row.doc,
              String(stamp.state),
              String(stamp.library),
              String(stamp.announcedLibrary),
              urlKey,
              stamp.bucket ?? "",
              pv,
              serverVersion
            ]),
            stamp
          }
        })
      case "viewCounts":
        return Effect.gen(function* () {
          const allowCache = Option.isNone(yield* Effect.serviceOption(sql.transactionService))
          const { real, announced } = yield* getCursors
          const dataVersion = yield* readDataVersion
          const hasLastDays = yield* getHasLastDays(real.state, dataVersion, allowCache)
          const bucket = hasLastDays ? minuteBucket(now) : null
          const stamp: RevisionStamp = {
            state: real.state,
            library: real.library,
            announcedLibrary: announced.library,
            writeVer: StateStore.writeVersion(sql),
            dataVersion,
            bucket
          }
          return {
            etag: weakHash([
              "view-counts",
              String(stamp.state),
              String(stamp.library),
              String(stamp.announcedLibrary),
              urlKey,
              bucket ?? "",
              pv,
              serverVersion
            ]),
            stamp
          }
        })
      case "reads":
      case "pagedReads":
        return Effect.map(readStamp(false, now), (stamp) => ({
          etag: weakHash([
            "reads",
            spec.kind === "pagedReads" ? continuationKeyId : "",
            String(stamp.state),
            String(stamp.library),
            String(stamp.announcedLibrary),
            urlKey,
            pv,
            serverVersion
          ]),
          stamp
        }))
      case "syncPull":
        return Effect.map(readStamp(false, now), (stamp) => ({
          etag: weakHash(["sync-pull", String(stamp.state), urlKey, pv, serverVersion]),
          stamp
        }))
      case "libraryChanges":
        return Effect.map(readStamp(false, now), (stamp) => ({
          etag: weakHash(["library-changes", String(stamp.library), urlKey, pv, serverVersion]),
          stamp
        }))
      case "subscriptions":
        return Effect.map(readStamp(false, now), (stamp) => ({
          etag: weakHash([
            "subscriptions",
            String(stamp.state),
            String(stamp.library),
            urlKey,
            pv,
            serverVersion
          ]),
          stamp
        }))
    }
  }

  return <E>(
    httpEffect: Effect.Effect<HttpServerResponse.HttpServerResponse, E>
  ): Effect.Effect<HttpServerResponse.HttpServerResponse, E, HttpServerRequest.HttpServerRequest> =>
    Effect.gen(function* () {
      const request = yield* HttpServerRequest.HttpServerRequest
      if (request.method !== "GET" && request.method !== "HEAD") {
        return yield* httpEffect
      }
      const url = new URL(request.url, "http://local")
      const spec = classifyRoute(url.pathname)
      if (spec === undefined) {
        return yield* httpEffect
      }

      const ifNoneMatch = request.headers["if-none-match"]
      const protocolVersion = Protocol.readerVersion(request.headers[Protocol.versionHeader])
      const vary = "vary" in spec ? spec.vary : undefined

      // Only pre-short-circuit when the client sent specific ETag(s) (never `*`)
      // and no continuation token (which must be validated by Reads).
      let preEtag: string | undefined
      let preStamp: RevisionStamp | undefined
      if (
        ifNoneMatch !== undefined &&
        !parseIfNoneMatch(ifNoneMatch).wildcard &&
        !url.searchParams.has("continuation")
      ) {
        const pre = yield* computeEtag(spec, url, protocolVersion, now)
        preEtag = pre.etag
        preStamp = pre.stamp
        if (preEtag !== undefined && matchesIfNoneMatch(ifNoneMatch, preEtag)) {
          return notModified(preEtag, spec.cacheControl, vary)
        }
      }

      const response = yield* httpEffect
      if (response.status !== 200) {
        return response
      }

      let etag: string | undefined
      if (spec.kind === "openapi") {
        if (openApiEtag === undefined) {
          const bodyHash = hashBody(response.body)
          if (bodyHash !== undefined) {
            openApiEtag = `W/"openapi-v${Protocol.version}-${bodyHash}"`
          }
        }
        etag = openApiEtag
      } else if (spec.kind === "directorySearch") {
        const bodyHash = hashBody(response.body)
        if (bodyHash !== undefined) {
          etag = `W/"dir-${bodyHash}"`
        }
      } else {
        // Reuse preEtag only if the post-response cursor/revision still matches the pre-read stamp.
        let canReusePreEtag = false
        if (preEtag !== undefined && preStamp !== undefined) {
          const postStamp = yield* readStamp(preStamp.bucket !== null, now)
          canReusePreEtag = sameStamp(preStamp, postStamp)
        }
        etag = canReusePreEtag
          ? preEtag
          : (yield* computeEtag(spec, url, protocolVersion, now)).etag
        if (etag === undefined) {
          const bodyHash = hashBody(response.body)
          if (bodyHash !== undefined) {
            etag = `W/"${bodyHash}"`
          }
        }
      }

      if (etag === undefined) {
        return response
      }

      if (ifNoneMatch !== undefined && matchesIfNoneMatch(ifNoneMatch, etag)) {
        return notModified(etag, spec.cacheControl, vary)
      }

      return withCaching(response, etag, spec.cacheControl, vary)
    })
})

/** Route-scoped middleware: provide `ConditionalGetMiddleware.layer` to `ApiRoutes`. */
export const ConditionalGetMiddleware = HttpRouter.middleware(makeConditionalGet)

/** Global middleware layer: merge directly with `Routes` in `HttpRouter.serve(...)`. */
export const ConditionalGetLayer = HttpRouter.middleware(makeConditionalGet, { global: true }).pipe(
  Layer.provide(Reads.layer)
)
