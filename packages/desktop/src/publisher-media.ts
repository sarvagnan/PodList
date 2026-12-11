import { createHash } from "node:crypto"
import { mkdir, readdir, readFile, rename, stat, unlink, writeFile } from "node:fs/promises"
import { join } from "node:path"
import { type PublisherFetch, publisherUrl, requestPublisher } from "@podlist/feeds/publisher"

const audioType =
  /^(?:audio\/|video\/|(?:application|binary)\/octet-stream\b|application\/(?:mp4|ogg)\b)/i
const imageType = /^image\//i
const imageLimit = 16 * 1024 * 1024
const artworkAccept = "image/avif, image/webp, image/*;q=0.8"
const artworkMaxAge = 604_800
const defaultArtworkCacheControl = `public, max-age=${artworkMaxAge}`

/** Supported artwork resize buckets; requested sizes round up to the next bucket (clamped to 512). */
export const artworkSizes = [64, 96, 128, 192, 256, 384, 512] as const

export const bucketArtworkSize = (raw: string | null): number | null => {
  if (raw === null || raw.trim() === "") return null
  const requested = Number(raw)
  if (!Number.isFinite(requested) || requested <= 0) return null
  return artworkSizes.find((size) => size >= requested) ?? 512
}

export interface ResizedArtwork {
  readonly bytes: Uint8Array
  readonly contentType: string
}

export type ArtworkResizer = (
  bytes: Uint8Array,
  size: number,
  contentType: string
) => Promise<ResizedArtwork | null> | ResizedArtwork | null

export interface CachedArtwork {
  readonly bytes: Uint8Array
  readonly contentType: string
  readonly etag: string
  readonly cacheControl: string
  readonly cachedAt: number
}

export interface ArtworkCache {
  readonly get: (key: string) => Promise<CachedArtwork | null> | CachedArtwork | null
  readonly set: (key: string, entry: CachedArtwork) => Promise<void> | void
  readonly flush?: () => Promise<void>
}

export interface ArtworkCacheOptions {
  readonly maxEntries?: number
  readonly maxBytes?: number
  readonly cacheDir?: string
  readonly maxDiskEntries?: number
  readonly maxDiskBytes?: number
  readonly maxPendingWriteBytes?: number
}

export interface PublisherMediaOptions {
  readonly resizeArtwork?: ArtworkResizer
  /** Pass an explicit cache, omit for the default bounded memory cache, or pass null to disable. */
  readonly artworkCache?: ArtworkCache | null
}

const stripWeak = (tag: string): string => (tag.startsWith("W/") ? tag.slice(2) : tag)

const matchesIfNoneMatch = (header: string | null, etag: string): boolean => {
  if (!header) return false
  const trimmed = header.trim()
  if (trimmed === "") return false
  if (trimmed === "*") return true
  const target = stripWeak(etag)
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
      )
        return true
    }
    let start = i
    if (trimmed[i] === "W" && trimmed[i + 1] === "/") {
      start = i + 2
      i += 2
    }
    if (trimmed[i] === '"') {
      const end = trimmed.indexOf('"', i + 1)
      if (end === -1) break
      if (trimmed.slice(start, end + 1) === target) return true
      i = end + 1
    } else {
      const comma = trimmed.indexOf(",", i)
      if (comma === -1) break
      i = comma + 1
    }
  }
  return false
}

const etagFor = (bytes: Uint8Array): string =>
  `"${createHash("sha256").update(bytes).digest("hex").slice(0, 16)}"`

const encodeDiskEntry = (entry: CachedArtwork): Buffer => {
  const meta = Buffer.from(
    JSON.stringify({
      contentType: entry.contentType,
      etag: entry.etag,
      cacheControl: entry.cacheControl,
      cachedAt: entry.cachedAt
    }),
    "utf8"
  )
  const header = Buffer.allocUnsafe(4)
  header.writeUInt32BE(meta.byteLength, 0)
  return Buffer.concat([header, meta, entry.bytes])
}

