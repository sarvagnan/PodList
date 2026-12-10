import { normalizeAppleDirectoryResults } from "./DirectoryResults.ts"
import { feedSizeLimit, type ParsedFeed, parseFeed } from "./FeedParser.ts"

import { conditionalFeedHeaders, type FeedValidators } from "./FeedPolling.ts"

import { fromId3, id3TagByteLength, initialProbeBytes, maxProbeBytes } from "./Id3Chapters.ts"

export type { FeedValidators } from "./FeedPolling.ts"

export type FeedRead =
  | {
      readonly kind: "notModified"
      readonly validators?: FeedValidators
      readonly resolvedUrl?: string
    }
  | {
      readonly kind: "updated"
      readonly feed: ParsedFeed
      readonly validators: FeedValidators
      readonly resolvedUrl?: string
    }

export interface DirectoryPodcast {
  readonly title: string
  readonly author: string | null
  readonly feedUrl: string
  readonly artworkUrl: string | null
  readonly source: "itunes" | "feed"
}

/** A fetch implementation supplied by the desktop host. */
export type PublisherFetch = (url: string, init: RequestInit) => Promise<Response>

const directoryUrl = "https://itunes.apple.com/search"
const directorySizeLimit = 2 * 1024 * 1024
const maxRedirects = 5
const redirectStatuses = new Set([301, 302, 303, 307, 308])
const permanentRedirectStatuses = new Set([301, 308])

export const publisherUrl = (address: string) => {
  const url = new URL(address)
  if (!["http:", "https:"].includes(url.protocol) || url.username || url.password)
    throw new Error("Enter an HTTP or HTTPS feed address.")
  url.hash = ""
  return url
}

const boundedText = async (response: Response, limit: number) => {
  const contentLength = Number(response.headers.get("content-length"))
  if (Number.isFinite(contentLength) && contentLength > limit) {
    await response.body?.cancel().catch(() => undefined)
    throw new Error("Publisher response is too large.")
  }
  const reader = response.body?.getReader()
  if (!reader) throw new Error("The publisher sent an empty response.")
  const decoder = new TextDecoder("utf-8", { fatal: true })
  const chunks: Array<string> = []
  let size = 0
  let complete = false
  try {
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      size += value.byteLength
      if (size > limit) throw new Error("Publisher response is too large.")
      chunks.push(decoder.decode(value, { stream: true }))
    }
    chunks.push(decoder.decode())
    complete = true
    return chunks.join("")
  } finally {
    if (!complete) await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
}

const readPrefix = async (response: Response, limit: number): Promise<Uint8Array> => {
  if (!response.body || limit <= 0) {
    await response.body?.cancel().catch(() => undefined)
    return new Uint8Array(0)
  }
  const prefix = new Uint8Array(limit)
  const reader = response.body.getReader()
  let length = 0
  try {
    while (length < prefix.length) {
      const { value, done } = await reader.read()
      if (done) break
      const chunk = value.subarray(0, prefix.length - length)
      prefix.set(chunk, length)
      length += chunk.length
    }
  } finally {
    await reader.cancel().catch(() => undefined)
    reader.releaseLock()
  }
  return prefix.subarray(0, length)
}

const nonEmpty = (value: unknown) => (typeof value === "string" && value.trim() ? value : null)

const directoryResults = (body: unknown): ReadonlyArray<DirectoryPodcast> => {
  if (!body || typeof body !== "object" || !("results" in body) || !Array.isArray(body.results))
    throw new Error("The podcast directory returned an invalid response.")
  return normalizeAppleDirectoryResults(body.results)
}

const requestPublisherWithRedirect = async (
  fetch: PublisherFetch,
  address: string,
  headers: Record<string, string>,
  cancel?: AbortSignal,
  timeoutMillis: number | null = 30_000
): Promise<{ readonly response: Response; readonly permanentUrl: string | null }> => {
  const timeout = timeoutMillis === null ? undefined : AbortSignal.timeout(timeoutMillis)
  const signal = cancel && timeout ? AbortSignal.any([cancel, timeout]) : (cancel ?? timeout)
  let url = publisherUrl(address)
  const initialHref = url.href
  let allPermanent = true
  let permanentUrl: string | null = null
  for (let redirects = 0; ; redirects++) {
    const response = await fetch(url.href, {
      cache: "no-store",
      credentials: "omit",
      headers: { ...headers, "user-agent": "PodList/1.0" },
      redirect: "manual",
      ...(signal ? { signal } : {})
    })
    if (!redirectStatuses.has(response.status)) {
      return {
        response,
        permanentUrl: permanentUrl !== null && permanentUrl !== initialHref ? permanentUrl : null
      }
    }
    const location = response.headers.get("location")
    await response.body?.cancel()
    if (!location || redirects >= maxRedirects)
      throw new Error("The publisher redirected too many times.")
    const next = publisherUrl(new URL(location, url).href)
    if (allPermanent && permanentRedirectStatuses.has(response.status)) {
      permanentUrl = next.href
    } else {
      allPermanent = false
    }
    // Feed validators describe the previous resource. Keep them on same-origin redirects.
    if (next.origin !== url.origin) headers = headers.range ? { range: headers.range } : {}
    url = next
  }
}

export const requestPublisher = async (
  fetch: PublisherFetch,
  address: string,
  headers: Record<string, string>,
  cancel?: AbortSignal,
  timeoutMillis: number | null = 30_000
) => (await requestPublisherWithRedirect(fetch, address, headers, cancel, timeoutMillis)).response

