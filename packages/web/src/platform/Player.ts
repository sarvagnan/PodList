import { downloadGain } from "./DownloadAnalysis.ts"
import { ContextReplay } from "./ContextReplay.ts"
import { playChoices } from "../lib/playChoices.ts"
import { PlaybackSession } from "@podlist/domain"
import { getCoreWasm } from "./CoreWasm.ts"
import type { FailureReason } from "./PlaybackContract.ts"
import { type Effects, effectsNode, hasEffects, supportsEffects } from "./Effects.ts"
import { Context, Data, Effect, Layer, Queue, Stream } from "effect"

const replays = () => playChoices.now().resumeContext

/** How long audio may keep the listener waiting before it is asked for again. */
const stallMillis = 10_000
/** How long to go on trying to get playing audio back: the shared core's `READ_BUDGET`. */
const recoveryMillis = 30_000
const recoveryPauseMillis = 2_000
/** An end this far before the duration, in seconds, may be a lost connection. */
const earlySeconds = 5

// The Player seam (ADR 0007). The web implementation drives an <audio> element and the
// Media Session API (lock screen, notification and headset controls); a native shell
// swaps in Media3 / AVPlayer behind the same interface.

/** What the lock screen and notification show for the current track. */
export interface TrackInfo {
  readonly title: string
  readonly podcast: string
  readonly artworkUrl: string | null
  /** Another Device has it, so this one mustn't say that it plays. */
  readonly elsewhere?: boolean
}

export interface Track extends TrackInfo {
  readonly url: string
  readonly proxyUrl?: string
  readonly volumeBoost?: boolean
  readonly effects?: Effects
  /** Where to start, in seconds (the Entry's Position). */
  readonly startAt: number
}

/** `command` is the newest one taken when it happened (see `PlaybackContract.ts`). */
export type PlayerEvent = Data.TaggedEnum<{
  /** Where the audio is. `playing` stays true while it waits for more of it. */
  State: {
    readonly command: number
    readonly seconds: number
    readonly duration: number | null
    readonly playing: boolean
    readonly trimmed?: number
  }
  Buffering: { readonly command: number }
  Ended: { readonly command: number }
  /** Final: only another `load` plays again. */
  Failed: Failure
  Notice: { readonly message: string | null }
}>
export const PlayerEvent = Data.taggedEnum<PlayerEvent>()

export interface Failure {
  readonly command: number
  readonly message: string
  readonly reason: FailureReason
  /** Where the audio was, if it had opened. */
  readonly seconds: number | null
}

/** Commands from outside the app: lock screen, headset buttons, media keys. */
export type RemoteCommand =
  | "play"
  | "pause"
  | "back"
  | "forward"
  | "previous"
  | "next"
  | "stop"
  | { readonly seekTo: number }

/** As the `Failed` event, for a failure that `play` was still waiting on. */
export class PlayError extends Data.TaggedError("PlayError")<Failure> {}