const decodeDiskEntry = (raw: Buffer): CachedArtwork | null => {
  if (raw.byteLength < 4) return null
  const metaLength = raw.readUInt32BE(0)
  if (metaLength === 0 || 4 + metaLength > raw.byteLength) return null
  try {
    const parsed = JSON.parse(raw.subarray(4, 4 + metaLength).toString("utf8")) as {
      contentType?: unknown
      etag?: unknown
      cacheControl?: unknown
      cachedAt?: unknown
    }
    if (
      typeof parsed.contentType !== "string" ||
      typeof parsed.etag !== "string" ||
      typeof parsed.cacheControl !== "string" ||
      (parsed.cachedAt !== undefined && typeof parsed.cachedAt !== "number")
    )
      return null
    return {
      contentType: parsed.contentType,
      etag: parsed.etag,
      cacheControl: parsed.cacheControl,
      cachedAt: parsed.cachedAt ?? 0,
      bytes: new Uint8Array(raw.subarray(4 + metaLength))
    }
  } catch {
    return null
  }
}

const PRUNE_IO_BATCH_SIZE = 32
const DISK_WRITE_CONCURRENCY = 2
const DEFAULT_MAX_PENDING_WRITE_BYTES = 16 * 1024 * 1024

export const createArtworkCache = (options: ArtworkCacheOptions = {}): ArtworkCache => {
  const maxEntries = options.maxEntries ?? 128
  const maxBytes = options.maxBytes ?? 32 * 1024 * 1024
  const cacheDir = options.cacheDir
  const maxDiskEntries = options.maxDiskEntries ?? 512
  const maxDiskBytes = options.maxDiskBytes ?? 128 * 1024 * 1024
  const maxPendingWriteBytes = options.maxPendingWriteBytes ?? DEFAULT_MAX_PENDING_WRITE_BYTES

  const memory = new Map<string, CachedArtwork>()
  let memoryBytes = 0
  let dirReady: Promise<void> | null = null
  let partSeq = 0
  let diskWrites = 0
  let prunePromise: Promise<void> | null = null
  let pruneQueued = false
  let pruneTimer: ReturnType<typeof setTimeout> | null = null
  const pendingWrites = new Map<
    string,
    { readonly entry: CachedArtwork; readonly bytes: number; readonly generation: number }
  >()
  let pendingWriteBytes = 0
  const inFlightKeys = new Set<string>()
  const keyGenerations = new Map<string, number>()
  let activeWrites = 0
  let drainScheduled = false
  const drainWaiters: Array<() => void> = []

  const remember = (key: string, entry: CachedArtwork) => {
    const existing = memory.get(key)
    if (existing) {
      memoryBytes -= existing.bytes.byteLength
      memory.delete(key)
    }
    if (maxEntries <= 0 || entry.bytes.byteLength > maxBytes) return
    while (
      memory.size > 0 &&
      (memory.size >= maxEntries || memoryBytes + entry.bytes.byteLength > maxBytes)
    ) {
      const oldestKey = memory.keys().next().value
      if (oldestKey === undefined) break
      const oldest = memory.get(oldestKey)
      if (oldest) memoryBytes -= oldest.bytes.byteLength
      memory.delete(oldestKey)
    }
    memory.set(key, entry)
    memoryBytes += entry.bytes.byteLength
  }

  const ensureDir = () => {
    if (!cacheDir) return Promise.resolve()
    dirReady ??= mkdir(cacheDir, { recursive: true }).then(() => undefined)
    return dirReady
  }

  const fileFor = (key: string) =>
    join(cacheDir as string, `${createHash("sha256").update(key).digest("hex")}.art`)

  const runPrune = async () => {
    if (!cacheDir) return
    try {
      const names = (await readdir(cacheDir)).filter((name) => name.endsWith(".art"))
      const files: Array<{
        readonly path: string
        readonly size: number
        readonly mtimeMs: number
      }> = []
      let totalBytes = 0
      for (let offset = 0; offset < names.length; offset += PRUNE_IO_BATCH_SIZE) {
        const batch = names.slice(offset, offset + PRUNE_IO_BATCH_SIZE)
        const stats = await Promise.all(
          batch.map(async (name) => {
            const path = join(cacheDir, name)
            const info = await stat(path).catch(() => null)
            return info && info.isFile() ? { path, size: info.size, mtimeMs: info.mtimeMs } : null
          })
        )
        for (let i = 0; i < stats.length; i++) {
          const item = stats[i]
          if (!item) continue
          totalBytes += item.size
          files.push(item)
        }
      }
      if (files.length <= maxDiskEntries && totalBytes <= maxDiskBytes) return
      files.sort((a, b) => a.mtimeMs - b.mtimeMs)
      const toRemove: string[] = []
      let remaining = files.length
      for (const file of files) {
        if (remaining <= maxDiskEntries && totalBytes <= maxDiskBytes) break
        toRemove.push(file.path)
        remaining--
        totalBytes -= file.size
      }
      for (let offset = 0; offset < toRemove.length; offset += PRUNE_IO_BATCH_SIZE) {
        const batch = toRemove.slice(offset, offset + PRUNE_IO_BATCH_SIZE)
        await Promise.all(batch.map((path) => unlink(path).catch(() => undefined)))
      }
    } catch {
      // Best-effort cache maintenance.
    }
  }

  const startPruneNow = () => {
    if (!cacheDir) return
    if (pruneTimer !== null) {
      clearTimeout(pruneTimer)
      pruneTimer = null
    }
    if (prunePromise !== null) {
      pruneQueued = true
      return
    }
    const loop = async () => {
      do {
        pruneQueued = false
        await runPrune()
      } while (pruneQueued)
    }
    prunePromise = loop().finally(() => {
      prunePromise = null
    })
  }

  const schedulePrune = () => {
    if (!cacheDir || pruneTimer !== null) return
    if (prunePromise !== null) {
      pruneQueued = true
      return
    }
    // Defer pruning slightly so bursts of artwork deliveries never contend on libuv threads.
    pruneTimer = setTimeout(() => {
      pruneTimer = null
      startPruneNow()
    }, 25)
    pruneTimer.unref?.()
  }

  const notifyDrained = () => {
    if (activeWrites === 0 && pendingWrites.size === 0) {
      keyGenerations.clear()
      if (drainWaiters.length > 0) {
        const waiters = drainWaiters.splice(0)
        for (let i = 0; i < waiters.length; i++) waiters[i]!()
      }
    }
  }

  const pickNextWrite = () => {
    for (const [key, item] of pendingWrites) {
      if (inFlightKeys.has(key)) continue
      pendingWrites.delete(key)
      pendingWriteBytes -= item.bytes
      return { key, ...item }
    }
    return undefined
  }

  const pumpWrites = () => {
    while (activeWrites < DISK_WRITE_CONCURRENCY && pendingWrites.size > 0) {
      const next = pickNextWrite()
      if (!next) break
      activeWrites++
      inFlightKeys.add(next.key)
      void (async () => {
        let partial: string | null = null
        try {
          await ensureDir()
          const target = fileFor(next.key)
          partial = `${target}.${process.pid}.${++partSeq}.part`
          await writeFile(partial, encodeDiskEntry(next.entry))
          if (keyGenerations.get(next.key) !== next.generation) {
            await unlink(partial).catch(() => undefined)
            partial = null
            return
          }
          await rename(partial, target)
          partial = null
          diskWrites++
          if (diskWrites > maxDiskEntries || diskWrites % 16 === 0) schedulePrune()
        } catch {
          if (partial !== null) await unlink(partial).catch(() => undefined)
          // Cache write errors never fail image delivery.
        } finally {
          inFlightKeys.delete(next.key)
          activeWrites--
          if (pendingWrites.size > 0) pumpWrites()
          notifyDrained()
        }
      })()
    }
  }

  const enqueueDiskWrite = (key: string, entry: CachedArtwork) => {
    const generation = (keyGenerations.get(key) ?? 0) + 1
    keyGenerations.set(key, generation)
    const bytes = entry.bytes.byteLength
    const existing = pendingWrites.get(key)
    if (existing !== undefined) {
      pendingWrites.delete(key)
      pendingWriteBytes -= existing.bytes
    }
    if (bytes > maxPendingWriteBytes) {
      // Best-effort disk write exceeds total pending budget; skip without unbounded queueing.
      notifyDrained()
      return
    }
    if (pendingWriteBytes + bytes > maxPendingWriteBytes) {
      // Over pending-write byte budget: drop this best-effort disk persistence write.
      notifyDrained()
      return
    }
    pendingWrites.set(key, { entry, bytes, generation })
    pendingWriteBytes += bytes
    if (!drainScheduled) {
      drainScheduled = true
      setImmediate(() => {
        drainScheduled = false
        pumpWrites()
      })
    }
  }

  const flush = async () => {
    if (pendingWrites.size > 0 || activeWrites > 0) {
      pumpWrites()
      if (pendingWrites.size > 0 || activeWrites > 0) {
        await new Promise<void>((resolve) => {
          drainWaiters.push(resolve)
        })
      }
    }
    if (pruneTimer !== null) startPruneNow()
    for (;;) {
      const activePrune = prunePromise
      if (activePrune === null) break
      await activePrune
      if (pruneTimer !== null) startPruneNow()
    }
  }

  return {
    get: (key) => {
      const hit = memory.get(key)
      if (hit) {
        // Touch LRU order.
        memory.delete(key)
        memory.set(key, hit)
        return hit
      }
      if (!cacheDir) return null
      return (async () => {
        try {
          const raw = await readFile(fileFor(key))
          const decoded = decodeDiskEntry(raw)
          if (!decoded) return null
          remember(key, decoded)
          return decoded
        } catch {
          return null
        }
      })()
    },
    set: (key, entry) => {
      remember(key, entry)
      if (!cacheDir) return
      // Persist to disk off the critical image-delivery response path.
      enqueueDiskWrite(key, entry)
    },
    flush
  }
}

