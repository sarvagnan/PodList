import { describe, expect, it, vi } from "@effect/vitest"
import { initialProbeBytes } from "@podlist/feeds/id3"
import { publisherFeeds } from "@podlist/feeds/publisher"

const feed =
  '<rss><channel><title>Test Feed</title><item><title>Episode</title><guid>one</guid><enclosure url="https://example.com/one.mp3" /></item></channel></rss>'

const buildId3 = (title: string, paddingBytes = 0) => {
  const syncsafe = (n: number) => [(n >> 21) & 127, (n >> 14) & 127, (n >> 7) & 127, n & 127]
  const u32 = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
  const frame = (id: string, body: Array<number>) => [
    ...Buffer.from(id),
    ...syncsafe(body.length),
    0,
    0,
    ...body
  ]
  const leading = paddingBytes > 0 ? frame("APIC", new Array<number>(paddingBytes).fill(0x2a)) : []
  const tit2 = frame("TIT2", [3, ...Buffer.from(title, "utf8")])
  const chap = frame("CHAP", [
    ...Buffer.from("ch0"),
    0,
    ...u32(1000),
    ...u32(2000),
    ...u32(0xffffffff),
    ...u32(0xffffffff),
    ...tit2
  ])
  const frames = [...leading, ...chap]
  const tagLength = 10 + frames.length
  const audio = new Uint8Array(64 * 1024)
  const file = new Uint8Array(tagLength + audio.length)
  file.set([...Buffer.from("ID3"), 4, 0, 0, ...syncsafe(frames.length), ...frames], 0)
  file.set(audio, tagLength)
  return { file, tagLength }
}

describe("publisher feeds", () => {
  it("reads RSS without credentials and returns validators for the next check", async () => {
    const fetch = vi.fn(
      async (_url: string, _init: RequestInit) =>
        new Response(feed, {
          headers: { etag: '"version1"', "last-modified": "Mon, 23 Nov 2026 00:00:00 GMT" }
        })
    )
    const publisher = publisherFeeds(fetch)
    expect(await publisher.read("https://example.com/feed")).toMatchObject({
      kind: "updated",
      feed: { title: "Test Feed", episodes: [{ guid: "one" }] },
      validators: { etag: '"version1"', lastModified: "Mon, 23 Nov 2026 00:00:00 GMT" }
    })
    fetch.mockResolvedValueOnce(new Response(null, { status: 304 }))
    expect(
      await publisher.read("https://example.com/feed", { etag: '"version1"', lastModified: null })
    ).toEqual({
      kind: "notModified"
    })
    expect(fetch.mock.calls[1]?.[1]).toMatchObject({
      credentials: "omit",
      headers: { "if-none-match": '"version1"' }
    })
  })

  it("validates redirects before issuing the next request", async () => {
    const fetch = vi.fn(
      async () =>
        new Response(null, { status: 302, headers: { location: "https://user@example.com/feed" } })
    )
    await expect(publisherFeeds(fetch).read("https://example.com/feed")).rejects.toThrow(
      "feed address"
    )
    expect(fetch).toHaveBeenCalledTimes(1)
  })

  it("uses Apple's public directory for names and reads addresses directly", async () => {
    const fetch = vi.fn(async (_url: string) =>
      Response.json({
        results: [
          { collectionName: "Test Feed", feedUrl: "https://example.com/feed" },
          { collectionName: "Duplicate", feedUrl: "https://example.com/feed" },
          { collectionName: "No feed" }
        ]
      })
    )
    const publisher = publisherFeeds(fetch)
    expect(await publisher.search(" test & more ")).toMatchObject([
      { title: "Test Feed", feedUrl: "https://example.com/feed", source: "itunes" }
    ])
    const url = new URL(fetch.mock.calls[0]?.[0] ?? "")
    expect(url.origin).toBe("https://itunes.apple.com")
    expect(url.searchParams.get("term")).toBe("test & more")
    fetch.mockResolvedValueOnce(new Response(feed))
    expect(await publisher.search("https://example.com/feed")).toMatchObject([
      { title: "Test Feed", feedUrl: "https://example.com/feed", source: "feed" }
    ])
    expect(fetch.mock.calls[1]?.[0]).toBe("https://example.com/feed")
  })
  it("reports permanent 301/308 redirect targets and updated 304 validators", async () => {
    const fetch = vi.fn(async (url: string, init: RequestInit) => {
      if (url === "https://old.example.com/feed") {
        return new Response(null, {
          status: 301,
          headers: { location: "https://new.example.com/feed" }
        })
      }
      const headers = new Headers(init.headers)
      if (headers.get("if-none-match") === '"v1"') {
        return new Response(null, { status: 304, headers: { etag: '"v2"' } })
      }
      return new Response(feed, { status: 200, headers: { etag: '"v1"' } })
    })
    const publisher = publisherFeeds(fetch)
    expect(await publisher.read("https://old.example.com/feed")).toMatchObject({
      kind: "updated",
      resolvedUrl: "https://new.example.com/feed",
      validators: { etag: '"v1"', lastModified: null }
    })
    expect(
      await publisher.read("https://new.example.com/feed", { etag: '"v1"', lastModified: null })
    ).toEqual({
      kind: "notModified",
      validators: { etag: '"v2"', lastModified: null }
    })
  })
})

