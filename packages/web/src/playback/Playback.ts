import {
  AudioSettings,
  Listening,
  Operation,
  PlaybackSession,
  PlaybackSettings,
  type Playing,
  PlayPlacement,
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
import {
  nothingPlaying,
  PlayingClient,
  type PlayingChoice,
  type PlayingEffect,
  type PlayingEvent,
  type PlayingMessage,
  type PlayingView
} from "../platform/Playing.ts"
import { playChoices } from "../lib/playChoices.ts"

// Plays the Active Playlist's Cursor Entry through the Player seam and reports where
// listening got to, as ReportPosition operations, so every Device resumes at the same
// place (latest listen wins, ADR 0003). Finishing an Entry marks it Played from its
// Playlist, and playback carries on with the Playlist's next Entry.
//
// The shared core decides what counts (`PlaybackContract.ts`): which player events are stale,
// when to report and how much was listened, when an Entry is Played or over, and when the
// sleep timer stops it. This adapter chooses what to load, tells the contract what the listener
// and the player do, and carries out its answers in order.
//
// One Device plays at a time (`Playing.ts`, docs/design/playing-across-devices.md). A press goes
// to those rules first, and only their `Start` starts sound: at once in the usual case, so it is
// still inside the click.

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
  /** The speed it plays at: the podcast's own, the global default, or another Device's. */
  readonly speed: number
  readonly sleep: SleepTimer | null
  /** The browser wants a click before it plays sound. */
  readonly needsClick?: boolean
  /** The podcast, with its own speed if it has one. */
  readonly subscriptionId?: string | null
  readonly ownSpeed?: number | null
}

/** Where a press came from, and what it was about. */
export interface Press {
  /** False when no question can be shown, like for a media key. */
  readonly canAsk?: boolean
  /** The person chose this very place, like a Chapter. */
  readonly exact?: boolean
}

export interface Pick {
  readonly seconds?: number
  readonly playlistId: string
  readonly episodeId: string
  /** What Play records for it, besides the Cursor. */
  readonly changes?: (state: State.State) => ReadonlyArray<Operation.Change>
}
/** The State around what a pick recorded. */
export interface Picked {
  readonly before: State.State
  readonly after: State.State
}

export interface Told {
  readonly id: number
  /** `NotSaved`: what was picked doesn't play, because the Playlist couldn't be changed. */
  readonly message: PlayingMessage | { readonly _tag: "NotSaved" }
}