const defaultArtworkCache = createArtworkCache()

type ArtworkFetchResult =
  | { readonly kind: "ok"; readonly entry: CachedArtwork }
  | { readonly kind: "status"; readonly status: number }
  | { readonly kind: "networkError" }

const inFlightArtwork = new WeakMap<ArtworkCache, Map<string, Promise<ArtworkFetchResult>>>()

// Keep the most recently requested resize only while its original is held.
const resizedArtwork = new WeakMap<
  CachedArtwork,
  { readonly size: number; readonly resize: ArtworkResizer; readonly entry: Promise<CachedArtwork> }
>()

const raceAbort = <T>(promise: Promise<T>, signal: AbortSignal): Promise<T> => {
  if (signal.aborted) return Promise.reject(signal.reason ?? new Error("Aborted"))
  return new Promise<T>((resolve, reject) => {
    const onAbort = () => reject(signal.reason ?? new Error("Aborted"))
    signal.addEventListener("abort", onAbort, { once: true })
    promise.then(
      (value) => {
        signal.removeEventListener("abort", onAbort)
        resolve(value)
      },
      (error) => {
        signal.removeEventListener("abort", onAbort)
        reject(error)
      }
    )
  })
}

class ArtworkTooLargeError extends Error {
  constructor() {
    super("Artwork is too large.")
  }
}

