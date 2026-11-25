import { SaxesParser } from "saxes"

export const sizeLimit = 8 * 1024 * 1024
export const sizeMessage = "Choose an OPML file under 8 MiB."

export interface Podcast {
  readonly feedUrl: string
  readonly title: string
}

type Result = { podcasts: Podcast[] } | { error: string }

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