export const publisherFeeds = (fetch: PublisherFetch) => {
  const read = async (
    feedUrl: string,
    validators?: FeedValidators,
    signal?: AbortSignal
  ): Promise<FeedRead> => {
    const headers = conditionalFeedHeaders(validators)
    const { response, permanentUrl } = await requestPublisherWithRedirect(
      fetch,
      feedUrl,
      headers,
      signal
    )
    if (response.status === 304 && Object.keys(headers).length > 0) {
      await response.body?.cancel().catch(() => undefined)
      const etag = response.headers.get("etag")
      const lastModified = response.headers.get("last-modified")
      const updatedValidators =
        etag !== null || lastModified !== null
          ? {
              etag: etag ?? validators?.etag ?? null,
              lastModified: lastModified ?? validators?.lastModified ?? null
            }
          : undefined
      return {
        kind: "notModified",
        ...(updatedValidators ? { validators: updatedValidators } : {}),
        ...(permanentUrl ? { resolvedUrl: permanentUrl } : {})
      }
    }
    if (!response.ok) {
      await response.body?.cancel()
      throw new Error("Could not read the feed. Try again.")
    }
    return {
      kind: "updated",
      feed: parseFeed(await boundedText(response, feedSizeLimit)),
      validators: {
        etag: response.headers.get("etag"),
        lastModified: response.headers.get("last-modified")
      },
      ...(permanentUrl ? { resolvedUrl: permanentUrl } : {})
    }
  }

  const search = async (
    query: string,
    signal?: AbortSignal
  ): Promise<ReadonlyArray<DirectoryPodcast>> => {
    const text = query.trim()
    if (!text) return []
    if (/^https?:\/\//i.test(text)) {
      const result = await read(text, undefined, signal)
      if (result.kind !== "updated") return []
      const { title, author, artworkUrl } = result.feed
      return [{ title, author, artworkUrl, feedUrl: text, source: "feed" }]
    }
    const url = new URL(directoryUrl)
    url.search = new URLSearchParams({
      media: "podcast",
      entity: "podcast",
      limit: "30",
      term: text
    }).toString()
    const response = await requestPublisher(fetch, url.href, {}, signal)
    if (!response.ok) {
      await response.body?.cancel()
      throw new Error("Could not reach the podcast directory. Try again.")
    }
    return directoryResults(JSON.parse(await boundedText(response, directorySizeLimit)))
  }

  const chapters = async (address: string, signal?: AbortSignal) => {
    const response = await requestPublisher(fetch, address, {}, signal)
    if (!response.ok) {
      await response.body?.cancel()
      throw new Error("Could not read Chapters. Try again.")
    }
    const body: unknown = JSON.parse(await boundedText(response, directorySizeLimit))
    if (!body || typeof body !== "object" || !("chapters" in body) || !Array.isArray(body.chapters))
      throw new Error("The publisher returned invalid Chapters.")
    return (body.chapters as ReadonlyArray<unknown>)
      .flatMap((row) => {
        if (!row || typeof row !== "object") return []
        const chapter = row as Record<string, unknown>
        if (
          chapter.toc === false ||
          typeof chapter.startTime !== "number" ||
          !Number.isFinite(chapter.startTime)
        )
          return []
        const artwork = nonEmpty(chapter.img)
        return [
          {
            start: Math.max(0, chapter.startTime),
            title: nonEmpty(chapter.title) ?? "",
            artwork: artwork ? { url: artwork } : null,
            url: nonEmpty(chapter.url)
          }
        ]
      })
      .sort((left, right) => left.start - right.start)
  }

  const formatAudioChapters = (bytes: Uint8Array) =>
    fromId3(bytes).map(({ start, title }) => ({
      start,
      title,
      artwork: null,
      url: null
    }))

  const audioChapters = async (address: string, signal?: AbortSignal) => {
    const stage1Response = await requestPublisher(
      fetch,
      address,
      { range: `bytes=0-${initialProbeBytes - 1}` },
      signal
    )
    if (!stage1Response.ok || !stage1Response.body) {
      await stage1Response.body?.cancel()
      throw new Error("Could not read Chapters from the audio. Try again.")
    }
    const stage1 = await readPrefix(stage1Response, initialProbeBytes)
    const tagLength = id3TagByteLength(stage1)
    if (
      tagLength === null ||
      tagLength <= stage1.length ||
      stage1.length < initialProbeBytes ||
      ((stage1[5] ?? 0) & 0xc0) !== 0
    ) {
      return formatAudioChapters(stage1)
    }
    const targetLength = Math.min(tagLength, maxProbeBytes)
    const stage2Response = await requestPublisher(
      fetch,
      address,
      { range: `bytes=${stage1.length}-${targetLength - 1}` },
      signal
    )
    if (stage2Response.status === 416) {
      await stage2Response.body?.cancel()
      return formatAudioChapters(stage1)
    }
    if (!stage2Response.ok || !stage2Response.body) {
      await stage2Response.body?.cancel()
      throw new Error("Could not read Chapters from the audio. Try again.")
    }
    if (stage2Response.status === 206) {
      const rest = await readPrefix(stage2Response, targetLength - stage1.length)
      const combined = new Uint8Array(stage1.length + rest.length)
      combined.set(stage1, 0)
      combined.set(rest, stage1.length)
      return formatAudioChapters(combined)
    }
    // Server ignored Range on Stage 2 and returned 200 OK from byte 0.
    const full = await readPrefix(stage2Response, targetLength)
    return formatAudioChapters(full)
  }

  return { read, search, chapters, audioChapters }
}
