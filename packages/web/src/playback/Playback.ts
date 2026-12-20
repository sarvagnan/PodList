import {
  AudioSettings,
  Listening,
  Operation,
  PlaybackSession,
  type PlaybackSettings,
  PlayedRules,
  type State,
  Units
} from "@podlist/domain"
import {
  Clock,
  Context,
  Duration,
  Effect,
  Fiber,
  Layer,
  Queue,
  Schema,
  Semaphore,
  Stream,
  SubscriptionRef
} from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import { getCoreWasm } from "../platform/CoreWasm.ts"
import {
  catalogueKey,
  chaptersKey,
  DataLayer,
  type EpisodeSummary,
  recordBatch,
  storedChaptersKey
} from "../data/DataLayer.ts"
import { nextChapterStart, type PlayerChapter, toPlayerChapter } from "../lib/chapters.ts"
import { effectiveSettings } from "../lib/playbackSettings.ts"
import { Player } from "../platform/Player.ts"

// Plays the Active Playlist's Cursor Entry through the Player seam and reports where
// listening got to, as ReportPosition operations, so every Device resumes at the same
// place (latest listen wins, ADR 0003). Finishing an Entry marks it Played from its
// Playlist, and playback carries on with the Playlist's next Entry.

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

/** How often a Position is reported while playing. */
export const reportEveryMillis = PlaybackSession.reportEveryMillis
export const backSeconds = 15
export const forwardSeconds = 30

