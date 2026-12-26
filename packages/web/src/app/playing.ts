import { AsyncResult, Atom } from "effect/reactivity"
import { Stream, SubscriptionRef, Effect } from "effect"
import type { PlayingBar } from "../platform/Playing.ts"
import { nothingPlaying } from "../platform/Playing.ts"
import { type NowPlaying, Playback } from "../playback/Playback.ts"
import { nowPlayingAtom, runtime } from "./runtime.ts"

// One Device plays at a time (docs/design/playing-across-devices.md): what the player shows when
// that is another one.

const changesOf = <A>(
  select: (playback: Playback["Service"]) => SubscriptionRef.SubscriptionRef<A>
) =>
  runtime.atom(
    Stream.unwrap(Effect.map(Playback, (playback) => SubscriptionRef.changes(select(playback))))
  )

const viewAtom = changesOf((playback) => playback.playing)
export const playingViewAtom = Atom.make((get) =>
  AsyncResult.getOrElse(get(viewAtom), () => nothingPlaying)
)
/** The Episode of the other Device, as the Library here knows it. */
const elsewhereAtom = changesOf((playback) => playback.elsewhere)
export const toldAtom = changesOf((playback) => playback.told)

export interface Shown extends NowPlaying {
  /** The Device that plays it, when that isn’t this one. */
  readonly other: Extract<PlayingBar, { readonly _tag: "PlayingOn" | "Lost" }> | null
}

/** The buttons here work that Device. */
export const isControlled = ({ other }: Shown) => other?._tag === "PlayingOn" && other.controlling

const sleepOf = (
  sleep: { readonly _tag: string; readonly remainingSeconds?: number } | null,
  asOf: number
): NowPlaying["sleep"] => {
  switch (sleep?._tag) {
    case "After":
      return { _tag: "At", until: asOf + (sleep.remainingSeconds ?? 0) * 1000 }
    case "ChapterEnd":
      // That Device knows where it ends.
      return { _tag: "EndOfChapter", at: Number.POSITIVE_INFINITY }
    case "EpisodeEnd":
      return { _tag: "EndOfEpisode" }
    default:
      return null
  }
}

const otherAtom = Atom.make((get): Shown | null => {
  const { bar } = get(playingViewAtom)
  if (bar._tag !== "PlayingOn" && bar._tag !== "Lost") return null
  const { item, asOf } = bar.device
  const found = AsyncResult.getOrElse(get(elsewhereAtom), () => null)
  const episode = found?.episodeId === item.episodeId ? found : null
  const playing = bar._tag === "PlayingOn" && bar.playing
  const duration = item.duration ?? episode?.duration ?? null
  const since = playing ? Math.max(0, Date.now() - asOf) / 1000 : 0
  if (playing) {
    const timer = setTimeout(() => get.refreshSelf(), 1000)
    get.addFinalizer(() => clearTimeout(timer))
  }
  return {
    episodeId: item.episodeId,
    playlistId: item.playlistId ?? "",
    title: episode?.title ?? "",
    podcast: episode?.podcast ?? "",
    artworkUrl: episode?.artworkUrl ?? null,
    chapters: episode?.chapters ?? [],
    subscriptionId: episode?.subscriptionId ?? null,
    duration,
    playing,
    position: Math.min(item.position + since * item.speed, duration ?? Number.POSITIVE_INFINITY),
    error: null,
    note: null,
    speed: item.speed,
    sleep: sleepOf(item.sleep, asOf),
    other: bar
  }
})

/** What the player shows: another Device’s Episode while that one plays, else the one here. */
export const shownAtom = Atom.make((get): Shown | null => {
  const other = get(otherAtom)
  if (other !== null) return other
  const here = AsyncResult.getOrElse(get(nowPlayingAtom), () => null)
  return here && { ...here, other: null }
})

/** What the buttons work: another Device’s Episode while it is controlled, else the one here. */
export const workedAtom = Atom.make((get): NowPlaying | null => {
  const other = get(otherAtom)
  if (other !== null && isControlled(other)) return other
  return AsyncResult.getOrElse(get(nowPlayingAtom), () => null)
})
