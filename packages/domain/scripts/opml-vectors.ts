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
  return {
    protocolVersion: Protocol.version,
    cases: Object.entries(documents).map(([name, xml]) => {
      const result = Opml.read(xml)
      return "error" in result
        ? { name, xml, rejection: result.error }
        : { name, xml, feedUrls: result.podcasts.map((podcast) => podcast.feedUrl) }
    })
  }
}
