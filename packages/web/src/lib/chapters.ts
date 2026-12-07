import { ArtworkRules } from "@podlist/domain"
import { AsyncResult } from "effect/reactivity"
/** A Chapter as the player uses it. */
export interface PlayerChapter {
  readonly start: number
  readonly title: string
  readonly artworkUrl: string | null
}

/** An Episode pane's Chapters: the server's answer once there is one, even none (the
 * publisher may have dropped them); the stored ones while it loads or if it fails. */
export const paneChapters = (
  result: AsyncResult.AsyncResult<ReadonlyArray<PlayerChapter>, unknown>,
  stored: ReadonlyArray<PlayerChapter>
) => (AsyncResult.isSuccess(result) ? result.value : stored)

/** The index of the Chapter playing at a Position, or -1 before the first. */
export const chapterAt = (chapters: ReadonlyArray<PlayerChapter>, position: number) => {
  let index = -1
  chapters.forEach((c, i) => {
    if (c.start <= position + 0.25) index = i
  })
  return index
}

/** Previous Chapter: back to the start of this one, unless already within its first 3 s. */
export const previousChapterStart = (chapters: ReadonlyArray<PlayerChapter>, position: number) => {
  const index = chapterAt(chapters, position)
  const current = chapters[index]
  if (current === undefined) return 0
  if (position - current.start > 3) return current.start
  return chapters[index - 1]?.start ?? 0
}

/** The next Chapter's start, or null in the last one. */
export const nextChapterStart = (chapters: ReadonlyArray<PlayerChapter>, position: number) =>
  chapters[chapterAt(chapters, position) + 1]?.start ?? null

export const toPlayerChapter = (c: {
  readonly start: number
  readonly title: string
  readonly artwork: { readonly url: string } | null
}): PlayerChapter => ({ start: c.start, title: c.title, artworkUrl: c.artwork?.url ?? null })

/** Chapters as the local catalogue stores them (JSON). */
export const fromStoredChapters = (json: string): ReadonlyArray<PlayerChapter> => {
  try {
    return (JSON.parse(json) as ReadonlyArray<Parameters<typeof toPlayerChapter>[0]>).map(
      toPlayerChapter
    )
  } catch {
    return []
  }
}

export const playingArtwork = (
  chapters: ReadonlyArray<PlayerChapter>,
  position: number,
  catalogueArt: string | null
) => ArtworkRules.chapterAtPosition(chapters, position)?.artworkUrl ?? catalogueArt
