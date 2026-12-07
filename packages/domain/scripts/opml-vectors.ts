import { Opml, Protocol } from "../src/index.ts"

export function buildOpmlVectors() {
  const documents = {
    "exported subscriptions": `<?xml version="1.0"?>
<opml version="2.0"><head><title>Subscriptions</title></head><body>
<outline text="A" xmlUrl="https://example.test/a?one=1&amp;two=2"/>
<outline title="B" xmlUrl="https://example.test/b"/>
</body></opml>`,
    "nested folders in document order": `<opml><body>
<outline xmlUrl="https://example.test/first"><outline><outline xmlUrl="https://example.test/second"/></outline></outline>
<outline xmlUrl="https://example.test/third"/></body></opml>`,
    "trim before deduplication": `<opml><body><outline xmlUrl="  https://example.test/a  "/>
<outline xmlUrl="https://example.test/b"/><outline xmlUrl="https://example.test/a"/>
<outline xmlUrl="&#9;https://example.test/b&#10;"/><outline xmlUrl="   "/><outline/></body></opml>`,
    "only body outlines supply feeds": `<opml><head><outline xmlUrl="https://example.test/head"/></head><body xmlUrl="https://example.test/body"><outline xmlUrl="https://example.test/feed"/></body></opml>`,
    "empty body": "<opml><body/></opml>",
    "mismatched close after a valid outline": `<opml>
<body>
<outline xmlUrl="https://example.test/early"/>
</opml>`,
    "truncated after a valid outline": `<opml><body><outline xmlUrl="https://example.test/early"/>`,
    "second root after a complete document": `<opml><body><outline xmlUrl="https://example.test/early"/></body></opml><extra/>`,
    "undeclared entity in a feed address": `<opml><body><outline xmlUrl="https://example.test/?v=&missing;"/></body></opml>`,
    "wrong kind of file": "<rss><channel/></rss>",
    "body missing from root": "<opml><head><body/></head></opml>",
    "forbidden declarations": "<!DOCTYPE opml><opml><body/></opml>"
  }
  // Files as saved on disk. Each client feeds these bytes through its production decoder.
  const files: Record<string, Uint8Array> = {
    "ISO-8859-1 declaration": singleByte(
      `<?xml version="1.0" encoding="ISO-8859-1"?>
<opml version="2.0"><body><outline text="Café" xmlUrl="https://example.test/café"/></body></opml>`
    ),
    "ISO-8859-1 declaration with a Windows-1252 quote": singleByte(
      `<?xml version="1.0" encoding="ISO-8859-1"?>
<opml version="2.0"><body><outline text="’" xmlUrl="https://example.test/quote’"/></body></opml>`
    ),
    "Windows-1252 declaration": singleByte(
      `<?xml version="1.0" encoding="windows-1252"?>
<opml version="2.0"><body><outline text="It’s on" xmlUrl="https://example.test/it’s"/></body></opml>`
    ),
    "UTF-8 with a BOM": bytes(
      [0xef, 0xbb, 0xbf],
      new TextEncoder().encode(`<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0"><body><outline text="Café" xmlUrl="https://example.test/bom"/></body></opml>`)
    ),
    "UTF-16LE with a BOM": bytes(
      [0xff, 0xfe],
      utf16le(`<?xml version="1.0" encoding="UTF-16"?>
<opml version="2.0"><body><outline text="Café" xmlUrl="https://example.test/café-16"/></body></opml>`)
    ),
    "invalid UTF-8 without a declaration": bytes(
      new TextEncoder().encode('<opml><body><outline text="Caf'),
      [0xe9],
      new TextEncoder().encode('" xmlUrl="https://example.test/latin"/></body></opml>')
    ),
    "unsupported declared encoding": new TextEncoder().encode(
      `<?xml version="1.0" encoding="x-podlist-unknown"?><opml version="2.0"><body/></opml>`
    )
  }
  const parsed = (xml: string) => {
    const result = Opml.read(xml)
    return "error" in result
      ? { rejection: result.error }
      : { feedUrls: result.podcasts.map((podcast) => podcast.feedUrl) }
  }
  return {
    protocolVersion: Protocol.version,
    cases: [
      ...Object.entries(documents).map(([name, xml]) => ({ name, xml, ...parsed(xml) })),
      ...Object.entries(files).map(([name, data]) => {
        const decoded = Opml.decode(data)
        const base64 = Buffer.from(data).toString("base64")
        return "error" in decoded
          ? { name, bytes: base64, rejection: decoded.error }
          : { name, bytes: base64, text: decoded.text, ...parsed(decoded.text) }
      })
    ]
  }
}

const windows1252 = new Map([["’", 0x92]])
function singleByte(text: string) {
  return Uint8Array.from(text, (char) => {
    const code = windows1252.get(char) ?? char.charCodeAt(0)
    if (code > 0xff) throw new Error(`No single-byte form for ${char}`)
    return code
  })
}
function utf16le(text: string) {
  const out = new Uint8Array(text.length * 2)
  for (let i = 0; i < text.length; i++) {
    out[i * 2] = text.charCodeAt(i) & 0xff
    out[i * 2 + 1] = text.charCodeAt(i) >> 8
  }
  return out
}
function bytes(...parts: ReadonlyArray<ArrayLike<number>>) {
  return Uint8Array.from(parts.flatMap((part) => Array.from(part)))
}