/** What another Device plays, for the player here to show. */
export interface Elsewhere extends PlaybackEpisode {
  readonly episodeId: string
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

const playerMissing = "The player didn’t load. Check your connection."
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

const sleepInput = (sleep: Playing.Sleep, starts: ReadonlyArray<number>): SleepInput => {
  switch (sleep._tag) {
    case "After":
      return { _tag: "After", seconds: sleep.remainingSeconds }
    case "ChapterEnd":
      return { _tag: "ChapterEnd", starts }
    case "EpisodeEnd":
      return { _tag: "EpisodeEnd" }
  }
}

const sleepButton = (request: SleepRequest | null): Playing.Button => {
  const sleep = () => {
    switch (request?._tag) {
      case "Minutes":
        return { _tag: "After", remainingSeconds: request.minutes * 60 }
      case "EndOfChapter":
        return { _tag: "ChapterEnd" }
      case "EndOfEpisode":
        return { _tag: "EpisodeEnd" }
      case undefined:
        return null
    }
  }
  return { _tag: "SetSleep", sleep: sleep() } as Playing.Button
}

const asItem = (item: {
  readonly episodeId: string
  readonly playlistId: string
  readonly position: number
  readonly duration: number | null
  readonly speed: number
  readonly sleep: { readonly _tag: string; readonly remainingSeconds?: number } | null
}) => item as unknown as Playing.Item

type Override = PlaybackSettings.PlaybackSettingsOverride
const sameItem = (a: Playing.Item, b: Playing.Item) =>
  a.episodeId === b.episodeId &&
  a.playlistId === b.playlistId &&
  a.position === b.position &&
  a.speed === b.speed &&
  (a.sleep === null) === (b.sleep === null)

const sameSettings = (a: Override, b: Override) =>
  a.speed === b.speed &&
  a.skipIntro === b.skipIntro &&
  a.skipOutro === b.skipOutro &&
  a.volumeBoost === b.volumeBoost

/** A computer that was asleep for longer than this stopped playing. */
const asleepMillis = 30_000
const beatMillis = 5_000
/** While playing, say where it is at least this often. */
const tellMillis = 10_000

/** What a pick records unless it says more: the Playlist becomes Active, with the Cursor on it. */
const cursorOn = ({ playlistId, episodeId }: EntryRef) =>
  function* (state: State.State): Generator<Operation.Change, void, State.State> {
    if (state.activePlaylistId !== playlistId)
      state = yield decodeChange({ _tag: "SetActivePlaylist", playlistId })
    if (state.playlists.find((p) => p.id === playlistId)?.cursor !== episodeId)
      yield decodeChange({ _tag: "SetCursor", playlistId, episodeId })
  }

// Optimistic episode metadata seeded from already-loaded list summaries so NowPlaying
// renders immediately on playEntry without waiting for a playbackEpisode round-trip.
export let episodeSummarySeed: ReadonlyMap<string, EpisodeSummary> = new Map()

export function seedEpisodeSummaries(episodes: ReadonlyMap<string, EpisodeSummary>) {
  episodeSummarySeed = new Map(episodes)
}

export class Playback extends Context.Service<
  Playback,
  {
    /** The loaded Entry and its playback status; null when the Active Playlist has no Cursor. */
    readonly now: SubscriptionRef.SubscriptionRef<NowPlaying | null>
    /** Who plays among the Devices, and what to show of it. */
    readonly playing: SubscriptionRef.SubscriptionRef<PlayingView>
    readonly elsewhere: SubscriptionRef.SubscriptionRef<Elsewhere | null>
    /** The last thing to say once, briefly. */
    readonly told: SubscriptionRef.SubscriptionRef<Told | null>
    readonly choose: (choice: PlayingChoice) => Effect.Effect<void>
    /** Completes once nothing plays that Playlist elsewhere, so that it can be rewound. False
     * when that took too long: then nothing may be recorded, and `told` says so. */
    readonly beforeRewind: (playlistId: string) => Effect.Effect<boolean>
    readonly play: Effect.Effect<void>
    readonly pause: Effect.Effect<void>
    readonly toggle: Effect.Effect<void>
    /** After a playback error: loads the Entry again where it was and plays. */
    readonly retry: Effect.Effect<void>
    /** The same without anyone asking, once the connection is back. */
    readonly recover: Effect.Effect<void>
    readonly seek: (seconds: number) => Effect.Effect<void>
    /** Moves by a number of seconds: negative goes back. */
    readonly skip: (seconds: number) => Effect.Effect<void>
    /** Makes the Playlist active, puts its Cursor on the Entry and plays it. */
    readonly playEntry: (playlistId: string, episodeId: string) => Effect.Effect<void>
    /** Plays an Episode that was picked. Null when it doesn't play here: the person chose
     * otherwise, or it couldn't be saved. */
    readonly pick: (pick: Pick) => Effect.Effect<Picked | null>
    /** Saves the speed for all podcasts, or for this one; null there goes back to that of all. */
    readonly setSpeed: (speed: number | null, scope?: "all" | "podcast") => Effect.Effect<void>
    /** Sets or clears (null) the sleep timer. */
    readonly setSleep: (request: SleepRequest | null) => Effect.Effect<void>
  }
>()("@podlist/web/Playback") {
  static readonly layer = (options: {
    /** The server proxy: fallback, or first when Volume Boost needs CORS (ADR 0009). */
    readonly audioUrl: (episodeId: string) => string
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
        const sources = (episodeId: string, host: string | null) => {
          const fallback = options.audioUrl(episodeId)
          return { url: host ?? fallback, proxyUrl: fallback }
        }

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
        /** The speed that is saved for the loaded Entry. */
        let savedSpeed: number | null = null
        /** The podcast's settings from before those saved here. They can still be read until the
         * server has these. */
        let replacedSettings: Array<Override> = []
        /** An Entry that is over, until playback has moved on from it. */
        let over: { readonly entry: EntryRef; readonly play: boolean } | null = null
        yield* Effect.addFinalizer(() =>
          Effect.sync(() => {
            contract?.dispose()
            contract = null
          })
        )

        const run = Effect.runForkWith(yield* Effect.context())
        const playing = yield* SubscriptionRef.make(nothingPlaying)
        const elsewhere = yield* SubscriptionRef.make<Elsewhere | null>(null)
        const told = yield* SubscriptionRef.make<Told | null>(null)
        const client = new PlayingClient({
          deviceId: engine.deviceId,
          host: { perform: (effect) => perform(effect), show: (view) => show(view) }
        })
        engine.connectPlaying?.(client)
        yield* Effect.addFinalizer(() =>
          Effect.sync(() => {
            client.stop()
            for (const { done } of rewinding.splice(0))
              Deferred.doneUnsafe(done, Effect.succeed(false))
          })
        )
        /** What the last effect set off, for whoever pressed to wait for. */
        let work: Fiber.Fiber<Effect.Effect<void>> | null = null
        /** The Episode that `Start` is about to load. What was loaded before says nothing now. */
        let opening: Playing.Item | null = null
        /** Rises when playback should stop, also while an Episode is still being looked up. */
        let stops = 0
        /** The place here was chosen since it was loaded, so another Device's doesn't count. */
        let placeChosen = false
        let picked:
          | (Pick & {
              readonly sent: Playing.Item
              readonly done: Deferred.Deferred<Picked | null>
            })
          | null = null
        const dropPick = () => {
          const dropped = picked
          picked = null
          if (dropped) run(Deferred.succeed(dropped.done, null))
        }
        let speedFor: { readonly scope: "all" | "podcast"; readonly clear: boolean } | null = null
        /** Rewinds that wait for the other Device, the oldest first. */
        let rewinding: Array<{
          readonly playlistId: string
          readonly done: Deferred.Deferred<boolean>
        }> = []
        let preparing: number | null = null
        /** The server took part, so playback may move while this computer sleeps. */
        let shared = false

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
        const noSound = (failure: Failure) => {
          if (audible || status === null || failure.command < status.load) return
          client.send({ _tag: "StartFailed", needsClick: failure.reason === "output" })
        }
        /** Starts the audio at once, and answers with the wait for it to play or fail. */
        const start: Effect.Effect<Effect.Effect<void>> = Effect.gen(function* () {
          yield* setContextLimits
          const fiber = yield* player.play.pipe(
            Effect.catch((failure) => {
              noSound(failure)
              return failed(failure)
            }),
            Effect.forkIn(scope, { startImmediately: true })
          )
          return Effect.asVoid(Fiber.await(fiber))
        })

        interface Input {
          readonly input: PlaybackInput
          /** With `Load`: what it loads. */
          readonly next?: Loaded
          /** The player's words for a `Failed`. */
          readonly message?: string
          readonly trimmed?: number
        }

        const carryOut = (at: number, effect: PlaybackEffect, next: Input["next"]) =>
          Effect.gen(function* () {
            if ("command" in effect) yield* player.take(effect.command)
            switch (effect._tag) {
              case "Load": {
                if (next) loaded = next
                if (!loaded) return Effect.void
                audible = false
                yield* player.load({ ...loaded.track, startAt: effect.position })
                yield* player.setRate(effect.speed)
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
              // Player handles recovery alongside the browser, so it never sends `Interrupted`.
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
              needsClick: status.failure === "output",
              ownSpeed: loaded?.override.speed ?? null,
              subscriptionId: loaded?.subscriptionId ?? null,
              ...(trimmed === undefined ? {} : { trimmed })
            }
            const same = (Object.keys(next) as Array<keyof NowPlaying>).every((key) =>
              key === "sleep"
                ? JSON.stringify(next.sleep) === JSON.stringify(n.sleep)
                : next[key] === n[key]
            )
            return same ? Option.none() : Option.some(next)
          })

        const itemNow = (at: number): Playing.Item | null => {
          if (status === null) return null
          const sleep = status.sleep
          return asItem({
            episodeId: status.episodeId,
            playlistId: status.playlistId,
            position: status.position,
            duration: status.duration ?? loaded?.duration ?? null,
            speed: status.speed,
            sleep:
              sleep === null
                ? null
                : sleep._tag === "Until"
                  ? ({
                      _tag: "After",
                      remainingSeconds: Math.max(0, (sleep.at - at) / 1000)
                    } as const)
                  : { _tag: sleep._tag }
          })
        }
        /** Says what the player does, when there is something new to say. */
        let lastTold: {
          readonly at: number
          readonly key: string
          readonly position: number
          readonly speed: number
          readonly playing: boolean
        } | null = null
        const tell = (at: number) => {
          // The next Episode starts by itself, so this isn't a pause.
          if (opening !== null || over?.play) return
          const item = itemNow(at)
          const plays = status !== null && status.playing && status.failure === null
          const key = JSON.stringify([
            item?.episodeId,
            item?.playlistId,
            item?.duration,
            item?.speed,
            status?.sleep
          ])
          const position = item?.position ?? 0
          if (lastTold !== null && lastTold.key === key && lastTold.playing === plays) {
            const passed = at - lastTold.at
            const expected = lastTold.position + (plays ? (passed / 1000) * lastTold.speed : 0)
            const moved = Math.abs(position - expected) >= (plays ? 1.5 : 0.01)
            if (!moved && (!plays || passed < tellMillis)) return
          }
          lastTold = { at, key, position, speed: item?.speed ?? 1, playing: plays }
          client.send({ _tag: "Player", item, playing: plays })
        }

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
            tell(at)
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
        const report = give({ _tag: "Flush" })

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

        // A Play can retry a failed download. Following its Cursor change or connecting
        // in the background must share the result, even when the download failed.
        const prepareCore = (retry: boolean) =>
          Effect.gen(function* () {
            if (contract !== null) return true
            const core = yield* Effect.promise(() => loadCore({ retry }).catch(() => null))
            if (core !== null) {
              contract ??= createPlaybackContract(core)
              client.begin(core)
            }
            return core !== null
          })
        const ready = prepareCore(true)
        const background = prepareCore(false)
        // Also with nothing to play, to see what plays on another Device.
        if (engine.connectPlaying) yield* Effect.forkScoped(background)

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
                ...sources(entry.episodeId, audioUrl),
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

        /** Loads other audio for the Entry the contract holds, keeping what the listener set. */
        const loadAgain = (next: Loaded) =>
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
                      position: status.position,
                      speed: status.speed,
                      duration: status.duration ?? next.duration,
                      playedThreshold: next.threshold,
                      play: status.playing
                    },
                    next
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

        const resume = apply(() => {
          opening = null
          placeChosen = false
          return status === null || (status.playing && status.failure === null)
            ? null
            : { input: { _tag: "Play" } }
        })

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
        const follow = (
          why: "state" | "play" | "over",
          at?: number
        ): Effect.Effect<Effect.Effect<void>> =>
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
              // latest listen wins here too, so a paused player moves to it (ADR 0003).
              const remote = next.entry
              if (at !== undefined) {
                yield* give({ _tag: "Seek", position: at })
              } else if (
                !status.playing &&
                remote.positionAt > lastReportAt &&
                Math.abs(remote.position - status.position) >= 1
              ) {
                lastReportAt = remote.positionAt
                yield* give({ _tag: "AdoptPosition", position: remote.position })
              }
              return why === "play" ? yield* resume : Effect.void
            }
            const play =
              why === "play" ||
              (why === "over" && ended?.play === true && ended.entry.episodeId !== entry.episodeId)
            return yield* open(entry, at ?? next.entry.position, play, undefined, at !== undefined)
          }).pipe(loading.withPermits(1))

