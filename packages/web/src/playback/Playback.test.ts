import { describe, expect, it } from "@effect/vitest"
import { vi } from "vitest"
import {
  Library,
  Operation,
  PlaybackSession,
  PlaybackSettings,
  type State,
  Units
} from "@podlist/domain"
import {
  Clock,
  Deferred,
  Effect,
  Fiber,
  Layer,
  Queue,
  Schema,
  Stream,
  SubscriptionRef
} from "effect"
import * as Reactivity from "effect/reactivity/Reactivity"
import listeningContract from "../../../domain/protocol/listening.json"
import playbackContract from "../../../domain/protocol/playback-sessions.json"
import { catalogueKey, chaptersFound, chaptersKey, DataLayer } from "../data/DataLayer.ts"
import { type CoreWasmClient, initCoreWasm } from "../platform/CoreWasm.ts"
import {
  Player,
  PlayError,
  PlayerEvent,
  type RemoteCommand,
  type Track,
  type TrackInfo
} from "../platform/Player.ts"
import type { PlayingChoice, PlayingLink } from "../platform/Playing.ts"
import { silentWav } from "../platform/testAudio.ts"
import { Offline } from "../sync/Transport.ts"
import { listenedDays, Playback, seedEpisodeSummaries } from "./Playback.ts"
import { TestData, testDataLayer } from "./testData.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1.5,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

type ChapterLookup = Parameters<typeof testDataLayer>[0]["chapters"]
const offline: ChapterLookup = () => Effect.fail(new Offline("offline"))

/** The Library as a pull brings it. */
const arrive = (all: ReadonlyArray<Library.Episode> = episodes) =>
  Effect.map(TestData, (data) => {
    data.subscriptions.set(subscription.id, subscription)
    for (const episode of all) data.episodes.set(episode.id, episode)
  })

/** A Player that records what it is asked to do; the test plays the audio element's part. */
const makeFakePlayer = Effect.gen(function* () {
  const events = yield* Queue.unbounded<PlayerEvent>()
  const remote = yield* Queue.unbounded<RemoteCommand>()
  const loads: Array<Track> = []
  const seeks: Array<number> = []
  const rates: Array<number> = []
  const described: Array<TrackInfo> = []
  const emit = (event: PlayerEvent) => Queue.offerUnsafe(events, event)
  // What the element knows, which every State tells.
  const audio = { command: 0, seconds: 0, duration: null as number | null, playing: false }
  /** What was asked of it, in order, with each command's number. */
  const asked: Array<string> = []
  const ask = (what: string, change: Partial<typeof audio> = {}) => {
    asked.push(`${what} ${audio.command}`)
    Object.assign(audio, change)
  }
  const tell = () => emit(PlayerEvent.State({ ...audio }))
  const player = Player.of({
    take: (command) => Effect.sync(() => void (audio.command = command)),
    load: (track) =>
      Effect.sync(() => {
        loads.push(track)
        ask("load", { seconds: track.startAt, duration: null, playing: false })
      }),
    describe: (info) => Effect.sync(() => void described.push(info)),
    play: Effect.sync(() => {
      ask("play", { playing: true })
      tell()
    }),
    pause: Effect.sync(() => {
      ask("pause", { playing: false })
      tell()
    }),
    seek: (seconds) =>
      Effect.sync(() => {
        seeks.push(seconds)
        ask("seek", { seconds })
      }),
    setRate: (rate) => Effect.sync(() => void rates.push(rate)),
    events: Stream.fromQueue(events),
    remote: Stream.fromQueue(remote)
  })
  return {
    player,
    loads,
    seeks,
    rates,
    described,
    asked,
    audio,
    emit,
    position: (seconds: number, duration: number | null) => {
      Object.assign(audio, { seconds, duration })
      tell()
    },
    ended: () => {
      audio.playing = false
      emit(PlayerEvent.Ended({ command: audio.command }))
    },
    fail: (message: string) => {
      audio.playing = false
      emit(
        PlayerEvent.Failed({
          command: audio.command,
          message,
          reason: "media",
          seconds: audio.seconds
        })
      )
    },
    press: (c: RemoteCommand) => Queue.offerUnsafe(remote, c)
  }
})

const episodes = ["e1", "e2", "e3"].map((id, i) =>
  Schema.decodeUnknownSync(Library.Episode)({
    id,
    subscriptionId: "s",
    guid: id,
    title: `Episode ${id}`,
    description: "",
    published: i,
    duration: 60,
    audioUrl: `https://cdn.test/${id}.mp3`,
    artwork: null,
    chapters: [],
    audioUpdatedAt: null
  })
)
const subscription = Schema.decodeUnknownSync(Library.Subscription)({
  id: "s",
  feedUrl: "https://feed.test",
  title: "Deep Field",
  author: null,
  description: null,
  artwork: { url: "https://img.test/s.jpg" },
  subscribedAt: 0,
  unsubscribedAt: null,
  playedThreshold: null,
  playbackSettings: {}
})

const change = (c: unknown) => Schema.decodeUnknownSync(Operation.Change)(c)
const add = (playlistId: string, episodeId: string) =>
  change({ _tag: "AddEntry", playlistId, episodeId, placement: "last" })
const entry = (state: State.State, playlistId: string, episodeId: string) =>
  state.playlists.find((p) => p.id === playlistId)?.entries.find((e) => e.episodeId === episodeId)

/** Waits for background fibers (Player events, State changes) to catch up. */
const eventually = <A, E, R>(read: Effect.Effect<A, E, R>, check: (a: A) => boolean, tries = 200) =>
  Effect.gen(function* () {
    for (let i = 0; i < tries; i++) {
      const value = yield* read
      if (check(value)) return value
      yield* Effect.sleep("5 millis")
    }
    return yield* Effect.die(new Error("condition not reached"))
  })

/** A Device with a catalogue and Default Playlist [e1, e2] whose Cursor is on e2 at 20 s. */
const withDevice = <A, E>(
  test: (
    fake: Effect.Success<typeof makeFakePlayer>
  ) => Effect.Effect<A, E, Playback | TestData | Reactivity.Reactivity>,
  options: {
    readonly catalogue?: boolean
    readonly chapters?: ChapterLookup
    readonly record?: (
      record: (change: Operation.Change) => Effect.Effect<void>
    ) => (change: Operation.Change) => Effect.Effect<void>
    readonly core?: () => Promise<CoreWasmClient>
    readonly player?: Player["Service"]
    readonly episodes?: ReadonlyArray<Library.Episode>
    readonly connectPlaying?: (link: PlayingLink) => void
    /** As a browser without a connection: nothing new is saved. */
    readonly refuse?: { now: boolean }
  } = {}
) =>
  Effect.gen(function* () {
    const fake = yield* makeFakePlayer
    const layer = Playback.layer({
      audioUrl: (id) => `/audio/${id}`,
      ...(options.core ? { core: options.core } : {})
    }).pipe(
      Layer.provideMerge(
        Layer.effect(
          DataLayer,
          Effect.map(DataLayer, (data) =>
            DataLayer.of({
              ...data,
              record: options.record?.(data.record) ?? data.record,
              recordBatch: (plan) =>
                options.refuse?.now
                  ? Effect.die(new Error("No connection"))
                  : data.recordBatch(plan),
              ...(options.connectPlaying ? { connectPlaying: options.connectPlaying } : {})
            })
          )
        )
      ),
      Layer.provideMerge(testDataLayer({ defaults, chapters: options.chapters ?? offline })),
      Layer.provideMerge(Reactivity.layer),
      Layer.provide(Layer.succeed(Player, options.player ?? fake.player))
    )
    return yield* Effect.gen(function* () {
      if (options.catalogue ?? true) yield* arrive(options.episodes)
      const engine = yield* TestData
      yield* engine.record(add("default", "e1"))
      yield* engine.record(add("default", "e2"))
      yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" }))
      yield* engine.record(
        change({
          _tag: "ReportPosition",
          playlistId: "default",
          episodeId: "e2",
          position: 20,
          listenedAt: Date.now()
        })
      )
      return yield* test(fake)
    }).pipe(Effect.provide(layer))
  })

const now = Effect.gen(function* () {
  return yield* SubscriptionRef.get((yield* Playback).now)
})
const state = Effect.gen(function* () {
  return yield* SubscriptionRef.get((yield* TestData).state)
})

/** The changes this Device recorded, in order. */
const recorded = (tag: string) =>
  Effect.map(TestData, ({ changes }) =>
    changes
      .map((c) => Schema.encodeSync(Operation.Change)(c) as Record<string, unknown>)
      .filter((c) => c._tag === tag)
  )

const playbackClock = (real: Clock.Clock, at: () => number): Clock.Clock => ({
  ...real,
  sleep: (duration) => real.sleep(duration),
  currentTimeNanosUnsafe: () => real.currentTimeNanosUnsafe(),
  monotonicTimeNanosUnsafe: () => real.monotonicTimeNanosUnsafe(),
  currentTimeMillisUnsafe: at,
  currentTimeMillis: Effect.sync(at)
})

