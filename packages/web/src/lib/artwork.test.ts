import { describe, expect, it } from "vitest"
import { artworkSrc } from "./artwork.ts"

describe("artworkSrc", () => {
  const url = "https://img.test/show.jpg"
  it("gives row thumbnails (<= 48 px) a 128 px image", () => {
    const sources = new Set([36, 40, 44, 48].map((drawn) => artworkSrc(url, drawn)))
    expect([...sources]).toEqual([`/api/artwork?size=128&url=${encodeURIComponent(url)}`])
  })
  it("gives medium artwork (49..128 px) a 256 px image", () => {
    const sources = new Set([72, 80, 96, 128].map((drawn) => artworkSrc(url, drawn)))
    expect([...sources]).toEqual([`/api/artwork?size=256&url=${encodeURIComponent(url)}`])
  })
  it("asks for 512 px only for larger artwork", () => {
    expect(artworkSrc(url, 320)).toBe(`/api/artwork?size=512&url=${encodeURIComponent(url)}`)
  })
})