        /** Loads an Entry. `exactly` is another Device's place, speed and sleep timer, or this
         * one's own from before; otherwise it starts as the settings say. */
        const open = (
          entry: EntryRef,
          from: number,
          play: boolean,
          exactly?: Playing.Item,
          explicitPosition = false
        ) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const before = stops
            const seeded = episodeSummarySeed.get(entry.episodeId)
            // Refreshing the same Entry after an edit must keep the retry button.
            const missing = current?.error === playerMissing && sameEntry(current, entry)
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
                position: from,
                error: missing ? playerMissing : null,
                note: null,
                speed: exactly?.speed ?? state.playbackSettings.speed,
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
              !explicitPosition &&
              exactly === undefined &&
              settings.skipIntro > 0 &&
              from < settings.skipIntro &&
              (info.duration === null || info.duration > settings.skipIntro)
                ? settings.skipIntro
                : from
            const speed = exactly?.speed ?? settings.speed
            const canPlay = yield* background
            yield* SubscriptionRef.set(now, {
              ...entry,
              ...info,
              playing: false,
              position,
              error: !canPlay && (play || missing) ? playerMissing : null,
              note: null,
              speed,
              sleep,
              subscriptionId: found.next.subscriptionId,
              ownSpeed: found.next.override.speed ?? null
            })
            // Stored Chapters show now; looking for others waits until it plays.
            chaptersLookup = null
            savedSpeed = settings.speed
            replacedSettings = []
            placeChosen = false
            const started = yield* apply(() => {
              opening = null
              return {
                input: {
                  _tag: "Load",
                  ...entry,
                  position,
                  speed,
                  duration: info.duration,
                  playedThreshold: found.next.threshold,
                  play: play && stops === before
                },
                next: found.next
              }
            })
            lastReportAt = yield* Clock.currentTimeMillis
            if (exactly !== undefined) yield* setSleepTo(exactly.sleep)
            return started
          })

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

        const setSleepTo = (sleep: Playing.Sleep | null) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const starts = (current?.chapters ?? []).map((chapter) => chapter.start)
            yield* apply(() =>
              status === null
                ? null
                : { input: { _tag: "SetSleep", sleep: sleep && sleepInput(sleep, starts) } }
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

        /** Presses, and waits for what follows from it here. */
        const send = (event: PlayingEvent): Effect.Effect<Effect.Effect<void>> =>
          Effect.suspend(() => {
            work = null
            const before = asked
            if (event._tag === "Press") expectOf(event.button)
            client.send(event)
            // A second press can leave the rules' view as it was, and the button still changes.
            if (asked !== before) show(client.view())
            const fiber: typeof work = work
            work = null
            return fiber === null ? Effect.succeed(Effect.void) : Fiber.join(fiber)
          })
        const press = (button: Playing.Button, how: Press = {}) =>
          send({
            _tag: "Press",
            button,
            canAsk: how.canAsk ?? true,
            exact: how.exact ?? false
          })
        /** The Device whose buttons are worked from here. */
        const controlled = () => {
          const { bar } = asAsked(client.view())
          return bar._tag === "PlayingOn" && bar.controlling ? bar : null
        }
        /** Play or Pause was pressed for the other Device, which hasn't said yet that it did it.
         * Until then the button shows what was asked, so that a second press means the opposite. */
        let asked: {
          readonly plays: boolean
          readonly item: Playing.Item
          readonly at: number
        } | null = null
        const expectOf = ({ _tag }: Playing.Button) => {
          const other = controlled()
          if (_tag === "PlayEntry") asked = null
          if (other === null || (_tag !== "Play" && _tag !== "Pause")) return
          const at = Date.now()
          const { item, asOf } = other.device
          const position = item.position + (other.playing ? ((at - asOf) / 1000) * item.speed : 0)
          asked = {
            plays: _tag === "Play",
            item: {
              ...item,
              position: Math.min(position, item.duration ?? position) as Playing.Item["position"]
            },
            at
          }
        }
        const asAsked = (view: PlayingView): PlayingView => {
          const { bar } = view
          if (asked === null || bar._tag !== "PlayingOn" || !bar.controlling || !bar.waiting)
            return view
          const { item } = bar.device
          if (item.episodeId !== asked.item.episodeId || item.playlistId !== asked.item.playlistId)
            return view
          const device = {
            ...bar.device,
            item: { ...item, position: asked.item.position },
            asOf: asked.at
          }
          return { ...view, bar: { ...bar, playing: asked.plays, device } }
        }

        const askToPlay = (how?: Press) =>
          Effect.gen(function* () {
            if (controlled()) return yield* press({ _tag: "Play" }, how)
            const canPlay = yield* ready
            // At or past its end, the contract knows whether this goes on or moves on.
            if (canPlay && over === null && !holding(yield* SubscriptionRef.get(now))) {
              yield* written
              yield* follow("state")
            }
            if (!canPlay) return yield* follow("play")
            if (status !== null)
              return yield* press({ _tag: "Play" }, { ...how, exact: placeChosen })
            const state = yield* SubscriptionRef.get(engine.state)
            const playlist = state.playlists.find((p) => p.id === state.activePlaylistId)
            const first = playlist?.cursor ?? playlist?.entries[0]?.episodeId
            if (!playlist || first === undefined) return Effect.void
            const done = yield* askToPick({ playlistId: playlist.id, episodeId: first }, how)
            return done?.started ?? Effect.void
          })
        const play = detached(askToPlay())

        /** What was picked, with the place and speed it would have here. */
        const itemOf = (pick: EntryRef) =>
          Effect.gen(function* () {
            const state = yield* SubscriptionRef.get(engine.state)
            const entry = state.playlists
              .find((p) => p.id === pick.playlistId)
              ?.entries.find((e) => e.episodeId === pick.episodeId)
            const item = asItem({
              ...pick,
              position: entry?.position ?? 0,
              duration: episodeSummarySeed.get(pick.episodeId)?.duration ?? null,
              speed: state.playbackSettings.speed,
              sleep: null
            })
            // It may play over there, so look it up. Otherwise that waits for `Start`, which
            // has to come inside the click.
            const { bar } = client.view()
            if (bar._tag !== "PlayingOn") return item
            const details = yield* engine.playbackEpisode(pick.episodeId)
            const settings = effectiveSettings(state.playbackSettings, details.override)
            return {
              ...item,
              position: Math.max(item.position, settings.skipIntro) as Playing.Item["position"],
              duration: (details.duration ?? item.duration) as Playing.Item["duration"],
              speed: settings.speed
            }
          })

        /** `done` hears as soon as it is saved, or that it won't play here. */
        const askToPick = (pick: Pick, how?: Press, done = Deferred.makeUnsafe<Picked | null>()) =>
          Effect.gen(function* () {
            yield* written
            if (!(yield* ready)) {
              const before = yield* SubscriptionRef.get(engine.state)
              if (!(yield* recordPick(pick))) return null
              const after = yield* SubscriptionRef.get(engine.state)
              yield* Deferred.succeed(done, { before, after })
              yield* follow("play", pick.seconds)
              return { before, after, started: Effect.void }
            }
            const { playlistId, episodeId } = pick
            const base = yield* itemOf({ playlistId, episodeId })
            const sent =
              pick.seconds === undefined
                ? base
                : { ...base, position: pick.seconds as Playing.Item["position"] }
            dropPick()
            const mine = { ...pick, sent, done }
            picked = mine
            const started = yield* press({ _tag: "PlayEntry", item: sent }, how)
            const view = client.view()
            // It went to the other Device, or waits for an answer.
            if (picked === mine && view.question === null && !view.moving) dropPick()
            const recorded = yield* Deferred.await(done)
            return recorded && { ...recorded, started }
          })
        /** Whether it is saved. If not, as in a browser without a connection, it says so. */
        const recordPick = (pick: Pick) =>
          recordBatch(engine, function* (state) {
            for (const change of pick.changes?.(state) ?? []) state = yield change
            // Together with the Playlist, so that nobody sees one without a Cursor.
            yield* cursorOn(pick)(state)
          }).pipe(
            Effect.as(true),
            Effect.catchCause((cause) =>
              Effect.logError("A pick wasn't stored", cause).pipe(
                Effect.andThen(say({ _tag: "NotSaved" })),
                Effect.as(false)
              )
            )
          )

        /** Answers once it is saved: its Undo is there while the audio is still on its way. */
        const pick = (request: Pick) =>
          Effect.gen(function* () {
            const done = Deferred.makeUnsafe<Picked | null>()
            yield* askToPick(request, {}, done).pipe(
              Effect.tap((picked) => Deferred.succeed(done, picked)),
              Effect.flatMap((picked) => picked?.started ?? Effect.void),
              Effect.onError((cause) => Deferred.failCause(done, cause)),
              Effect.forkIn(scope, { startImmediately: true })
            )
            const picked = yield* Deferred.await(done)
            return picked && { before: picked.before, after: picked.after }
          })

        // The rest carries out what the rules of the Playing Device say.

        /** Starts sound. Nothing else does. */
        const begin = (item: Playing.Item, isPick: boolean) =>
          Effect.gen(function* () {
            const isMine =
              picked?.episodeId === item.episodeId && picked.playlistId === item.playlistId
            const mine = isPick && isMine ? picked : null
            if (mine) picked = null
            else dropPick()
            opening = item
            const state = yield* SubscriptionRef.get(engine.state)
            const entry = {
              playlistId: item.playlistId ?? state.activePlaylistId,
              episodeId: item.episodeId
            }
            if (isPick) {
              const playlist = state.playlists.find((p) => p.id === entry.playlistId)
              const changes =
                mine?.changes ??
                // Picked on another Device: an Entry stays where it is.
                (playlist && !playlist.entries.some((e) => e.episodeId === entry.episodeId)
                  ? () =>
                      PlayPlacement.playChanges(
                        playlist,
                        item.episodeId,
                        playChoices.now().playPlacement
                      )
                  : () => [])
              if (!(yield* recordPick({ ...entry, changes }))) {
                // Playing it anyway would lose it at the next Pause, when the Cursor counts again.
                // So what was here stays, and nobody hears that the other one plays.
                client.send({ _tag: "StartFailed", needsClick: false })
                lastTold = null
                if (mine) yield* Deferred.succeed(mine.done, null)
                return Effect.void
              }
              if (superseded !== null) yield* Deferred.succeed(superseded, null)
              if (mine) {
                const after = yield* SubscriptionRef.get(engine.state)
                yield* Deferred.succeed(mine.done, { before: state, after })
                // Nobody changed the place, so it starts as a pick here always does.
                if (sameItem(mine.sent, item)) return yield* follow("play", mine.seconds)
              }
            }
            if (superseded !== null) yield* Deferred.succeed(superseded, null)
            return yield* Effect.gen(function* () {
              if (loaded === null || !sameEntry(status, entry))
                return yield* open(entry, item.position, true, item)
              yield* takeOver(item)
              return yield* resume
            }).pipe(loading.withPermits(1))
          }).pipe(
            Effect.ensuring(
              Effect.gen(function* () {
                opening = null
                tell(yield* Clock.currentTimeMillis)
              })
            )
          )
        /** Brings the loaded Entry to this place, speed and sleep timer. */
        const takeOver = (item: Playing.Item) =>
          Effect.gen(function* () {
            const own = itemNow(yield* Clock.currentTimeMillis)
            if (own === null) return
            if (Math.abs(own.position - item.position) >= 0.5) {
              // The contract leaves a playing Entry where it is.
              if (status?.playing) yield* give({ _tag: "Pause" })
              yield* give({ _tag: "AdoptPosition", position: item.position })
            }
            if (own.speed !== item.speed) yield* give({ _tag: "SetSpeed", speed: item.speed })
            const same =
              own.sleep?._tag === "After" && item.sleep?._tag === "After"
                ? Math.abs(own.sleep.remainingSeconds - item.sleep.remainingSeconds) < 2
                : own.sleep?._tag === item.sleep?._tag
            if (!same) yield* setSleepTo(item.sleep)
          })

        const getReady = (id: number, item: Playing.Item) =>
          Effect.gen(function* () {
            const entry = { playlistId: item.playlistId ?? "", episodeId: item.episodeId }
            let track = sameEntry(loaded, entry) ? loaded?.track : undefined
            if (track === undefined) {
              let details = yield* engine.playbackEpisode(item.episodeId)
              if (details.audioUrl === null) {
                // It may be new to this Device.
                yield* Effect.ignore(engine.sync)
                details = yield* engine.playbackEpisode(item.episodeId)
              }
              if (details.audioUrl !== null) track = (yield* look(entry, details)).next.track
            }
            const ready =
              track !== undefined &&
              (yield* (player.prepare?.({ ...track, startAt: item.position }) ?? Effect.void).pipe(
                Effect.as(true),
                Effect.catch(() => Effect.succeed(false))
              ))
            if (preparing === id) client.send({ _tag: ready ? "Prepared" : "PrepareFailed", id })
          })

        const yieldPlayback = Effect.gen(function* () {
          const last = opening
          stops += 1
          // The sleep timer goes along, so say what it was.
          const sleep = itemNow(yield* Clock.currentTimeMillis)?.sleep ?? null
          yield* give({ _tag: "Pause" })
          yield* setSleepTo(null)
          const here = itemNow(yield* Clock.currentTimeMillis)
          const item = last ?? (here && { ...here, sleep })
          if (item !== null) client.send({ _tag: "Yielded", item })
        })

        const saveSpeed = (speed: number, how: typeof speedFor) =>
          Effect.gen(function* () {
            const entry = loaded
            const own = entry?.override.speed
            // Without a word on what it is for, from another Device: whichever this Episode goes by.
            const scope = how?.scope ?? (own === undefined ? "all" : "podcast")
            const podcast = scope === "podcast" ? (entry?.subscriptionId ?? null) : null
            // Its own speed still applies to this podcast.
            if (podcast !== null || own === undefined) {
              savedSpeed = speed
              yield* give({ _tag: "SetSpeed", speed })
            }
            if (scope === "all") {
              const { playbackSettings } = yield* SubscriptionRef.get(engine.state)
              if (playbackSettings.speed === speed) return
              yield* engine.record(
                decodeChange({
                  _tag: "SetPlaybackSettings",
                  settings: Schema.encodeSync(PlaybackSettings.PlaybackSettings)(
                    new PlaybackSettings.PlaybackSettings({ ...playbackSettings, speed })
                  )
                })
              )
              return
            }
            if (entry === null || podcast === null) return
            const { subscriptionId, override, threshold } = yield* engine.playbackEpisode(
              entry.episodeId
            )
            // This edit replaces every preference. A failed read has no subscription.
            if (subscriptionId !== podcast) return
            const { speed: _speed, ...rest } = override
            // The speed of all podcasts needs no copy here.
            const { playbackSettings } = yield* SubscriptionRef.get(engine.state)
            const next = how?.clear || speed === playbackSettings.speed ? rest : { ...rest, speed }
            if (loaded?.subscriptionId === podcast && sameEntry(loaded, entry)) {
              replacedSettings.push(override, loaded.override)
              loaded = { ...loaded, override: next }
              yield* publish(undefined)
            }
            yield* engine.record(
              decodeChange({
                _tag: "SetSubscriptionOverrides",
                subscriptionId: podcast,
                playbackSettings: next,
                playedThreshold: threshold
              })
            )
          }).pipe(
            // Offline, a browser can't save it. It counts for this Episode then.
            Effect.catchCause((cause) => Effect.logError("The speed wasn't saved", cause))
          )

        const doButton = (button: Playing.Button): Effect.Effect<unknown> => {
          switch (button._tag) {
            case "Pause":
              stops += 1
              return give({ _tag: "Pause" })
            case "Seek":
              return move(() => button.position)
            case "Skip":
              return move((position) => position + button.seconds)
            case "Previous":
              return move(() => 0)
            case "SetSpeed":
              return saveSpeed(button.speed, speedFor)
            case "SetSleep":
              return setSleepTo(button.sleep)
            // There is no next here, and only `Start` plays.
            case "Next":
            case "Play":
            case "PlayEntry":
              return Effect.void
          }
        }

        const say = (message: Told["message"]) =>
          SubscriptionRef.update(told, (last) => ({ id: (last?.id ?? 0) + 1, message }))
        const perform = (effect: PlayingEffect) => {
          switch (effect._tag) {
            case "Start":
              work = run(begin(effect.item, effect.picked))
              return
            case "Do":
              work = run(Effect.as(doButton(effect.button), Effect.void))
              return
            case "Prepare":
              preparing = effect.id
              // Still inside the click, which lets it play later.
              run(player.arm ?? Effect.void)
              run(getReady(effect.id, effect.item))
              return
            case "Abandon":
              preparing = null
              run(player.abandon ?? Effect.void)
              return
            case "PauseAndReport":
              run(yieldPlayback)
              return
            case "Rewind":
            case "RewindDropped": {
              const waiting = rewinding.find((r) => r.playlistId === effect.playlistId)
              if (waiting === undefined) return
              rewinding = rewinding.filter((r) => r !== waiting)
              run(Deferred.succeed(waiting.done, effect._tag === "Rewind"))
              return
            }
            case "Tell":
              run(say(effect.message))
          }
        }

        const show = (said: PlayingView) => {
          if (said.bar._tag !== "PlayingOn" || !said.bar.waiting) asked = null
          const view = asAsked(said)
          shared ||= view.available
          if (view.question === null && !view.moving) dropPick()
          run(SubscriptionRef.set(playing, view))
          const { bar } = view
          const device = bar._tag === "PlayingOn" || bar._tag === "Lost" ? bar.device : null
          run(showElsewhere(device?.item.episodeId ?? null))
          run(describe)
        }
        const showElsewhere = (episodeId: string | null) =>
          Effect.gen(function* () {
            const shown = yield* SubscriptionRef.get(elsewhere)
            if ((shown?.episodeId ?? null) === episodeId) return
            if (episodeId === null) return yield* SubscriptionRef.set(elsewhere, null)
            const seeded = episodeSummarySeed.get(episodeId)
            yield* SubscriptionRef.set(elsewhere, {
              episodeId,
              title: seeded?.title ?? "",
              podcast: seeded?.podcast ?? "",
              artworkUrl: seeded?.artworkUrl ?? null,
              duration: seeded?.duration ?? null,
              audioUrl: null,
              threshold: null,
              subscriptionId: null,
              override: {},
              chapters: []
            })
            const details = yield* engine.playbackEpisode(episodeId)
            yield* SubscriptionRef.update(elsewhere, (current) =>
              current?.episodeId === episodeId && details.title !== ""
                ? { episodeId, ...details }
                : current
            )
            yield* describe
          })

        /** The lock screen shows the Episode that its keys work: the other Device's while that is
         * controlled, with the Device's name and never as playing here. */
        let described = ""
        const describe = Effect.gen(function* () {
          const other = controlled()
          const details = yield* SubscriptionRef.get(elsewhere)
          const info =
            other !== null && details?.episodeId === other.device.item.episodeId
              ? {
                  title: details.title,
                  podcast: `On ${other.device.name}`,
                  artworkUrl: lockScreenArt(details.artworkUrl),
                  elsewhere: true
                }
              : null
          const key = JSON.stringify(info)
          if (info === null ? described === "" : described === key) return
          described = info === null ? "" : key
          if (info !== null) yield* player.describe(info)
          else if (loaded !== null) yield* player.describe(loaded.track)
        })

        const choose = (choice: PlayingChoice) => Effect.asVoid(send({ _tag: "Choose", choice }))
        const beforeRewind = (playlistId: string) =>
          Effect.gen(function* () {
            if (!(yield* ready)) return true
            const { bar } = client.view()
            const done = Deferred.makeUnsafe<boolean>()
            rewinding.push({ playlistId, done })
            client.send({ _tag: "WantsToRewind", playlistId })
            if (!(yield* Deferred.await(done))) return false
            // Its last report, so that Undo knows of it.
            if (bar._tag === "PlayingOn") yield* Effect.ignore(engine.sync)
            return true
          })

        const pause = Effect.flatten(press({ _tag: "Pause" }))

        /** `to` gets the Position after every input before this one. */
        const move = (to: (position: number) => number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            placeChosen ||= status?.playing === false
            yield* apply(() => {
              if (status === null || !sameEntry(current, status)) return null
              const duration = status.duration ?? current?.duration ?? Infinity
              const position = Math.max(0, Math.min(to(status.position), duration))
              return Number.isFinite(position) ? { input: { _tag: "Seek", position } } : null
            })
          })
        const seek = (seconds: number) =>
          Effect.flatten(press({ _tag: "Seek", position: Math.max(0, seconds) } as Playing.Button))
        const skip = (seconds: number) => Effect.flatten(press({ _tag: "Skip", seconds }))
        const toggle = Effect.gen(function* () {
          const other = controlled()
          if (other) return yield* Effect.flatten(press({ _tag: other.playing ? "Pause" : "Play" }))
          const current = yield* SubscriptionRef.get(now)
          yield* current?.playing ? pause : play
        })

        /** Unlike `pick`, waits for its audio: a move right after it is for this Entry. */
        const playEntry = (playlistId: string, episodeId: string) =>
          detached(
            askToPick({ playlistId, episodeId }).pipe(
              Effect.map((picked) => picked?.started ?? Effect.void)
            )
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
                noSound(event)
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
        const onPageHide = (event: PageTransitionEvent) => {
          run(report)
          const item = itemNow(Date.now())
          // Closing pauses it. If the page stays after all, the next event of the player says so.
          if (item !== null && status?.playing) {
            lastTold = null
            client.send({ _tag: "Player", item, playing: false })
          }
          // It isn't kept for the Back button, so this is the last chance to say it.
          if (!event.persisted) client.stop()
        }
        const onHide = () => {
          const visible = document.visibilityState !== "hidden"
          client.send({ _tag: "OnScreen", visible })
          if (!visible) run(report)
        }
        client.send({ _tag: "OnScreen", visible: document.visibilityState !== "hidden" })
        let beatAt = Date.now()
        const beat = setInterval(() => {
          const slept = Date.now() - beatAt > asleepMillis
          beatAt = Date.now()
          if (!slept || !shared || !status?.playing) return
          run(
            Effect.andThen(
              give({ _tag: "Pause" }),
              Effect.sync(() => {
                client.send({ _tag: "WantsToResume", reason: "wake" })
              })
            )
          )
        }, beatMillis)
        yield* Effect.acquireRelease(
          Effect.sync(() => {
            document.addEventListener("visibilitychange", onHide)
            window.addEventListener("pagehide", onPageHide)
          }),
          () =>
            Effect.sync(() => {
              clearInterval(beat)
              document.removeEventListener("visibilitychange", onHide)
              window.removeEventListener("pagehide", onPageHide)
            })
        )

        // Lock screen, notification and headset buttons.
        yield* player.remote.pipe(
          Stream.runForEach((command) => {
            // None of these can show a question, and the next button must not wait for the audio.
            const send = (button: Playing.Button) => Effect.asVoid(press(button, { canAsk: false }))
            if (typeof command !== "string")
              return send({ _tag: "Seek", position: command.seekTo } as Playing.Button)
            switch (command) {
              case "play":
              case "pause": {
                // The system says "play" for the one key, as nothing plays here.
                const other = controlled()
                if (other) return send({ _tag: other.playing ? "Pause" : "Play" })
                return command === "pause"
                  ? send({ _tag: "Pause" })
                  : Effect.asVoid(askToPlay({ canAsk: false }))
              }
              case "back":
                return send({ _tag: "Skip", seconds: -backSeconds })
              case "forward":
                return send({ _tag: "Skip", seconds: forwardSeconds })
              case "previous":
                return send({ _tag: "Previous" })
              case "next":
                return send({ _tag: "Next" })
            }
          }),
          Effect.forkScoped
        )

        /** A speed saved anywhere counts at once. One that came along from another Device stays
         * until then. */
        const followSpeed = Effect.gen(function* () {
          const { playbackSettings } = yield* SubscriptionRef.get(engine.state)
          if (loaded === null || savedSpeed === null) return
          const speed = loaded.override.speed ?? playbackSettings.speed
          if (speed === savedSpeed) return
          savedSpeed = speed
          yield* give({ _tag: "SetSpeed", speed })
        })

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
              yield* followSpeed
              yield* follow("state")
            })
          ),
          Effect.forkScoped
        )

        // A fresh Device can receive its State before the catalogue: fill in the loaded
        // Entry's details once the Episode arrives, and Chapters once they are found.
        const refreshLoaded = (catalogue: boolean) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            if (current === null || loaded === null || !sameEntry(current, loaded)) return
            const read = yield* engine.playbackEpisode(loaded.episodeId)
            const { override } = loaded
            const old =
              !sameSettings(read.override, override) &&
              replacedSettings.some((settings) => sameSettings(settings, read.override))
            // Without a podcast it couldn't be read.
            const known = read.subscriptionId !== null && !old
            if (known) replacedSettings = []
            const details = known ? read : { ...read, override }
            const replaced = details.audioUrl !== null && details.audioUrl !== loaded.audioUrl
            // The Podcast's own settings, as saved on its page or on another Device.
            const changed = !sameSettings(details.override, loaded.override)
            if (
              catalogue &&
              !replaced &&
              !changed &&
              loaded.audioUrl !== null &&
              current.title !== "" &&
              // A cover inside the audio is found when it first plays.
              (!known || read.artworkUrl === current.artworkUrl)
            )
              return
            const found = yield* look(loaded, details)
            const { info } = found
            const before = loaded
            const { url: _url, proxyUrl: _proxyUrl, ...track } = found.next.track
            const next: Loaded = {
              ...found.next,
              skipOutro: before.skipOutro,
              // The source it has stays.
              ...(replaced
                ? {}
                : { audioUrl: before.audioUrl, track: { ...before.track, ...track } })
            }
            if (replaced) {
              chaptersLookup = null
              yield* update((n) => ({ ...n, chapters: info.chapters }))
            }
            if (replaced && status?.finished === false) {
              yield* loadAgain(next)
            } else {
              // A load would forget that this Entry was already Played.
              yield* swapAudio(next, replaced)
              yield* apply(() =>
                sameEntry(status, next)
                  ? {
                      input: {
                        _tag: "SetDetails",
                        duration: next.duration,
                        playedThreshold: next.threshold
                      }
                    }
                  : null
              )
            }
            if (changed) {
              yield* publish(undefined)
              yield* followSpeed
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

        const lookAgain = Effect.gen(function* () {
          if (loaded === null || (status?.failure ?? null) === null) return
          // The host's URL may have changed.
          const { next } = yield* look(loaded)
          yield* swapAudio(next, false)
        })
        const retry = Effect.andThen(lookAgain, play)
        const recover = lookAgain.pipe(
          Effect.andThen(send({ _tag: "WantsToResume", reason: "interruption" })),
          Effect.flatten
        )

        const setSpeed = (speed: number | null, scope: "all" | "podcast" = "all") =>
          Effect.gen(function* () {
            const { playbackSettings } = yield* SubscriptionRef.get(engine.state)
            speedFor = { scope, clear: speed === null }
            const done = yield* press({
              _tag: "SetSpeed",
              speed: speed ?? playbackSettings.speed
            }).pipe(Effect.ensuring(Effect.sync(() => void (speedFor = null))))
            yield* done
          })

        const setSleep = (request: SleepRequest | null) =>
          Effect.flatten(press(sleepButton(request)))

        return Playback.of({
          now,
          playing,
          elsewhere,
          told,
          choose,
          beforeRewind,
          play,
          pause,
          toggle,
          retry,
          recover,
          seek,
          skip,
          playEntry,
          pick,
          setSpeed,
          setSleep
        })
      })
    )
}
