import type { Artwork, Episode, Subscription } from "./Library.ts"
import type { Seconds } from "./Units.ts"

export type ArtworkLevel = "chapter" | "episode" | "podcast"

export const chapterAtPosition = <T extends { readonly start: number }>(
  chapters: readonly T[],
  position?: number
) =>
  position === undefined ? undefined : chapters.findLast((chapter) => chapter.start <= position)

export function resolveLevels<T>(
  chapter: T | null | undefined,
  episode: T | null | undefined,
  podcast: T | null | undefined
): {
  artwork: T | null
  level: ArtworkLevel | null
} {
  if (chapter != null) return { artwork: chapter, level: "chapter" }
  if (episode != null) return { artwork: episode, level: "episode" }
  if (podcast != null) return { artwork: podcast, level: "podcast" }
  return { artwork: null, level: null }
}

/**
 * The image to show for what is playing: the most specific one available wins —
 * the current Chapter's, then the Episode's, then the podcast's (CONTEXT.md › Artwork).
 * `position` picks the Chapter; omit it to ignore Chapter art.
 */
export const resolve = (
  subscription: Pick<Subscription, "artwork">,
  episode: Pick<Episode, "artwork" | "chapters">,
  position?: Seconds
): { readonly artwork: Artwork | null; readonly level: ArtworkLevel | null } => {
  return resolveLevels(
    chapterAtPosition(episode.chapters, position)?.artwork,
    episode.artwork,
    subscription.artwork
  )
}
