import { describe, expect, it } from "vitest"
import { noteChapters, showNotes, timedNotes } from "./showNotes.ts"

const showNotesText = (html: string) =>
  showNotes(html).map((parts) => parts.map((part) => part.text).join(""))

describe("show notes", () => {
  it("links times without replacing publisher links or treating prose as chapters", () => {
    const html =
      '<p>🎧 at 0:15 and <a href="https://example.com">0:20</a></p><p>00:30 First<br>01:30 Second<br>03:00 Beyond</p>'
    const parts = timedNotes(html, 100).flat()
    expect(parts.flatMap((p) => p.seconds ?? [])).toEqual([15, 30, 90])
    expect(parts.find((p) => p.text === "0:20")?.href).toBe("https://example.com/")
    expect(noteChapters(html, 100)).toEqual([
      { start: 30, title: "First", artworkUrl: null },
      { start: 90, title: "Second", artworkUrl: null }
    ])
  })

  it("keeps the text and paragraphs of feed HTML, and nothing else", () => {
    const html =
      '<p>First <b>part</b>.</p><p>Second<br>line <a href="https://x.test">link</a></p><img src=x onerror="alert(1)"><script>alert(2)</script>'
    expect(showNotesText(html)).toEqual(["First part.", "Second\nline link"])
  })

  it("keeps safe links and their text, without feed markup or attributes", () => {
    expect(
      showNotes(
        '<p>Read <a href="https://x.test/?a=1&amp;b=2" onclick="evil()"><b>more</b></a> now.</p><p><a href="mailto:host@x.test">Email</a></p>'
      )
    ).toEqual([
      [
        { text: "Read ", href: null },
        { text: "more", href: "https://x.test/?a=1&b=2" },
        { text: " now.", href: null }
      ],
      [{ text: "Email", href: "mailto:host@x.test" }]
    ])
  })

  it.each([
    "javascript:alert(1)",
    "jav&#x61;script:alert(1)",
    "java&#10;script:alert(1)",
    "data:text/html,evil",
    "vbscript:evil",
    "/relative",
    "//evil.test",
    "file:///tmp/evil"
  ])("drops unsafe or unresolved href %s", (href) => {
    expect(showNotes(`<a href="${href}">Readable</a>`)).toEqual([
      [{ text: "Readable", href: null }]
    ])
  })

  it("drops executable content and keeps paragraph and line boundaries", () => {
    expect(
      showNotesText(
        '<div>One <a href="https://x.test">two<br>three</a></div><div>Four</div><svg><a href="https://evil.test">hidden</a></svg><iframe>hidden</iframe>'
      )
    ).toEqual(["One two\nthree", "Four"])
  })

  it("handles comments, nested skip tags, quoted angle brackets, and entities", () => {
    const html =
      '<!-- secret comment --><p>Café &mdash; 5 &lt; 10 <a title="a > b" href="https://x.test/path?q=1&amp;b=2">Read &ldquo;more&rdquo;</a></p>' +
      "<style>body { color: red; }</style><template><p>hidden template</p></template>" +
      "<math><mi>x</mi></math><noscript>no js</noscript><object>obj</object><p>Plain &eacute; text</p>"
    expect(showNotes(html)).toEqual([
      [
        { text: "Café \u2014 5 < 10 ", href: null },
        { text: "Read \u201cmore\u201d", href: "https://x.test/path?q=1&b=2" }
      ],
      [{ text: "Plain é text", href: null }]
    ])
  })

  it("preserves bare <3 text without truncating following notes", () => {
    expect(showNotes("Rating <3 stars. More notes follow.")).toEqual([
      [{ text: "Rating <3 stars. More notes follow.", href: null }]
    ])
  })

  it("keeps <textarea> content as inert literal text without creating links", () => {
    expect(showNotes('<textarea><a href="https://a.test">x</a></textarea>')).toEqual([
      [{ text: '<a href="https://a.test">x</a>', href: null }]
    ])
  })

  it("skips <head> and <title> metadata while preserving <body> text", () => {
    expect(showNotes("<head><title>Meta</title></head><body>Summary</body>")).toEqual([
      [{ text: "Summary", href: null }]
    ])
    expect(showNotes("<title>Only title</title><p>Body text</p>")).toEqual([
      [{ text: "Body text", href: null }]
    ])
  })

  it("decodes case-sensitive named entities (&Gt;) and Windows-1252 numeric references (&#128;)", () => {
    expect(showNotes("&Gt; &gt; &#128; &#x80; &#X80; &#147;hi&#148; &#151;")).toEqual([
      [{ text: "\u226b > \u20ac \u20ac \u20ac \u201chi\u201d \u2014", href: null }]
    ])
  })

  it("ignores closing tags inside quoted attributes when skipping nested containers", () => {
    expect(
      showNotes('<svg><g data-x="</svg>"><a href="https://evil.test">hidden</a></g></svg>Visible')
    ).toEqual([[{ text: "Visible", href: null }]])
    expect(
      showNotes(
        '<template><div title="</template>"><a href="https://evil.test">nope</a></div></template><p>After</p>'
      )
    ).toEqual([[{ text: "After", href: null }]])
  })
})
