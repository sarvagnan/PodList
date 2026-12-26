import { type Operation, PlaybackSettings, type PlayChoices, Units } from "@podlist/domain"
import { Effect, Layer, Queue, Stream, SubscriptionRef } from "effect"
import { Atom } from "effect/reactivity"
import { clientLayer, playerLayer } from "#client"
import { DataLayer } from "../data/DataLayer.ts"
import { Downloads } from "../downloads/DownloadService.ts"
import { artworkSrc } from "../lib/artwork.ts"
import { desktopStandalone, publisherAudioUrl } from "../lib/desktopSession.ts"
import { keepPlayChoices } from "../lib/playChoices.ts"
import { LibraryClient } from "../library/LibraryClient.ts"
import type { PlayingChoice } from "../platform/Playing.ts"
import { Playback, type SleepRequest } from "../playback/Playback.ts"
import { Transport } from "../sync/Transport.ts"

// The app runtime selects its platform data and playback services at build time.
// Only Electron waits for the local database gate.

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

const deviceName = () => {
  const ua = navigator.userAgent
  if (/Android/i.test(ua)) return "Android phone"
  if (/Electron/i.test(ua)) return "Mac app"
  if (/Macintosh/i.test(ua)) return "Mac browser"
  return "Browser"
}

// Kept for fallback and Volume Boost; Playback reads the host URL locally (ADR 0009).
const audioUrl = (id: string) => `/api/episodes/${id}/audio`

/** Playback plays a stored download when this Device has one. */
const PlaybackLive = Layer.unwrap(
  Effect.gen(function* () {
    const downloads = yield* Downloads
    return Playback.layer({
      audioUrl,
      ...(desktopStandalone ? { publisherAudioUrl } : {}),
      localAudio: downloads.playableUrl,
      // Reuse the 256 px artwork bucket for MediaSession instead of fetching a separate 512 px copy.
      artworkUrl: (url) => new URL(artworkSrc(url, 128), location.origin).href
    })
  })
)

// Vite selects the platform adapter and excludes local storage from web.
export const AppLayer = PlaybackLive.pipe(
  Layer.provideMerge(
    clientLayer({ defaults, deviceName: deviceName(), audioUrl, origin: location.origin })
  ),
  Layer.provide(playerLayer),
  Layer.provide(
    desktopStandalone ? Transport.layerStandalone : Transport.layerHttp(location.origin)
  )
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
    const library = yield* LibraryClient
    yield* Effect.forkScoped(engine.runInBackground)
    if (library.runInBackground) yield* Effect.forkScoped(library.runInBackground)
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

/** This Device's id: Download Rules are per Device. */
export const deviceIdAtom = runtime.atom(Effect.map(DataLayer, (engine) => engine.deviceId))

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
  | { readonly _tag: "stop" }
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

export const flushPlaybackAtom = runtime.fn(() =>
  Effect.flatMap(Playback, (playback) => playback.flush ?? playback.pause)
)

/** Player controls: play/pause, skip, seek and Play from here. */
export const playbackAtom = runtime.fn((command: Command) =>
  Effect.gen(function* () {
    const playback = yield* Playback
    switch (command._tag) {
      case "toggle":
        return yield* playback.toggle
      case "stop":
        return yield* playback.stop ?? playback.pause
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

/** Downloads on this Device, by Episode. */
export const downloadsAtom = runtime.atom(
  Stream.unwrap(
    Effect.gen(function* () {
      const downloads = yield* Downloads
      return SubscriptionRef.changes(downloads.status)
    })
  )
)

export type DownloadCommand = {
  readonly _tag: "download" | "cancel" | "remove"
  readonly episodeId: string
}

/** Download, stop, or delete an Episode's download on this Device. */
export const downloadAtom = runtime.fn((command: DownloadCommand) =>
  Effect.gen(function* () {
    const downloads = yield* Downloads
    return yield* downloads[command._tag](command.episodeId)
  })
)

export const retrySyncAtom = runtime.fn(() => Effect.flatMap(DataLayer, (data) => data.sync))
