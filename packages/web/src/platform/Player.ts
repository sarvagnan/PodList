import { downloadGain } from "./DownloadAnalysis.ts"
import { ContextReplay } from "./ContextReplay.ts"
import { resumeContext } from "../lib/remembered.ts"
import { PlaybackSession } from "@podlist/domain"
import { getCoreWasm } from "./CoreWasm.ts"
import { type Effects, effectsNode, hasEffects, supportsEffects } from "./Effects.ts"
import { Context, Data, Effect, Layer, Queue, Stream } from "effect"

// The Player seam (ADR 0007). The web implementation drives an <audio> element and the
// Media Session API (lock screen, notification and headset controls); a native shell
// swaps in Media3 / AVPlayer behind the same interface.

/** What the lock screen and notification show for the current track. */
export interface TrackInfo {
  readonly title: string
  readonly podcast: string
  readonly artworkUrl: string | null
}

export interface Track extends TrackInfo {
  readonly url: string
  readonly proxyUrl?: string
  readonly volumeBoost?: boolean
  readonly effects?: Effects
  /** Where to start, in seconds (the Entry's Position). */
  readonly startAt: number
}

// oxlint-disable-next-line typescript/no-generated-empty-object-type -- Effect Data.TaggedEnum needs a zero-key field record (Record<string, never> collides with _tag).
type NoFields = Record<never, never>
export type PlayerEvent = Data.TaggedEnum<{
  Discontinuity: NoFields
  Playing: NoFields
  Paused: NoFields
  Position: {
    readonly seconds: number
    readonly duration: number | null
    readonly trimmed?: number
  }
  Ended: NoFields
  Failed: { readonly message: string }
  Notice: { readonly message: string | null }
}>
export const PlayerEvent = Data.taggedEnum<PlayerEvent>()

/** Commands from outside the app: lock screen, headset buttons, media keys. */
export type RemoteCommand = "play" | "pause" | "back" | "forward" | "previous" | "next" | "stop"

export class PlayError extends Data.TaggedError("PlayError")<{ readonly message: string }> {}

export class Player extends Context.Service<
  Player,
  {
    readonly load: (track: Track) => Effect.Effect<void>
    /** Updates the lock screen details without reloading the audio. */
    readonly describe: (info: TrackInfo) => Effect.Effect<void>
    readonly play: Effect.Effect<void, PlayError>
    readonly pause: Effect.Effect<void>
    /** Releases the audio source. Play resumes from the supplied Position. */
    readonly stop?: (position: number) => Effect.Effect<void>
    readonly seek: (seconds: number) => Effect.Effect<void>
    readonly setContextLimits?: (
      intro: number,
      chapters: ReadonlyArray<number>
    ) => Effect.Effect<void>
    readonly setRate: (rate: number) => Effect.Effect<void>
    /** Louder, evened-out speech (compressor and gain), for quiet or uneven podcasts. */
    readonly setEffects?: (next: Effects) => Effect.Effect<void>
    readonly setVolumeBoost: (on: boolean) => Effect.Effect<void>
    readonly events: Stream.Stream<PlayerEvent>
    readonly remote: Stream.Stream<RemoteCommand>
  }
