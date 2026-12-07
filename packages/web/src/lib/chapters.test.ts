import { ArtworkRules } from "@podlist/domain"
import { AsyncResult } from "effect/reactivity"
import { describe, expect, it } from "vitest"
import fixture from "../../../domain/protocol/artwork.json"
import {
  chapterAt,
  paneChapters,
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

describe("paneChapters", () => {
  const stored = [{ start: 0, title: "Stored", artworkUrl: null }]
  const found = [{ start: 0, title: "Found", artworkUrl: null }]
  it("shows the stored Chapters while loading or if the request fails", () => {
    expect(paneChapters(AsyncResult.initial(true), stored)).toBe(stored)
    expect(paneChapters(AsyncResult.fail(new Error("offline")), stored)).toBe(stored)
  })
  it("shows the server's answer once it has one, even none", () => {
    expect(paneChapters(AsyncResult.success(found), stored)).toBe(found)
    expect(paneChapters(AsyncResult.success([]), stored)).toEqual([])
  })
})