describe("publisher audio Chapters", () => {
  it("requests a 16 KiB Stage 1 prefix and stops reading when a host ignores Range on non-ID3 audio", async () => {
    const cancelled = vi.fn()
    const fetch = vi.fn(
      async (_url: string, _init: RequestInit) =>
        new Response(
          new ReadableStream<Uint8Array>({
            pull(controller) {
              controller.enqueue(new Uint8Array(64 * 1024))
            },
            cancel: cancelled
          })
        )
    )
    expect(await publisherFeeds(fetch).audioChapters("https://example.com/audio.mp3")).toEqual([])
    expect(fetch).toHaveBeenCalledTimes(1)
    expect(fetch.mock.calls[0]?.[1]).toMatchObject({
      credentials: "omit",
      headers: { range: `bytes=0-${initialProbeBytes - 1}` }
    })
    expect(cancelled).toHaveBeenCalledOnce()
  })

  it("stops at Stage 1 when ID3 tag fits within 16 KiB and fetches exact remainder when larger", async () => {
    const small = buildId3("Small Chapter")
    const smallFetch = vi.fn(async (_url: string, init: RequestInit) => {
      const range = new Headers(init.headers).get("range")
      const match = range?.match(/^bytes=(\d+)-(\d+)$/)
      const slice = match ? small.file.subarray(Number(match[1]), Number(match[2]) + 1) : small.file
      return new Response(slice, { status: 206 })
    })
    expect(await publisherFeeds(smallFetch).audioChapters("https://example.com/small.mp3")).toEqual(
      [{ start: 1, title: "Small Chapter", artwork: null, url: null }]
    )
    expect(smallFetch).toHaveBeenCalledTimes(1)

    const large = buildId3("Large Chapter", 32 * 1024)
    const largeRanges: Array<string | null> = []
    const largeFetch = vi.fn(async (_url: string, init: RequestInit) => {
      const range = new Headers(init.headers).get("range")
      largeRanges.push(range)
      const match = range?.match(/^bytes=(\d+)-(\d+)$/)
      const slice = match ? large.file.subarray(Number(match[1]), Number(match[2]) + 1) : large.file
      return new Response(slice, { status: 206 })
    })
    expect(await publisherFeeds(largeFetch).audioChapters("https://example.com/large.mp3")).toEqual(
      [{ start: 1, title: "Large Chapter", artwork: null, url: null }]
    )
    expect(largeRanges).toEqual([
      `bytes=0-${initialProbeBytes - 1}`,
      `bytes=${initialProbeBytes}-${large.tagLength - 1}`
    ])
  })
})