describe("Playback", () => {
  for (const session of playbackContract.sessions) {
    it.live(session.name, () =>
      Effect.gen(function* () {
        const base = Date.now() + 86400000
        let at = base
        const real = yield* Clock.Clock
        const clock = playbackClock(real, () => at)
        yield* withDevice((fake) =>
          Effect.gen(function* () {
            const engine = yield* TestData
            const playback = yield* Playback
            yield* eventually(now, (n) => n?.episodeId === "e2")
            for (const step of session.steps) {
              const before = engine.changes.length
              at = base + step.at
              switch (step.action) {
                case "play":
                  yield* playback.play
                  break
                case "position":
                  fake.position(
                    Schema.decodeUnknownSync(Schema.Number)(step.position),
                    playbackContract.initial.duration
                  )
                  break
                case "pause":
                  yield* playback.pause
                  break
                case "speed":
                  yield* playback.setSpeed(Schema.decodeUnknownSync(Schema.Number)(step.position))
                  break
                case "seek":
                  yield* playback.seek(Schema.decodeUnknownSync(Schema.Number)(step.position))
                  break
                case "hidden":
                  window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }))
                  break
                case "changeEntry":
                  yield* playback.playEntry("default", "e1")
                  break
                case "cursor":
                  yield* engine.record(
                    change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" })
                  )
                  break
                case "sleep":
                  yield* playback.setSleep({ _tag: "EndOfEpisode" })
                  break
                case "ended":
                  fake.ended()
                  break
                default:
                  throw new Error(step.action)
              }
              const reported = Effect.sync(() =>
                engine.changes
                  .slice(before)
                  .map((c) => c._tag)
                  .filter((tag) =>
                    ["ReportPosition", "RecordListening", "FinishEntry"].includes(tag)
                  )
              )
              yield* eventually(reported, (tags) => tags.length >= step.reports.length)
              // Nothing may follow either.
              yield* Effect.sleep("15 millis")
              expect(yield* reported, step.action).toEqual(
                step.reports.map((tag) => (tag === "MarkPlayed" ? "FinishEntry" : tag))
              )
              if (step.action === "ended") {
                yield* eventually(now, (n) => n?.episodeId === "e1")
                expect((yield* now)?.playing).toBe(session.endAction === "advance")
              } else if (step.action === "cursor" || step.reports.includes("MarkPlayed")) {
                expect((yield* now)?.episodeId).toBe("e2")
              }
            }
          })
        ).pipe(Effect.provideService(Clock.Clock, clock))
      })
    )
  }
  it("uses the shared audio source order", () => {
    for (const s of playbackContract.sources) {
      expect(
        PlaybackSession.sourceCandidates(s.stored ?? s.host ?? s.proxy, s.proxy, true)
      ).toEqual(s.webWithVolumeBoost)
      expect(
        PlaybackSession.sourceCandidates(s.stored ?? s.host ?? s.proxy, s.proxy, false).map(
          (c) => c.url
        )
      ).toEqual(s.expected)
    }
  })
  for (const session of listeningContract.sessions) {
    it.live(`Listening lifecycle vector: ${session.name}`, () => {
      const start = new Date()
      start.setDate(start.getDate() + 1)
      start.setHours(12, 0, 0, 0)
      let at = start.getTime()
      const base = at
      return Effect.gen(function* () {
        const real = yield* Clock.Clock
        const clock = playbackClock(real, () => at)
        return yield* withDevice((fake) =>
          Effect.gen(function* () {
            const playback = yield* Playback
            const engine = yield* TestData
            yield* engine.record(
              change({
                _tag: "SetClearOnPlayed",
                playlistId: "default",
                clearOnPlayed: session.initial.clearOnPlayed
              })
            )
            yield* eventually(now, (n) => n?.episodeId === session.initial.episodeId)
            for (const step of session.steps) {
              at = base + step.at
              switch (step.action) {
                case "play":
                  yield* playback.play
                  yield* eventually(now, (n) => n?.playing === true)
                  break
                case "pause":
                  yield* playback.pause
                  yield* eventually(now, (n) => n?.playing === false)
                  break
                case "position":
                  if (step.position === undefined || step.duration === undefined)
                    throw new Error("Position needs seconds and duration")
                  fake.position(step.position, step.duration)
                  yield* eventually(now, (n) => n?.position === step.position)
                  break
                case "seek":
                  if (step.position === undefined) throw new Error("Seek needs seconds")
                  yield* playback.seek(step.position)
                  break
                case "speed":
                  if (step.speed === undefined) throw new Error("Speed needs rate")
                  yield* playback.setSpeed(step.speed)
                  break
                case "discontinuity":
                  // The jump itself says enough.
                  break
                default:
                  throw new Error(`Unknown lifecycle action: ${step.action}`)
              }
              // Hiding the page stores what was counted, without waiting for a report to be due.
              window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted: true }))
              const logged = Effect.map(state, (s) =>
                Object.values(s.listeningLog ?? {}).reduce(
                  (sum, amounts) => sum + (amounts[session.initial.subscriptionId] ?? 0),
                  0
                )
              )
              const expected = step.expectedSeconds
              yield* eventually(logged, (seconds) => seconds >= expected)
              // Let the event/report fiber finish before advancing the controlled clock.
              yield* Effect.sleep("10 millis")
              expect(yield* logged, `${session.name}: ${step.action} at ${step.at}`).toBe(expected)
            }
            const current = yield* state
            expect(current.episodeStates[session.initial.episodeId]?.played != null).toBe(
              session.expectedPlayed
            )
            expect(entry(current, "default", session.initial.episodeId)?.position).toBe(
              session.expectedEntryPosition
            )
          })
        ).pipe(Effect.provideService(Clock.Clock, clock))
      })
    })
  }

  it.live("logs audio after the Played threshold without moving a reset Entry", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(
          change({ _tag: "SetClearOnPlayed", playlistId: "default", clearOnPlayed: false })
        )
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* Effect.sleep("120 millis")
        fake.position(20.18, 31)
        yield* eventually(state, (s) => s.episodeStates.e2?.played !== undefined)
        const total = (s: State.State) =>
          Object.values(s.listeningLog ?? {})
            .flatMap(Object.values)
            .reduce((a, b) => a + b, 0)
        const before = total(yield* state)
        yield* Effect.sleep("120 millis")
        fake.position(20.36, 31)
        yield* eventually(now, (n) => n?.position === 20.36)
        // The final, unfinished reporting interval must flush even on the last Entry.
        fake.ended()
        const after = yield* eventually(state, (s) => total(s) > before)
        expect(entry(after, "default", "e2")?.position).toBe(0)
        expect(total(after)).toBeGreaterThan(before)
      })
    )
  )

  it.live("loads the Active Playlist's Cursor Entry at its Position", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const loaded = yield* eventually(now, (n) => n?.episodeId === "e2" && n.position === 20)
        expect(loaded).toMatchObject({ title: "Episode e2", podcast: "Deep Field", playing: false })
        expect(fake.loads.at(-1)).toMatchObject({ url: "https://cdn.test/e2.mp3", startAt: 20 })
        expect(fake.loads.at(-1)?.artworkUrl).toBe("https://img.test/s.jpg")
        expect(fake.rates.at(-1)).toBe(1.5)
      })
    )
  )

  it.live("fills in the Entry's details when the catalogue arrives after the State", () =>
    withDevice(
      (fake) =>
        Effect.gen(function* () {
          yield* eventually(now, (n) => n?.title === "")
          yield* arrive()
          yield* Reactivity.invalidate([catalogueKey])
          const filled = yield* eventually(now, (n) => n?.title === "Episode e2")
          expect(filled).toMatchObject({ podcast: "Deep Field", duration: 60 })
          expect(fake.described.at(-1)?.title).toBe("Episode e2")
          expect(fake.loads).toHaveLength(2)
          expect(fake.loads.at(-1)).toMatchObject({ url: "https://cdn.test/e2.mp3", startAt: 20 })
        }),
      { catalogue: false }
    )
  )

  it.live("reports the Position while playing and when paused", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        fake.position(31, 600)
        fake.position(37.5, 600)
        yield* eventually(now, (n) => n?.position === 37.5)
        yield* playback.pause
        const paused = yield* eventually(now, (n) => n?.playing === false)
        expect(paused?.position).toBe(37.5)
        yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 37.5)
      })
    )
  )

  it.live("a show-note timestamp starts the chosen episode at that position", () =>
    withDevice(() =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.pick({ playlistId: "default", episodeId: "e1", seconds: 42 })
        const playing = yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
        expect(playing?.position).toBe(42)
      })
    )
  )

  it.live("Play from here makes the Playlist active, moves its Cursor and plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* engine.record(
          change({ _tag: "CreatePlaylist", playlistId: "p2", name: "Commute", clearOnPlayed: true })
        )
        yield* engine.record(add("p2", "e3"))
        yield* playback.playEntry("p2", "e3")
        const playing = yield* eventually(now, (n) => n?.episodeId === "e3" && n.playing)
        expect(playing?.playlistId).toBe("p2")
        const s = yield* state
        expect(s.activePlaylistId).toBe("p2")
        expect(s.playlists.find((p) => p.id === "p2")?.cursor).toBe("e3")
        // Loaded once: a second load would interrupt the play that just started.
        expect(fake.loads.map((t) => t.url)).toEqual([
          "https://cdn.test/e2.mp3",
          "https://cdn.test/e3.mp3"
        ])
      })
    )
  )

  it.live("Try again after a playback error loads the Entry again and plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        fake.fail("MEDIA_ELEMENT_ERROR: Format error")
        yield* eventually(now, (n) => n?.error !== null)
        yield* playback.retry
        const again = yield* eventually(now, (n) => n?.playing === true)
        expect(again?.error).toBeNull()
        expect(fake.loads.map((t) => [t.url, t.startAt])).toEqual([
          ["https://cdn.test/e2.mp3", 20],
          ["https://cdn.test/e2.mp3", 20]
        ])
      })
    )
  )

  for (const action of ["retry", "remove"] as const) {
    it.live(`keeps the unsent listening tail on ${action} after a playback error`, () =>
      Effect.gen(function* () {
        const start = new Date()
        start.setDate(start.getDate() + 1)
        start.setHours(12, 0, 0, 0)
        let at = start.getTime()
        const real = yield* Clock.Clock
        yield* withDevice((fake) =>
          Effect.gen(function* () {
            const playback = yield* Playback
            const engine = yield* TestData
            if (action === "remove") {
              yield* engine.record(
                change({ _tag: "RemoveEntry", playlistId: "default", episodeId: "e1" })
              )
            }
            yield* eventually(now, (n) => n?.episodeId === "e2" && n.position === 20)
            yield* playback.play
            yield* eventually(now, (n) => n?.playing === true)
            // The audio is heard at the old time before the clock moves on.
            yield* Effect.sleep("10 millis")
            at += 8000
            fake.position(32, 600)
            yield* eventually(now, (n) => n?.position === 32)
            expect((yield* state).listeningLog ?? {}).toEqual({})

            fake.fail("Media error")
            yield* eventually(now, (n) => n?.error === "Media error")
            if (action === "retry") {
              yield* playback.retry
              yield* eventually(now, (n) => n?.playing === true)
            } else {
              yield* engine.record(
                change({ _tag: "RemoveEntry", playlistId: "default", episodeId: "e2" })
              )
              yield* eventually(now, (n) => n === null)
            }

            const log = yield* eventually(state, (s) => s.listeningLog !== undefined)
            expect(Object.values(log.listeningLog ?? {})).toEqual([{ s: 8 }])
          })
        ).pipe(
          Effect.provideService(
            Clock.Clock,
            playbackClock(real, () => at)
          )
        )
      })
    )
  }

  const chapterLookups = (answers: Array<"offline" | ReadonlyArray<string>>) => {
    const asked: Array<string> = []
    const chapters: ChapterLookup = (id) =>
      Effect.suspend(() => {
        asked.push(id)
        const answer = answers[Math.min(asked.length, answers.length) - 1]!
        return answer === "offline"
          ? Effect.fail(new Offline("offline"))
          : Effect.succeed(
              answer.map((title, i) =>
                Schema.decodeUnknownSync(Library.Chapter)({
                  start: i * 95,
                  title,
                  artwork: null,
                  url: null
                })
              )
            )
      })
    return { asked, chapters }
  }
  const settle = Effect.sleep("30 millis")

  it.live("looks the Episode's Chapters up when it starts playing, not when it loads", () => {
    const server = chapterLookups([["Cold open", "The interview"]])
    return withDevice(
      () =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* settle
          expect(server.asked).toEqual([])
          yield* playback.play
          const loaded = yield* eventually(now, (n) => (n?.chapters.length ?? 0) > 0)
          expect(loaded?.chapters.map((c) => [c.start, c.title])).toEqual([
            [0, "Cold open"],
            [95, "The interview"]
          ])
          expect(server.asked).toEqual(["e2"])
        }),
      { chapters: server.chapters }
    )
  })

  it.live("asks again on the next play after a failed lookup, and not after an answer", () => {
    const server = chapterLookups(["offline", [], ["Never asked"]])
    return withDevice(
      () =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(
            Effect.sync(() => server.asked.length),
            (n) => n === 1
          )
          yield* settle
          yield* playback.pause
          yield* eventually(now, (n) => n?.playing === false)
          yield* playback.play
          yield* eventually(
            Effect.sync(() => server.asked.length),
            (n) => n === 2
          )
          yield* settle
          // None is an answer: pausing and playing again doesn't ask a third time.
          yield* playback.pause
          yield* eventually(now, (n) => n?.playing === false)
          yield* playback.play
          yield* eventually(now, (n) => n?.playing === true)
          yield* settle
          expect(server.asked).toEqual(["e2", "e2"])
        }),
      { chapters: server.chapters }
    )
  })

  for (const played of [false, true]) {
    it.live(
      `checks Chapters again when audio changes ${played ? "after" : "before"} Played`,
      () => {
        const server = chapterLookups([["Original"], ["Updated"]])
        return withDevice(
          (fake) =>
            Effect.gen(function* () {
              const library = yield* TestData
              const playback = yield* Playback
              yield* eventually(now, (n) => n?.episodeId === "e2")
              yield* playback.play
              yield* eventually(now, (n) => n?.chapters[0]?.title === "Original")
              fake.position(played ? 580 : 100, 600)
              if (played) yield* eventually(recorded("FinishEntry"), (c) => c.length === 1)
              library.setEpisode("e2", { audioUrl: "https://cdn.test/new.mp3", chapters: [] })
              yield* Reactivity.invalidate([catalogueKey])
              yield* eventually(now, (n) => n?.chapters[0]?.title === "Updated")
              expect(server.asked).toEqual(["e2", "e2"])
            }),
          { chapters: server.chapters }
        )
      }
    )
  }

  it.live("clears replaced Chapters while paused and waits for Play to ask again", () => {
    const server = chapterLookups([["Original"], []])
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const library = yield* TestData
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(now, (n) => n?.chapters[0]?.title === "Original")
          yield* playback.pause
          library.setEpisode("e2", { audioUrl: "https://cdn.test/new.mp3", chapters: [] })
          yield* Reactivity.invalidate([catalogueKey])
          yield* eventually(
            Effect.sync(() => fake.loads.length),
            (n) => n === 2
          )
          expect(yield* now).toMatchObject({ playing: false, chapters: [] })
          expect(server.asked).toEqual(["e2"])
          yield* playback.play
          yield* eventually(
            Effect.sync(() => server.asked.length),
            (n) => n === 2
          )
          expect((yield* now)?.chapters).toEqual([])
        }),
      { chapters: server.chapters }
    )
  })

  it.live("shows Chapters of the loaded Episode when they are found elsewhere", () =>
    withDevice(() =>
      Effect.gen(function* () {
        const library = yield* TestData
        const reactivity = yield* Reactivity.Reactivity
        yield* eventually(now, (n) => n?.episodeId === "e2")
        library.setEpisode("e2", {
          chapters: [
            Schema.decodeUnknownSync(Library.Chapter)({
              start: 0,
              title: "Found",
              artwork: null,
              url: null
            })
          ]
        })
        yield* reactivity.invalidate(chaptersFound("e2"))
        const loaded = yield* eventually(now, (n) => (n?.chapters.length ?? 0) > 0)
        expect(loaded?.chapters.map((c) => c.title)).toEqual(["Found"])
      })
    )
  )

  it.live("shows a cover that a sync brings while its Episode plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const library = yield* TestData
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        const url = "https://example.com/e2.mp3#podlist-picture=100-199"
        library.setEpisode("e2", { artwork: { url } })
        yield* Reactivity.invalidate([catalogueKey])
        yield* eventually(now, (n) => n?.artworkUrl === url)
        yield* eventually(
          Effect.sync(() => fake.described.at(-1)?.artworkUrl),
          (shown) => shown?.includes(encodeURIComponent(url)) === true || shown === url
        )
        expect(fake.loads).toHaveLength(1)
      })
    )
  )

  it.live("moves a paused player to a later listen from another Device", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.position === 20)
        // As a sync would bring it: another Device listened on to 5:00 just now.
        yield* engine.record(
          change({
            _tag: "ReportPosition",
            playlistId: "default",
            episodeId: "e2",
            position: 300,
            listenedAt: Date.now() + 1000
          })
        )
        yield* eventually(now, (n) => n?.position === 300)
        expect(fake.seeks.at(-1)).toBe(300)
        expect(fake.loads).toHaveLength(1)
      })
    )
  )

  it.live("hiding the page or changing the threshold reaches neither the player nor Sleep", () => {
    const server = chapterLookups([["One", "Two", "Three"]])
    const start = new Date()
    start.setDate(start.getDate() + 1)
    start.setHours(12, 0, 0, 0)
    let at = start.getTime()
    return Effect.gen(function* () {
      const real = yield* Clock.Clock
      yield* withDevice(
        (fake) =>
          Effect.gen(function* () {
            const playback = yield* Playback
            const engine = yield* TestData
            const library = yield* TestData
            const listened = Effect.map(state, (s) =>
              Object.values(s.listeningLog ?? {})
                .flatMap(Object.values)
                .reduce((a, b) => a + b, 0)
            )
            const hear = (millis: number, seconds: number) =>
              Effect.gen(function* () {
                at += millis
                fake.position(seconds, 600)
                yield* eventually(now, (n) => n?.position === seconds)
              })
            const hide = (type: "pagehide" | "visibilitychange") =>
              Effect.gen(function* () {
                if (type === "pagehide")
                  window.dispatchEvent(new PageTransitionEvent(type, { persisted: true }))
                else document.dispatchEvent(new Event(type))
                yield* Effect.sleep("15 millis")
              })
            yield* engine.record(
              change({ _tag: "SetClearOnPlayed", playlistId: "default", clearOnPlayed: false })
            )
            yield* eventually(now, (n) => n?.episodeId === "e2")
            yield* playback.play
            yield* eventually(now, (n) => n?.chapters.length === 3)
            yield* playback.setSpeed(1)
            yield* playback.setSleep({ _tag: "EndOfChapter" })
            yield* hear(1000, 21)
            const asked = [...fake.asked]
            const rates = [...fake.rates]
            const command = fake.audio.command
            const reports = (yield* recorded("ReportPosition")).length

            // Between two Positions: the time since the first must not be lost.
            yield* hear(4000, 25)
            at += 2000
            yield* hide("pagehide")
            yield* eventually(listened, (seconds) => seconds === 5)
            expect(entry(yield* state, "default", "e2")?.position).toBe(25)
            yield* hide("pagehide")
            expect(yield* recorded("ReportPosition")).toHaveLength(reports + 1)
            yield* hear(2000, 29)
            Object.defineProperty(document, "visibilityState", {
              configurable: true,
              value: "hidden"
            })
            yield* hide("visibilitychange").pipe(
              Effect.ensuring(
                Effect.sync(() => Reflect.deleteProperty(document, "visibilityState"))
              )
            )
            yield* eventually(listened, (seconds) => seconds === 9)

            // 570 of 600 seconds: Played from 30 seconds in.
            library.setSubscriptions({ playedThreshold: Units.Seconds.make(570) })
            yield* Reactivity.invalidate([catalogueKey, chaptersKey])
            yield* Effect.sleep("30 millis")
            expect(yield* recorded("FinishEntry")).toHaveLength(0)
            yield* hear(2000, 31)
            yield* eventually(recorded("FinishEntry"), (c) => c.length === 1)
            library.setSubscriptions({ playedThreshold: Units.Seconds.make(560) })
            yield* Reactivity.invalidate([catalogueKey, chaptersKey])
            yield* Effect.sleep("30 millis")
            yield* hear(2000, 33)
            yield* hide("pagehide")
            expect(yield* recorded("FinishEntry")).toHaveLength(1)
            yield* eventually(listened, (seconds) => seconds === 13)

            expect(fake.asked).toEqual(asked)
            expect(fake.rates).toEqual(rates)
            expect(fake.audio.command).toBe(command)
            expect(yield* now).toMatchObject({
              playing: true,
              position: 33,
              speed: 1,
              sleep: { _tag: "EndOfChapter", at: 95 }
            })
          }),
        { chapters: server.chapters }
      ).pipe(
        Effect.provideService(
          Clock.Clock,
          playbackClock(real, () => at)
        )
      )
    })
  })

  it.live("headset back and forward skip within the Episode", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        yield* eventually(now, (n) => n?.episodeId === "e2")
        fake.press("back")
        yield* eventually(now, (n) => n?.position === 5)
        fake.press("forward")
        fake.press("forward")
        yield* eventually(now, (n) => n?.position === 60)
        expect(fake.seeks).toEqual([5, 35, 60])
        yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 60)
      })
    )
  )

  it.live("follows a Cursor moved elsewhere while paused, but not while playing", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" }))
        yield* Effect.sleep("50 millis")
        expect((yield* now)?.episodeId).toBe("e1")
        expect(fake.loads.map((t) => t.url)).toEqual([
          "https://cdn.test/e2.mp3",
          "https://cdn.test/e1.mp3"
        ])
      })
    )
  )

  it.live("finishing an Entry marks it Played from its Playlist and plays the next one", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        // Within 30 s of the end counts as finishing: Played, and Clear on Played removes it.
        fake.position(45, 60)
        const s = yield* eventually(state, (s) => s.episodeStates.e1?.played != null)
        expect(s.episodeStates.e1?.played?.source).toEqual({
          _tag: "Playback",
          playlistId: "default"
        })
        expect(s.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e2"])
        expect(s.playlists[0]?.history.map((h) => h.episodeId)).toEqual(["e1"])
        // The rest of the Episode still plays, then the next Entry starts at its Position.
        expect((yield* now)?.episodeId).toBe("e1")
        fake.position(55, 60)
        fake.ended()
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing)
        expect(fake.loads.at(-1)).toMatchObject({ url: "https://cdn.test/e2.mp3", startAt: 20 })
      })
    )
  )

  it.live("stops after the last Entry", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        // No known duration: only the end of the audio finishes it.
        fake.ended()
        yield* eventually(now, (n) => n === null)
        const s = yield* state
        expect(s.episodeStates.e2?.played?.source._tag).toBe("Playback")
        expect(s.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e1"])
        expect(s.playlists[0]?.cursor).toBeNull()
      })
    )
  )

  it.live("a Playlist that keeps Entries resets the finished one to the start", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(
          change({ _tag: "CreatePlaylist", playlistId: "keep", name: "Keep", clearOnPlayed: false })
        )
        yield* engine.record(add("keep", "e1"))
        yield* engine.record(add("keep", "e3"))
        yield* playback.playEntry("keep", "e1")
        yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
        fake.position(50, 60)
        fake.position(58, 60)
        yield* playback.pause
        yield* eventually(now, (n) => n?.playing === false)
        // Paused just short of the end: playing again finishes this Episode first.
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        expect((yield* now)?.episodeId).toBe("e1")
        fake.ended()
        yield* eventually(now, (n) => n?.episodeId === "e3" && n.playing)
        const keep = (yield* state).playlists.find((p) => p.id === "keep")
        expect(keep?.entries.map((e) => [e.episodeId, e.position])).toEqual([
          ["e1", 0],
          ["e3", 0]
        ])
        expect(keep?.cursor).toBe("e3")
      })
    )
  )

  const delayedMetadata = (
    delay: (id: string, rate: number | undefined) => boolean = (id) => id === "e1"
  ) =>
    Effect.gen(function* () {
      const fake = yield* makeFakePlayer
      const release = yield* Deferred.make<void>()
      const started = yield* Deferred.make<void>()
      const baseLayer = testDataLayer({ defaults, chapters: offline }).pipe(
        Layer.provideMerge(Reactivity.layer)
      )
      const delayedData = Layer.effect(
        DataLayer,
        Effect.gen(function* () {
          const inner = yield* DataLayer
          return DataLayer.of({
            ...inner,
            playbackEpisode: (id) =>
              delay(id, fake.rates.at(-1))
                ? Deferred.succeed(started, undefined).pipe(
                    Effect.andThen(Deferred.await(release)),
                    Effect.andThen(inner.playbackEpisode(id))
                  )
                : inner.playbackEpisode(id)
          })
        })
      ).pipe(Layer.provideMerge(baseLayer))
      const layer = Playback.layer({
        audioUrl: (id) => `/audio/${id}`
      }).pipe(Layer.provideMerge(delayedData), Layer.provide(Layer.succeed(Player, fake.player)))

      return { fake, layer, release, started }
    })

  it.live("only replaces podcast preferences after reading the same subscription", () =>
    withDevice(() =>
      Effect.gen(function* () {
        const playback = yield* Playback
        const library = yield* TestData
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.subscriptionId === "s")
        const saved = {
          playbackSettings: { skipIntro: Units.Seconds.make(12), volumeBoost: true },
          playedThreshold: Units.Seconds.make(5)
        }
        library.setSubscriptions(saved)
        // A failed read returns an empty Episode with no subscription.
        const episode = library.episodes.get("e2")!
        library.episodes.delete("e2")
        yield* playback.setSpeed(2, "podcast")
        expect((yield* now)?.speed).toBe(2)
        expect(yield* recorded("SetSubscriptionOverrides")).toEqual([])

        const other = Schema.decodeUnknownSync(Library.Subscription)({
          ...subscription,
          id: "other"
        })
        library.subscriptions.set(other.id, other)
        library.episodes.set("e2", { ...episode, subscriptionId: other.id })
        yield* playback.setSpeed(1.25, "podcast")
        expect(yield* recorded("SetSubscriptionOverrides")).toEqual([])
        expect(library.subscriptions.get("s")).toMatchObject(saved)

        library.episodes.set("e2", episode)
        yield* playback.setSpeed(1.75, "podcast")
        expect(yield* recorded("SetSubscriptionOverrides")).toEqual([
          {
            _tag: "SetSubscriptionOverrides",
            subscriptionId: "s",
            ...saved,
            playbackSettings: { ...saved.playbackSettings, speed: 1.75 }
          }
        ])
      })
    )
  )

  it.live("a delayed speed change is saved for its original podcast alone", () =>
    Effect.gen(function* () {
      // The catalogue also refreshes the loaded Episode. Wait only on the preference
      // read that follows applying the new rate to the player.
      const { fake, layer, release, started } = yield* delayedMetadata(
        (id, rate) => id === "e2" && rate === 2
      )
      yield* Effect.gen(function* () {
        yield* arrive()
        const library = yield* TestData
        const playback = yield* Playback
        const other = Schema.decodeUnknownSync(Library.Subscription)({
          ...subscription,
          id: "other",
          playbackSettings: { speed: 1.25 }
        })
        library.subscriptions.set(other.id, other)
        library.setEpisode("e1", { subscriptionId: other.id })
        yield* library.record(add("default", "e2"))
        // Wait for the player itself. Now Playing can show an optimistic title earlier.
        const track = Effect.sync(() => fake.loads.at(-1)?.title)
        yield* eventually(track, (title) => title === "Episode e2")
        const saving = yield* Effect.forkChild(playback.setSpeed(2, "podcast"))
        yield* Deferred.await(started).pipe(Effect.timeout("3 seconds"))
        expect(fake.rates.at(-1)).toBe(2)
        // One synced edit switches the paused player while the preference read is pending.
        yield* library.record(
          change({ _tag: "AddEntry", playlistId: "default", episodeId: "e1", placement: "now" })
        )
        yield* eventually(track, (title) => title === "Episode e1")
        yield* Deferred.succeed(release, undefined)
        yield* Fiber.join(saving)
        expect(library.subscriptions.get("s")?.playbackSettings).toEqual({ speed: 2 })
        expect(yield* now).toMatchObject({ episodeId: "e1", speed: 1.25, ownSpeed: 1.25 })
      }).pipe(Effect.provide(layer))
    })
  )

  it.live("skips the intro and plays at the podcast's own speed", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        const library = yield* TestData
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* engine.record(
          change({
            _tag: "SetPlaybackSettings",
            settings: { speed: 1.5, skipIntro: 30, skipOutro: 0, volumeBoost: false }
          })
        )
        library.setSubscriptions({ playbackSettings: { speed: 2 } })
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        const loaded = yield* eventually(now, (n) => n?.episodeId === "e1")
        expect(fake.loads.at(-1)?.startAt).toBe(30)
        expect(loaded?.speed).toBe(2)
        expect(fake.rates.at(-1)).toBe(2)
        // A speed for all podcasts leaves this one's own, which goes on playing.
        yield* playback.setSpeed(1.25)
        expect(fake.rates.at(-1)).toBe(2)
        expect((yield* now)?.speed).toBe(2)
        expect((yield* state).playbackSettings.speed).toBe(1.25)
        expect(library.subscriptions.get("s")?.playbackSettings).toEqual({ speed: 2 })
        yield* playback.setSpeed(1.75, "podcast")
        expect((yield* now)?.speed).toBe(1.75)
        expect((yield* now)?.ownSpeed).toBe(1.75)
        expect(yield* recorded("SetSubscriptionOverrides")).toMatchObject([
          { subscriptionId: "s", playbackSettings: { speed: 1.75 } }
        ])
        // Back to that of all podcasts.
        yield* playback.setSpeed(null, "podcast")
        expect((yield* now)?.speed).toBe(1.25)
        expect((yield* now)?.ownSpeed).toBeNull()
        expect((yield* recorded("SetSubscriptionOverrides")).at(-1)).toMatchObject({
          playbackSettings: {}
        })
      })
    )
  )

  it.live(
    "a speed picked here is saved for all podcasts, and one saved elsewhere counts here",
    () =>
      withDevice((fake) =>
        Effect.gen(function* () {
          const engine = yield* TestData
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.setSpeed(1.75)
          expect(fake.rates.at(-1)).toBe(1.75)
          expect((yield* now)?.speed).toBe(1.75)
          const { playbackSettings } = yield* state
          expect(playbackSettings).toMatchObject({ speed: 1.75, skipIntro: 0, volumeBoost: false })
          yield* engine.record(
            change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" })
          )
          const next = yield* eventually(now, (n) => n?.episodeId === "e1")
          expect(next?.speed).toBe(1.75)
          yield* engine.record(
            change({
              _tag: "SetPlaybackSettings",
              settings: { speed: 2, skipIntro: 0, skipOutro: 0, volumeBoost: false }
            })
          )
          yield* eventually(now, (n) => n?.speed === 2)
          expect(fake.rates.at(-1)).toBe(2)
        })
      )
  )

  it.live("skips the outro: the last seconds end the Episode and the next one plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(
          change({
            _tag: "SetPlaybackSettings",
            settings: { speed: 1, skipIntro: 0, skipOutro: 20, volumeBoost: false }
          })
        )
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        fake.position(41, 60)
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing)
        expect((yield* state).episodeStates.e1?.played).not.toBeNull()
      })
    )
  )

  it.live("a sleep timer for the end of the Episode stops before the next one", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* playback.setSleep({ _tag: "EndOfEpisode" })
        fake.ended()
        const next = yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* Effect.sleep("50 millis")
        expect((yield* now)?.playing).toBe(false)
        expect(next?.sleep).toBeNull()
      })
    )
  )

  it.live("a sleep timer in minutes pauses when it runs out", () =>
    withDevice(() =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* playback.setSleep({ _tag: "Minutes", minutes: 0.002 })
        expect((yield* now)?.sleep?._tag).toBe("At")
        const paused = yield* eventually(now, (n) => n?.playing === false)
        expect(paused?.sleep).toBeNull()
      })
    )
  )

  it.live(
    "ignores prior track Position and Ended ticks during optimistic switch while new metadata loads",
    () =>
      Effect.gen(function* () {
        const { fake, layer, release: releaseB, started: bLookupStarted } = yield* delayedMetadata()
        yield* Effect.gen(function* () {
          yield* arrive()
          seedEpisodeSummaries(
            new Map([
              [
                "e1",
                {
                  id: "e1",
                  title: "Episode e1",
                  podcast: "Deep Field",
                  duration: 60,
                  artworkUrl: null
                }
              ]
            ])
          )
          const engine = yield* TestData
          const playback = yield* Playback
          yield* engine.record(add("default", "e1"))
          yield* engine.record(add("default", "e2"))
          yield* engine.record(
            change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" })
          )
          yield* eventually(now, (n) => n?.episodeId === "e2" && n.title === "Episode e2")
          yield* playback.play
          yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing)

          // Start switching to e1 (B) while its playbackEpisode lookup is delayed.
          const switchFiber = yield* Effect.forkChild(playback.playEntry("default", "e1"))
          yield* Deferred.await(bLookupStarted)
          // Optimistic display metadata has already switched to e1 before e1's audio attaches.
          expect((yield* now)?.episodeId).toBe("e1")

          // Episode A (e2) emits a final near-end Position tick and Ended while B is still loading.
          fake.position(58, 60)
          fake.ended()
          yield* Effect.sleep("20 millis")

          // Release B's metadata lookup and let the switch complete.
          yield* Deferred.succeed(releaseB, undefined)
          yield* Fiber.join(switchFiber)
          yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)

          const s = yield* state
          expect(s.episodeStates.e1?.played).toBeUndefined()
          expect(entry(s, "default", "e1")).toBeDefined()
          expect((yield* now)?.position).toBe(0)
        }).pipe(Effect.provide(layer))
      })
  )

  it.live("a pick answers, for its Undo, before its audio is there", () =>
    Effect.gen(function* () {
      const { fake, layer, release } = yield* delayedMetadata()
      yield* Effect.gen(function* () {
        yield* arrive()
        const engine = yield* TestData
        const playback = yield* Playback
        yield* engine.record(add("default", "e1"))
        yield* engine.record(add("default", "e2"))
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" }))
        yield* eventually(now, (n) => n?.episodeId === "e2")
        const picked = yield* playback
          .pick({ playlistId: "default", episodeId: "e1" })
          .pipe(Effect.timeoutOption("2 seconds"))
        expect(picked._tag).toBe("Some")
        expect((yield* state).playlists[0]?.cursor).toBe("e1")
        expect(fake.loads.some((track) => track.url.includes("e1"))).toBe(false)
        yield* Deferred.succeed(release, undefined)
        yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
      }).pipe(Effect.provide(layer))
    })
  )

  const settled = Effect.sleep("30 millis")
  const heard = (command: number, seconds: number) =>
    PlayerEvent.State({ command, seconds, duration: 600, playing: true })

  it.live("ignores what the player said before a seek, also after a later seek landed", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        fake.position(30, 600)
        yield* eventually(now, (n) => n?.position === 30)
        const before = fake.audio.command
        yield* playback.seek(200)
        expect((yield* now)?.position).toBe(200)
        fake.emit(heard(before, 30.25))
        yield* playback.seek(400)
        fake.emit(heard(before + 1, 200))
        yield* settled
        expect((yield* now)?.position).toBe(400)
        fake.position(400.5, 600)
        yield* eventually(now, (n) => n?.position === 400.5)
        fake.emit(heard(before, 31))
        fake.emit(PlayerEvent.Ended({ command: before }))
        yield* settled
        expect(yield* now).toMatchObject({ episodeId: "e2", position: 400.5, playing: true })
        expect(yield* recorded("FinishEntry")).toEqual([])
      })
    )
  )

  it.live("an end from before a seek plays on from there", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        fake.position(300, 600)
        yield* eventually(now, (n) => n?.position === 300)
        const before = fake.audio.command
        yield* playback.seek(100)
        fake.asked.length = 0
        fake.emit(PlayerEvent.Ended({ command: before }))
        yield* eventually(
          Effect.sync(() => fake.asked),
          (asked) => asked.length > 0
        )
        expect(fake.asked).toEqual([`play ${before + 2}`])
        expect(yield* now).toMatchObject({ episodeId: "e2", position: 100, playing: true })
      })
    )
  )

  it.live("stores Played once, and before it loads the next Entry", () => {
    const release = Deferred.makeUnsafe<void>()
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const engine = yield* TestData
          const playback = yield* Playback
          yield* engine.record(
            change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" })
          )
          yield* eventually(now, (n) => n?.episodeId === "e1")
          yield* playback.play
          const loads = fake.loads.length
          const { command } = fake.audio
          fake.ended()
          fake.emit(PlayerEvent.Ended({ command }))
          // An edit that has nothing to do with it must not load anything meanwhile.
          yield* engine.record(change({ _tag: "SetStar", episodeId: "e3", starred: true }))
          yield* settled
          expect(fake.loads).toHaveLength(loads)
          expect((yield* now)?.episodeId).toBe("e1")
          yield* Deferred.succeed(release, undefined)
          yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing)
          fake.emit(PlayerEvent.Ended({ command }))
          fake.emit(PlayerEvent.State({ command, seconds: 59, duration: 60, playing: true }))
          yield* settled
          expect(yield* now).toMatchObject({ episodeId: "e2", position: 20, playing: true })
          expect(yield* recorded("FinishEntry")).toEqual([
            {
              _tag: "FinishEntry",
              episodeId: "e1",
              playlistId: "default"
            }
          ])
          expect(fake.loads).toHaveLength(loads + 1)
        }),
      {
        record: (record) => (c) =>
          c._tag === "FinishEntry" ? Effect.andThen(Deferred.await(release), record(c)) : record(c)
      }
    )
  })

  it.live("seeking back from the end cancels the move to the next Entry", () => {
    const release = Deferred.makeUnsafe<void>()
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          fake.position(300, 600)
          fake.ended()
          yield* eventually(now, (n) => n?.playing === false)
          yield* playback.seek(10)
          yield* Deferred.succeed(release, undefined)
          yield* eventually(recorded("FinishEntry"), (changes) => changes.length === 1)
          yield* settled
          expect(yield* now).toMatchObject({ episodeId: "e2", position: 10 })
          expect(fake.loads).toHaveLength(1)
        }),
      {
        record: (record) => (c) =>
          c._tag === "FinishEntry" ? Effect.andThen(Deferred.await(release), record(c)) : record(c)
      }
    )
  })

  it.live("a report that is slow to store doesn't delay Pause, and keeps its place", () => {
    const release = Deferred.makeUnsafe<void>()
    let slow = false
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          fake.position(30, 600)
          yield* eventually(now, (n) => n?.position === 30)
          slow = true
          yield* playback.pause
          expect(fake.asked.at(-1)).toMatch(/^pause/)
          expect((yield* now)?.playing).toBe(false)
          yield* playback.seek(90)
          yield* settled
          const positions = Effect.map(recorded("ReportPosition"), (reports) =>
            reports.map((c) => c.position)
          )
          expect(yield* positions).toEqual([20])
          yield* Deferred.succeed(release, undefined)
          yield* eventually(positions, (stored) => stored.length === 3)
          expect(yield* positions).toEqual([20, 30, 90])
        }),
      {
        record: (record) => (c) =>
          slow && c._tag === "ReportPosition" && c.position === 30
            ? Effect.andThen(Deferred.await(release), record(c))
            : record(c)
      }
    )
  })

  it.live("a report that can't be stored doesn't stop the next ones", () =>
    withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.seek(30)
          yield* playback.seek(50)
          yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 50)
          expect(fake.seeks).toEqual([30, 50])
        }),
      {
        record: (record) => (c) =>
          c._tag === "ReportPosition" && c.position === 30 ? Effect.die("refused") : record(c)
      }
    )
  )

  it.live("carries out a command whose caller is interrupted for the next one", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        const caller = yield* Effect.forkChild(playback.playEntry("default", "e1"), {
          startImmediately: true
        })
        yield* Fiber.interrupt(caller)
        yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
        expect(fake.loads).toHaveLength(2)
      })
    )
  )

  for (const played of [false, true]) {
    it.live(
      `replaces the source ${played ? "after" : "before"} Played without losing its place`,
      () =>
        withDevice((fake) =>
          Effect.gen(function* () {
            const library = yield* TestData
            const playback = yield* Playback
            yield* eventually(now, (n) => n?.episodeId === "e2")
            yield* playback.play
            const seconds = played ? 580 : 100
            fake.position(seconds, 600)
            yield* eventually(now, (n) => n?.position === seconds)
            yield* eventually(recorded("FinishEntry"), (c) => c.length === (played ? 1 : 0))
            yield* playback.setSpeed(2)
            yield* playback.setSleep({ _tag: "EndOfEpisode" })
            const { command } = fake.audio
            library.setEpisode("e2", { audioUrl: "https://cdn.test/new.mp3" })
            yield* Reactivity.invalidate(chaptersFound("e2"))
            yield* eventually(
              Effect.sync(() => fake.loads.length),
              (n) => n === 2
            )
            expect(fake.loads.at(-1)).toMatchObject({
              url: "https://cdn.test/new.mp3",
              startAt: seconds
            })
            expect(fake.asked.slice(-2).map((a) => a.split(" ")[0])).toEqual(["load", "play"])
            if (!played) fake.emit(heard(command, 5))
            yield* settled
            expect(yield* now).toMatchObject({
              position: seconds,
              playing: true,
              speed: 2,
              sleep: { _tag: "EndOfEpisode" }
            })
            fake.position(599, 600)
            fake.ended()
            yield* eventually(now, (n) => n === null || n.episodeId !== "e2")
            expect(yield* recorded("FinishEntry")).toHaveLength(1)
          })
        )
    )
  }

  it.live("stays playing through a stall and counts only what was heard", () => {
    const start = new Date()
    start.setDate(start.getDate() + 1)
    let at = start.setHours(12, 0, 0, 0)
    return Effect.gen(function* () {
      const real = yield* Clock.Clock
      yield* withDevice((fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* settled
          at += 2000
          fake.position(23, 600)
          yield* settled
          fake.emit(PlayerEvent.Buffering({ command: fake.audio.command }))
          yield* settled
          expect(yield* now).toMatchObject({ playing: true, position: 23, error: null })
          at += 20_000
          fake.position(23, 600)
          yield* settled
          at += 1000
          fake.position(24.5, 600)
          yield* settled
          yield* playback.pause
          const log = yield* eventually(state, (s) =>
            Object.values(s.listeningLog ?? {}).some((day) => day.s === 3)
          )
          expect(entry(log, "default", "e2")?.position).toBe(24.5)
        })
      ).pipe(
        Effect.provideService(
          Clock.Clock,
          playbackClock(real, () => at)
        )
      )
    })
  })

  it.live("a sleep timer for the end of a Chapter follows a seek", () => {
    const server = chapterLookups([["One", "Two", "Three"]])
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(now, (n) => n?.chapters.length === 3)
          fake.position(30, 600)
          yield* eventually(now, (n) => n?.position === 30)
          yield* playback.setSleep({ _tag: "EndOfChapter" })
          expect((yield* now)?.sleep).toEqual({ _tag: "EndOfChapter", at: 95 })
          yield* playback.seek(120)
          expect((yield* now)?.sleep).toEqual({ _tag: "EndOfChapter", at: 190 })
          fake.position(190.1, 600)
          yield* eventually(now, (n) => n?.playing === false)
          expect((yield* now)?.sleep).toBeNull()
          expect(fake.asked.at(-1)).toMatch(/^pause/)
        }),
      { chapters: server.chapters }
    )
  })

  it("splits listening at this Device's midnight", () => {
    const at = new Date(2026, 5, 2, 0, 0, 4).getTime()
    expect(listenedDays(at, 10, "s")).toEqual([
      { day: "2026-06-01", subscriptionId: "s", seconds: 6 },
      { day: "2026-06-02", subscriptionId: "s", seconds: 4 }
    ])
    expect(listenedDays(at, 3, "s")).toEqual([
      { day: "2026-06-02", subscriptionId: "s", seconds: 3 }
    ])
    expect(listenedDays(at, 0, "s")).toEqual([])
  })

  it.live("without core.wasm only playing fails, and playing again fetches it", () => {
    let online = false
    return withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          const loaded = yield* eventually(now, (n) => n?.title === "Episode e2")
          expect(loaded?.error).toBeNull()
          yield* playback.play
          yield* eventually(now, (n) => n !== null && n.error !== null)
          expect(fake.loads).toEqual([])
          online = true
          yield* playback.retry
          yield* eventually(now, (n) => n?.playing === true && n.error === null)
          expect(fake.loads).toHaveLength(1)
        }),
      { core: () => (online ? initCoreWasm() : Promise.reject(new Error("offline"))) }
    )
  })
})

