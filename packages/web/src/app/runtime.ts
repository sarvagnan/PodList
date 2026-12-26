import { type Operation, PlaybackSettings, type PlayChoices, Units } from "@podlist/domain"
import { Effect, Layer, Queue, Stream, SubscriptionRef } from "effect"
import { Atom } from "effect/reactivity"
import { DataLayer } from "../data/DataLayer.ts"
import { serverDataLayer } from "../data/ServerDataLayer.ts"
import { webPlayerLayer } from "../data/WebPlayer.ts"
import { artworkSrc } from "../lib/artwork.ts"
import { keepPlayChoices } from "../lib/playChoices.ts"
import { LibraryClient } from "../library/LibraryClient.ts"
import type { PlayingChoice } from "../platform/Playing.ts"
import { Playback, type SleepRequest } from "../playback/Playback.ts"
import { Transport } from "../sync/Transport.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

const deviceName = () => {
  const ua = navigator.userAgent
  if (/Android/i.test(ua)) return "Android phone"
  if (/Macintosh/i.test(ua)) return "Mac browser"
  return "Browser"
}

// Kept for fallback and Volume Boost; Playback reads the host URL locally (ADR 0009).
const audioUrl = (id: string) => `/api/episodes/${id}/audio`

const PlaybackLive = Playback.layer({
  audioUrl,
  // Reuse the 256 px artwork bucket for MediaSession instead of fetching a separate 512 px copy.
  artworkUrl: (url) => new URL(artworkSrc(url, 128), location.origin).href
})

export const AppLayer = PlaybackLive.pipe(
  Layer.provideMerge(
    serverDataLayer({ defaults, deviceName: deviceName(), origin: location.origin })
  ),
  Layer.provideMerge(LibraryClient.layerHttp(location.origin)),
  Layer.provide(webPlayerLayer),
  Layer.provide(Transport.layerHttp(location.origin))
)

export const runtime = Atom.runtime(AppLayer)

/**
 * The optimistic user State; updates on accepted edits and server catch-up.
 */
export const stateAtom = runtime.atom(
  Stream.unwrap(
    Effect.gen(function* () {
      const engine = yield* DataLayer
      return SubscriptionRef.changes(engine.state)
    })
  )
)

export const syncStatusAtom = runtime.atom(
  Stream.unwrap(
    Effect.gen(function* () {
      const engine = yield* DataLayer
      return SubscriptionRef.changes(engine.status)
    })
  )
)

/** Mounted once at the root: keeps the Device in sync while the app is open. */
export const backgroundSyncAtom = runtime.atom(
  Effect.gen(function* () {
    const engine = yield* DataLayer
    yield* Effect.forkScoped(engine.runInBackground)
  })
)

/** Mounted once at the root: Play behaves the same on every Device. Says what another Device's
 * choice took the place of. */
export const replacedChoicesAtom = runtime.atom(
  Stream.unwrap(
    Effect.map(DataLayer, (data) =>
      Stream.callback<ReadonlyArray<PlayChoices.Replaced>>((queue) =>
        keepPlayChoices(data, (replaced) => Queue.offerUnsafe(queue, replaced))
      )
    )
  )
)

/** Before a Rewind of this Playlist: what plays it elsewhere stops first. Answers with the State
 * after its last report, or null when the Rewind was dropped. */
export const beforeRewindAtom = runtime.fn(
  (playlistId: string) =>
    Effect.gen(function* () {
      const playback = yield* Playback
      if (!(yield* playback.beforeRewind(playlistId))) return null
      return yield* SubscriptionRef.get((yield* DataLayer).state)
    }),
  // A second Rewind waits for its own answer and doesn't end the first one's wait.
  { concurrent: true }
)

/** Records an edit (applied locally at once, synced in the background). */
export const recordAtom = runtime.fn(
  (change: Operation.Change) =>
    Effect.gen(function* () {
      const engine = yield* DataLayer
      yield* engine.record(change)
    }),
  // Quick edits (a View's conditions) must each be recorded, not cancel one another.
  { concurrent: true }
)

/** The loaded Entry and whether it is playing; null when nothing is queued. */
export const nowPlayingAtom = runtime.atom(
  Stream.unwrap(
    Effect.gen(function* () {
      const playback = yield* Playback
      return SubscriptionRef.changes(playback.now)
    })
  )
)

type Command =
  | { readonly _tag: "toggle" }
  | { readonly _tag: "retry" }
  | { readonly _tag: "recover" }
  | { readonly _tag: "choose"; readonly choice: PlayingChoice }
  | { readonly _tag: "skip"; readonly seconds: number }
  | { readonly _tag: "seek"; readonly seconds: number }
  | { readonly _tag: "playEntry"; readonly playlistId: string; readonly episodeId: string }
  | {
      readonly _tag: "setSpeed"
      readonly speed: number | null
      readonly scope?: "all" | "podcast"
    }
  | { readonly _tag: "setSleep"; readonly sleep: SleepRequest | null }

/** Player controls: play/pause, skip, seek and Play from here. */
export const playbackAtom = runtime.fn((command: Command) =>
  Effect.gen(function* () {
    const playback = yield* Playback
    switch (command._tag) {
      case "toggle":
        return yield* playback.toggle
      case "retry":
        return yield* playback.retry
      case "recover":
        return yield* playback.recover
      case "choose":
        return yield* playback.choose(command.choice)
      case "skip":
        return yield* playback.skip(command.seconds)
      case "seek":
        return yield* playback.seek(command.seconds)
      case "playEntry":
        return yield* playback.playEntry(command.playlistId, command.episodeId)
      case "setSpeed":
        return yield* playback.setSpeed(command.speed, command.scope)
      case "setSleep":
        return yield* playback.setSleep(command.sleep)
    }
  })
)

export const retrySyncAtom = runtime.fn(() => Effect.flatMap(DataLayer, (data) => data.sync))
