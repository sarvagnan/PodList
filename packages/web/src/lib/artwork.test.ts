import { describe, expect, it } from "vitest"
import { artworkSrc } from "./artwork.ts"

describe("artworkSrc", () => {
  const url = "https://img.test/show.jpg"
  it("shares one 256 px image across rows, Episode panes and mini players", () => {
    const sources = new Set(
      [36, 40, 44, 48, 72, 80, 96, 128].map((drawn) => artworkSrc(url, drawn))
    )
    expect([...sources]).toEqual([`/api/artwork?size=256&url=${encodeURIComponent(url)}`])
  })
  it("asks for 512 px only for larger artwork", () => {
    expect(artworkSrc(url, 320)).toBe(`/api/artwork?size=512&url=${encodeURIComponent(url)}`)
  })
})