// The same with a real <audio> element, playing generated audio.
describe("Playback of real audio", () => {
  const withAudio = <A, E>(
    seconds: number,
    test: Effect.Effect<A, E, Playback | TestData | Reactivity.Reactivity>
  ) => {
    const urls = [silentWav(seconds), silentWav(seconds)]
    return Effect.gen(function* () {
      const player = yield* Player
      return yield* withDevice(
        () =>
          Effect.gen(function* () {
            const engine = yield* TestData
            const library = yield* TestData
            yield* eventually(now, (n) => n?.episodeId === "e2")
            // Only the very end counts as finished: these Episodes are short.
            library.setSubscriptions({ playedThreshold: Units.Seconds.make(0) })
            yield* engine.record(
              change({
                _tag: "ReportPosition",
                playlistId: "default",
                episodeId: "e2",
                position: 0,
                listenedAt: Date.now() + 1000
              })
            )
            // Let the paused player adopt the fixture's zero Position before changing
            // effects or asking it to play another Entry.
            yield* eventually(now, (n) => n?.episodeId === "e2" && n.position === 0 && !n.playing)
            return yield* test
          }),
        {
          player,
          episodes: episodes.map((e, i) => ({ ...e, duration: null, audioUrl: urls[i] ?? "" }))
        }
      )
    }).pipe(
      Effect.provide(Player.layerWeb),
      Effect.ensuring(Effect.sync(() => urls.forEach((url) => URL.revokeObjectURL(url))))
    )
  }
  const effects = (settings: object) =>
    Effect.gen(function* () {
      const engine = yield* TestData
      yield* engine.record(change({ _tag: "SetAudioSettings", subscriptionId: null, settings }))
    })

  it.live("seeks, ends once and goes on to the next Entry", () =>
    withAudio(
      6,
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* playback.playEntry("default", "e1")
        yield* eventually(now, (n) => (n?.position ?? 0) > 0.3, 600)
        yield* playback.seek(5)
        const seen: number[] = []
        yield* eventually(
          Effect.map(now, (n) => {
            if (n?.episodeId === "e1") seen.push(n.position)
            return n
          }),
          (n) => n?.episodeId === "e2" && n.playing && n.position > 0.1,
          1000
        )
        expect(Math.min(...seen)).toBeGreaterThanOrEqual(5)
        expect((yield* recorded("FinishEntry")).map((c) => c.episodeId)).toEqual(["e1"])
        expect((yield* now)?.position).toBeLessThan(3)
      })
    )
  )

  it.live("trims silence without counting the time it saved as listened", () =>
    withAudio(
      30,
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* effects({ trimSilence: "balanced" })
        const start = performance.now()
        yield* playback.playEntry("default", "e1")
        yield* eventually(now, (n) => (n?.trimmed ?? 0) > 1, 1500)
        yield* playback.pause
        const wall = (performance.now() - start) / 1000
        const position = (yield* now)?.position ?? 0
        const log = yield* eventually(state, (s) => s.listeningLog !== undefined)
        const listened = Object.values(log.listeningLog ?? {}).reduce(
          (sum, day) => sum + (day.s ?? 0),
          0
        )
        expect(listened).toBeGreaterThan(0)
        expect(listened).toBeLessThanOrEqual(wall)
        // At 1.5x the Episode has moved further than that listening alone explains.
        expect(position / 1.5).toBeGreaterThan(listened + 0.5)
      })
    )
  )

  for (const missing of ["this browser lacks", "that doesn't load"] as const) {
    it.live(`plays on, dry, past a worklet ${missing}`, () => {
      const addModule = vi.spyOn(AudioWorklet.prototype, "addModule")
      if (missing === "this browser lacks") vi.stubGlobal("AudioWorkletNode", undefined)
      else addModule.mockRejectedValue(new Error("blocked"))
      return withAudio(
        2,
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* effects({ trimSilence: "balanced", normalizeVolume: true })
          yield* playback.playEntry("default", "e1")
          yield* eventually(now, (n) => n?.note === "Playing without audio effects.", 600)
          yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing, 1000)
          expect((yield* recorded("FinishEntry")).map((c) => c.episodeId)).toEqual(["e1"])
        })
      ).pipe(
        Effect.ensuring(
          Effect.sync(() => {
            addModule.mockRestore()
            vi.unstubAllGlobals()
          })
        )
      )
    })
  }
})

