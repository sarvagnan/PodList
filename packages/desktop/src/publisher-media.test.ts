import { createHash } from "node:crypto"
import { mkdtemp, readdir, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { describe, expect, it, vi } from "vitest"
import { createArtworkCache, publisherMedia } from "./publisher-media.ts"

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

  it("shares the publisher original across concurrent and later artwork sizes", async () => {
    const cache = createArtworkCache()
    const original = new Uint8Array([1, 2, 3])
    const fetcher = vi.fn(
      async () =>
        new Response(original, {
          headers: { "content-type": "image/jpeg" }
        })
    )
    const resizeArtwork = vi.fn((bytes: Uint8Array, size: number) => {
      expect(bytes).toEqual(original)
      return { bytes: new Uint8Array([size / 64]), contentType: "image/webp" }
    })
    const get = async (size: number) => {
      const { url } = request(undefined, "/publisher/artwork")
      url.searchParams.set("size", String(size))
      const response = await publisherMedia(new Request(url), url, "artwork", fetcher, {
        artworkCache: cache,
        resizeArtwork
      })
      return new Uint8Array(await response.arrayBuffer())
    }
    expect(await Promise.all([get(256), get(512)])).toEqual([
      new Uint8Array([4]),
      new Uint8Array([8])
    ])
    expect(await get(256)).toEqual(new Uint8Array([4]))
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

  it("serves old per-size disk entries offline and refreshes them when connected", async () => {
    const dir = await mkdtemp(join(tmpdir(), "podlist-artwork-upgrade-"))
    const cache = createArtworkCache({ cacheDir: dir })
    try {
      const { url } = request(undefined, "/publisher/artwork")
      const key = `${url.searchParams.get("url")}#256`
      const oldFile = join(dir, `${createHash("sha256").update(key).digest("hex")}.art`)
      // The old layout had size in the key and no cachedAt in the metadata.
      const metadata = Buffer.from(
        JSON.stringify({
          contentType: "image/jpeg",
          etag: '"old-cover"',
          cacheControl: "public, max-age=604800"
        })
      )
      const header = Buffer.alloc(4)
      header.writeUInt32BE(metadata.length)
      await writeFile(oldFile, Buffer.concat([header, metadata, Buffer.from("old")]))
      const fetcher = vi.fn<() => Promise<Response>>(async () => {
        throw new Error("Offline")
      })
      const get = (size: number) => {
        url.searchParams.set("size", String(size))
        return publisherMedia(new Request(url), url, "artwork", fetcher, { artworkCache: cache })
      }
      const offline = await get(256)
      expect(offline.status).toBe(200)
      expect(offline.headers.get("etag")).toBe('"old-cover"')
      expect(await offline.text()).toBe("old")
      expect(await (await get(512)).text()).toBe("old")

      fetcher.mockResolvedValue(
        new Response("updated", { headers: { "content-type": "image/jpeg" } })
      )
      expect(await (await get(256)).text()).toBe("updated")
      expect(await (await get(512)).text()).toBe("updated")
      expect(fetcher).toHaveBeenCalledTimes(3)
    } finally {
      await cache.flush?.()
      await rm(dir, { recursive: true, force: true })
    }
  })

  it("refreshes artwork in memory and on disk after the existing seven-day max-age", async () => {
    const dir = await mkdtemp(join(tmpdir(), "podlist-artwork-expiry-"))
    const clock = vi.spyOn(Date, "now")
    try {
      const start = clock()
      const age = 7 * 24 * 60 * 60 * 1000
      const { url, input } = request(undefined, "/publisher/artwork")
      const fetcher = vi.fn(
        async () =>
          new Response("old", {
            headers: { "content-type": "image/jpeg" }
          })
      )
      const cache = createArtworkCache({ cacheDir: dir })
      const get = (artworkCache = cache) =>
        publisherMedia(input, url, "artwork", fetcher, { artworkCache })
      clock.mockReturnValue(start)
      expect(await (await get()).text()).toBe("old")
      await cache.flush?.()

      const reopened = createArtworkCache({ cacheDir: dir })
      clock.mockReturnValue(start + age - 1000)
      expect(await (await get(reopened)).text()).toBe("old")
      expect(fetcher).toHaveBeenCalledTimes(1)

      clock.mockReturnValue(start + age)
      fetcher.mockRejectedValueOnce(new Error("Offline"))
      expect(await (await get()).text()).toBe("old")
      fetcher.mockImplementation(
        async () =>
          new Response("new", {
            headers: { "content-type": "image/jpeg" }
          })
      )
      const diskOnly = createArtworkCache({ cacheDir: dir })
      expect(await (await get(diskOnly)).text()).toBe("new")
      await diskOnly.flush?.()
      expect(await (await get()).text()).toBe("new")
      expect(fetcher).toHaveBeenCalledTimes(4)
      await cache.flush?.()
    } finally {
      clock.mockRestore()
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
})
