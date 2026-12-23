import { Effect, Layer } from "effect"
import { experimentalRenderer } from "../lib/remembered.ts"
import { Player } from "../platform/Player.ts"
import { renderedAudio } from "../platform/RenderedAudio.ts"

const browserPlayer = Player.layerBrowser(() =>
  experimentalRenderer.get() ? renderedAudio() : new Audio()
)

/** Play only claims this browser profile, never another Device. Pausing the peer
 * uses the normal player event path, which flushes Position and Listening. */
export const webPlayerLayer = Layer.effect(
  Player,
  Effect.gen(function* () {
    const player = yield* Player
    const channel = yield* Effect.acquireRelease(
      Effect.sync(() => new BroadcastChannel("podlist:web-playback")),
      (channel) => Effect.sync(() => channel.close())
    )
    channel.onmessage = (event) => {
      if (event.data === "play") Effect.runFork(player.pause)
    }
    return Player.of({
      ...player,
      // oxlint-disable-next-line unicorn/require-post-message-target-origin -- BroadcastChannel.postMessage only takes a message.
      play: player.play.pipe(Effect.tap(() => Effect.sync(() => channel.postMessage("play"))))
    })
  })
).pipe(Layer.provide(browserPlayer))
