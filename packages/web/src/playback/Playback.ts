import {
  AudioSettings,
  Listening,
  Operation,
  PlaybackSession,
  type PlaybackSettings,
  type State
} from "@podlist/domain"
import {
  Clock,
  Context,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Option,
  Queue,
  Schema,
  Semaphore,
  Stream,
  SubscriptionRef
} from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { type CoreWasmClient, getCoreWasm, initCoreWasm } from "../platform/CoreWasm.ts"
import {
  catalogueKey,
  chaptersKey,
  DataLayer,
  type EpisodeSummary,
  type PlaybackEpisode,
  recordBatch,
  storedChaptersKey
} from "../data/DataLayer.ts"
import { type PlayerChapter, toPlayerChapter } from "../lib/chapters.ts"
import { effectiveSettings } from "../lib/playbackSettings.ts"
import {
  createPlaybackContract,
  type EntryRef,
  type PlaybackContract,
  type PlaybackEffect,
  type PlaybackInput,
  type PlaybackStatus,
  type SleepRequest as SleepInput
} from "../platform/PlaybackContract.ts"
import { type Failure, Player, type PlayerEvent, type Track } from "../platform/Player.ts"

// Plays the Active Playlist's Cursor Entry through the Player seam and reports where
// listening got to, as ReportPosition operations, so every Device resumes at the same
// place (latest listen wins, ADR 0003). Finishing an Entry marks it Played from its
// Playlist, and playback carries on with the Playlist's next Entry.
//
// The shared core decides what counts (`PlaybackContract.ts`): which player events are stale,
// when to report and how much was listened, when an Entry is Played or over, and when the
// sleep timer stops it. This adapter chooses what to load, tells the contract what the listener
// and the player do, and carries out its answers in order.

export interface NowPlaying {
  readonly playlistId: string
  readonly episodeId: string
  readonly title: string
  readonly podcast: string
  readonly artworkUrl: string | null
  readonly playing: boolean
  readonly position: number
  readonly duration: number | null
  readonly error: string | null
  readonly trimmed?: number
  readonly note?: string | null
  /** The Episode's Chapters, in order; empty when it has none (or they aren't known yet). */
  readonly chapters: ReadonlyArray<PlayerChapter>
  /** The speed it plays at: the podcast's own, or the global default. */
  readonly speed: number
  readonly sleep: SleepTimer | null
}

/** When playback will pause by itself. */
export type SleepTimer =
  | { readonly _tag: "At"; readonly until: number }
  | { readonly _tag: "EndOfEpisode" }
  | { readonly _tag: "EndOfChapter"; readonly at: number }

export type SleepRequest =
  | { readonly _tag: "Minutes"; readonly minutes: number }
  | { readonly _tag: "EndOfEpisode" }
  | { readonly _tag: "EndOfChapter" }

export const backSeconds = 15
export const forwardSeconds = 30

const decodeChange = Schema.decodeUnknownSync(Operation.Change)

/** The contract counts seconds; the log keeps them by this Device's calendar day. */
export const listenedDays = (at: number, seconds: number, subscriptionId: string) => {
  const today = (at - new Date(at).setHours(0, 0, 0, 0)) / 1000
  const before = Math.max(0, seconds - today)
  return [
    { day: Listening.localDay(new Date(at - seconds * 1000)), subscriptionId, seconds: before },
    { day: Listening.localDay(new Date(at)), subscriptionId, seconds: seconds - before }
  ].filter((amount) => amount.seconds > 0)
}

const sleepTimer = (sleep: PlaybackStatus["sleep"]): SleepTimer | null => {
  switch (sleep?._tag) {
    case "Until":
      return { _tag: "At", until: sleep.at }
    case "ChapterEnd":
      return { _tag: "EndOfChapter", at: sleep.position }
    case "EpisodeEnd":
      return { _tag: "EndOfEpisode" }
    case undefined:
      return null
  }
}

const sleepInput = (request: SleepRequest, starts: ReadonlyArray<number>): SleepInput => {
  switch (request._tag) {
    case "Minutes":
      return { _tag: "After", seconds: request.minutes * 60 }
    case "EndOfChapter":
      return { _tag: "ChapterEnd", starts }
    case "EndOfEpisode":
      return { _tag: "EpisodeEnd" }
  }
}

// Optimistic episode metadata seeded from already-loaded list summaries so NowPlaying
// renders immediately on playEntry without waiting for a playbackEpisode round-trip.
let episodeSummarySeed: ReadonlyMap<string, EpisodeSummary> = new Map()

export function seedEpisodeSummaries(episodes: ReadonlyMap<string, EpisodeSummary>) {
  episodeSummarySeed = new Map(episodes)
}

