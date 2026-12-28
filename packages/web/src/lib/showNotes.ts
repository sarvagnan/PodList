import { getCoreWasm } from "../platform/CoreWasm.ts"
export interface NotePart {
  readonly text: string
  readonly seconds?: number
  readonly href: string | null
}

const emptyNotes: ReadonlyArray<ReadonlyArray<NotePart>> = []
const cacheLimit = 256
const notesCache = new Map<string, ReadonlyArray<ReadonlyArray<NotePart>>>()

const namedEntities: Record<string, string> = {
  amp: "&",
  AMP: "&",
  lt: "<",
  LT: "<",
  gt: ">",
  GT: ">",
  quot: '"',
  QUOT: '"',
  apos: "'",
  nbsp: "\u00a0",
  mdash: "\u2014",
  ndash: "\u2013",
  hellip: "\u2026",
  lsquo: "\u2018",
  rsquo: "\u2019",
  ldquo: "\u201c",
  rdquo: "\u201d",
  copy: "\u00a9",
  COPY: "\u00a9",
  reg: "\u00ae",
  REG: "\u00ae",
  trade: "\u2122",
  bull: "\u2022",
  middot: "\u00b7",
  times: "\u00d7",
  divide: "\u00f7",
  plusmn: "\u00b1",
  deg: "\u00b0",
  euro: "\u20ac",
  pound: "\u00a3",
  yen: "\u00a5",
  cent: "\u00a2",
  sect: "\u00a7",
  para: "\u00b6",
  laquo: "\u00ab",
  raquo: "\u00bb",
  ensp: "\u2002",
  emsp: "\u2003",
  thinsp: "\u2009",
  zwnj: "\u200c",
  zwj: "\u200d"
}

// HTML5 numeric character reference replacement table for 0x80..0x9F (Windows-1252).
const windows1252: Record<number, number> = {
  0x80: 0x20ac,
  0x82: 0x201a,
  0x83: 0x0192,
  0x84: 0x201e,
  0x85: 0x2026,
  0x86: 0x2020,
  0x87: 0x2021,
  0x88: 0x02c6,
  0x89: 0x2030,
  0x8a: 0x0160,
  0x8b: 0x2039,
  0x8c: 0x0152,
  0x8e: 0x017d,
  0x91: 0x2018,
  0x92: 0x2019,
  0x93: 0x201c,
  0x94: 0x201d,
  0x95: 0x2022,
  0x96: 0x2013,
  0x97: 0x2014,
  0x98: 0x02dc,
  0x99: 0x2122,
  0x9a: 0x0161,
  0x9b: 0x203a,
  0x9c: 0x0153,
  0x9e: 0x017e,
  0x9f: 0x0178
}

const rareEntityCache = new Map<string, string>()
let entityDecoder: HTMLTextAreaElement | null = null

const decodeRareEntity = (entity: string): string => {
  const cached = rareEntityCache.get(entity)
  if (cached !== undefined) return cached
  if (typeof document === "undefined") return entity
  entityDecoder ??= document.createElement("textarea")
  entityDecoder.innerHTML = entity
  const decoded = entityDecoder.value
  if (rareEntityCache.size >= 512) rareEntityCache.clear()
  rareEntityCache.set(entity, decoded)
  return decoded
}

const codePointToChar = (cp: number): string => {
  if (!Number.isFinite(cp) || cp <= 0 || cp > 0x10ffff || (cp >= 0xd800 && cp <= 0xdfff)) {
    return "\ufffd"
  }
  const mapped = cp >= 0x80 && cp <= 0x9f ? windows1252[cp] : undefined
  return String.fromCodePoint(mapped ?? cp)
}

