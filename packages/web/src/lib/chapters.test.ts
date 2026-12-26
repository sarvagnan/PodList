import { ArtworkRules } from "@podlist/domain"
import { describe, expect, it, vi } from "vitest"
import fixture from "../../../domain/protocol/artwork.json"
import { initCoreWasm } from "../platform/CoreWasm.ts"
import {
  chapterAt,
  nextChapterStart,
  playingArtwork,
  previousChapterStart,
  toPlayerChapter
} from "./chapters.ts"

const chapters = [0, 120, 600].map((start, i) => ({ start, title: `C${i}`, artworkUrl: null }))

describe("Chapter navigation", () => {
  it("finds the Chapter playing at a Position", () => {
    expect(chapterAt(chapters, 0)).toBe(0)
    expect(chapterAt(chapters, 119.9)).toBe(1)
    expect(chapterAt(chapters, 700)).toBe(2)
    expect(chapterAt([], 50)).toBe(-1)
  })

  it("goes back to this Chapter's start, or to the previous one from its first seconds", () => {
    expect(previousChapterStart(chapters, 300)).toBe(120)
    expect(previousChapterStart(chapters, 122)).toBe(0)
    expect(previousChapterStart(chapters, 1)).toBe(0)
  })

  it("goes to the next Chapter, with none after the last", () => {
    expect(nextChapterStart(chapters, 10)).toBe(120)
    expect(nextChapterStart(chapters, 650)).toBeNull()
  })
})

it.each(fixture.cases)("$name", (v) => {
  const catalogue = ArtworkRules.resolveLevels(null, v.episode, v.podcast).artwork
  const chapters = fixture.chapters.map(toPlayerChapter)
  expect(v.position === null ? catalogue : playingArtwork(chapters, v.position, catalogue)).toBe(
    v.expected
  )
})

it("matches core at exact starts, ties and out-of-order starts without calling it on playback", async () => {
  const core = await initCoreWasm()
  const source = [10, 30, 10, 20].map((start, i) => ({
    start,
    title: `C${i}`,
    artwork: { url: `image-${i}.jpg` },
    url: null
  }))
  const player = source.map(toPlayerChapter)
  const positions = [9.9, 10, 19.99, 20, 30]
  const expected = positions.map((p) => core.chapterAtPosition(source, p)?.artwork.url ?? null)
  const lookup = vi.spyOn(core, "chapterAtPosition")
  try {
    expect(positions.map((p) => playingArtwork(player, p, null))).toEqual(expected)
    expect(lookup).not.toHaveBeenCalled()
  } finally {
    lookup.mockRestore()
  }
})

it("uses catalogue art when the current Chapter has an empty artwork URL", () => {
  const empty = [{ start: 0, title: "Opening", artworkUrl: "" }]
  expect(playingArtwork(empty, 0, "cover.jpg")).toBe("cover.jpg")
  expect(playingArtwork(empty, 0, null)).toBeNull()
  expect(playingArtwork([], 0, "")).toBe("")
})