>()("@podlist/web/Player") {
  static readonly layerBrowser = (createAudio: () => HTMLAudioElement = () => new Audio()) =>
    Layer.effect(
      Player,
      Effect.gen(function* () {
        const events = yield* Queue.unbounded<PlayerEvent>()
        const remote = yield* Queue.unbounded<RemoteCommand>()
        const offer = (event: PlayerEvent) => Queue.offerUnsafe(events, event)
        let audio = createAudio()
        let cleanup = () => {}
        let context: AudioContext | null = null
        let worklet: AudioWorkletNode | null = null
        let track: Track | null = null
        let candidates: Array<{ url: string; boost: boolean }> = []
        let source = 0
        let wanted = false
        let rate = 1
        const replay = new ContextReplay()
        let intro = 0
        let chapters: ReadonlyArray<number> = []
        let sequence = 0
        let trimmed = 0
        let trimStart: number | null = null
        // Source seconds traversed in excess of the listener's chosen rate.
        // Seek jumps must never contribute to the counter.
        const measureTrim = () => {
          if (trimStart !== null && !audio.seeking && audio.playbackRate > rate) {
            const delta = audio.currentTime - trimStart
            if (delta > 0) trimmed += delta * (1 - rate / audio.playbackRate)
            trimStart = audio.currentTime
          }
          return trimmed
        }
        let lease: ReturnType<typeof setTimeout> | undefined
        const restoreRate = () => {
          measureTrim()
          trimStart = null
          clearTimeout(lease)
          if (audio.playbackRate !== rate) audio.playbackRate = rate
        }
        const resetTiming = (seek = false) => {
          if (seek) trimStart = null
          restoreRate()
          worklet?.port.postMessage({ reset: true, seek, sequence: ++sequence }, [])
        }
        // Web Audio quanta carry no source timestamp. Anchor to the actual
        // media clock on starts, seeks, rate changes and periodic updates.
        let syncGain: (() => void) | undefined
        const connectTiming = (node: AudioWorkletNode, ctx: AudioContext) => {
          node.port.onmessage = ({ data }) => {
            if (
              node !== worklet ||
              data.sequence !== sequence ||
              !wanted ||
              audio.paused ||
              audio.seeking
            )
              return
            const age = Math.max(0, ctx.currentTime - data.at)
            if (age > 0.1) return restoreRate()
            if (data.speechStart)
              replay.onset(audio.currentTime - (age + 0.08) * audio.playbackRate)
            if (data.factor <= 1 || !track?.effects || track.effects.trimSilence === "off")
              return restoreRate()
            const target = Math.max(rate, Math.min(3, rate * data.factor))
            if (audio.playbackRate !== target) {
              measureTrim()
              trimStart = audio.currentTime
              audio.playbackRate = target
            }
            clearTimeout(lease)
            lease = setTimeout(restoreRate, 180)
          }
          resetTiming()
        }
        let stoppedAt: number | null = null
        let pendingStart: number | null = null
        let timeout: ReturnType<typeof setTimeout> | undefined
        const clearTimer = () => clearTimeout(timeout)
        const dispose = () => {
          clearTimer()
          restoreRate()
          replay.clear()
          pendingStart = null
          syncGain = undefined
          cleanup()
          audio.pause()
          audio.removeAttribute("src")
          audio.load()
          worklet?.disconnect()
          worklet = null
          void context?.close()
          context = null
        }
        const failed = (message: string) => {
          clearTimer()
          wanted = false
          offer(PlayerEvent.Failed({ message }))
        }
        const fallback = () => {
          if (source + 1 >= candidates.length) return false
          const position = pendingStart ?? audio.currentTime
          source++
          select(position)
          if (wanted) void start().catch((error: Error) => failed(error.message))
          return true
        }
        const armTimer = () => {
          clearTimer()
          timeout = setTimeout(() => {
            if (wanted && !fallback()) failed("The Episode’s audio didn’t load.")
          }, 10_000)
        }
        // Each source gets a fresh element: Web Audio cannot be detached, and even at
        // unity gain it silences a CORS-less host (pod-13u).
        const select = (position: number) => {
          dispose()
          audio = createAudio()
          const element = audio
          const candidate = candidates[source]
          if (!candidate) return
          audio.preload = "none"
          audio.playbackRate = rate
          const effects = track?.effects
          const wantsEffects = hasEffects(effects) || (!!effects && resumeContext.get())
          if (candidate.boost && wantsEffects && effects && supportsEffects()) {
            // Connect a dry path immediately. A blocked module or unsupported worklet
            // must never leave a playing media element disconnected from its output.
            try {
              const ctx = new AudioContext()
              context = ctx
              audio.crossOrigin = "anonymous"
              const input = ctx.createMediaElementSource(audio)
              input.connect(ctx.destination)
              const bypass = () => {
                if (audio !== element) return
                input.disconnect()
                input.connect(ctx.destination)
                restoreRate()
                worklet?.disconnect()
                worklet = null
                offer(PlayerEvent.Notice({ message: "Playing without audio effects." }))
              }
              void effectsNode(ctx, effects, resumeContext.get())
                .then((node) => {
                  if (audio !== element || ctx !== context) {
                    node.disconnect()
                    return
                  }
                  worklet = node
                  connectTiming(node, ctx)
                  void downloadGain(candidate.url)?.then((gains) => {
                    if (!gains || node !== worklet || audio !== element) return
                    node.port.postMessage({ gains }, [])
                    syncGain = () =>
                      node.port.postMessage(
                        {
                          position: element.currentTime,
                          clock: ctx.currentTime,
                          rate: element.paused || element.seeking ? 0 : element.playbackRate
                        },
                        []
                      )
                    syncGain()
                  })
                  node.onprocessorerror = bypass
                  node.port.postMessage(track?.effects ?? effects, [])
                  node.connect(ctx.destination)
                  input.disconnect()
                  input.connect(node)
                })
                .catch(bypass)
              void ctx.resume().catch(() => {
                if (element === audio) fallback()
              })
            } catch {
              void context?.close()
              context = null
            }
          } else if (candidate.boost && !wantsEffects) {
            audio.crossOrigin = "anonymous"
            context = new AudioContext()
            const compressor = context.createDynamicsCompressor()
            compressor.threshold.value = -30
            compressor.knee.value = 20
            compressor.ratio.value = 4
            const gain = context.createGain()
            gain.gain.value = 1.8
            context
              .createMediaElementSource(audio)
              .connect(compressor)
              .connect(gain)
              .connect(context.destination)
            void context.resume()
          }
          const listeners: Array<[string, () => void]> = [
            [
              "loadedmetadata",
              () => {
                if (pendingStart === null) return
                const target = pendingStart
                pendingStart = null
                if (Math.abs(element.currentTime - target) >= 0.5) element.currentTime = target
              }
            ],
            [
              "playing",
              () => {
                syncGain?.()
                clearTimer()
                resetTiming()
                offer(PlayerEvent.Playing())
              }
            ],
            [
              "pause",
              () => {
                syncGain?.()
                resetTiming()
                offer(PlayerEvent.Paused())
              }
            ],
            // Native seeks and buffering break the measurement boundary too.
            [
              "seeking",
              () => {
                resetTiming(true)
                syncGain?.()
                offer(PlayerEvent.Discontinuity())
              }
            ],
            [
              "waiting",
              () => {
                resetTiming()
                offer(PlayerEvent.Discontinuity())
              }
            ],
            ["seeked", () => syncGain?.()],
            [
              "ratechange",
              () => {
                syncGain?.()
                offer(PlayerEvent.Discontinuity())
              }
            ],
            [
              "ended",
              () => {
                wanted = false
                offer(PlayerEvent.Ended())
              }
            ],
            [
              "timeupdate",
              () => {
                syncGain?.()
                offer(
                  PlayerEvent.Position({
                    seconds: element.currentTime,
                    trimmed: measureTrim(),
                    duration: Number.isFinite(element.duration) ? element.duration : null
                  })
                )
              }
            ],
            [
              "error",
              () => {
                if (!fallback()) failed(element.error?.message ?? "Playback failed")
              }
            ]
          ]
          for (const [name, listener] of listeners) element.addEventListener(name, listener)
          cleanup = () => {
            for (const [name, listener] of listeners) element.removeEventListener(name, listener)
          }
          pendingStart = position > 0 ? position : null
          audio.src = candidate.url
          audio.currentTime = position
          offer(
            PlayerEvent.Notice({
              message:
                wantsEffects && (!candidate.boost || !context)
                  ? "Playing without audio effects."
                  : track?.volumeBoost && !candidate.boost
                    ? "Playing directly without Volume Boost."
                    : null
            })
          )
        }
        const start = async (): Promise<void> => {
          if (stoppedAt !== null) {
            const position = stoppedAt
            stoppedAt = null
            select(position)
          }
          if (!wanted && resumeContext.get()) {
            const position = audio.currentTime
            const floor = chapters.reduce(
              (min, t) => (t <= position ? Math.max(min, t) : min),
              intro
            )
            const target = replay.consume(position, floor)
            if (target !== null) {
              pendingStart = null
              resetTiming()
              audio.currentTime = target
              offer(PlayerEvent.Discontinuity())
            }
          } else if (!resumeContext.get()) replay.clear()
          worklet?.port.postMessage({ detect: resumeContext.get() }, [])
          wanted = true
          const element = audio
          armTimer()
          try {
            await element.play()
          } catch (error) {
            // An error event may already have switched the source, or a new Entry loaded.
            if (element !== audio || !wanted) return
            if (error instanceof DOMException && error.name === "NotAllowedError") {
              clearTimer()
              throw error
            }
            if (!fallback()) {
              clearTimer()
              throw error
            }
          }
        }
        yield* Effect.addFinalizer(() => Effect.sync(dispose))

        const session = "mediaSession" in navigator ? navigator.mediaSession : undefined
        const actions: Array<[MediaSessionAction, RemoteCommand]> = [
          ["play", "play"],
          ["pause", "pause"],
          ["seekbackward", "back"],
          ["seekforward", "forward"],
          ["previoustrack", "previous"],
          ["nexttrack", "next"]
        ]
        if (import.meta.env.MODE === "desktop") actions.push(["stop", "stop"])
        yield* Effect.acquireRelease(
          Effect.sync(() => {
            for (const [action, command] of actions) {
              session?.setActionHandler(action, () => Queue.offerUnsafe(remote, command))
            }
            session?.setActionHandler("seekto", (details) => {
              if (details.seekTime === undefined) return
              replay.clear()
              pendingStart = null
              if (stoppedAt === null) audio.currentTime = details.seekTime
              else stoppedAt = details.seekTime
            })
          }),
          () =>
            Effect.sync(() => {
              for (const [action] of actions) session?.setActionHandler(action, null)
              session?.setActionHandler("seekto", null)
            })
        )

        const showInfo = (info: TrackInfo) =>
          Effect.sync(() => {
            if (session && typeof MediaMetadata !== "undefined") {
              session.metadata = new MediaMetadata({
                title: info.title,
                artist: info.podcast,
                artwork:
                  info.artworkUrl === null ? [] : [{ src: info.artworkUrl, sizes: "256x256" }]
              })
            }
          })

        const prepare = (next: Track) => {
          track = next
          source = 0
          const boost = !!next.volumeBoost || (hasEffects(next.effects) && supportsEffects())
          const core = getCoreWasm()
          candidates = core
            ? core.playbackSourceCandidates(next.url, next.proxyUrl ?? null, boost)
            : PlaybackSession.sourceCandidates(next.url, next.proxyUrl ?? undefined, boost)
        }
        const load = (next: Track) =>
          Effect.gen(function* () {
            wanted = false
            prepare(next)
            // Defer attaching the audio source until play() so startup and cursor
            // changes while paused never speculatively download audio bytes.
            dispose()
            trimmed = 0
            stoppedAt = next.startAt
            offer(PlayerEvent.Notice({ message: null }))
            yield* showInfo(next)
          })
        const setVolumeBoost = (on: boolean) =>
          Effect.gen(function* () {
            if (!track || !!track.volumeBoost === on) return
            if (stoppedAt !== null) {
              prepare({ ...track, startAt: stoppedAt, volumeBoost: on })
              return
            }
            const resume = wanted
            yield* load({ ...track, startAt: audio.currentTime, volumeBoost: on })
            if (resume)
              yield* Effect.promise(() => start().catch((error: Error) => failed(error.message)))
          })

        const setEffects = (effects: Effects) =>
          Effect.gen(function* () {
            if (!track) return
            const previous = track.effects
            if (
              previous?.trimSilence === effects.trimSilence &&
              previous.normalizeVolume === effects.normalizeVolume &&
              previous.enhanceSpeech === effects.enhanceSpeech &&
              previous.monoAudio === effects.monoAudio &&
              previous.volumeBoost === effects.volumeBoost
            )
              return
            const next = { ...track, effects, volumeBoost: effects.volumeBoost }
            if (!supportsEffects() && !!track.volumeBoost === effects.volumeBoost) {
              track = next
            } else if (worklet) {
              track = next
              if (previous?.trimSilence !== effects.trimSilence) resetTiming()
              worklet.port.postMessage(effects, [])
            } else if (stoppedAt !== null) {
              prepare({ ...next, startAt: stoppedAt })
            } else if (
              hasEffects(previous) ||
              hasEffects(effects) ||
              !!track.volumeBoost !== effects.volumeBoost
            ) {
              const resume = wanted
              yield* load({ ...next, startAt: pendingStart ?? audio.currentTime })
              if (resume)
                yield* Effect.promise(() => start().catch((error: Error) => failed(error.message)))
            } else track = next
          })
        return Player.of({
          setEffects,
          setVolumeBoost,
          load,
          describe: showInfo,
          play: Effect.tryPromise({
            try: start,
            catch: (e) => new PlayError({ message: e instanceof Error ? e.message : String(e) })
          }),
          setContextLimits: (skip, starts) =>
            Effect.sync(() => {
              intro = skip
              chapters = starts
            }),
          pause: Effect.sync(() => {
            if (wanted && resumeContext.get() && !audio.paused && !audio.seeking)
              replay.remember(audio.currentTime)
            if (!resumeContext.get()) replay.clear()
            resetTiming()
            wanted = false
            clearTimer()
            audio.pause()
          }),
          stop: (position) =>
            Effect.sync(() => {
              if (!track) return
              wanted = false
              stoppedAt = position
              dispose()
            }),
          seek: (seconds) =>
            Effect.sync(() => {
              replay.clear()
              resetTiming()
              pendingStart = null
              if (stoppedAt === null) audio.currentTime = seconds
              else stoppedAt = seconds
            }),
          setRate: (next) =>
            Effect.sync(() => {
              restoreRate()
              rate = next
              resetTiming()
            }),
          events: Stream.fromQueue(events),
          remote: Stream.fromQueue(remote)
        })
      })
    )

  static readonly layerWeb = Player.layerBrowser()
}
