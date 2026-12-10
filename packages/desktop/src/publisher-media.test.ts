import { mkdtemp, readdir, rm } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it, vi } from "vitest"
import {
  artworkSizes,
  bucketArtworkSize,
  createArtworkCache,
  publisherMedia
} from "./publisher-media.ts"

const request = (headers?: HeadersInit, resource = "/audio-download") => {
  const url = new URL(`app://podlist${resource}`)
  url.searchParams.set("url", "https://publisher.example/resource")
  return { url, input: new Request(url, headers ? { headers } : {}) }
}

describe("publisher media", () => {
  it.each(["file:///etc/hosts", "https://user:password@publisher.example/resource", "not a URL"])(
    "rejects an invalid publisher address before fetching (%s)",
    async (address) => {
      const { url } = request()
      url.searchParams.set("url", address)
      const fetcher = vi.fn(async () => new Response())
      const response = await publisherMedia(new Request(url), url, "audio", fetcher)
      expect(response.status).toBe(400)
      expect(response.body).toBeNull()
      expect(fetcher).not.toHaveBeenCalled()
    }
  )

  it("passes through byte ranges and omits Chromium cookies", async () => {
    const { url, input } = request({ range: "bytes=4-7", cookie: "outside=1" })
    const fetcher = vi.fn(
      async () =>
        new Response("2345", {
          status: 206,
          headers: {
            "content-type": "audio/mpeg",
            "content-range": "bytes 4-7/8",
            "content-length": "4",
            "set-cookie": "upstream=1"
          }
        })
    )
    const response = await publisherMedia(input, url, "audio", fetcher)
    expect(fetcher).toHaveBeenCalledWith(
      "https://publisher.example/resource",
      expect.objectContaining({
        credentials: "omit",
        headers: { range: "bytes=4-7", "accept-encoding": "identity", "user-agent": "PodList/1.0" }
      })
    )
    expect(response.status).toBe(206)
    expect(response.headers.get("content-range")).toBe("bytes 4-7/8")
    expect(response.headers.has("set-cookie")).toBe(false)
    expect(await response.text()).toBe("2345")
  })

  it("rejects unexpected content and strips upstream error bodies", async () => {
    const { url, input } = request(undefined, "/publisher/artwork")
    const fetcher = vi.fn(
      async () =>
        new Response("<script>bad()</script>", {
          headers: { "content-type": "text/html" }
        })
    )
    const response = await publisherMedia(input, url, "artwork", fetcher)
    expect(response.status).toBe(415)
    expect(response.body).toBeNull()
    fetcher.mockResolvedValueOnce(new Response("private error", { status: 403 }))
    const failed = await publisherMedia(input, url, "artwork", fetcher)
    expect(failed.status).toBe(403)
    expect(failed.body).toBeNull()
  })

  it("buckets artwork ?size= into supported dimensions and ignores invalid values", () => {
    expect(artworkSizes).toEqual([64, 96, 128, 192, 256, 384, 512])
    expect(bucketArtworkSize(null)).toBeNull()
    expect(bucketArtworkSize("")).toBeNull()
    expect(bucketArtworkSize("abc")).toBeNull()
    expect(bucketArtworkSize("0")).toBeNull()
    expect(bucketArtworkSize("-10")).toBeNull()
    expect(bucketArtworkSize("32")).toBe(64)
    expect(bucketArtworkSize("64")).toBe(64)
    expect(bucketArtworkSize("80")).toBe(96)
    expect(bucketArtworkSize("128")).toBe(128)
    expect(bucketArtworkSize("200")).toBe(256)
    expect(bucketArtworkSize("256")).toBe(256)
    expect(bucketArtworkSize("300")).toBe(384)
    expect(bucketArtworkSize("512")).toBe(512)
    expect(bucketArtworkSize("3000")).toBe(512)
  })

  it("negotiates modern artwork formats without forcing identity encoding and applies default Cache-Control", async () => {
    const cache = createArtworkCache()
    const { url, input } = request(undefined, "/publisher/artwork")
    const payload = new Uint8Array([1, 2, 3, 4])
    const fetcher = vi.fn(
      async () =>
        new Response(payload, {
          headers: { "content-type": "image/jpeg" }
        })
    )
    const response = await publisherMedia(input, url, "artwork", fetcher, { artworkCache: cache })
    expect(response.status).toBe(200)
    expect(fetcher).toHaveBeenCalledTimes(1)
    const init = (fetcher.mock.calls[0] as unknown as [string, RequestInit])[1]
    const sentHeaders = init.headers as Record<string, string>
    expect(sentHeaders.accept).toBe("image/avif, image/webp, image/*;q=0.8")
    expect(sentHeaders["accept-encoding"]).toBeUndefined()
    expect(response.headers.get("cache-control")).toBe("public, max-age=604800")
    expect(response.headers.get("etag")).toMatch(/^"[0-9a-f]{16}"$/)
    expect(response.headers.get("content-security-policy")).toBe("default-src 'none'; sandbox")
    expect(response.headers.get("x-content-type-options")).toBe("nosniff")
    expect(new Uint8Array(await response.arrayBuffer())).toEqual(payload)
  })

  it("resizes artwork to the bucketed ?size=, caches results, and answers matching If-None-Match with 304", async () => {
    const cache = createArtworkCache()
    const url = new URL("app://podlist/publisher/artwork")
    url.searchParams.set("url", "https://publisher.example/cover.jpg")
    url.searchParams.set("size", "200")
    const original = new Uint8Array(4096).fill(7)
    const resizedBytes = new Uint8Array([9, 8, 7])
    const fetcher = vi.fn(
      async () =>
        new Response(original, {
          headers: { "content-type": "image/jpeg", "cache-control": "public, max-age=3600" }
        })
    )
    const resizeArtwork = vi.fn((bytes: Uint8Array, size: number, contentType: string) => {
      expect(bytes).toEqual(original)
      expect(size).toBe(256)
      expect(contentType).toBe("image/jpeg")
      return { bytes: resizedBytes, contentType: "image/webp" }
    })

    const first = await publisherMedia(new Request(url), url, "artwork", fetcher, {
      artworkCache: cache,
      resizeArtwork
    })
    expect(first.status).toBe(200)
    expect(first.headers.get("content-type")).toBe("image/webp")
    expect(first.headers.get("cache-control")).toBe("public, max-age=3600")
    const etag = first.headers.get("etag")
    expect(etag).toBeTruthy()
    expect(new Uint8Array(await first.arrayBuffer())).toEqual(resizedBytes)

    // Second request hits cache without fetching or resizing again.
    const second = await publisherMedia(new Request(url), url, "artwork", fetcher, {
      artworkCache: cache,
      resizeArtwork
    })
    expect(second.status).toBe(200)
    expect(new Uint8Array(await second.arrayBuffer())).toEqual(resizedBytes)
    expect(fetcher).toHaveBeenCalledTimes(1)
    expect(resizeArtwork).toHaveBeenCalledTimes(1)

    // Conditional request with matching ETag (including weak form) returns 304 with no body.
    const notModified = await publisherMedia(
      new Request(url, { headers: { "if-none-match": `W/${etag}` } }),
      url,
      "artwork",
      fetcher,
      { artworkCache: cache, resizeArtwork }
    )
    expect(notModified.status).toBe(304)
    expect(notModified.body).toBeNull()
    expect(notModified.headers.get("etag")).toBe(etag)
    expect(fetcher).toHaveBeenCalledTimes(1)
  })

  it("persists cached artwork to disk and enforces bounded disk/memory cache limits", async () => {
    const dir = await mkdtemp(join(tmpdir(), "podlist-artwork-test-"))
    try {
      const cache1 = createArtworkCache({
        cacheDir: dir,
        maxEntries: 2,
        maxDiskEntries: 2
      })
      const fetchCover = (name: string) => {
        const url = new URL("app://podlist/publisher/artwork")
        url.searchParams.set("url", `https://publisher.example/${name}.jpg`)
        const fetcher = vi.fn(
          async () =>
            new Response(new Uint8Array([1, 2, name.charCodeAt(0)]), {
              headers: { "content-type": "image/jpeg" }
            })
        )
        return { url, fetcher }
      }

      const first = fetchCover("alpha")
      const res1 = await publisherMedia(
        new Request(first.url),
        first.url,
        "artwork",
        first.fetcher,
        {
          artworkCache: cache1
        }
      )
      expect(res1.status).toBe(200)
      expect(first.fetcher).toHaveBeenCalledTimes(1)
      await cache1.flush?.()

      // Fresh cache pointing to the same disk dir serves alpha without hitting network.
      const cache2 = createArtworkCache({ cacheDir: dir, maxEntries: 2, maxDiskEntries: 2 })
      const hitFromDisk = await publisherMedia(
        new Request(first.url),
        first.url,
        "artwork",
        first.fetcher,
        { artworkCache: cache2 }
      )
      expect(hitFromDisk.status).toBe(200)
      expect(first.fetcher).toHaveBeenCalledTimes(1)
      expect(new Uint8Array(await hitFromDisk.arrayBuffer())).toEqual(
        new Uint8Array([1, 2, "alpha".charCodeAt(0)])
      )

      // Writing two more entries triggers bounded disk pruning down to maxDiskEntries = 2.
      for (const name of ["beta", "gamma"]) {
        const cover = fetchCover(name)
        const res = await publisherMedia(
          new Request(cover.url),
          cover.url,
          "artwork",
          cover.fetcher,
          { artworkCache: cache1 }
        )
        expect(res.status).toBe(200)
      }
      await cache1.flush?.()
      const files = (await readdir(dir)).filter((f) => f.endsWith(".art"))
      expect(files.length).toBeLessThanOrEqual(2)
    } finally {
      await rm(dir, { recursive: true, force: true })
    }
  })

  it("enforces the 16 MiB artwork cap on both Content-Length and streamed bodies", async () => {
    const cache = createArtworkCache()
    const { url, input } = request(undefined, "/publisher/artwork")
    const overDeclared = vi.fn(
      async () =>
        new Response(new Uint8Array([1]), {
          headers: {
            "content-type": "image/png",
            "content-length": String(16 * 1024 * 1024 + 1)
          }
        })
    )
    const declaredRes = await publisherMedia(input, url, "artwork", overDeclared, {
      artworkCache: cache
    })
    expect(declaredRes.status).toBe(413)

    // Stream exceeding 16 MiB without Content-Length also returns 413.
    const chunk = new Uint8Array(1024 * 1024)
    const overStreamed = vi.fn(async () => {
      let sent = 0
      const stream = new ReadableStream<Uint8Array>({
        pull(controller) {
          if (sent >= 17) controller.close()
          else {
            sent++
            controller.enqueue(chunk)
          }
        }
      })
      return new Response(stream, { headers: { "content-type": "image/png" } })
    })
    const streamedRes = await publisherMedia(input, url, "artwork", overStreamed, {
      artworkCache: cache
    })
    expect(streamedRes.status).toBe(413)
  })

  it("supports HEAD probes for audio while rejecting HEAD for artwork", async () => {
    const { url } = request()
    const headAudio = new Request(url, { method: "HEAD" })
    const fetcher = vi.fn(
      async () =>
        new Response(null, {
          status: 200,
          headers: {
            "content-type": "audio/mpeg",
            "content-length": "12345",
            "accept-ranges": "bytes"
          }
        })
    )
    const response = await publisherMedia(headAudio, url, "audio", fetcher)
    expect(response.status).toBe(200)
    expect(response.body).toBeNull()
    expect(response.headers.get("content-length")).toBe("12345")
    expect(response.headers.get("accept-ranges")).toBe("bytes")
    expect(response.headers.get("content-security-policy")).toBe("default-src 'none'; sandbox")
    expect(response.headers.get("x-content-type-options")).toBe("nosniff")
    expect(fetcher).toHaveBeenCalledWith(
      "https://publisher.example/resource",
      expect.objectContaining({ method: "HEAD" })
    )

    const artworkUrl = new URL("app://podlist/publisher/artwork")
    artworkUrl.searchParams.set("url", "https://publisher.example/cover.jpg")
    const headArtwork = await publisherMedia(
      new Request(artworkUrl, { method: "HEAD" }),
      artworkUrl,
      "artwork",
      fetcher
    )
    expect(headArtwork.status).toBe(405)
  })

  it("caps pending disk write bytes and serializes same-key writes so latest wins", async () => {
    const cacheDir = await mkdtemp(join(tmpdir(), "podlist-art-queue-"))
    try {
      // 1. Same-key rapid writes: latest generation must win on disk.
      const serialCache = createArtworkCache({
        cacheDir,
        maxEntries: 0,
        maxPendingWriteBytes: 1024 * 1024
      })
      for (let i = 1; i <= 25; i++) {
        serialCache.set("same-key", {
          bytes: new TextEncoder().encode(`payload-v${i}-${"x".repeat((26 - i) * 64)}`),
          contentType: "image/png",
          etag: `"v${i}"`,
          cacheControl: "public, max-age=60"
        })
      }
      await serialCache.flush?.()
      const readBack = createArtworkCache({ cacheDir, maxEntries: 16 })
      const loaded = await readBack.get("same-key")
      expect(loaded?.etag).toBe('"v25"')

      // 2. Pending write byte budget: oversized or over-budget best-effort writes are dropped.
      const budgetDir = await mkdtemp(join(tmpdir(), "podlist-art-budget-"))
      try {
        const boundedCache = createArtworkCache({
          cacheDir: budgetDir,
          maxEntries: 0,
          maxPendingWriteBytes: 100
        })
        boundedCache.set("fits-1", {
          bytes: new Uint8Array(60).fill(1),
          contentType: "image/png",
          etag: '"f1"',
          cacheControl: "public, max-age=60"
        })
        boundedCache.set("dropped-over-budget", {
          bytes: new Uint8Array(60).fill(2),
          contentType: "image/png",
          etag: '"drop"',
          cacheControl: "public, max-age=60"
        })
        await boundedCache.flush?.()
        const verifier = createArtworkCache({ cacheDir: budgetDir, maxEntries: 16 })
        expect((await verifier.get("fits-1"))?.etag).toBe('"f1"')
        expect(await verifier.get("dropped-over-budget")).toBeNull()
      } finally {
        await rm(budgetDir, { recursive: true, force: true })
      }
    } finally {
      await rm(cacheDir, { recursive: true, force: true })
    }
  })
})