const readBoundedBytes = async (response: Response, limit: number): Promise<Uint8Array> => {
  if (!response.body) return new Uint8Array(0)
  const reader = response.body.getReader()
  const chunks: Array<Uint8Array> = []
  let total = 0
  let complete = false
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      total += value.byteLength
      if (total > limit) throw new ArtworkTooLargeError()
      chunks.push(value)
    }
    complete = true
    const combined = new Uint8Array(total)
    let offset = 0
    for (const chunk of chunks) {
      combined.set(chunk, offset)
      offset += chunk.byteLength
    }
    return combined
  } finally {
    if (!complete) await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
}

const artworkResponse = (entry: CachedArtwork, ifNoneMatch: string | null): Response => {
  const age = Math.max(0, Math.floor((Date.now() - entry.cachedAt) / 1000))
  const cacheControl = /\bmax-age=(\d+)\b/i.test(entry.cacheControl)
    ? entry.cacheControl.replace(
        /\bmax-age=(\d+)\b/i,
        (_, seconds: string) => `max-age=${Math.min(Number(seconds), artworkMaxAge)}`
      )
    : `${entry.cacheControl}, max-age=${artworkMaxAge}`
  const headers = new Headers({
    etag: entry.etag,
    "cache-control": cacheControl,
    age: String(age),
    "content-security-policy": "default-src 'none'; sandbox",
    "x-content-type-options": "nosniff"
  })
  if (matchesIfNoneMatch(ifNoneMatch, entry.etag)) {
    return new Response(null, { status: 304, headers })
  }
  headers.set("content-type", entry.contentType)
  headers.set("content-length", String(entry.bytes.byteLength))
  return new Response(new Uint8Array(entry.bytes), { status: 200, headers })
}

