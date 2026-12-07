import { SaxesParser } from "saxes"

export const sizeLimit = 8 * 1024 * 1024
export const sizeMessage = "Choose an OPML file under 8 MiB."

export interface Podcast {
  readonly feedUrl: string
  readonly title: string
}

type Result = { podcasts: Podcast[] } | { error: string }

export const invalidEncodingMessage = (encoding: string) =>
  `This OPML file contains characters that are not valid ${encoding}. Save it as UTF-8 and try again.`
export const unsupportedEncodingMessage = (encoding: string) =>
  `This OPML file uses the ${encoding} encoding, which PodList cannot read. Save it as UTF-8 and try again.`

const utf8Names = new Set(["utf-8", "utf8", "us-ascii", "ascii"])
// A declaration readable as ASCII bytes cannot belong to a UTF-16 document without a BOM.
const utf16Names = new Set(["utf-16", "utf-16le", "utf-16be"])

/** The encoding named in an ASCII-compatible XML declaration, as written. */
export function declaredEncoding(bytes: Uint8Array): string | null {
  let declaration = ""
  for (const byte of bytes.subarray(0, 256)) {
    if (byte === 0x3e) break
    declaration += String.fromCharCode(byte)
  }
  return /^<\?xml\s[^?]*?\bencoding\s*=\s*["']([^"']+)["']/.exec(declaration)?.[1] ?? null
}

/**
 * The one place OPML bytes become text. A BOM decides first (UTF-8 or UTF-16), then the
 * encoding named in the XML declaration, then UTF-8. Invalid bytes are rejected, never replaced.
 */
export function decode(bytes: Uint8Array): { text: string } | { error: string } {
  let name = "UTF-8"
  let label = "utf-8"
  let body = bytes
  if (bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) body = bytes.subarray(3)
  else if (bytes[0] === 0xff && bytes[1] === 0xfe) {
    name = "UTF-16LE"
    label = "utf-16le"
    body = bytes.subarray(2)
  } else if (bytes[0] === 0xfe && bytes[1] === 0xff) {
    name = "UTF-16BE"
    label = "utf-16be"
    body = bytes.subarray(2)
  } else {
    const declared = declaredEncoding(bytes)
    if (declared !== null) {
      name = declared
      const key = declared.toLowerCase()
      if (utf16Names.has(key)) return { error: invalidEncodingMessage(declared) }
      if (!utf8Names.has(key)) label = key
    }
  }
  let decoder: TextDecoder
  try {
    decoder = new TextDecoder(label, { fatal: true, ignoreBOM: true })
  } catch {
    return { error: unsupportedEncodingMessage(name) }
  }
  try {
    return { text: decoder.decode(body) }
  } catch {
    return { error: invalidEncodingMessage(name) }
  }
}

/** Validate the complete document before exposing any podcast to an importer. */
export function read(xml: string): Result {
  if (xml.length > sizeLimit || new TextEncoder().encode(xml).length > sizeLimit)
    return { error: sizeMessage }
  if (/<!DOCTYPE|<!ENTITY/i.test(xml))
    return {
      error:
        "This OPML file contains a DTD or entity declaration. Export it without these declarations."
    }

  const parser = new SaxesParser({ xmlns: true })
  const podcasts = new Map<string, Podcast>()
  let depth = 0
  let root = ""
  let inBody = false
  let hasBody = false
  parser.on("opentag", ({ name, attributes }) => {
    depth++
    if (depth === 1) root = name
    if (depth === 2 && name === "body") {
      inBody = true
      hasBody = true
    }
    if (inBody && name === "outline") {
      const feedUrl = attributes.xmlUrl?.value.trim()
      if (feedUrl && !podcasts.has(feedUrl)) {
        podcasts.set(feedUrl, {
          feedUrl,
          title: attributes.text?.value || attributes.title?.value || feedUrl
        })
      }
    }
  })
  parser.on("closetag", () => {
    if (depth === 2) inBody = false
    depth--
  })
  try {
    parser.write(xml).close()
  } catch {
    return { error: `This file is not valid OPML. Check the XML near line ${parser.line}.` }
  }
  if (root !== "opml")
    return { error: "This is not an OPML file. Export an OPML file from your other podcast app." }
  if (!hasBody)
    return {
      error: "This OPML file is missing its body. Export it again from your other podcast app."
    }
  return { podcasts: [...podcasts.values()] }
}