// The rules are tested in `packages/core/src/domain/playing`, and with real servers in
// `e2e/playing.mjs`. This is what the player here does with them.
describe("Playing across Devices", () => {
  const nobody = {
    revision: 1,
    clock: 1_000_000,
    device: null,
    offer: null,
    recent: null,
    commands: 0
  }
  const item = {
    episodeId: "e2",
    playlistId: "default",
    position: 30,
    duration: 60,
    speed: 1,
    sleep: null as unknown
  }
  const device = (here: boolean, more: Record<string, unknown> = {}) => ({
    id: here ? "me" : "pixel",
    name: here ? "Browser" : "Pixel",
    kind: here ? "web" : "android",
    here,
    takeover: here ? 6 : 5,
    press: here ? 106 : 105,
    state: "playing",
    reachable: true,
    item,
    itemAgoMillis: 0,
    heardAgoMillis: 0,
    problem: null,
    handled: [],
    ...more
  })
  let revision = 1
  const status = (shown: unknown, more: Record<string, unknown> = {}) =>
    ({ ...nobody, revision: ++revision, device: shown, ...more }) as never

  /** A server that this Device is connected to. `asked` is what it was sent. */
  const withServer = (
    test: (
      fake: Effect.Success<typeof makeFakePlayer>,
      server: {
        /** This Device plays now. */
        readonly plays: (device: unknown) => void
        /** Another Device presses this for the Episode here. */
        readonly press: (button: unknown) => void
        readonly asked: Array<Record<string, unknown>>
      }
    ) => Effect.Effect<void, unknown, Playback | TestData | Reactivity.Reactivity>,
    options: {
      readonly first?: unknown
      readonly prepared?: boolean
      readonly refuse?: { now: boolean }
      /** The other Device takes long to do what it is asked. */
      readonly slow?: boolean
      /** The answer to a takeover comes after this. */
      readonly late?: Promise<void>
    } = {}
  ) =>
    Effect.gen(function* () {
      const asked: Array<Record<string, unknown>> = []
      const pressed: Array<unknown> = []
      const { fetch } = globalThis
      let current: unknown = options.first ?? null
      vi.stubGlobal("fetch", async (url: string, init: RequestInit) => {
        if (url !== "/api/playing") return fetch(url, init)
        const request = JSON.parse(init.body as string) as Record<string, unknown>
        asked.push(request)
        if (request._tag === "Command" && options.slow) return new Promise(() => {})
        if (request._tag === "Take") {
          await options.late
          const state = request.playing ? "playing" : "paused"
          current = device(true, { item: request.item, state })
        }
        const claimed = request._tag === "Claim" ? pressed.splice(0) : []
        const answer = {
          Take: {
            _tag: "Taken",
            takeover: 6,
            item: request.continues ? { ...item, position: 33 } : request.item,
            exact: true,
            status: status(current)
          },
          Announce: { _tag: "Announced", status: status(current) },
          Yield: { _tag: "Yielded", status: status(current) },
          Command: { _tag: "Accepted", status: status(current) },
          Claim: { _tag: "Commands", commands: claimed, status: status(current) }
        }[request._tag as string]
        return Response.json(answer)
      })
      let link: PlayingLink | undefined
      const fake = yield* makeFakePlayer
      const player = {
        ...fake.player,
        prepare: (track: Track) =>
          Effect.suspend(() => {
            fake.asked.push(`prepare ${track.url} ${Math.floor(track.startAt)}`)
            return options.prepared === false
              ? Effect.fail(
                  new PlayError({ command: 0, message: "", reason: "media", seconds: null })
                )
              : Effect.void
          }),
        abandon: Effect.sync(() => void fake.asked.push("abandon"))
      }
      yield* withDevice(
        () =>
          Effect.gen(function* () {
            yield* eventually(now, (n) => n?.episodeId === "e2")
            // The sources and settings of what loads come just after its title.
            yield* eventually(
              Effect.sync(() => fake.loads.length),
              (loads) => loads === 1
            )
            yield* Effect.sleep("5 millis")
            link!.connected()
            link!.received(status(current))
            const plays = (next: unknown) => {
              current = next
              link!.received(status(next))
            }
            const press = (button: unknown) => {
              pressed.push({ id: `c${++revision}`, episodeId: "e2", button, agoMillis: 0 })
              link!.received(status(current, { commands: 1 }))
            }
            yield* test(fake, { plays, press, asked })
          }),
        {
          player: Player.of(player),
          ...(options.refuse ? { refuse: options.refuse } : {}),
          connectPlaying: (made) => {
            link = made
          }
        }
      )
    }).pipe(Effect.ensuring(Effect.sync(() => vi.unstubAllGlobals())))

  const view = Effect.gen(function* () {
    return yield* SubscriptionRef.get((yield* Playback).playing)
  })
  const choose = (choice: PlayingChoice) =>
    Effect.flatMap(Playback, (playback) => playback.choose(choice))
  const plays = (fake: Effect.Success<typeof makeFakePlayer>) =>
    fake.asked.filter((what) => what.startsWith("play")).length

  it.live("nothing plays elsewhere: Play starts before the press returns", () =>
    withServer((fake, server) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        Effect.runFork(playback.play)
        expect(plays(fake)).toBe(1)
        yield* eventually(
          Effect.sync(() => server.asked),
          (asked) => asked.some((a) => a._tag === "Take" && a.playing === true)
        )
        expect((yield* now)?.playing).toBe(true)
      })
    )
  )

  it.live.each([
    ["kept for the Back button", true, 2],
    ["closed", false, 1]
  ] as const)("a page that is %s says that it paused", ([, persisted, plays]) =>
    withServer((_, server) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* playback.play
        const last = Effect.sync(() => server.asked.at(-1))
        yield* eventually(last, (a) => a?._tag === "Take" || a?._tag === "Announce")
        yield* Effect.sleep("20 millis")
        window.dispatchEvent(new PageTransitionEvent("pagehide", { persisted }))
        yield* eventually(last, (a) => a?._tag === "Announce" && a.playing === false)
        // A page that comes back takes part again. One that doesn't says nothing after that.
        yield* Effect.sleep("20 millis")
        yield* playback.pause
        yield* playback.play
        yield* Effect.sleep("50 millis")
        expect(server.asked.filter((a) => a.playing === true)).toHaveLength(plays)
      })
    )
  )

  it.live("Play asks while another Device plays, and Move here goes on at its exact place", () =>
    withServer(
      (fake, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* playback.play
          expect((yield* view).question).toMatchObject({ name: "Pixel", sameEpisode: true })
          expect(plays(fake)).toBe(0)
          yield* choose("moveHere")
          yield* eventually(now, (n) => n?.playing === true)
          expect(fake.asked.find((what) => what.startsWith("prepare"))).toBe(
            "prepare https://cdn.test/e2.mp3 30"
          )
          expect(fake.audio.seconds).toBe(33)
          expect((yield* now)?.speed).toBe(1)
          // Moving is no pick, so nothing about the Playlist or the settings changes.
          expect((yield* state).playbackSettings.speed).toBe(1.5)
          expect(server.asked[0]).toMatchObject({ _tag: "Take", continues: true })
        }),
      { first: device(false) }
    )
  )

  it.live("an Episode that can't be played here leaves the other Device playing", () =>
    withServer(
      (fake, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* choose("moveHere")
          const told = yield* eventually(SubscriptionRef.get(playback.told), (t) => t !== null)
          expect(told?.message).toEqual({ _tag: "CannotPlayHere" })
          expect(plays(fake)).toBe(0)
          expect(server.asked).toEqual([])
        }),
      { first: device(false), prepared: false }
    )
  )

  it.live("a pick is recorded only once it plays here", () =>
    withServer(
      (fake, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          const picked = yield* Effect.forkChild(
            playback.pick({ playlistId: "default", episodeId: "e1" }),
            { startImmediately: true }
          )
          yield* eventually(view, (v) => v.question !== null)
          expect((yield* state).playlists[0]?.cursor).toBe("e2")
          yield* choose("playThere")
          expect(yield* Fiber.join(picked)).toBeNull()
          expect(plays(fake)).toBe(0)
          expect((yield* state).playlists[0]?.cursor).toBe("e2")
          yield* eventually(
            Effect.sync(() => server.asked),
            (asked) => asked.length > 0
          )
          expect(server.asked[0]).toMatchObject({
            _tag: "Command",
            button: { _tag: "PlayEntry", item: { episodeId: "e1" } }
          })
          yield* choose("releaseControl")
          const again = yield* Effect.forkChild(
            playback.pick({ playlistId: "default", episodeId: "e1" }),
            { startImmediately: true }
          )
          yield* eventually(view, (v) => v.question !== null)
          yield* choose("playHere")
          expect(yield* Fiber.join(again)).not.toBeNull()
          yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
          expect((yield* state).playlists[0]?.cursor).toBe("e1")
        }),
      { first: device(false) }
    )
  )

  it.live("while controlling, buttons and media keys work the other Device", () =>
    withServer(
      (fake, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* choose("control")
          yield* eventually(
            Effect.sync(() => fake.described.at(-1)),
            (info) => info?.podcast === "On Pixel"
          )
          yield* playback.toggle
          // It hasn't said that it paused, but the button shows it, and the key goes by that.
          expect((yield* view).bar).toMatchObject({ playing: false, waiting: true })
          fake.press("play")
          yield* eventually(view, ({ bar }) => bar._tag === "PlayingOn" && bar.playing)
          yield* playback.setSpeed(2)
          const buttons = yield* eventually(
            Effect.sync(() =>
              server.asked.filter((a) => a._tag === "Command").map((a) => a.button)
            ),
            (sent) => sent.length >= 3
          )
          expect(buttons).toEqual([
            { _tag: "Pause" },
            { _tag: "Play" },
            { _tag: "SetSpeed", speed: 2 }
          ])
          expect(plays(fake)).toBe(0)
          expect((yield* state).playbackSettings.speed).toBe(1.5)
          yield* choose("releaseControl")
          yield* eventually(
            Effect.sync(() => fake.described.at(-1)),
            (info) => info?.podcast === "Deep Field"
          )
        }),
      { first: device(false) }
    )
  )

  it.live("a quick second press shows at once, before the other Device answers", () =>
    withServer(
      () =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* choose("control")
          yield* playback.toggle
          expect((yield* view).bar).toMatchObject({ playing: false, waiting: true })
          yield* playback.toggle
          expect((yield* view).bar).toMatchObject({ playing: true, waiting: true })
        }),
      { first: device(false), slow: true }
    )
  )

  it.live("a speed from another Device is saved for what this Episode goes by", () =>
    withServer((_fake, server) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        // The server has heard that it plays here.
        yield* eventually(
          Effect.sync(() => server.asked.map((a) => a._tag)),
          (asked) => asked.includes("Take")
        )
        yield* Effect.sleep("20 millis")
        server.press({ _tag: "SetSpeed", speed: 2 })
        yield* eventually(now, (n) => n?.speed === 2)
        yield* eventually(state, (s) => s.playbackSettings.speed === 2)
        expect((yield* now)?.ownSpeed).toBeNull()
        yield* playback.setSpeed(1.25, "podcast")
        server.press({ _tag: "SetSpeed", speed: 1.75 })
        yield* eventually(now, (n) => n?.ownSpeed === 1.75 && n.speed === 1.75)
        expect((yield* state).playbackSettings.speed).toBe(2)
      })
    )
  )

  it.live("a podcast speed saved on another Device counts for the loaded Episode", () =>
    withServer((fake, server) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* playback.play
        yield* eventually(
          Effect.sync(() => server.asked.map((a) => a._tag)),
          (asked) => asked.includes("Take")
        )
        yield* Effect.sleep("20 millis")
        const library = yield* TestData
        // As it comes with the catalogue.
        const saved = (settings: PlaybackSettings.PlaybackSettingsOverride) =>
          Effect.gen(function* () {
            library.setSubscriptions({ playbackSettings: settings })
            yield* Reactivity.invalidate([catalogueKey])
          })
        yield* saved({ speed: 1.25 })
        yield* eventually(now, (n) => n?.speed === 1.25 && n.ownSpeed === 1.25)
        expect(fake.rates.at(-1)).toBe(1.25)
        // So a later speed is for this podcast, and not for all.
        server.press({ _tag: "SetSpeed", speed: 2 })
        yield* eventually(now, (n) => n?.speed === 2 && n.ownSpeed === 2)
        expect((yield* state).playbackSettings.speed).toBe(1.5)
        // The catalogue still has the older one until the server has heard of this.
        yield* saved({ speed: 1.25 })
        yield* Effect.sleep("50 millis")
        expect(yield* now).toMatchObject({ speed: 2, ownSpeed: 2 })
        yield* saved({ speed: 2 })
        yield* Effect.sleep("20 millis")
        yield* saved({})
        yield* eventually(now, (n) => n?.speed === 1.5 && n.ownSpeed === null)
        // It went on playing all the while.
        expect(plays(fake)).toBe(1)
        expect(fake.loads).toHaveLength(1)
      })
    )
  )

  it.live("a pick that can't be saved plays nothing, says so, and nobody sees it play", () => {
    const refuse = { now: false }
    return withServer(
      (fake, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          refuse.now = true
          expect(yield* playback.pick({ playlistId: "default", episodeId: "e1" })).toBeNull()
          expect((yield* SubscriptionRef.get(playback.told))?.message).toEqual({ _tag: "NotSaved" })
          const last = Effect.sync(() => server.asked.at(-1))
          yield* eventually(last, (a) => a?._tag === "Announce" && a.playing === false)
          expect(plays(fake)).toBe(0)
          expect(yield* now).toMatchObject({ episodeId: "e2", playing: false })

          // What plays goes on, and the others know.
          yield* playback.play
          yield* eventually(last, (a) => a?.playing === true)
          yield* playback.playEntry("default", "e1")
          yield* Effect.sleep("50 millis")
          expect(yield* now).toMatchObject({ episodeId: "e2", playing: true })
          yield* eventually(last, (a) => a?.playing === true)
          expect(server.asked.at(-1)).toMatchObject({ item: { episodeId: "e2" } })
        }),
      { refuse }
    )
  })

  it.live("a media key without a question moves playback here", () =>
    withServer(
      (fake) =>
        Effect.gen(function* () {
          fake.press("play")
          yield* eventually(now, (n) => n?.playing === true)
          expect((yield* view).question).toBeNull()
          expect(fake.audio.seconds).toBe(33)
        }),
      { first: device(false) }
    )
  )

  it.live("two Rewinds while another Device plays each go on once it has stopped", () =>
    withServer(
      (_, server) =>
        Effect.gen(function* () {
          const { beforeRewind } = yield* Playback
          expect(yield* beforeRewind("another")).toBe(true)
          expect(server.asked).toEqual([])
          const both = [beforeRewind("default"), beforeRewind("default")]
          expect(yield* Effect.all(both, { concurrency: "unbounded" })).toEqual([true, true])
          expect(server.asked.filter((a) => a._tag === "Take")).toHaveLength(1)
        }),
      { first: device(false) }
    )
  )

  it.live("a Rewind that slept for over 5 seconds is dropped, and says so", () => {
    let answer = () => {}
    const late = new Promise<void>((resolve) => {
      answer = resolve
    })
    return withServer(
      (_, server) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          const rewound = yield* Effect.forkChild(playback.beforeRewind("default"))
          yield* eventually(
            Effect.sync(() => server.asked),
            (asked) => asked.some((a) => a._tag === "Take")
          )
          const now = performance.now.bind(performance)
          vi.spyOn(performance, "now").mockImplementation(() => now() + 6_000)
          answer()
          expect(yield* Fiber.join(rewound)).toBe(false)
          const told = yield* eventually(SubscriptionRef.get(playback.told), (t) => t !== null)
          expect(told?.message).toEqual({ _tag: "NoAnswer", name: "Pixel" })
          // The next one has nothing to do with it.
          expect(yield* playback.beforeRewind("default")).toBe(true)
        }).pipe(Effect.ensuring(Effect.sync(() => vi.restoreAllMocks()))),
      { first: device(false), late }
    )
  })

  it.live("another Device takes over: pause, report the exact place, sleep timer off", () =>
    withServer((fake, server) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* playback.play
        yield* playback.setSleep({ _tag: "EndOfEpisode" })
        fake.position(25, 60)
        yield* eventually(now, (n) => n?.position === 25)
        yield* eventually(
          Effect.sync(() => server.asked),
          (asked) => asked.some((a) => a._tag === "Take")
        )
        yield* Effect.sleep("20 millis")
        server.plays(device(false, { takeover: 7 }))
        yield* eventually(now, (n) => n?.playing === false)
        expect((yield* now)?.sleep).toBeNull()
        const sent = yield* eventually(
          Effect.sync(() => server.asked.find((a) => a._tag === "Yield")),
          (found) => found !== undefined
        )
        expect(sent).toMatchObject({
          item: { episodeId: "e2", position: 25, sleep: { _tag: "EpisodeEnd" } }
        })
        yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 25)
      })
    )
  )

  it.live("without a server that knows it, everything is as before", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        expect((yield* view).available).toBe(false)
        expect((yield* now)?.playing).toBe(true)
        expect(plays(fake)).toBe(1)
      })
    )
  )
})