const decodeChange = Schema.decodeUnknownSync(Operation.Change)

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
    readonly reportEveryMillis?: number
  }) =>
    Layer.effect(
      Playback,
      Effect.gen(function* () {
        const player = yield* Player
        const engine = yield* DataLayer
        const reactivity = yield* Reactivity.Reactivity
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
        let sample: Listening.Sample | null = null
        let pending: Array<{ day: string; subscriptionId: string; seconds: number }> = []
        let lastReport = { at: 0, position: -1 }
        // Monotonic generation separating optimistic display metadata in `now` from the
        // audio track actually attached to `player`. Events from an earlier generation
        // (or while a new track is still loading) are ignored.
        let loadGeneration = 0
        type LoadedTrack = {
          readonly generation: number
          readonly playlistId: string
          readonly episodeId: string
          threshold: number | null
          finished: boolean
          ended: boolean
          subscriptionId: string | null
          override: PlaybackSettings.PlaybackSettingsOverride
          skipOutro: number
          audioUrl: string | null
        }
        let loaded: LoadedTrack | null = null
        const isAttached = (track: LoadedTrack | null): track is LoadedTrack =>
          track !== null && track.generation === loadGeneration

        const target = (state: State.State) => {
          const playlist = state.playlists.find((p) => p.id === state.activePlaylistId)
          const entry = playlist?.entries.find((e) => e.episodeId === playlist.cursor)
          return playlist && entry ? { playlist, entry } : undefined
        }

        // One load at a time: Play from here and a State change can both ask for a load,
        // and a second load would interrupt the first one's play.
        const loading = yield* Semaphore.make(1)

        const flushListening = Effect.suspend(() => {
          if (pending.length === 0) return Effect.void
          const amounts = pending
          pending = []
          return engine.record(decodeChange({ _tag: "RecordListening", amounts }))
        })

        /** Loads the Active Playlist's Cursor Entry unless it is already loaded. */
        const follow = (state: State.State) =>
          Effect.gen(function* () {
            const next = target(state)
            const current = yield* SubscriptionRef.get(now)
            if (next === undefined) {
              loadGeneration += 1
              loaded = null
              sample = null
              yield* flushListening
              if (current !== null) {
                yield* player.pause
                yield* SubscriptionRef.set(now, null)
              }
              return
            }
            if (
              isAttached(loaded) &&
              current?.playlistId === next.playlist.id &&
              current.episodeId === next.entry.episodeId &&
              loaded.playlistId === next.playlist.id &&
              loaded.episodeId === next.entry.episodeId &&
              !loaded.finished
            ) {
              // Another Device listened to this Entry since this one last reported: the
              // latest listen wins here too, so a paused player moves to it (ADR 0003).
              const remote = next.entry
              if (
                !current.playing &&
                remote.positionAt > lastReport.at &&
                Math.abs(remote.position - current.position) >= 1
              ) {
                lastReport = { at: remote.positionAt, position: remote.position }
                yield* player.seek(remote.position)
                yield* SubscriptionRef.set(now, { ...current, position: remote.position })
              }
              return
            }
            // Leaving an Entry: keep where it got to.
            if (current !== null && isAttached(loaded)) yield* report(current.position)
            const generation = ++loadGeneration
            loaded = null
            sample = null
            yield* flushListening
            const previousSleep = current?.sleep ?? null
            const seeded = episodeSummarySeed.get(next.entry.episodeId)
            if (seeded !== undefined) {
              yield* SubscriptionRef.set(now, {
                playlistId: next.playlist.id,
                episodeId: next.entry.episodeId,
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
                sleep: previousSleep?._tag === "At" ? previousSleep : null
              })
            }
            const { threshold, subscriptionId, override, audioUrl, ...info } =
              yield* engine.playbackEpisode(next.entry.episodeId)
            const settings = effectiveSettings(state.playbackSettings, override)
            const effects =
              getCoreWasm()?.resolveAudioSettings(
                state.audioSettings ?? null,
                subscriptionId ?? "",
                settings.volumeBoost
              ) ??
              AudioSettings.resolve(state.audioSettings, subscriptionId ?? "", settings.volumeBoost)
            // Skip intro: an Episode started from (near) the beginning starts after it.
            const startAt =
              settings.skipIntro > 0 &&
              next.entry.position < settings.skipIntro &&
              (info.duration === null || info.duration > settings.skipIntro)
                ? settings.skipIntro
                : next.entry.position
            const track: NowPlaying = {
              playlistId: next.playlist.id,
              episodeId: next.entry.episodeId,
              ...info,
              playing: false,
              position: startAt,
              error: null,
              note: null,
              speed: settings.speed,
              // A timer in minutes carries on to the next Episode; the others were for this one.
              sleep: previousSleep?._tag === "At" ? previousSleep : null
            }
            yield* player.load({
              ...(yield* sources(track.episodeId, audioUrl)),
              effects,
              volumeBoost: effects.volumeBoost,
              title: track.title,
              podcast: track.podcast,
              artworkUrl: lockScreenArt(track.artworkUrl),
              startAt: track.position
            })
            yield* player.setRate(settings.speed)
            yield* player.setVolumeBoost(effects.volumeBoost)
            loaded = {
              generation,
              playlistId: track.playlistId,
              episodeId: track.episodeId,
              threshold,
              finished: false,
              ended: false,
              subscriptionId,
              override,
              skipOutro: settings.skipOutro,
              audioUrl
            }
            lastReport = { at: yield* Clock.currentTimeMillis, position: next.entry.position }
            if (
              seeded === undefined ||
              track.title !== seeded.title ||
              track.podcast !== seeded.podcast ||
              track.artworkUrl !== seeded.artworkUrl ||
              track.duration !== seeded.duration ||
              track.position !== next.entry.position ||
              track.speed !== state.playbackSettings.speed ||
              track.chapters.length > 0
            ) {
              yield* SubscriptionRef.set(now, track)
            }
            // Stored Chapters show now; looking for others waits until it plays.
            chaptersLookup = null
          }).pipe(loading.withPermits(1))

        const report = (position: number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const active = loaded
            // A finished Entry has been reset or removed; later Positions would undo that.
            if (
              current === null ||
              !isAttached(active) ||
              current.playlistId !== active.playlistId ||
              current.episodeId !== active.episodeId ||
              !(
                getCoreWasm()?.playbackShouldReport(
                  position,
                  lastReport.position,
                  active.finished,
                  pending.length > 0
                ) ??
                PlaybackSession.shouldReport(
                  position,
                  lastReport.position,
                  active.finished,
                  pending.length > 0
                )
              )
            )
              return
            const at = yield* Clock.currentTimeMillis
            lastReport = { at, position }
            const listening = pending
            pending = []
            if (active.finished) {
              yield* engine.record(decodeChange({ _tag: "RecordListening", amounts: listening }))
              return
            }
            yield* engine.record(
              decodeChange({
                _tag: "ReportPosition",
                playlistId: active.playlistId,
                episodeId: active.episodeId,
                position: Units.Seconds.make(Math.max(0, position)),
                listenedAt: at,
                ...(listening.length === 0 ? {} : { listening })
              })
            )
          })

        const update = (f: (n: NowPlaying) => NowPlaying) =>
          SubscriptionRef.update(now, (n) => (n === null ? n : f(n)))

        // Chapters are looked up when the loaded Episode starts playing, never when it only
        // loads: a lookup can reach its publisher. An answer, even none, stands for this load;
        // a failure is retried at the next play.
        let chaptersLookup: string | null = null
        const lookUpChapters = (episodeId: string) =>
          Effect.gen(function* () {
            if (chaptersLookup === episodeId) return
            chaptersLookup = episodeId
            yield* engine.chapters(episodeId).pipe(
              Effect.flatMap((chapters) =>
                Effect.gen(function* () {
                  if (chapters.length > 0) {
                    yield* update((n) =>
                      n.episodeId === episodeId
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
                  if (chaptersLookup === episodeId) chaptersLookup = null
                })
              ),
              Effect.forkIn(scope)
            )
          })

        /** Marks the loaded Episode Played from its Playlist; the domain then moves the
         * Cursor on, records History and applies Clear on Played. */
        const finish = Effect.gen(function* () {
          const current = yield* SubscriptionRef.get(now)
          const active = loaded
          if (
            current === null ||
            !isAttached(active) ||
            current.playlistId !== active.playlistId ||
            current.episodeId !== active.episodeId ||
            active.finished
          )
            return
          yield* report(current.position)
          if (!isAttached(loaded) || loaded !== active) return
          active.finished = true
          yield* engine.record(
            decodeChange({
              _tag: "MarkPlayed",
              episodeId: active.episodeId,
              source: { _tag: "Playback", playlistId: active.playlistId }
            })
          )
        })

        /** Finished but not at the end yet: stay on it rather than jumping to the next Entry. */
        const holding = (n: NowPlaying | null) =>
          n !== null &&
          isAttached(loaded) &&
          PlaybackSession.holdLoaded(n.playing, loaded.finished, loaded.ended)

        const start = player.play.pipe(
          Effect.catch((e) => update((n) => ({ ...n, playing: false, error: e.message })))
        )

        const play = Effect.gen(function* () {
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
          if (!holding(yield* SubscriptionRef.get(now))) {
            yield* follow(yield* SubscriptionRef.get(engine.state))
          }
          const current = yield* SubscriptionRef.get(now)
          if (current === null) return
          if (loaded && player.setContextLimits) {
            const settings = effectiveSettings(state.playbackSettings, loaded.override)
            yield* player.setContextLimits(
              settings.skipIntro,
              current.chapters.map((chapter) => chapter.start)
            )
          }
          yield* start
        })

        const pause = player.pause
        const flush = Effect.gen(function* () {
          const current = yield* SubscriptionRef.get(now)
          if (!current) return
          yield* pause
          yield* report(current.position)
        })
        const stop = Effect.gen(function* () {
          const current = yield* SubscriptionRef.get(now)
          if (!current) return
          yield* flush
          yield* player.stop?.(current.position) ?? Effect.void
          yield* update((n) => ({ ...n, playing: false }))
        }).pipe(loading.withPermits(1))
        const seek = (seconds: number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            if (current === null) return
            const position = Math.max(0, Math.min(seconds, current.duration ?? seconds))
            // Flush accrued listening at the pre-seek boundary before jumping; when no
            // listening is pending, emit a single report for the target position.
            if (pending.length > 0) yield* report(current.position)
            sample = null
            yield* player.seek(position)
            yield* update((n) => ({ ...n, position }))
            yield* report(position)
          })
        const skip = (seconds: number) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            if (current !== null) yield* seek(current.position + seconds)
          })
        const toggle = Effect.gen(function* () {
          const current = yield* SubscriptionRef.get(now)
          yield* current?.playing ? pause : play
        })

        const playEntry = (playlistId: string, episodeId: string) =>
          Effect.gen(function* () {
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
            yield* follow(yield* SubscriptionRef.get(engine.state))
            if ((yield* SubscriptionRef.get(now)) !== null) yield* start
          })

        /** The Episode is over (its audio ended, or skip outro reached): finish it, then go on
         * to the Playlist's next Entry, unless the sleep timer said to stop here. */
        const endOfEpisode: Effect.Effect<void> = Effect.gen(function* () {
          const active = loaded
          if (!isAttached(active)) return
          const current = yield* SubscriptionRef.get(now)
          if (current !== null) yield* report(current.position)
          yield* finish
          if (!isAttached(loaded) || loaded !== active) return
          active.ended = true
          const ended = yield* SubscriptionRef.get(now)
          yield* update((n) => ({ ...n, playing: false }))
          yield* follow(yield* SubscriptionRef.get(engine.state))
          const next = yield* SubscriptionRef.get(now)
          const action =
            getCoreWasm()?.playbackAtAudioEnd(
              ended?.sleep?._tag === "EndOfEpisode",
              next !== null && next.episodeId !== ended?.episodeId
            ) ??
            PlaybackSession.atAudioEnd(
              ended?.sleep?._tag === "EndOfEpisode",
              next !== null && next.episodeId !== ended?.episodeId
            )
          if (action === "sleep") return yield* clearSleep
          if (action === "advance") yield* start
        })

        // Player events drive the status and periodic Position reports.
        yield* player.events.pipe(
          Stream.runForEach((event) =>
            Effect.gen(function* () {
              const active = loaded
              if (!isAttached(active)) return
              const generation = active.generation
              const stillCurrent = () =>
                loaded === active &&
                loaded.generation === generation &&
                generation === loadGeneration
              switch (event._tag) {
                case "Discontinuity":
                  sample = null
                  return
                case "Playing": {
                  const current = yield* SubscriptionRef.get(now)
                  if (!stillCurrent()) return
                  sample =
                    current === null
                      ? null
                      : { at: yield* Clock.currentTimeMillis, position: current.position }
                  if (current !== null) yield* lookUpChapters(active.episodeId)
                  if (!stillCurrent()) return
                  return yield* update((n) =>
                    n.episodeId === active.episodeId ? { ...n, playing: true, error: null } : n
                  )
                }
                case "Paused": {
                  sample = null
                  yield* update((n) =>
                    n.episodeId === active.episodeId ? { ...n, playing: false } : n
                  )
                  if (!stillCurrent()) return
                  const current = yield* SubscriptionRef.get(now)
                  if (current !== null) yield* report(current.position)
                  return
                }
                case "Position": {
                  const previous = yield* SubscriptionRef.get(now)
                  if (!stillCurrent() || previous?.episodeId !== active.episodeId) return
                  const point = { at: yield* Clock.currentTimeMillis, position: event.seconds }
                  if (!stillCurrent()) return
                  if (previous.playing && active.subscriptionId !== null) {
                    const subscriptionId = active.subscriptionId
                    const offsetMinutes = new Date(point.at).getTimezoneOffset()
                    const amounts =
                      getCoreWasm()?.listeningSample(
                        sample,
                        point,
                        previous.speed,
                        offsetMinutes
                      ) ?? Listening.sample(sample, point, previous.speed, offsetMinutes)
                    for (const amount of amounts) {
                      const existing = pending.find(
                        (a) => a.day === amount.day && a.subscriptionId === subscriptionId
                      )
                      if (existing === undefined) {
                        pending.push({
                          day: amount.day,
                          subscriptionId,
                          seconds: amount.seconds
                        })
                      } else {
                        existing.seconds += amount.seconds
                      }
                    }
                  }
                  sample = previous.playing ? point : null
                  yield* update((n) =>
                    n.episodeId === active.episodeId
                      ? {
                          ...n,
                          position: event.seconds,
                          trimmed: event.trimmed ?? 0,
                          duration: event.duration ?? n.duration
                        }
                      : n
                  )
                  if (!stillCurrent()) return
                  const current = yield* SubscriptionRef.get(now)
                  if (!stillCurrent() || current === null || current.episodeId !== active.episodeId)
                    return
                  if (
                    getCoreWasm()?.isFinished(event.seconds, current.duration, active.threshold) ??
                    PlayedRules.isFinished(
                      Units.Seconds.make(event.seconds),
                      current.duration === null ? null : Units.Seconds.make(current.duration),
                      active.threshold === null ? null : Units.Seconds.make(active.threshold)
                    )
                  ) {
                    yield* finish
                    if (!stillCurrent()) return
                  }
                  // Skip outro: the last seconds count as the end of the Episode.
                  if (
                    current.playing &&
                    active.skipOutro > 0 &&
                    current.duration !== null &&
                    !active.ended &&
                    event.seconds >= current.duration - active.skipOutro
                  ) {
                    yield* player.pause
                    return yield* endOfEpisode
                  }
                  if (current.sleep?._tag === "EndOfChapter" && event.seconds >= current.sleep.at) {
                    yield* clearSleep
                    yield* player.pause
                  }
                  if (
                    current.playing &&
                    point.at - lastReport.at >= (options.reportEveryMillis ?? reportEveryMillis)
                  ) {
                    yield* report(event.seconds)
                  }
                  return
                }
                case "Ended":
                  if (active.ended) return
                  return yield* endOfEpisode
                case "Notice":
                  return yield* update((n) =>
                    n.episodeId === active.episodeId ? { ...n, note: event.message } : n
                  )
                case "Failed":
                  sample = null
                  return yield* update((n) =>
                    n.episodeId === active.episodeId
                      ? { ...n, playing: false, error: event.message }
                      : n
                  )
              }
            })
          ),
          Effect.forkScoped
        )

        // Leaving the page (reload, closing, switching apps, the OS reclaiming it):
        // report where listening got to now rather than at the next 15 s tick.
        const hidden = yield* Queue.unbounded<void>()
        const onHide = () => {
          if (document.visibilityState === "hidden") Queue.offerUnsafe(hidden, undefined)
        }
        const onPageHide = () => Queue.offerUnsafe(hidden, undefined)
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
        yield* Stream.fromQueue(hidden).pipe(
          Stream.runForEach(() =>
            Effect.gen(function* () {
              const current = yield* SubscriptionRef.get(now)
              if (current !== null) yield* report(current.position)
            })
          ),
          Effect.forkScoped
        )

        // Lock screen, notification and headset buttons.
        yield* player.remote.pipe(
          Stream.runForEach((command) => {
            switch (command) {
              case "play":
                return play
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
                yield* player.setEffects(
                  getCoreWasm()?.resolveAudioSettings(
                    state.audioSettings ?? null,
                    loaded.subscriptionId ?? "",
                    boost
                  ) ??
                    AudioSettings.resolve(state.audioSettings, loaded.subscriptionId ?? "", boost)
                )
              }
              if (holding(yield* SubscriptionRef.get(now))) return
              yield* follow(state)
            })
          ),
          Effect.forkScoped
        )

        // A fresh Device can receive its State before the catalogue: fill in the loaded
        // Entry's details once the Episode arrives, and Chapters stored once its download lands.
        const refreshLoaded = (onlyWhenMissing: boolean) =>
          Effect.gen(function* () {
            const current = yield* SubscriptionRef.get(now)
            const active = loaded
            if (current === null || !isAttached(active)) return
            if (onlyWhenMissing && active.audioUrl !== null && current.title !== "") return
            const { threshold, audioUrl, ...info } = yield* engine.playbackEpisode(
              current.episodeId
            )
            const state = yield* SubscriptionRef.get(engine.state)
            active.override = info.override
            const settings = effectiveSettings(state.playbackSettings, info.override)
            const effects = AudioSettings.resolve(
              state.audioSettings,
              info.subscriptionId ?? "",
              settings.volumeBoost
            )
            if (audioUrl !== null && active.audioUrl !== audioUrl) {
              active.audioUrl = audioUrl
              yield* player.load({
                ...(yield* sources(current.episodeId, audioUrl)),
                effects,
                volumeBoost: effects.volumeBoost,
                title: info.title,
                podcast: info.podcast,
                artworkUrl: lockScreenArt(info.artworkUrl),
                startAt: current.position
              })
              yield* player.setRate(current.speed)
              if (current.playing) yield* start
            } else if (player.setEffects) yield* player.setEffects(effects)
            active.threshold = threshold
            active.subscriptionId = info.subscriptionId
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
          loadGeneration += 1
          loaded = null
          yield* SubscriptionRef.set(now, null)
          yield* follow(yield* SubscriptionRef.get(engine.state))
          if ((yield* SubscriptionRef.get(now)) !== null) yield* start
        })

        // For this Episode only: the next one plays at its own or the default speed again.
        const setSpeed = (speed: number) =>
          Effect.gen(function* () {
            if ((yield* SubscriptionRef.get(now)) === null) return
            const current = yield* SubscriptionRef.get(now)
            if (current !== null) yield* report(current.position)
            sample = null
            yield* player.setRate(speed)
            yield* update((n) => ({ ...n, speed }))
          })

        let sleepFiber: Fiber.Fiber<void> | undefined
        const clearSleep = Effect.gen(function* () {
          if (sleepFiber !== undefined) yield* Fiber.interrupt(sleepFiber)
          sleepFiber = undefined
          yield* update((n) => ({ ...n, sleep: null }))
        })
        const setSleep = (request: SleepRequest | null) =>
          Effect.gen(function* () {
            yield* clearSleep
            const current = yield* SubscriptionRef.get(now)
            if (request === null || current === null) return
            switch (request._tag) {
              case "Minutes": {
                const until = (yield* Clock.currentTimeMillis) + request.minutes * 60_000
                yield* update((n) => ({ ...n, sleep: { _tag: "At", until } }))
                sleepFiber = yield* Effect.sleep(Duration.minutes(request.minutes)).pipe(
                  Effect.andThen(player.pause),
                  Effect.andThen(update((n) => ({ ...n, sleep: null }))),
                  Effect.forkIn(scope)
                )
                return
              }
              case "EndOfChapter": {
                const at = nextChapterStart(current.chapters, current.position)
                return yield* update((n) => ({
                  ...n,
                  sleep: at === null ? { _tag: "EndOfEpisode" } : { _tag: "EndOfChapter", at }
                }))
              }
              case "EndOfEpisode":
                return yield* update((n) => ({ ...n, sleep: { _tag: "EndOfEpisode" } }))
            }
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