const entityPattern = /&(?:#(\d+);?|#[xX]([0-9a-fA-F]+);?|([a-zA-Z][a-zA-Z0-9]+);)/g

const decodeEntities = (text: string): string => {
  if (!text.includes("&")) return text
  return text.replace(entityPattern, (match, dec, hex, named) => {
    if (dec !== undefined) return codePointToChar(Number.parseInt(dec, 10))
    if (hex !== undefined) return codePointToChar(Number.parseInt(hex, 16))
    return Object.hasOwn(namedEntities, named) ? namedEntities[named]! : decodeRareEntity(match)
  })
}

/** Only absolute web and email links survive. No feed attributes or HTML are rendered. */
const safeLink = (href: string | null): string | null => {
  if (!href) return null
  const trimmed = href.trim()
  if (!trimmed) return null
  try {
    const url = new URL(trimmed)
    return url.protocol === "https:" || url.protocol === "http:" || url.protocol === "mailto:"
      ? url.href
      : null
  } catch {
    return null
  }
}

const rawSkipTags = new Set(["script", "style", "noscript", "iframe", "title"])
const nestedSkipTags = new Set(["template", "object", "svg", "math"])
const blockBreakTags = new Set(["p", "div", "li", "h1", "h2", "h3", "h4", "h5", "h6"])

const isAsciiAlpha = (code: number) => (code >= 65 && code <= 90) || (code >= 97 && code <= 122)

const isTagNameChar = (code: number) =>
  isAsciiAlpha(code) || (code >= 48 && code <= 57) || code === 45 || code === 58

const isWhitespace = (code: number) =>
  code === 32 || code === 9 || code === 10 || code === 13 || code === 12

/** Advance from the start of a tag's attributes to its closing `>`, optionally extracting `href`. */
const scanTagEnd = (
  html: string,
  from: number,
  wantHref: boolean
): { readonly end: number; readonly selfClosing: boolean; readonly href: string | null } => {
  const len = html.length
  let i = from
  let href: string | null = null
  let lastNonSpace = -1
  while (i < len) {
    const ch = html.charCodeAt(i)
    if (ch === 62 /* > */) {
      return { end: i + 1, selfClosing: lastNonSpace === 47 /* / */, href }
    }
    if (isWhitespace(ch)) {
      i++
      continue
    }
    if (ch === 47 /* / */) {
      lastNonSpace = ch
      i++
      continue
    }
    // Attribute name
    const nameStart = i
    while (i < len) {
      const c = html.charCodeAt(i)
      if (isWhitespace(c) || c === 61 /* = */ || c === 62 /* > */ || c === 47 /* / */) break
      i++
    }
    const attrName = wantHref && href === null ? html.slice(nameStart, i).toLowerCase() : ""
    while (i < len && isWhitespace(html.charCodeAt(i))) i++
    if (i < len && html.charCodeAt(i) === 61 /* = */) {
      i++
      while (i < len && isWhitespace(html.charCodeAt(i))) i++
      if (i < len) {
        const quote = html.charCodeAt(i)
        if (quote === 34 /* " */ || quote === 39 /* ' */) {
          i++
          const valStart = i
          const close = html.indexOf(quote === 34 ? '"' : "'", i)
          if (close === -1) {
            if (attrName === "href") href = html.slice(valStart)
            return { end: len, selfClosing: false, href }
          }
          if (attrName === "href") href = html.slice(valStart, close)
          i = close + 1
          lastNonSpace = quote
        } else {
          const valStart = i
          while (i < len) {
            const c = html.charCodeAt(i)
            if (isWhitespace(c) || c === 62 /* > */) break
            i++
          }
          if (attrName === "href") href = html.slice(valStart, i)
          lastNonSpace = i > valStart ? html.charCodeAt(i - 1) : -1
        }
      }
    } else {
      lastNonSpace = i > nameStart ? html.charCodeAt(i - 1) : -1
    }
  }
  return { end: len, selfClosing: false, href }
}

/** Find the closing `</tag>` for raw-text/RCDATA tags (`<script>`, `<style>`, `<textarea>`). */
const findRawCloseTagBounds = (
  html: string,
  from: number,
  tag: string
): { readonly contentEnd: number; readonly tagEnd: number } => {
  const len = html.length
  const tagLen = tag.length
  let i = from
  while (i < len) {
    const lt = html.indexOf("</", i)
    if (lt === -1) return { contentEnd: len, tagEnd: len }
    const nameStart = lt + 2
    const nameEnd = nameStart + tagLen
    if (nameEnd <= len && html.slice(nameStart, nameEnd).toLowerCase() === tag) {
      const next = nameEnd < len ? html.charCodeAt(nameEnd) : 62
      if (next === 62 /* > */ || isWhitespace(next) || next === 47 /* / */) {
        const gt = html.indexOf(">", nameEnd)
        return { contentEnd: lt, tagEnd: gt === -1 ? len : gt + 1 }
      }
    }
    i = lt + 2
  }
  return { contentEnd: len, tagEnd: len }
}

const findRawCloseTag = (html: string, from: number, tag: string): number =>
  findRawCloseTagBounds(html, from, tag).tagEnd

/** Skip a nested container like `<svg>...</svg>`, `<template>...</template>`, or `<head>...</head>`,
 * respecting comments, raw-text children, and quoted attribute values. */
const findNestedCloseTag = (
  html: string,
  from: number,
  tag: string,
  stopBeforeBody = false
): number => {
  const len = html.length
  let depth = 1
  let i = from
  while (i < len && depth > 0) {
    const lt = html.indexOf("<", i)
    if (lt === -1) return len
    if (html.startsWith("<!--", lt)) {
      const close = html.indexOf("-->", lt + 4)
      i = close === -1 ? len : close + 3
      continue
    }
    if (html.startsWith("<![CDATA[", lt)) {
      const close = html.indexOf("]]>", lt + 9)
      i = close === -1 ? len : close + 3
      continue
    }
    if (lt + 1 >= len) return len
    const nextCode = html.charCodeAt(lt + 1)
    const isClose = nextCode === 47 /* / */
    const nameStart = isClose ? lt + 2 : lt + 1
    if (nameStart >= len || !isAsciiAlpha(html.charCodeAt(nameStart))) {
      i = lt + 1
      continue
    }
    let nameEnd = nameStart + 1
    while (nameEnd < len && isTagNameChar(html.charCodeAt(nameEnd))) nameEnd++
    const otherTag = html.slice(nameStart, nameEnd).toLowerCase()
    if (stopBeforeBody && !isClose && otherTag === "body") {
      return lt
    }
    const scanned = scanTagEnd(html, nameEnd, false)
    if (otherTag === tag) {
      if (isClose) depth--
      else if (!scanned.selfClosing) depth++
      i = scanned.end
      continue
    }
    if (!isClose && !scanned.selfClosing && rawSkipTags.has(otherTag)) {
      i = findRawCloseTag(html, scanned.end, otherTag)
      continue
    }
    i = scanned.end
  }
  return i
}

const collapseSpaces = (text: string) =>
  text.includes("  ") || text.includes("\t") ? text.replace(/[ \t]+/g, " ") : text

const normalizeParagraphs = (
  paragraphs: Array<Array<{ text: string; href: string | null }>>
): ReadonlyArray<ReadonlyArray<NotePart>> => {
  const result: Array<Array<NotePart>> = []
  for (const parts of paragraphs) {
    let start = 0
    let end = parts.length
    while (start < end && !parts[start]!.text.trimStart()) start++
    while (end > start && !parts[end - 1]!.text.trimEnd()) end--
    if (start >= end) continue
    const trimmed: Array<NotePart> = []
    for (let i = start; i < end; i++) {
      const part = parts[i]!
      const text =
        i === start && i === end - 1
          ? part.text.trim()
          : i === start
            ? part.text.trimStart()
            : i === end - 1
              ? part.text.trimEnd()
              : part.text
      if (text) trimmed.push({ text, href: part.href })
    }
    if (trimmed.length > 0) result.push(trimmed)
  }
  return result
}

const parseShowNotes = (html: string): ReadonlyArray<ReadonlyArray<NotePart>> => {
  const paragraphs: Array<Array<{ text: string; href: string | null }>> = [[]]
  let currentParts = paragraphs[0]!
  let buffer = ""
  let bufferHref: string | null = null

  const pushSegment = (raw: string, href: string | null) => {
    if (raw.includes("\n")) {
      const pieces = raw.split(/\n[ \t\r\f\v\n]*\n/)
      for (let i = 0; i < pieces.length; i++) {
        if (i > 0) {
          currentParts = []
          paragraphs.push(currentParts)
        }
        const piece = pieces[i]!
        if (!piece) continue
        const normalized = collapseSpaces(piece)
        const prev = currentParts[currentParts.length - 1]
        if (prev !== undefined && prev.href === href) {
          prev.text += normalized
        } else {
          currentParts.push({ text: normalized, href })
        }
      }
      return
    }
    const normalized = collapseSpaces(raw)
    const prev = currentParts[currentParts.length - 1]
    if (prev !== undefined && prev.href === href) {
      prev.text += normalized
    } else {
      currentParts.push({ text: normalized, href })
    }
  }

  const flush = () => {
    if (buffer) {
      pushSegment(buffer, bufferHref)
      buffer = ""
    }
  }

  const appendText = (text: string, href: string | null) => {
    if (!text) return
    if (buffer && bufferHref !== href) flush()
    bufferHref = href
    buffer += text
  }

  // Fast path: plain text with no markup or entities.
  if (!html.includes("<") && !html.includes("&")) {
    pushSegment(html.replace(/\r\n?/g, "\n"), null)
    return normalizeParagraphs(paragraphs)
  }

  const len = html.length
  let i = 0
  let currentHref: string | null = null

  while (i < len) {
    const lt = html.indexOf("<", i)
    if (lt === -1) {
      appendText(decodeEntities(html.slice(i).replace(/\r\n?/g, "\n")), currentHref)
      break
    }
    if (lt > i) {
      appendText(decodeEntities(html.slice(i, lt).replace(/\r\n?/g, "\n")), currentHref)
    }

    // Comment or declaration
    if (lt + 1 >= len) {
      appendText("<", currentHref)
      break
    }
    const nextCode = html.charCodeAt(lt + 1)
    if (nextCode === 33 /* ! */) {
      if (html.startsWith("<!--", lt)) {
        const close = html.indexOf("-->", lt + 4)
        i = close === -1 ? len : close + 3
      } else if (html.startsWith("<![CDATA[", lt)) {
        const close = html.indexOf("]]>", lt + 9)
        i = close === -1 ? len : close + 3
      } else {
        const close = html.indexOf(">", lt + 2)
        i = close === -1 ? len : close + 1
      }
      continue
    }
    if (nextCode === 63 /* ? */) {
      const close = html.indexOf(">", lt + 2)
      i = close === -1 ? len : close + 1
      continue
    }

    const isClose = nextCode === 47 /* / */
    const nameStart = isClose ? lt + 2 : lt + 1
    if (nameStart >= len || !isAsciiAlpha(html.charCodeAt(nameStart))) {
      if (isClose) {
        // HTML5 end-tag open with non-alpha: `</>` is ignored, `</...>` is a bogus comment.
        const close = html.indexOf(">", nameStart)
        i = close === -1 ? len : close + 1
      } else {
        // Bare `<` followed by a digit/punctuation (e.g. `<3`): literal text per HTML5.
        appendText("<", currentHref)
        i = lt + 1
      }
      continue
    }
    let nameEnd = nameStart + 1
    while (nameEnd < len && isTagNameChar(html.charCodeAt(nameEnd))) nameEnd++

    const tag = html.slice(nameStart, nameEnd).toLowerCase()
    const scanned = scanTagEnd(html, nameEnd, !isClose && tag === "a")
    i = scanned.end

    if (isClose) {
      if (tag === "a") {
        flush()
        currentHref = null
      } else if (blockBreakTags.has(tag)) {
        flush()
        if (currentParts.length > 0) {
          currentParts = []
          paragraphs.push(currentParts)
        }
      }
      continue
    }

    if (tag === "head") {
      flush()
      if (!scanned.selfClosing) i = findNestedCloseTag(html, i, "head", true)
      continue
    }
    if (tag === "textarea") {
      if (!scanned.selfClosing) {
        const bounds = findRawCloseTagBounds(html, i, "textarea")
        appendText(
          decodeEntities(html.slice(i, bounds.contentEnd).replace(/\r\n?/g, "\n")),
          currentHref
        )
        i = bounds.tagEnd
      }
      continue
    }
    if (rawSkipTags.has(tag)) {
      flush()
      i = findRawCloseTag(html, i, tag)
      continue
    }
    if (nestedSkipTags.has(tag)) {
      flush()
      if (!scanned.selfClosing) i = findNestedCloseTag(html, i, tag)
      continue
    }
    if (tag === "br") {
      appendText("\n", currentHref)
      continue
    }
    if (tag === "a") {
      flush()
      currentHref = scanned.href === null ? null : safeLink(decodeEntities(scanned.href))
    }
  }

  flush()
  return normalizeParagraphs(paragraphs)
}

/** Parse inert feed HTML into paragraphs of text and safe links for React to render. */
export const showNotes = (html: string): ReadonlyArray<ReadonlyArray<NotePart>> => {
  if (!html) return emptyNotes
  const cached = notesCache.get(html)
  if (cached !== undefined) {
    // Refresh LRU order.
    notesCache.delete(html)
    notesCache.set(html, cached)
    return cached
  }
  const parsed = parseShowNotes(html)
  if (notesCache.size >= cacheLimit) {
    const oldest = notesCache.keys().next().value
    if (oldest !== undefined) notesCache.delete(oldest)
  }
  notesCache.set(html, parsed)
  return parsed
}

interface NoteTime {
  start: number
  end: number
  seconds: number
  title: string | null
}

const times = (text: string, duration: number | null) =>
  text.includes(":")
    ? (getCoreWasm()?.call<NoteTime[]>("note_times", { text, duration }) ?? [])
    : []

export function timedNotes(html: string, duration: number | null) {
  return showNotes(html).map((parts) =>
    parts.flatMap((part): NotePart[] => {
      if (part.href) return [part]
      const result: NotePart[] = []
      let from = 0
      for (const time of times(part.text, duration)) {
        if (time.start > from) result.push({ text: part.text.slice(from, time.start), href: null })
        result.push({
          text: part.text.slice(time.start, time.end),
          seconds: time.seconds,
          href: null
        })
        from = time.end
      }
      if (from < part.text.length) result.push({ text: part.text.slice(from), href: null })
      return result
    })
  )
}

export function noteChapters(html: string, duration: number | null) {
  if (!html.includes(":")) return []
  const text = showNotes(html)
    .map((parts) => parts.map((part) => part.text).join(""))
    .join("\n")
  return times(text, duration).flatMap((t) =>
    t.title ? [{ start: t.seconds, title: t.title, artworkUrl: null }] : []
  )
}