export class Playback extends Context.Service<
  Playback,
  {
    /** The loaded Entry and its playback status; null when the Active Playlist has no Cursor. */
    readonly now: SubscriptionRef.SubscriptionRef<NowPlaying | null>
    readonly play: Effect.Effect<void>
    readonly pause: Effect.Effect<void>
    readonly stop?: Effect.Effect<void>
    /** Pause and durably report the Position and any accrued listening. */
    readonly flush?: Effect.Effect<void>
    readonly toggle: Effect.Effect<void>
    /** After a playback error: loads the Entry again where it was and plays. */
    readonly retry: Effect.Effect<void>
    readonly seek: (seconds: number) => Effect.Effect<void>
    /** Moves by a number of seconds: negative goes back. */
    readonly skip: (seconds: number) => Effect.Effect<void>
    /** Makes the Playlist active, puts its Cursor on the Entry and plays it. */
    readonly playEntry: (playlistId: string, episodeId: string) => Effect.Effect<void>
    /** Changes the speed of the Episode playing now; the saved speeds stay as they are. */
    readonly setSpeed: (speed: number) => Effect.Effect<void>
    /** Sets or clears (null) the sleep timer. */
    readonly setSleep: (request: SleepRequest | null) => Effect.Effect<void>
  }
>()("@podlist/web/Playback") {
  static readonly layer = (options: {
    /** The server proxy: fallback, or first when Volume Boost needs CORS (ADR 0009). */
    readonly audioUrl: (episodeId: string) => string
    readonly publisherAudioUrl?: (url: string) => string
    /** The Episode's audio stored on this Device, if any: played instead of streaming. */
    readonly localAudio?: (episodeId: string) => Effect.Effect<string | null>
    /** Where the lock screen fetches a feed image from; the image itself by default. */
    readonly artworkUrl?: (url: string) => string
    /** Where the playback decisions come from; the app's `core.wasm` by default. */
    readonly core?: () => Promise<CoreWasmClient>
  }) =>
    Layer.effect(
      Playback,
      Effect.gen(function* () {
        const player = yield* Player
        const engine = yield* DataLayer
        const reactivity = yield* Reactivity.Reactivity
        const loadCore = options.core ?? initCoreWasm
        const now = yield* SubscriptionRef.make<NowPlaying | null>(null)
        const scope = yield* Effect.scope
        const lockScreenArt = (url: string | null) =>
          url === null ? null : (options.artworkUrl?.(url) ?? url)
        const sources = (episodeId: string, host: string | null) =>
          Effect.gen(function* () {
            const downloaded = options.localAudio ? yield* options.localAudio(episodeId) : null
            if (options.publisherAudioUrl) {
              const published = host ? options.publisherAudioUrl(host) : null
              // An empty audio source must never leave the previous Entry loaded.
              return { url: downloaded ?? published ?? "data:audio/mpeg," }
            }
            const fallback = options.audioUrl(episodeId)
            return { url: downloaded ?? host ?? fallback, proxyUrl: fallback }
          })

        /** What the contract doesn't know about the Entry it holds. */
        interface Loaded extends EntryRef {
          readonly threshold: number | null
          /** The feed's. */
          readonly duration: number | null
          readonly subscriptionId: string | null
          readonly override: PlaybackSettings.PlaybackSettingsOverride
          readonly skipOutro: number
          readonly audioUrl: string | null
          readonly track: Track
        }
        let contract: PlaybackContract | null = null
        let status: PlaybackStatus | null = null
        let loaded: Loaded | null = null
        let failureMessage: string | null = null
        /** The audio was last heard playing, not only asked to. */
        let audible = false
        /** When the loaded Entry's Position was last this Device's own. */
        let lastReportAt = 0
        /** An Entry that is over, until playback has moved on from it. */
        let over: { readonly entry: EntryRef; readonly play: boolean } | null = null
        yield* Effect.addFinalizer(() =>
          Effect.sync(() => {
            contract?.dispose()
            contract = null
          })
        )

        const sameEntry = (a: EntryRef | null, b: EntryRef | null) =>
          a !== null && b !== null && a.episodeId === b.episodeId && a.playlistId === b.playlistId

        // One input at a time, each with all it asks of the player. That part never waits, so
        // a slow report can't delay a Pause. The reports go on one queue in the same order.
        const inputs = yield* Semaphore.make(1)
        // One load at a time: Play from here and a State change can both ask for a load,
        // and a second load would interrupt the first one's play.
        const loading = yield* Semaphore.make(1)

        const writes = yield* Queue.unbounded<Effect.Effect<void>>()
        let writing = 0
        const write = (effect: Effect.Effect<void>) => {
          writing += 1
          Queue.offerUnsafe(writes, effect)
        }
        yield* Queue.take(writes).pipe(
          Effect.flatMap((effect) =>
            effect.pipe(
              // One report that can't be stored must not hold back the others.
              Effect.catchCause((cause) =>
                Effect.logError("A playback report wasn't stored", cause)
              )
            )
          ),
          Effect.andThen(Effect.sync(() => void (writing -= 1))),
          Effect.forever,
          Effect.forkScoped
        )
        /** Waits until every report given so far is stored. */
        const written = Effect.suspend(() => {
          if (writing === 0) return Effect.void
          const done = Deferred.makeUnsafe<void>()
          write(Effect.asVoid(Deferred.succeed(done, undefined)))
          return Deferred.await(done)
        })

        const listening = (entry: EntryRef, at: number, seconds: number) => {
          const subscriptionId = sameEntry(loaded, entry) ? loaded?.subscriptionId : null
          return subscriptionId ? listenedDays(at, seconds, subscriptionId) : []
        }
        const record = (change: unknown) => {
          const decoded = decodeChange(change)
          write(engine.record(decoded))
        }

        const setContextLimits = Effect.gen(function* () {
          if (!loaded || !player.setContextLimits) return
          const state = yield* SubscriptionRef.get(engine.state)
          const current = yield* SubscriptionRef.get(now)
          const chapters = sameEntry(current, loaded) ? (current?.chapters ?? []) : []
          yield* player.setContextLimits(
            effectiveSettings(state.playbackSettings, loaded.override).skipIntro,
            chapters.map((chapter) => chapter.start)
          )
        })
        /** Starts the audio at once, and answers with the wait for it to play or fail. */
        const start: Effect.Effect<Effect.Effect<void>> = Effect.gen(function* () {
          yield* setContextLimits
          const fiber = yield* player.play.pipe(
            Effect.catch((failure) => failed(failure)),
            Effect.forkIn(scope, { startImmediately: true })
          )
          return Effect.asVoid(Fiber.await(fiber))
        })

        /** What the player has to do for a `Load`: open the audio, only move in it, or nothing
         * because the audio it has goes on. */
        type Audio = "open" | "seek" | "keep"
        interface Input {
          readonly input: PlaybackInput
          /** With `Load`: what it loads. */
          readonly next?: { readonly loaded: Loaded; readonly audio: Audio }
          /** The player's words for a `Failed`. */
          readonly message?: string
          readonly trimmed?: number
        }

        const carryOut = (at: number, effect: PlaybackEffect, next: Input["next"]) =>
          Effect.gen(function* () {
            if ("command" in effect) yield* player.take(effect.command)
            switch (effect._tag) {
              case "Load": {
                if (next) loaded = next.loaded
                if (!loaded) return Effect.void
                if (next?.audio === "keep") return Effect.void
                audible = false
                if (next?.audio === "seek") {
                  yield* player.seek(effect.position)
                  return Effect.void
                }
                yield* player.load({ ...loaded.track, startAt: effect.position })
                yield* player.setRate(effect.speed)
                yield* player.setVolumeBoost(loaded.track.volumeBoost === true)
                return effect.play ? yield* start : Effect.void
              }
              case "Play":
                return yield* start
              case "Pause":
                yield* player.pause
                break
              case "Seek":
                yield* player.seek(effect.position)
                break
              case "SetSpeed":
                yield* player.setRate(effect.speed)
                break
              case "Stop":
                yield* player.pause
                yield* player.stop?.(status?.position ?? 0) ?? Effect.void
                loaded = null
                break
              case "ReportPosition": {
                lastReportAt = at
                const amounts = listening(effect, at, effect.listenedSeconds)
                record({
                  _tag: "ReportPosition",
                  playlistId: effect.playlistId,
                  episodeId: effect.episodeId,
                  position: effect.position,
                  listenedAt: at,
                  ...(amounts.length === 0 ? {} : { listening: amounts })
                })
                break
              }
              case "RecordListening": {
                const amounts = listening(effect, at, effect.listenedSeconds)
                if (amounts.length > 0) record({ _tag: "RecordListening", amounts })
                break
              }
              case "MarkPlayed":
                record({
                  _tag: "MarkPlayed",
                  episodeId: effect.episodeId,
                  source: { _tag: "Playback", playlistId: effect.playlistId }
                })
                break
              // Waits for the reports: see `apply`.
              case "Advance":
              // The <audio> element repeats its own requests, so `Interrupted` is never sent.
              case "Retry":
                break
            }
            return Effect.void
          })

        /** Shows the contract's status, unless another Entry is about to replace this one. */
        const publish = (trimmed: number | undefined) =>
          SubscriptionRef.updateSome(now, (n) => {
            if (n === null || status === null || !sameEntry(n, status)) return Option.none()
            const next: NowPlaying = {
              ...n,
              position: status.position,
              duration: status.duration ?? n.duration,
              playing: status.playing,
              speed: status.speed,
              sleep: sleepTimer(status.sleep),
              error: status.failure === null ? null : (failureMessage ?? "Playback failed"),
              ...(trimmed === undefined ? {} : { trimmed })
            }
            const same = (Object.keys(next) as Array<keyof NowPlaying>).every((key) =>
              key === "sleep"
                ? JSON.stringify(next.sleep) === JSON.stringify(n.sleep)
                : next[key] === n[key]
            )
            return same ? Option.none() : Option.some(next)
          })

        /**
         * Gives the contract one input and carries out its answer. `choose` runs once the inputs
         * before it are done; null gives none. Whoever asked can be interrupted, the answer
         * can't: its reports come only once. Answers with the wait for audio it started.
         */
        const apply = (
          choose: () => Input | null,
          notBefore = 0
        ): Effect.Effect<Effect.Effect<void>> =>
          Effect.gen(function* () {
            const chosen = contract === null ? null : choose()
            if (contract === null || chosen === null) return Effect.void
            const at = Math.max(yield* Clock.currentTimeMillis, notBefore)
            const before = status
            const answer = contract.apply(at, chosen.input)
            if (answer.status?.failure && !before?.failure) failureMessage = chosen.message ?? null
            let started: Effect.Effect<void> = Effect.void
            for (const effect of answer.effects) {
              const wait = yield* carryOut(at, effect, chosen.next)
              if ("play" in effect || effect._tag === "Play") started = wait
            }
            status = answer.status
            const advance = answer.effects.some((effect) => effect._tag === "Advance")
            if (!status?.ended) over = null
            else if (advance || !before?.ended) {
              over = { entry: status, play: advance }
              // Queued behind this answer's reports: Played decides what comes next.
              write(Effect.asVoid(Effect.forkIn(follow("over"), scope)))
            }
            yield* publish(chosen.trimmed)
            yield* armSleep
            return started
          }).pipe(inputs.withPermits(1), Effect.uninterruptible)
        const give = (input: PlaybackInput) => apply(() => ({ input }))

        const failed = (failure: Failure) =>
          apply(() => ({
            input: {
              _tag: "Transport",
              command: failure.command,
              event: {
                _tag: "Failed",
                reason: failure.reason,
                position:
                  failure.seconds === null ? null : { _tag: "Source", seconds: failure.seconds }
              }
            },
            message: failure.message
          }))
        /** Stores what hasn't been: the contract does so before any new speed, also the same. */
        const report = apply(() =>
          status === null ? null : { input: { _tag: "SetSpeed", speed: status.speed } }
        )

        // The contract stops the audio when an event comes at or after the time. Without
        // events, while it loads or stalls, this does.
        let sleepTimerAt: number | null = null
        let sleepFiber: Fiber.Fiber<void> | null = null
        const armSleep = Effect.gen(function* () {
          const at = status?.sleep?._tag === "Until" ? status.sleep.at : null
          if (at === sleepTimerAt) return
          sleepTimerAt = at
          sleepFiber?.interruptUnsafe()
          sleepFiber = null
          if (at === null) return
          const wait = Math.max(0, at - (yield* Clock.currentTimeMillis))
          sleepFiber = yield* Effect.sleep(wait).pipe(
            // Forked, because the answer interrupts this fiber.
            Effect.andThen(
              Effect.forkIn(
                apply(() => ({ input: { _tag: "Tick" } }), at),
                scope
              )
            ),
            Effect.asVoid,
            Effect.forkIn(scope)
          )
        })

        /** Creates the contract on first use. Without `core.wasm` the rest of the app works, and
         * the next Play tries to fetch it again. */
        const ready = Effect.gen(function* () {
          if (contract !== null) return true
          const core = yield* Effect.promise(() => loadCore().catch(() => null))
          if (core !== null) contract ??= createPlaybackContract(core)
          return core !== null
        })

        const target = (state: State.State) => {
          const playlist = state.playlists.find((p) => p.id === state.activePlaylistId)
          const entry = playlist?.entries.find((e) => e.episodeId === playlist.cursor)
          return playlist && entry ? { playlist, entry } : undefined
        }

        const resolveEffects = (
          state: State.State,
          subscriptionId: string | null,
          volumeBoost: boolean
        ) =>
          getCoreWasm()?.resolveAudioSettings(
            state.audioSettings ?? null,
            subscriptionId ?? "",
            volumeBoost
          ) ?? AudioSettings.resolve(state.audioSettings, subscriptionId ?? "", volumeBoost)

        /** Everything a load of the Entry needs, as the Library and the settings are now. */
        const look = (entry: EntryRef, known?: PlaybackEpisode) =>
          Effect.gen(function* () {
            const details = known ?? (yield* engine.playbackEpisode(entry.episodeId))
            const state = yield* SubscriptionRef.get(engine.state)
            const { threshold, subscriptionId, override, audioUrl, ...info } = details
            const settings = effectiveSettings(state.playbackSettings, override)
            const effects = resolveEffects(state, subscriptionId, settings.volumeBoost)
            const next: Loaded = {
              playlistId: entry.playlistId,
              episodeId: entry.episodeId,
              threshold,
              duration: info.duration,
              subscriptionId,
              override,
              skipOutro: settings.skipOutro,
              audioUrl,
              track: {
                ...(yield* sources(entry.episodeId, audioUrl)),
                effects,
                volumeBoost: effects.volumeBoost,
                title: info.title,
                podcast: info.podcast,
                artworkUrl: lockScreenArt(info.artworkUrl),
                startAt: 0
              }
            }
            return { info, settings, next }
          })

        /** Loads the Entry the contract already holds, keeping what the listener set. */
        const loadAgain = (next: Loaded, audio: Audio, position?: number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const sleep = status?.sleep ?? null
            const started = yield* apply(() =>
              status === null || !sameEntry(status, next)
                ? null
                : {
                    input: {
                      _tag: "Load",
                      episodeId: next.episodeId,
                      playlistId: next.playlistId,
                      position: position ?? status.position,
                      speed: status.speed,
                      duration: status.duration ?? next.duration,
                      playedThreshold: next.threshold,
                      play: status.playing
                    },
                    // Audio that failed can't go on.
                    next: { loaded: next, audio: status.failure === null ? audio : "open" }
                  }
            )
            // A load forgets these, being for the Episode before it.
            if (sleep?._tag === "EpisodeEnd") {
              yield* give({ _tag: "SetSleep", sleep: { _tag: "EpisodeEnd" } })
            } else if (sleep?._tag === "ChapterEnd") {
              const starts = (current?.chapters ?? []).map((chapter) => chapter.start)
              yield* give({ _tag: "SetSleep", sleep: { _tag: "ChapterEnd", starts } })
            }
            return started
          })

        const resume = apply(() =>
          status === null || (status.playing && status.failure === null)
            ? null
            : { input: { _tag: "Play" } }
        )

        /** Playing, or finished but not at the end yet: stay on it rather than jumping to the
         * Cursor's Entry. */
        const holding = (n: NowPlaying | null) =>
          status !== null &&
          sameEntry(n, status) &&
          (getCoreWasm()?.playbackHoldLoaded(status.playing, status.finished, status.ended) ??
            PlaybackSession.holdLoaded(status.playing, status.finished, status.ended))

        /** Ends the wait for the details of an Entry that another one has replaced. */
        let superseded: Deferred.Deferred<null> | null = null

        /** Loads the Active Playlist's Cursor Entry unless it is already loaded. `over` goes on
         * from an Entry that ended, `play` also plays, and `state` leaves playing audio alone. */
        const follow = (why: "state" | "play" | "over"): Effect.Effect<Effect.Effect<void>> =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const ended = over
            if (why === "over") {
              if (ended === null || !sameEntry(ended.entry, status)) return Effect.void
              over = null
            } else if (why === "state" && (ended !== null || holding(current))) return Effect.void

            const next = target(yield* SubscriptionRef.get(engine.state))
            if (next === undefined) {
              yield* give({ _tag: "Stop" })
              yield* SubscriptionRef.set(now, null)
              return Effect.void
            }
            const entry: EntryRef = {
              playlistId: next.playlist.id,
              episodeId: next.entry.episodeId
            }
            if (
              loaded !== null &&
              status !== null &&
              sameEntry(current, entry) &&
              sameEntry(status, entry) &&
              !status.finished
            ) {
              // Another Device listened to this Entry since this one last reported: the
              // latest listen wins here too, so a paused player moves to it (ADR 0003). It is
              // a load, because a seek would report that Position as listened to here.
              const remote = next.entry
              if (
                !status.playing &&
                remote.positionAt > lastReportAt &&
                Math.abs(remote.position - status.position) >= 1
              ) {
                lastReportAt = remote.positionAt
                yield* loadAgain(loaded, "seek", remote.position)
              }
              return why === "play" ? yield* resume : Effect.void
            }
            const play =
              why === "play" ||
              (why === "over" && ended?.play === true && ended.entry.episodeId !== entry.episodeId)
            const seeded = episodeSummarySeed.get(entry.episodeId)
            // A timer in minutes carries on to the next Episode; the others were for this one.
            const sleep = current?.sleep?._tag === "At" ? current.sleep : null
            if (seeded !== undefined) {
              const state = yield* SubscriptionRef.get(engine.state)
              yield* SubscriptionRef.set(now, {
                ...entry,
                title: seeded.title,
                podcast: seeded.podcast,
                artworkUrl: seeded.artworkUrl,
                duration: seeded.duration,
                chapters: [],
                playing: false,
                position: next.entry.position,
                error: null,
                note: null,
                speed: state.playbackSettings.speed,
                sleep
              })
            }
            const replaced = (superseded = Deferred.makeUnsafe<null>())
            const found = yield* Effect.raceFirst(look(entry), Deferred.await(replaced))
            superseded = null
            if (found === null) return Effect.void
            const { info, settings } = found
            // Skip intro: an Episode started from (near) the beginning starts after it.
            const position =
              settings.skipIntro > 0 &&
              next.entry.position < settings.skipIntro &&
              (info.duration === null || info.duration > settings.skipIntro)
                ? settings.skipIntro
                : next.entry.position
            const canPlay = yield* ready
            yield* SubscriptionRef.set(now, {
              ...entry,
              ...info,
              playing: false,
              position,
              error: canPlay || !play ? null : "The player didn’t load. Check your connection.",
              note: null,
              speed: settings.speed,
              sleep
            })
            // Stored Chapters show now; looking for others waits until it plays.
            chaptersLookup = null
            const started = yield* apply(() => ({
              input: {
                _tag: "Load",
                ...entry,
                position,
                speed: settings.speed,
                duration: info.duration,
                playedThreshold: found.next.threshold,
                play
              },
              next: { loaded: found.next, audio: "open" }
            }))
            lastReportAt = yield* Clock.currentTimeMillis
            return started
          }).pipe(loading.withPermits(1))

        const update = (f: (n: NowPlaying) => NowPlaying) =>
          SubscriptionRef.update(now, (n) => (n === null ? n : f(n)))

        // Chapters are looked up when the loaded Episode starts playing, never when it only
        // loads: a lookup can reach its publisher. An answer, even none, stands for this load;
        // a failure is retried at the next play.
        let chaptersLookup: { episodeId: string } | null = null
        const lookUpChapters = (episodeId: string) =>
          Effect.gen(function* () {
            if (chaptersLookup?.episodeId === episodeId) return
            // A feed can replace the audio without changing the Episode ID.
            const lookup = { episodeId }
            chaptersLookup = lookup
            yield* engine.chapters(episodeId).pipe(
              Effect.flatMap((chapters) =>
                Effect.gen(function* () {
                  if (chaptersLookup !== lookup) return
                  if (chapters.length > 0) {
                    yield* update((n) =>
                      chaptersLookup === lookup && n.episodeId === episodeId
                        ? { ...n, chapters: chapters.map(toPlayerChapter) }
                        : n
                    )
                  }
                  // An open pane for this Episode shows what was found.
                  yield* reactivity.invalidate([storedChaptersKey(episodeId)])
                })
              ),
              Effect.catch(() =>
                Effect.sync(() => {
                  if (chaptersLookup === lookup) chaptersLookup = null
                })
              ),
              Effect.forkIn(scope)
            )
          })

        /** The atoms that run these interrupt one command for the next. Every one counts, so
         * only the wait for its audio can be interrupted. */
        const detached = (effect: Effect.Effect<Effect.Effect<void>>) =>
          effect.pipe(
            Effect.forkIn(scope, { startImmediately: true }),
            Effect.flatMap(Fiber.join),
            Effect.flatten
          )

        const askToPlay = Effect.gen(function* () {
          // At or past its end, the contract knows whether this goes on or moves on.
          if (over !== null || holding(yield* SubscriptionRef.get(now))) return yield* resume
          yield* written
          const state = yield* SubscriptionRef.get(engine.state)
          const playlist = state.playlists.find((p) => p.id === state.activePlaylistId)
          const first = playlist?.entries[0]
          if (playlist && playlist.cursor === null && first) {
            yield* engine.record(
              decodeChange({
                _tag: "SetCursor",
                playlistId: playlist.id,
                episodeId: first.episodeId
              })
            )
          }
          return yield* follow("play")
        })
        const play = detached(askToPlay)

        const pause = Effect.asVoid(give({ _tag: "Pause" }))
        const flush = pause.pipe(Effect.andThen(written))
        // Keeps the Entry, but lets go of its audio.
        const stop = Effect.gen(function* () {
          yield* flush
          if (status !== null) yield* player.stop?.(status.position) ?? Effect.void
        }).pipe(loading.withPermits(1))

        /** `to` gets the Position after every input before this one. */
        const move = (to: (position: number) => number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            yield* apply(() => {
              if (status === null || !sameEntry(current, status)) return null
              const duration = status.duration ?? current?.duration ?? Infinity
              const position = Math.max(0, Math.min(to(status.position), duration))
              return Number.isFinite(position) ? { input: { _tag: "Seek", position } } : null
            })
          })
        const seek = (seconds: number) => move(() => seconds)
        const skip = (seconds: number) => move((position) => position + seconds)
        const toggle = Effect.gen(function* () {
          const current = yield* SubscriptionRef.get(now)
          yield* current?.playing ? pause : play
        })

        const playEntry = (playlistId: string, episodeId: string) =>
          detached(
            Effect.gen(function* () {
              yield* written
              const state = yield* SubscriptionRef.get(engine.state)
              const playlist = state.playlists.find((p) => p.id === playlistId)
              if (state.activePlaylistId !== playlistId || playlist?.cursor !== episodeId) {
                // Batch SetActivePlaylist + SetCursor so subscribers never observe a
                // transient cursor === null state that unmounts NowPlaying and reflows.
                yield* recordBatch(engine, function* (current) {
                  if (current.activePlaylistId !== playlistId) {
                    current = yield decodeChange({ _tag: "SetActivePlaylist", playlistId })
                  }
                  const targetPlaylist = current.playlists.find((p) => p.id === playlistId)
                  if (targetPlaylist?.cursor !== episodeId) {
                    yield decodeChange({ _tag: "SetCursor", playlistId, episodeId })
                  }
                })
              }
              if (superseded !== null) yield* Deferred.succeed(superseded, null)
              return yield* follow("play")
            })
          )

        const heard = (event: PlayerEvent) =>
          Effect.gen(function* () {
            switch (event._tag) {
              case "Buffering":
              case "Ended":
                return yield* give({
                  _tag: "Transport",
                  command: event.command,
                  event: { _tag: event._tag }
                })
              case "Failed":
                return yield* failed(event)
              case "Notice":
                return yield* update((n) =>
                  sameEntry(n, loaded) && n.note !== event.message
                    ? { ...n, note: event.message }
                    : n
                )
              case "State": {
                const isCurrent = () => status !== null && event.command >= status.load
                yield* apply(() => ({
                  input: {
                    _tag: "Transport",
                    command: event.command,
                    event: {
                      _tag: "State",
                      position: { _tag: "Source", seconds: event.seconds },
                      duration: event.duration,
                      playing: event.playing
                    }
                  },
                  ...(isCurrent() ? { trimmed: event.trimmed ?? 0 } : {})
                }))
                if (!isCurrent() || status === null || loaded === null) return
                if (event.playing && !audible) yield* lookUpChapters(loaded.episodeId)
                audible = event.playing
                // Skip outro: the last seconds count as the end of the Episode.
                const { playing, ended, position, duration } = status
                if (
                  event.playing &&
                  playing &&
                  !ended &&
                  loaded.skipOutro > 0 &&
                  duration !== null &&
                  position >= duration - loaded.skipOutro
                ) {
                  yield* player.pause
                  yield* give({
                    _tag: "Transport",
                    command: event.command,
                    event: { _tag: "Ended" }
                  })
                }
              }
            }
          })
        yield* player.events.pipe(Stream.runForEach(heard), Effect.forkScoped)

        // Leaving the page (reload, closing, switching apps, the OS reclaiming it):
        // report where listening got to now rather than at the next 15 s tick.
        // Applied within the event, since the page may not get to do much after it.
        const run = Effect.runForkWith(yield* Effect.context())
        const onPageHide = () => void run(report)
        const onHide = () => {
          if (document.visibilityState === "hidden") onPageHide()
        }
        yield* Effect.acquireRelease(
          Effect.sync(() => {
            document.addEventListener("visibilitychange", onHide)
            window.addEventListener("pagehide", onPageHide)
          }),
          () =>
            Effect.sync(() => {
              document.removeEventListener("visibilitychange", onHide)
              window.removeEventListener("pagehide", onPageHide)
            })
        )

        // Lock screen, notification and headset buttons.
        yield* player.remote.pipe(
          Stream.runForEach((command) => {
            if (typeof command !== "string") return seek(command.seekTo)
            switch (command) {
              case "play":
                // The next button must not wait for the audio to start.
                return Effect.asVoid(askToPlay)
              case "pause":
                return pause
              case "stop":
                return stop
              case "back":
                return skip(-backSeconds)
              case "forward":
                return skip(forwardSeconds)
              case "previous":
                return seek(0)
              case "next":
                return Effect.void
            }
          }),
          Effect.forkScoped
        )

        // Follow the Active Playlist's Cursor (edits here or synced from another Device),
        // except while playing: what this Device is playing wins until it pauses.
        yield* SubscriptionRef.changes(engine.state).pipe(
          Stream.runForEach((state) =>
            Effect.gen(function* () {
              if (player.setEffects && loaded) {
                const boost = effectiveSettings(state.playbackSettings, loaded.override).volumeBoost
                const effects = resolveEffects(state, loaded.subscriptionId, boost)
                loaded = {
                  ...loaded,
                  track: { ...loaded.track, effects, volumeBoost: effects.volumeBoost }
                }
                yield* player.setEffects(effects)
              }
              yield* follow("state")
            })
          ),
          Effect.forkScoped
        )

        // A fresh Device can receive its State before the catalogue: fill in the loaded
        // Entry's details once the Episode arrives, and Chapters stored once its download lands.
        const refreshLoaded = (catalogue: boolean) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            if (current === null || loaded === null || !sameEntry(current, loaded)) return
            const details = yield* engine.playbackEpisode(loaded.episodeId)
            const replaced = details.audioUrl !== null && details.audioUrl !== loaded.audioUrl
            if (catalogue && !replaced && loaded.audioUrl !== null && current.title !== "") return
            const found = yield* look(loaded, details)
            const { info } = found
            const before = loaded
            const { url: _url, proxyUrl: _proxyUrl, ...track } = found.next.track
            const next: Loaded = {
              ...found.next,
              skipOutro: before.skipOutro,
              // The source it has stays, also when a download could take over.
              ...(replaced
                ? {}
                : { audioUrl: before.audioUrl, track: { ...before.track, ...track } })
            }
            if (replaced) {
              chaptersLookup = null
              yield* update((n) => ({ ...n, chapters: info.chapters }))
            }
            if (status?.finished === false && (replaced || next.threshold !== before.threshold)) {
              yield* loadAgain(next, replaced ? "open" : "keep")
            } else {
              // The contract holds an Entry that was already Played, and must not forget that.
              yield* swapAudio(next, replaced)
            }
            if (!replaced && next.track.effects) {
              yield* player.setEffects?.(next.track.effects) ?? Effect.void
            }
            if (
              info.title === current.title &&
              info.artworkUrl === current.artworkUrl &&
              info.chapters.length <= current.chapters.length
            ) {
              return
            }
            yield* update((n) =>
              n.episodeId === current.episodeId
                ? {
                    ...n,
                    ...info,
                    duration: n.duration ?? info.duration,
                    chapters: info.chapters.length > 0 ? info.chapters : n.chapters
                  }
                : n
            )
            yield* player.describe({ ...info, artworkUrl: lockScreenArt(info.artworkUrl) })
          }).pipe(loading.withPermits(1))
        /** Opens other audio for the Entry without the contract, as the player does when it falls
         * back to its proxy. */
        const swapAudio = (next: Loaded, replaced: boolean) =>
          Effect.gen(function* () {
            if (!sameEntry(loaded, next)) return
            loaded = next
            if (!replaced || status === null || status.failure !== null) return
            audible = false
            yield* player.load({ ...next.track, startAt: status.position })
            if (status.playing) yield* start
          }).pipe(inputs.withPermits(1), Effect.uninterruptible)

        yield* reactivity
          .stream([catalogueKey], refreshLoaded(true))
          .pipe(Stream.runDrain, Effect.forkScoped)
        let chaptersStreamReady = false
        yield* reactivity
          .stream(
            [chaptersKey],
            Effect.suspend(() => {
              if (!chaptersStreamReady) {
                chaptersStreamReady = true
                return Effect.void
              }
              return refreshLoaded(false)
            })
          )
          .pipe(Stream.runDrain, Effect.forkScoped)

        const retry = Effect.gen(function* () {
          const failure = status?.failure ?? null
          if (loaded !== null && failure !== null) {
            // Its download may have come or gone, and the host's URL may have changed.
            const { next } = yield* look(loaded)
            yield* swapAudio(next, false)
          }
          yield* play
        })

        // For this Episode only: the next one plays at its own or the default speed again.
        const setSpeed = (speed: number) => Effect.asVoid(give({ _tag: "SetSpeed", speed }))

        const setSleep = (request: SleepRequest | null) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const starts = (current?.chapters ?? []).map((chapter) => chapter.start)
            yield* apply(() =>
              status === null
                ? null
                : { input: { _tag: "SetSleep", sleep: request && sleepInput(request, starts) } }
            )
          })

        return Playback.of({
          now,
          play,
          pause,
          stop,
          flush,
          toggle,
          retry,
          seek,
          skip,
          playEntry,
          setSpeed,
          setSleep
        })
      })
    )
}