/** Deliver publisher bytes to the app without exposing publisher HTTP headers or error bodies. */
export const publisherMedia = async (
  request: Request,
  url: URL,
  kind: "audio" | "artwork",
  fetcher: PublisherFetch = fetch,
  options?: PublisherMediaOptions
) => {
  const head = request.method === "HEAD"
  if (request.method !== "GET" && !(kind === "audio" && head))
    return new Response(null, { status: 405 })
  const value = url.searchParams.get("url")
  if (!value || value.length > 8192) return new Response(null, { status: 400 })
  let address: URL
  try {
    address = publisherUrl(value)
  } catch {
    return new Response(null, { status: 400 })
  }

  if (kind === "artwork") {
    const size = bucketArtworkSize(url.searchParams.get("size"))
    const cache = options?.artworkCache === undefined ? defaultArtworkCache : options.artworkCache
    const cacheKey = address.href
    const ifNoneMatch = request.headers.get("if-none-match")

    const fetchArtwork = async (signal?: AbortSignal): Promise<ArtworkFetchResult> => {
      const timeout = new AbortController()
      const timer = setTimeout(() => timeout.abort(), 30_000)
      try {
        const upstream = await requestPublisher(
          fetcher,
          address.href,
          { accept: artworkAccept },
          signal ? AbortSignal.any([signal, timeout.signal]) : timeout.signal,
          30_000
        )
        const type = upstream.headers.get("content-type") ?? ""
        if (!upstream.ok || !imageType.test(type)) {
          await upstream.body?.cancel()
          return { kind: "status", status: upstream.ok ? 415 : upstream.status }
        }
        const length = upstream.headers.get("content-length")
        if (length && Number(length) > imageLimit) {
          await upstream.body?.cancel()
          return { kind: "status", status: 413 }
        }
        const bytes = await readBoundedBytes(upstream, imageLimit)
        const entry: CachedArtwork = {
          bytes,
          contentType: type,
          etag: etagFor(bytes),
          cacheControl: upstream.headers.get("cache-control") || defaultArtworkCacheControl,
          cachedAt: Date.now()
        }
        if (cache) {
          const write = cache.set(cacheKey, entry)
          if (write instanceof Promise) await write
        }
        return { kind: "ok", entry }
      } catch (error) {
        if (error instanceof ArtworkTooLargeError) return { kind: "status", status: 413 }
        return { kind: "networkError" }
      } finally {
        clearTimeout(timer)
      }
    }

    let result: ArtworkFetchResult
    if (cache) {
      let bucket = inFlightArtwork.get(cache)
      if (!bucket) {
        bucket = new Map()
        inFlightArtwork.set(cache, bucket)
      }
      let pending = bucket.get(cacheKey)
      if (!pending) {
        pending = (async (): Promise<ArtworkFetchResult> => {
          const cached = await cache.get(cacheKey)
          if (cached && Date.now() - cached.cachedAt < artworkMaxAge * 1000) {
            return { kind: "ok", entry: cached }
          }
          const fetched = await fetchArtwork()
          return cached && fetched.kind === "networkError" ? { kind: "ok", entry: cached } : fetched
        })().finally(() => {
          bucket.delete(cacheKey)
        })
        bucket.set(cacheKey, pending)
      }
      try {
        result = await raceAbort(pending, request.signal)
      } catch {
        return Response.error()
      }
    } else {
      result = await fetchArtwork(request.signal)
    }
    if (result.kind === "status") return new Response(null, { status: result.status })
    if (result.kind === "networkError") {
      if (cache) {
        // Versions that cached each size separately can still supply artwork offline.
        for (const legacySize of new Set([size, null, ...artworkSizes.toReversed()])) {
          const stale = await cache.get(`${cacheKey}#${legacySize ?? "orig"}`)
          if (stale) return artworkResponse(stale, ifNoneMatch)
        }
      }
      return Response.error()
    }
    const original = result.entry
    const resize = options?.resizeArtwork
    if (size === null || !resize) return artworkResponse(original, ifNoneMatch)

    let variant = resizedArtwork.get(original)
    if (variant?.size !== size || variant.resize !== resize) {
      const entry = (async () => {
        try {
          const resized = await resize(original.bytes, size, original.contentType)
          if (resized && resized.bytes.byteLength > 0) {
            return { ...original, ...resized, etag: etagFor(resized.bytes) }
          }
        } catch {
          // Serve the validated original bytes if resizing fails.
        }
        return original
      })()
      variant = { size, resize, entry }
      resizedArtwork.set(original, variant)
    }
    return artworkResponse(await variant.entry, ifNoneMatch)
  }

  const requestHeaders: Record<string, string> = { "accept-encoding": "identity" }
  const range = request.headers.get("range")
  if (range) {
    if (!/^bytes=(?:\d+-\d*|-\d+)$/.test(range)) return new Response(null, { status: 416 })
    requestHeaders.range = range
  }
  const upstreamFetcher: PublisherFetch = head
    ? (target, init) => fetcher(target, { ...init, method: "HEAD" })
    : fetcher
  const timeout = new AbortController()
  const timer = setTimeout(() => timeout.abort(), 30_000)
  try {
    const upstream = await requestPublisher(
      upstreamFetcher,
      address.href,
      requestHeaders,
      AbortSignal.any([request.signal, timeout.signal]),
      null
    )
    const type = upstream.headers.get("content-type") ?? ""
    const allowed = type === "" || audioType.test(type)
    if (!upstream.ok || !allowed) {
      await upstream.body?.cancel()
      return new Response(null, { status: upstream.ok ? 415 : upstream.status })
    }
    const headers = new Headers({
      "content-type": type || "application/octet-stream",
      "content-security-policy": "default-src 'none'; sandbox",
      "x-content-type-options": "nosniff"
    })
    for (const key of ["cache-control", "accept-ranges", "content-range"]) {
      const headerValue = upstream.headers.get(key)
      if (headerValue) headers.set(key, headerValue)
    }
    const length = upstream.headers.get("content-length")
    if (length && !upstream.headers.has("content-encoding")) headers.set("content-length", length)
    if (head) {
      await upstream.body?.cancel()
      return new Response(null, { headers, status: upstream.status })
    }
    return new Response(upstream.body, { headers, status: upstream.status })
  } catch {
    return Response.error()
  } finally {
    clearTimeout(timer)
  }
}
