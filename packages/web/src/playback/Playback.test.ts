import { describe, expect, it } from "@effect/vitest"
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
import { SqlClient } from "effect/sql"
import listeningContract from "../../../domain/protocol/listening.json"
import playbackContract from "../../../domain/protocol/playback-sessions.json"
import { chaptersFound, DataLayer, storedChaptersKey } from "../data/DataLayer.ts"
import { LocalDataLayer } from "../data/LocalDataLayer.ts"
import * as LocalDb from "../platform/LocalDb.ts"
import {
  Player,
  PlayerEvent,
  type RemoteCommand,
  type Track,
  type TrackInfo
} from "../platform/Player.ts"
import { upsertEpisodes, upsertSubscriptions } from "../sync/Catalogue.ts"
import { catalogueKey, SyncEngine } from "../sync/SyncEngine.ts"
import { Offline, Transport } from "../sync/Transport.ts"
import { Playback, seedEpisodeSummaries } from "./Playback.ts"

const defaults = new PlaybackSettings.PlaybackSettings({
  speed: 1.5,
  skipIntro: Units.Seconds.make(0),
  skipOutro: Units.Seconds.make(0),
  volumeBoost: false
})

const offline = Transport.of({
  registerDevice: () => Effect.fail(new Offline("offline")),
  push: () => Effect.fail(new Offline("offline")),
  pull: () => Effect.fail(new Offline("offline")),
  catalogue: () => Effect.fail(new Offline("offline")),
  chapters: () => Effect.fail(new Offline("offline"))
})