export class Player extends Context.Service<
  Player,
  {
    /** Gives the number of the command that the next call carries out. */
    readonly take: (command: number) => Effect.Effect<void>
    readonly load: (track: Track) => Effect.Effect<void>
    /** Updates the lock screen details without reloading the audio. */
    readonly describe: (info: TrackInfo) => Effect.Effect<void>
    /** Completes once it plays, or once something else was asked for. */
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
    /** Inside a click: lets the audio that is prepared next play later. */
    readonly arm?: Effect.Effect<void>
    /** Buffers a track beside the loaded one, without sound. `load` and `play` then use it. */
    readonly prepare?: (track: Track) => Effect.Effect<void, PlayError>
    /** Throws away what was prepared. */
    readonly abandon?: Effect.Effect<void>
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
        /** Web Audio has this element's sound, for as long as the element lives. */
        let wired = false
        let worklet: AudioWorkletNode | null = null
        let track: Track | null = null
        let candidates: Array<{ url: string; boost: boolean }> = []
        let source = 0
        /** Counts starts, so that a late answer to an earlier one is known. */
        let starts = 0
        let wanted = false
        let taken = 0
        /** The end was told before the element's own event for it. */
        let endTold = false
        /** This element has said something about its audio. */
        let opened = false
        /** The loaded audio has played, whichever element it was. */
        let heard = false
        /** When the audio stopped arriving, until it moves on from `lostAt`. */
        let lostSince: number | null = null
        let lostAt = 0
        /** The duration while the element still had audio ahead of it. */
        let promised: number | null = null
        /** Where audio last ended before that. */
        let endedAt: number | null = null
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
        let waitsAt = 0
        const clearTimer = () => {
          clearTimeout(timeout)
          timeout = undefined
        }
        const dispose = () => {
          clearTimer()
          restoreRate()
          replay.clear()
          pendingStart = null
          opened = false
          endTold = false
          promised = null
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
        /** Audio that gets ready in its own element, while the loaded one stays as it is. */
        let spare: {
          readonly element: HTMLAudioElement
          readonly gaveUp: AbortController
          source: { readonly url: string; readonly boost: boolean } | null
          ready: boolean
        } | null = null
        const abandon = () => {
          const element = spare?.element
          spare?.gaveUp.abort()
          spare = null
          if (!element) return
          element.pause()
          element.removeAttribute("src")
          element.load()
        }
        const arm = () => {
          abandon()
          const element = createAudio()
          element.muted = true
          spare = { element, gaveUp: new AbortController(), source: null, ready: false }
          // WebKit lets an element play later if it was asked to inside a click.
          element.play().catch(() => {})
        }
        const position = () => pendingStart ?? audio.currentTime
        /** WebKit takes the end of a lost connection for the end of the audio, and shortens the
         * duration to match. That would make the Episode Played. */
        const cutShort = () =>
          promised !== null &&
          promised - audio.currentTime > earlySeconds &&
          (audio.ended || audio.duration - audio.currentTime < 1)
        const tell = () => {
          if (Number.isFinite(audio.duration) && audio.duration - audio.currentTime >= 1)
            promised = audio.duration
          const duration = cutShort() ? promised : audio.duration
          offer(
            PlayerEvent.State({
              command: taken,
              seconds: position(),
              duration: duration !== null && Number.isFinite(duration) ? duration : null,
              playing: wanted,
              trimmed: measureTrim()
            })
          )
        }
        /** Lets go of the audio, so that nothing plays after a failure was reported. */
        const giveUp = (message: string, reason: FailureReason): Failure => {
          const failure = { command: taken, message, reason, seconds: opened ? position() : null }
          wanted = false
          stoppedAt = position()
          dispose()
          return failure
        }
        const failed = (message: string, reason: FailureReason) => {
          offer(PlayerEvent.Failed(giveUp(message, reason)))
        }
        const restart = () =>
          start().catch((error: unknown) => {
            if (error instanceof PlayError) offer(PlayerEvent.Failed(error))
            else failed(String(error), "media")
          })
        const fallback = () => {
          if (source + 1 >= candidates.length) return false
          const from = position()
          source++
          select(from)
          if (wanted) void restart()
          return true
        }
        /** Asks for playing audio again, from each source in turn: false once that took too long.
         * Browsers differ too much to leave it to them: after a lost connection Chromium asks
         * again for half a minute, Firefox waits forever and WebKit says it is the end. */
        const recover = () => {
          if (!heard) return fallback()
          const now = performance.now()
          const from = position()
          const first = lostSince === null
          if (lostSince === null) {
            lostSince = now
            lostAt = from
          }
          if (now - lostSince >= recoveryMillis) return false
          source = (source + 1) % candidates.length
          stoppedAt = from
          dispose()
          offer(PlayerEvent.Buffering({ command: taken }))
          timeout = setTimeout(() => void restart(), first ? 0 : recoveryPauseMillis)
          return true
        }
        /** Runs until the audio moves: Firefox can say it plays while it is stuck. */
        const armTimer = () => {
          clearTimer()
          waitsAt = position()
          timeout = setTimeout(() => {
            if (wanted && !recover()) failed("The Episode’s audio didn’t load.", "network")
          }, stallMillis)
        }
        /** The end, unless it came early: then the rest is asked for once. Audio can also be
         * shorter than it claims, and ends in the same place again. */
        const endedEarly = () => {
          if (!cutShort()) return false
          const at = audio.currentTime
          if (endedAt !== null && Math.abs(at - endedAt) < 1) return false
          endedAt = at
          if (!recover()) failed("The Episode’s audio didn’t load.", "network")
          return true
        }
        // An element that had Web Audio isn't used again: that cannot be detached, and even at
        // unity gain it silences a CORS-less host (pod-13u). Any other is, because WebKit lets
        // the element that the listener started play later, but not a new one.
        const select = (position: number) => {
          dispose()
          const prepared = spare?.ready ? spare : null
          const at = candidates.findIndex(
            ({ url, boost }) => url === prepared?.source?.url && boost === prepared.source.boost
          )
          const adopted = prepared !== null && at >= source
          if (adopted) {
            source = at
            audio = prepared.element
            spare = null
          } else if (wired) audio = createAudio()
          wired = false
          const element = audio
          const candidate = candidates[source]
          if (!candidate) return
          if (!adopted) audio.preload = "none"
          audio.playbackRate = rate
          const effects = track?.effects
          const wantsEffects = hasEffects(effects) || (!!effects && replays())
          if (candidate.boost && wantsEffects && effects && supportsEffects()) {
            // Connect a dry path immediately. A blocked module or unsupported worklet
            // must never leave a playing media element disconnected from its output.
            try {
              const ctx = new AudioContext()
              context = ctx
              audio.crossOrigin = "anonymous"
              wired = true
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
              void effectsNode(ctx, effects, replays())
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
                if (ctx === context) fallback()
              })
            } catch {
              void context?.close()
              context = null
            }
          } else if (candidate.boost && !wantsEffects) {
            audio.crossOrigin = "anonymous"
            wired = true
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
                const target = pendingStart
                pendingStart = null
                if (target !== null && Math.abs(element.currentTime - target) >= 0.5)
                  element.currentTime = target
                opened = true
                tell()
              }
            ],
            [
              "playing",
              () => {
                syncGain?.()
                if (wanted) armTimer()
                resetTiming()
                opened = true
                heard = true
                tell()
              }
            ],
            [
              "pause",
              () => {
                syncGain?.()
                resetTiming()
                // It already plays again, or it is the end, which says so itself.
                if (!element.paused || element.ended) return
                // The browser can pause it too.
                wanted = false
                clearTimer()
                tell()
              }
            ],
            // Seeks and buffering break the trim measurement.
            [
              "seeking",
              () => {
                resetTiming(true)
                syncGain?.()
                if (wanted) armTimer()
              }
            ],
            [
              "waiting",
              () => {
                resetTiming()
                if (wanted && timeout === undefined) armTimer()
                offer(PlayerEvent.Buffering({ command: taken }))
              }
            ],
            [
              "seeked",
              () => {
                syncGain?.()
                tell()
              }
            ],
            ["ratechange", () => syncGain?.()],
            [
              "progress",
              () => {
                // Slow audio still arrives. Asking again would lose what came.
                if (heard && timeout !== undefined) armTimer()
              }
            ],
            [
              "ended",
              () => {
                const late = endTold && !element.ended
                endTold = false
                if (late || (wanted && endedEarly())) return
                clearTimer()
                wanted = false
                offer(PlayerEvent.Ended({ command: taken }))
              }
            ],
            [
              "timeupdate",
              () => {
                syncGain?.()
                if (!element.seeking && Math.abs(element.currentTime - waitsAt) > 0.05) {
                  clearTimer()
                  if (Math.abs(element.currentTime - lostAt) > 1) lostSince = null
                  if (endedAt !== null && element.currentTime > endedAt + 1) endedAt = null
                }
                tell()
              }
            ],
            [
              "error",
              () => {
                const network = element.error?.code === MediaError.MEDIA_ERR_NETWORK
                if (network && heard && !wanted) {
                  // Nobody is listening: the next play asks for it again.
                  stoppedAt = pendingStart ?? element.currentTime
                  dispose()
                  return
                }
                // A host that can't be reached again looks like one without usable audio.
                if (wanted && (network || lostSince !== null) ? recover() : fallback()) return
                failed(
                  element.error?.message ?? "Playback failed",
                  network || lostSince !== null ? "network" : "media"
                )
              }
            ]
          ]
          for (const [name, listener] of listeners) element.addEventListener(name, listener)
          cleanup = () => {
            for (const [name, listener] of listeners) element.removeEventListener(name, listener)
          }
          if (adopted) {
            opened = true
            if (Math.abs(audio.currentTime - position) >= 0.05) audio.currentTime = position
            audio.muted = false
          } else {
            pendingStart = position > 0 ? position : null
            audio.src = candidate.url
            audio.currentTime = position
          }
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
          if (!wanted && replays()) {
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
            }
          } else if (!replays()) replay.clear()
          worklet?.port.postMessage({ detect: replays() }, [])
          if (!wanted) lostSince = null
          wanted = true
          const started = ++starts
          armTimer()
          try {
            await audio.play()
          } catch (error) {
            // An error event may already have switched the source, or a new Entry loaded.
            if (started !== starts || !wanted || stoppedAt !== null) return
            const refused = error instanceof DOMException && error.name === "NotAllowedError"
            const lost = lostSince !== null
            if (!refused && (lost ? recover() : fallback())) return
            const message = error instanceof Error ? error.message : String(error)
            throw new PlayError(giveUp(message, refused ? "output" : lost ? "network" : "media"))
          }
        }
        yield* Effect.addFinalizer(() =>
          Effect.sync(() => {
            abandon()
            dispose()
          })
        )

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
              if (details.seekTime !== undefined)
                Queue.offerUnsafe(remote, { seekTo: details.seekTime })
            })
          }),
          () =>
            Effect.sync(() => {
              for (const [action] of actions) session?.setActionHandler(action, null)
              session?.setActionHandler("seekto", null)
            })
        )

        let elsewhere = false
        const showInfo = (info: TrackInfo) =>
          Effect.sync(() => {
            if (session && elsewhere !== (info.elsewhere ?? false)) {
              // Browsers find out by themselves whether the audio here plays. Safari can stay at
              // "playing" when that ended only a moment ago.
              elsewhere = !elsewhere
              session.playbackState = elsewhere ? "paused" : "none"
            }
            if (session && typeof MediaMetadata !== "undefined") {
              session.metadata = new MediaMetadata({
                title: info.title,
                artist: info.podcast,
                artwork:
                  info.artworkUrl === null ? [] : [{ src: info.artworkUrl, sizes: "256x256" }]
              })
            }
          })

        const candidatesFor = (next: Track) => {
          const boost = !!next.volumeBoost || (hasEffects(next.effects) && supportsEffects())
          const core = getCoreWasm()
          return core
            ? core.playbackSourceCandidates(next.url, next.proxyUrl ?? null, boost)
            : PlaybackSession.sourceCandidates(next.url, next.proxyUrl ?? undefined, boost)
        }
        const prepare = (next: Track) => {
          track = next
          source = 0
          candidates = candidatesFor(next)
        }
        /** Plays it without sound until it does play, then waits at the place. Only playing makes
         * every browser buffer. */
        const buffer = async (next: Track) => {
          if (spare === null) arm()
          const mine = spare!
          const { element, gaveUp } = mine
          element.preload = "auto"
          let last: unknown = new Error("There is no audio.")
          for (const candidate of candidatesFor(next)) {
            const until = (name: string) =>
              new Promise<void>((resolve, reject) => {
                const signal = AbortSignal.any([gaveUp.signal, AbortSignal.timeout(stallMillis)])
                const settled = new AbortController()
                const once = { once: true, signal: settled.signal }
                const settle = (done: () => void) => () => {
                  settled.abort()
                  done()
                }
                element.addEventListener(name, settle(resolve), once)
                const lost = settle(() => {
                  reject(new Error(element.error?.message ?? "The audio didn’t load."))
                })
                element.addEventListener("error", lost, once)
                signal.addEventListener("abort", lost, once)
              })
            try {
              if (candidate.boost) element.crossOrigin = "anonymous"
              else element.removeAttribute("crossorigin")
              const plays = until("playing")
              element.src = candidate.url
              element.currentTime = next.startAt
              await Promise.all([plays, element.play()])
              element.pause()
              if (Math.abs(element.currentTime - next.startAt) >= 0.05) {
                const back = until("seeked")
                element.currentTime = next.startAt
                await back
              }
              mine.source = candidate
              mine.ready = true
              return
            } catch (error) {
              last = error
              if (gaveUp.signal.aborted) break
            }
          }
          if (spare === mine) abandon()
          throw last
        }
        const load = (next: Track) =>
          Effect.gen(function* () {
            wanted = false
            heard = false
            lostSince = null
            endedAt = null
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
            yield* load({ ...track, startAt: position(), volumeBoost: on })
            if (resume) yield* Effect.promise(restart)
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
              yield* load({ ...next, startAt: position() })
              if (resume) yield* Effect.promise(restart)
            } else track = next
          })
        return Player.of({
          setEffects,
          setVolumeBoost,
          take: (command) =>
            Effect.sync(() => {
              // The end came before this command, but the element hasn't said so yet.
              if (wanted && audio.ended && !endedEarly()) {
                wanted = false
                endTold = true
                offer(PlayerEvent.Ended({ command: taken }))
              }
              taken = command
            }),
          load,
          arm: Effect.sync(arm),
          prepare: (next) =>
            Effect.tryPromise({
              try: () => buffer(next),
              catch: (error) =>
                new PlayError({
                  command: taken,
                  message: error instanceof Error ? error.message : String(error),
                  reason: "media",
                  seconds: null
                })
            }),
          abandon: Effect.sync(abandon),
          describe: showInfo,
          play: Effect.tryPromise({
            try: start,
            catch: (e) => (e instanceof PlayError ? e : new PlayError(giveUp(String(e), "media")))
          }),
          setContextLimits: (skip, starts) =>
            Effect.sync(() => {
              intro = skip
              chapters = starts
            }),
          pause: Effect.sync(() => {
            if (wanted && replays() && !audio.paused && !audio.seeking)
              replay.remember(audio.currentTime)
            if (!replays()) replay.clear()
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
              endedAt = null
              // Applied again once the audio opens, in case the browser forgot it.
              if (pendingStart !== null) pendingStart = seconds
              if (stoppedAt === null) audio.currentTime = seconds
              else stoppedAt = seconds
            }),
          setRate: (next) =>
            Effect.sync(() => {
              if (next === rate) return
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