/** A Player that records what it is asked to do; the test plays the audio element's part. */
const makeFakePlayer = Effect.gen(function* () {
  const events = yield* Queue.unbounded<PlayerEvent>()
  const remote = yield* Queue.unbounded<RemoteCommand>()
  const loads: Array<Track> = []
  const seeks: Array<number> = []
  const rates: Array<number> = []
  const described: Array<TrackInfo> = []
  const boosts: Array<boolean> = []
  const emit = (event: PlayerEvent) => Queue.offerUnsafe(events, event)
  const player = Player.of({
    load: (track) => Effect.sync(() => void loads.push(track)),
    describe: (info) => Effect.sync(() => void described.push(info)),
    play: Effect.sync(() => void emit(PlayerEvent.Playing())),
    pause: Effect.sync(() => void emit(PlayerEvent.Paused())),
    seek: (seconds) => Effect.sync(() => void seeks.push(seconds)),
    setRate: (rate) => Effect.sync(() => void rates.push(rate)),
    setVolumeBoost: (on) => Effect.sync(() => void boosts.push(on)),
    events: Stream.fromQueue(events),
    remote: Stream.fromQueue(remote)
  })
  return {
    player,
    loads,
    seeks,
    rates,
    described,
    boosts,
    emit,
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
const eventually = <A, E, R>(read: Effect.Effect<A, E, R>, check: (a: A) => boolean) =>
  Effect.gen(function* () {
    for (let i = 0; i < 200; i++) {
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
  ) => Effect.Effect<A, E, Playback | SyncEngine | SqlClient.SqlClient | Reactivity.Reactivity>,
  options: {
    readonly catalogue?: boolean
    readonly reportEveryMillis?: number
    readonly transport?: typeof offline
  } = {}
) =>
  Effect.gen(function* () {
    const fake = yield* makeFakePlayer
    const layer = Playback.layer({
      audioUrl: (id) => `/audio/${id}`,
      reportEveryMillis: options.reportEveryMillis ?? 0
    }).pipe(
      Layer.provideMerge(LocalDataLayer),
      Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
      Layer.provideMerge(LocalDb.layerMemory),
      Layer.provideMerge(Reactivity.layer),
      Layer.provide(Layer.succeed(Player, fake.player)),
      Layer.provide(Layer.succeed(Transport, options.transport ?? offline))
    )
    return yield* Effect.gen(function* () {
      if (options.catalogue ?? true) {
        yield* upsertSubscriptions([subscription])
        yield* upsertEpisodes(episodes)
      }
      const engine = yield* SyncEngine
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
  return yield* SubscriptionRef.get((yield* SyncEngine).state)
})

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
        yield* withDevice(
          (fake) =>
            Effect.gen(function* () {
              const engine = yield* SyncEngine
              const playback = yield* Playback
              const sql = yield* SqlClient.SqlClient
              yield* eventually(now, (n) => n?.episodeId === "e2")
              for (const step of session.steps) {
                const [before] = yield* sql<{ seq: number }>`SELECT MAX(seq) AS seq FROM outbox`
                at = base + step.at
                switch (step.action) {
                  case "play":
                    yield* playback.play
                    break
                  case "position":
                    fake.emit(
                      PlayerEvent.Position({
                        seconds: Schema.decodeUnknownSync(Schema.Number)(step.position),
                        duration: playbackContract.initial.duration
                      })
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
                    window.dispatchEvent(new Event("pagehide"))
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
                    fake.emit(PlayerEvent.Ended())
                    break
                  default:
                    throw new Error(step.action)
                }
                yield* Effect.sleep("15 millis")
                const ops = yield* sql<{
                  operation: string
                }>`SELECT operation FROM outbox WHERE seq > ${before?.seq ?? 0} ORDER BY seq`
                expect(
                  ops
                    .map((row) => JSON.parse(row.operation).change._tag)
                    .filter((tag) =>
                      ["ReportPosition", "RecordListening", "MarkPlayed"].includes(tag)
                    ),
                  step.action
                ).toEqual(step.reports)
                if (step.action === "ended") {
                  expect((yield* now)?.episodeId).toBe("e1")
                  expect((yield* now)?.playing).toBe(session.endAction === "advance")
                } else if (step.action === "cursor" || step.reports.includes("MarkPlayed")) {
                  expect((yield* now)?.episodeId).toBe("e2")
                }
              }
            }),
          { reportEveryMillis: playbackContract.reportEveryMillis }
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
            const engine = yield* SyncEngine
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
                  fake.emit(
                    PlayerEvent.Position({ seconds: step.position, duration: step.duration })
                  )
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
                  fake.emit(PlayerEvent.Discontinuity())
                  break
                default:
                  throw new Error(`Unknown lifecycle action: ${step.action}`)
              }
              // Let the event/report fiber finish before advancing the controlled clock.
              yield* Effect.sleep("10 millis")
              const current = yield* state
              const seconds = Object.values(current.listeningLog ?? {}).reduce(
                (sum, amounts) => sum + (amounts[session.initial.subscriptionId] ?? 0),
                0
              )
              expect(seconds, `${session.name}: ${step.action} at ${step.at}`).toBe(
                step.expectedSeconds
              )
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

  it.live("logs forward listening but excludes seeks and paused time", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* Effect.sleep("120 millis")
        fake.emit(PlayerEvent.Position({ seconds: 20.18, duration: 60 }))
        const seconds = (s: State.State) =>
          Object.values(s.listeningLog ?? {})
            .flatMap(Object.values)
            .reduce((a, b) => a + b, 0)
        const logged = seconds(yield* eventually(state, (s) => seconds(s) > 0))
        expect(logged).toBeLessThanOrEqual(0.12)
        yield* playback.seek(5)
        fake.emit(PlayerEvent.Position({ seconds: 5, duration: 60 }))
        yield* eventually(now, (n) => n?.position === 5)
        yield* playback.pause
        yield* eventually(now, (n) => n?.playing === false)
        fake.emit(PlayerEvent.Position({ seconds: 6, duration: 60 }))
        yield* eventually(now, (n) => n?.position === 6)
        expect(seconds(yield* state)).toBe(logged)
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        fake.emit(PlayerEvent.Discontinuity())
        fake.emit(PlayerEvent.Position({ seconds: 25, duration: 60 }))
        yield* eventually(now, (n) => n?.position === 25)
        expect(seconds(yield* state)).toBe(logged)
      })
    )
  )

  it.live("logs audio after the Played threshold without moving a reset Entry", () =>
    withDevice(
      (fake) =>
        Effect.gen(function* () {
          const engine = yield* SyncEngine
          const playback = yield* Playback
          yield* engine.record(
            change({ _tag: "SetClearOnPlayed", playlistId: "default", clearOnPlayed: false })
          )
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(now, (n) => n?.playing === true)
          yield* Effect.sleep("120 millis")
          fake.emit(PlayerEvent.Position({ seconds: 20.18, duration: 31 }))
          yield* eventually(state, (s) => s.episodeStates.e2?.played !== undefined)
          const total = (s: State.State) =>
            Object.values(s.listeningLog ?? {})
              .flatMap(Object.values)
              .reduce((a, b) => a + b, 0)
          const before = total(yield* state)
          yield* Effect.sleep("120 millis")
          fake.emit(PlayerEvent.Position({ seconds: 20.36, duration: 31 }))
          yield* eventually(now, (n) => n?.position === 20.36)
          // The final, unfinished reporting interval must flush even on the last Entry.
          fake.emit(PlayerEvent.Ended())
          const after = yield* eventually(state, (s) => total(s) > before)
          expect(entry(after, "default", "e2")?.position).toBe(0)
          expect(total(after)).toBeGreaterThan(before)
        }),
      { reportEveryMillis: 15_000 }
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
          yield* upsertSubscriptions([subscription])
          yield* upsertEpisodes(episodes)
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
        fake.emit(PlayerEvent.Position({ seconds: 31, duration: 600 }))
        yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 31)
        fake.emit(PlayerEvent.Position({ seconds: 37.5, duration: 600 }))
        yield* playback.pause
        const paused = yield* eventually(now, (n) => n?.playing === false)
        expect(paused?.position).toBe(37.5)
        yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 37.5)
      })
    )
  )

  it.live("Play from here makes the Playlist active, moves its Cursor and plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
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
        fake.emit(PlayerEvent.Failed({ message: "MEDIA_ELEMENT_ERROR: Format error" }))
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

  it.live("reports the Position when the page goes away", () =>
    withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(now, (n) => n?.playing === true)
          // Not yet time for a periodic report.
          fake.emit(PlayerEvent.Position({ seconds: 24.5, duration: 600 }))
          yield* eventually(now, (n) => n?.position === 24.5)
          window.dispatchEvent(new PageTransitionEvent("pagehide"))
          yield* eventually(state, (s) => entry(s, "default", "e2")?.position === 24.5)
        }),
      { reportEveryMillis: 60_000 }
    )
  )

  const chapterLookups = (answers: Array<"offline" | ReadonlyArray<string>>) => {
    const asked: Array<string> = []
    const transport = Transport.of({
      ...offline,
      chapters: (id) =>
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
    })
    return { asked, transport }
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
      { transport: server.transport }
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
      { transport: server.transport }
    )
  })

  it.live("refreshes an open Episode pane once playback has found its Chapters", () => {
    const server = chapterLookups([["Cold open"]])
    return withDevice(
      () =>
        Effect.gen(function* () {
          const playback = yield* Playback
          const reactivity = yield* Reactivity.Reactivity
          let refreshed = 0
          reactivity.registerUnsafe([storedChaptersKey("e2")], () => refreshed++)
          yield* eventually(now, (n) => n?.episodeId === "e2")
          yield* playback.play
          yield* eventually(
            Effect.sync(() => refreshed),
            (n) => n > 0
          )
        }),
      { transport: server.transport }
    )
  })

  it.live("shows Chapters stored for the loaded Episode when its download lands", () =>
    withDevice(() =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const reactivity = yield* Reactivity.Reactivity
        yield* eventually(now, (n) => n?.episodeId === "e2")
        // What the download watcher does when e2's file holds Chapters.
        yield* sql`UPDATE episode SET chapters = ${JSON.stringify([
          { start: 0, title: "From the file", artwork: null, url: null }
        ])} WHERE id = 'e2'`
        yield* reactivity.invalidate(chaptersFound("e2"))
        const loaded = yield* eventually(now, (n) => (n?.chapters.length ?? 0) > 0)
        expect(loaded?.chapters.map((c) => c.title)).toEqual(["From the file"])
      })
    )
  )

  it.live("moves a paused player to a later listen from another Device", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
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
        const engine = yield* SyncEngine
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
        const engine = yield* SyncEngine
        const playback = yield* Playback
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        // Within 30 s of the end counts as finishing: Played, and Clear on Played removes it.
        fake.emit(PlayerEvent.Position({ seconds: 45, duration: 60 }))
        const s = yield* eventually(state, (s) => s.episodeStates.e1?.played != null)
        expect(s.episodeStates.e1?.played?.source).toEqual({
          _tag: "Playback",
          playlistId: "default"
        })
        expect(s.playlists[0]?.entries.map((e) => e.episodeId)).toEqual(["e2"])
        expect(s.playlists[0]?.history.map((h) => h.episodeId)).toEqual(["e1"])
        // The rest of the Episode still plays, then the next Entry starts at its Position.
        expect((yield* now)?.episodeId).toBe("e1")
        fake.emit(PlayerEvent.Position({ seconds: 55, duration: 60 }))
        fake.emit(PlayerEvent.Ended())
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
        fake.emit(PlayerEvent.Ended())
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
        const engine = yield* SyncEngine
        const playback = yield* Playback
        yield* engine.record(
          change({ _tag: "CreatePlaylist", playlistId: "keep", name: "Keep", clearOnPlayed: false })
        )
        yield* engine.record(add("keep", "e1"))
        yield* engine.record(add("keep", "e3"))
        yield* playback.playEntry("keep", "e1")
        yield* eventually(now, (n) => n?.episodeId === "e1" && n.playing)
        fake.emit(PlayerEvent.Position({ seconds: 50, duration: 60 }))
        fake.emit(PlayerEvent.Position({ seconds: 58, duration: 60 }))
        yield* playback.pause
        yield* eventually(now, (n) => n?.playing === false)
        // Paused just short of the end: playing again finishes this Episode first.
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        expect((yield* now)?.episodeId).toBe("e1")
        fake.emit(PlayerEvent.Ended())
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

  it.live("skips the intro and plays at the podcast's own speed", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
        const playback = yield* Playback
        const sql = yield* SqlClient.SqlClient
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* engine.record(
          change({
            _tag: "SetPlaybackSettings",
            settings: { speed: 1.5, skipIntro: 30, skipOutro: 0, volumeBoost: false }
          })
        )
        yield* sql`UPDATE subscription SET playback_settings = '{"speed":2}' WHERE id = 's'`
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        const loaded = yield* eventually(now, (n) => n?.episodeId === "e1")
        expect(fake.loads.at(-1)?.startAt).toBe(30)
        expect(loaded?.speed).toBe(2)
        expect(fake.rates.at(-1)).toBe(2)
        // Changing speed while it plays leaves the podcast's own speed as it was.
        yield* playback.setSpeed(1.25)
        expect(fake.rates.at(-1)).toBe(1.25)
        const [row] = yield* sql<{ playback_settings: string }>`
          SELECT playback_settings FROM subscription WHERE id = 's'`
        expect(JSON.parse(row?.playback_settings ?? "{}")).toEqual({ speed: 2 })
        expect((yield* state).playbackSettings.speed).toBe(1.5)
      })
    )
  )

  it.live("a speed change lasts for this Episode only; the defaults stay", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
        const playback = yield* Playback
        yield* eventually(now, (n) => n?.episodeId === "e2")
        yield* playback.setSpeed(1.75)
        expect(fake.rates.at(-1)).toBe(1.75)
        expect((yield* now)?.speed).toBe(1.75)
        expect((yield* state).playbackSettings.speed).toBe(1.5)
        // The next Episode plays at the default again.
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        const next = yield* eventually(now, (n) => n?.episodeId === "e1")
        expect(next?.speed).toBe(1.5)
        expect(fake.rates.at(-1)).toBe(1.5)
      })
    )
  )

  it.live("skips the outro: the last seconds end the Episode and the next one plays", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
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
        fake.emit(PlayerEvent.Position({ seconds: 41, duration: 60 }))
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.playing)
        expect((yield* state).episodeStates.e1?.played).not.toBeNull()
      })
    )
  )

  it.live("a sleep timer for the end of the Episode stops before the next one", () =>
    withDevice((fake) =>
      Effect.gen(function* () {
        const engine = yield* SyncEngine
        const playback = yield* Playback
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e1" }))
        yield* eventually(now, (n) => n?.episodeId === "e1")
        yield* playback.play
        yield* eventually(now, (n) => n?.playing === true)
        yield* playback.setSleep({ _tag: "EndOfEpisode" })
        fake.emit(PlayerEvent.Ended())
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

  it.live("does not re-fetch already-loaded episode metadata on catalogueKey invalidation", () =>
    Effect.gen(function* () {
      const fake = yield* makeFakePlayer
      let reads = 0
      const baseLayer = LocalDataLayer.pipe(
        Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
        Layer.provideMerge(LocalDb.layerMemory),
        Layer.provideMerge(Reactivity.layer),
        Layer.provide(Layer.succeed(Transport, offline))
      )
      const countingData = Layer.effect(
        DataLayer,
        Effect.gen(function* () {
          const inner = yield* DataLayer
          return DataLayer.of({
            ...inner,
            playbackEpisode: (id) =>
              Effect.sync(() => {
                reads++
              }).pipe(Effect.andThen(inner.playbackEpisode(id)))
          })
        })
      ).pipe(Layer.provideMerge(baseLayer))
      const layer = Playback.layer({
        audioUrl: (id) => `/audio/${id}`,
        reportEveryMillis: 0
      }).pipe(Layer.provideMerge(countingData), Layer.provide(Layer.succeed(Player, fake.player)))

      yield* Effect.gen(function* () {
        yield* upsertSubscriptions([subscription])
        yield* upsertEpisodes(episodes)
        const engine = yield* SyncEngine
        yield* engine.record(add("default", "e2"))
        yield* engine.record(change({ _tag: "SetCursor", playlistId: "default", episodeId: "e2" }))
        yield* eventually(now, (n) => n?.episodeId === "e2" && n.title === "Episode e2")
        expect(reads).toBe(1)
        yield* Reactivity.invalidate([catalogueKey])
        yield* Effect.sleep("30 millis")
        expect(reads).toBe(1)
      }).pipe(Effect.provide(layer))
    })
  )

  it.live("emits a single ReportPosition when seeking without pending listening", () =>
    withDevice(
      (fake) =>
        Effect.gen(function* () {
          const playback = yield* Playback
          const sql = yield* SqlClient.SqlClient
          yield* eventually(now, (n) => n?.episodeId === "e2")
          // Move position while paused (no listening accrued) then seek.
          fake.emit(PlayerEvent.Position({ seconds: 25, duration: 60 }))
          yield* eventually(now, (n) => n?.position === 25)
          const [before] = yield* sql<{ seq: number }>`SELECT MAX(seq) AS seq FROM outbox`
          yield* playback.seek(45)
          yield* Effect.sleep("15 millis")
          const ops = yield* sql<{
            operation: string
          }>`SELECT operation FROM outbox WHERE seq > ${before?.seq ?? 0} ORDER BY seq`
          const tags = ops.map((row) => JSON.parse(row.operation).change._tag)
          expect(tags).toEqual(["ReportPosition"])
          expect(JSON.parse(ops[0]!.operation).change.position).toBe(45)
        }),
      { reportEveryMillis: 60_000 }
    )
  )

  it.live(
    "ignores prior track Position and Ended ticks during optimistic switch while new metadata loads",
    () =>
      Effect.gen(function* () {
        const fake = yield* makeFakePlayer
        const releaseB = yield* Deferred.make<void>()
        const bLookupStarted = yield* Deferred.make<void>()
        const baseLayer = LocalDataLayer.pipe(
          Layer.provideMerge(SyncEngine.layer({ defaults, deviceName: "test" })),
          Layer.provideMerge(LocalDb.layerMemory),
          Layer.provideMerge(Reactivity.layer),
          Layer.provide(Layer.succeed(Transport, offline))
        )
        const delayedData = Layer.effect(
          DataLayer,
          Effect.gen(function* () {
            const inner = yield* DataLayer
            return DataLayer.of({
              ...inner,
              playbackEpisode: (id) =>
                id === "e1"
                  ? Deferred.succeed(bLookupStarted, undefined).pipe(
                      Effect.andThen(Deferred.await(releaseB)),
                      Effect.andThen(inner.playbackEpisode(id))
                    )
                  : inner.playbackEpisode(id)
            })
          })
        ).pipe(Layer.provideMerge(baseLayer))
        const layer = Playback.layer({
          audioUrl: (id) => `/audio/${id}`,
          reportEveryMillis: 0
        }).pipe(Layer.provideMerge(delayedData), Layer.provide(Layer.succeed(Player, fake.player)))

        yield* Effect.gen(function* () {
          yield* upsertSubscriptions([subscription])
          yield* upsertEpisodes(episodes)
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
          const engine = yield* SyncEngine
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
          fake.emit(PlayerEvent.Position({ seconds: 58, duration: 60 }))
          fake.emit(PlayerEvent.Ended())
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
})
