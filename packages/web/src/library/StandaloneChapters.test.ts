import { describe, expect, it } from "@effect/vitest"
import { Library } from "@podlist/domain"
import { Effect, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { vi } from "vitest"
import vectors from "../../../domain/protocol/id3-chapters.json" with { type: "json" }
import * as LocalDb from "../platform/LocalDb.ts"
import { upsertEpisodes, upsertSubscriptions } from "../sync/Catalogue.ts"
import { Offline } from "../sync/Transport.ts"
import { desktopPublisher } from "./DesktopPublisher.ts"
import { makeStandaloneChapters } from "./StandaloneChapters.ts"

const id = "ep_standalone_chapters"
const vector = vectors.cases.find((c) => c.chapters.length > 0)!
const id3 = Uint8Array.from(atob(vector.base64), (char) => char.charCodeAt(0))
const subscription = Schema.decodeUnknownSync(Library.Subscription)({
  id: "s",
  feedUrl: "https://publisher.test/rss",
  title: "Podcast",
  author: null,
  description: null,
  artwork: null,
  subscribedAt: 0,
  unsubscribedAt: null,
  playedThreshold: null,
  playbackSettings: {}
})
const episode = Schema.decodeUnknownSync(Library.Episode)({
  id,
  subscriptionId: "s",
  guid: "g",
  title: "Episode",
  description: "",
  published: 0,
  duration: 60,
  audioUrl: "https://publisher.test/audio.mp3",
  artwork: null,
  chapters: [],
  audioUpdatedAt: null
})

const chaptersUrl = "https://publisher.test/chapters.json"
const fromFile = vector.chapters.map((c) => ({ start: c.start, title: c.title }))

/** The Episode stored, and a count of the UPDATEs that touch it from here on. */
const seed = (columns: { chapters?: string; chaptersUrl?: string; fetchedAt?: number }) =>
  Effect.gen(function* () {
    const sql = yield* SqlClient.SqlClient
    yield* upsertSubscriptions([subscription])
    yield* upsertEpisodes([episode])
    yield* sql`UPDATE episode SET chapters = ${columns.chapters ?? "[]"},
      chapters_url = ${columns.chaptersUrl ?? null},
      chapters_fetched_at = ${columns.fetchedAt ?? null} WHERE id = ${id}`
    yield* sql`CREATE TABLE updates (n INTEGER NOT NULL)`
    yield* sql`INSERT INTO updates VALUES (0)`
    yield* sql`CREATE TRIGGER count_updates AFTER UPDATE ON episode
      BEGIN UPDATE updates SET n = n + 1; END`
    return {
      updates: sql<{ n: number }>`SELECT n FROM updates`.pipe(Effect.map(([row]) => row!.n)),
      stored: sql<{ chapters: string; chapters_fetched_at: number | null }>`
        SELECT chapters, chapters_fetched_at FROM episode WHERE id = ${id}`.pipe(
        Effect.map(([row]) => row!)
      )
    }
  })

const spyPublisher = () => ({
  json: vi.spyOn(desktopPublisher, "chapters").mockResolvedValue([]),
  audio: vi.spyOn(desktopPublisher, "audioChapters").mockResolvedValue([])
})

describe("Standalone Chapters", () => {
  it.effect("a fetched empty answer is final for play: no file read, request or write", () =>
    Effect.gen(function* () {
      const { updates, stored } = yield* seed({ chaptersUrl })
      const { json, audio } = spyPublisher()
      try {
        let file: Uint8Array | null = null
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(file?.subarray(0, bytes) ?? null)
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        // Streamed: the publisher's JSON and audio both answer "none".
        expect(yield* find(id)).toEqual([])
        expect((yield* stored).chapters_fetched_at).not.toBeNull()
        expect(audio).toHaveBeenCalledTimes(1)
        const written = yield* updates

        // Playing again, even with a stored file, keeps the answer.
        file = id3
        readPrefix.mockClear()
        json.mockClear()
        audio.mockClear()
        expect(yield* find(id)).toEqual([])
        expect(readPrefix).not.toHaveBeenCalled()
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        expect(yield* updates).toBe(written)
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("a landed download re-reads a saved 'none' from the file alone", () =>
    Effect.gen(function* () {
      // The publisher re-uploaded at the same address with Chapters: a refresh can't tell.
      const { updates, stored } = yield* seed({ chaptersUrl, fetchedAt: 1 })
      const { json, audio } = spyPublisher()
      try {
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(id3.subarray(0, bytes))
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        const found = yield* find(id, { landed: true })
        expect(found.map(({ start, title }) => ({ start, title }))).toEqual(fromFile)
        expect(readPrefix).toHaveBeenCalledTimes(1)
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        expect(yield* updates).toBe(1)
        expect(JSON.parse((yield* stored).chapters)).toEqual(found)

        // Saved Chapters answer from then on, landed or played.
        readPrefix.mockClear()
        expect(yield* find(id, { landed: true })).toEqual(found)
        expect(yield* find(id)).toEqual(found)
        expect(readPrefix).not.toHaveBeenCalled()
        expect(yield* updates).toBe(1)
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("a landed file without Chapters leaves a saved 'none' unwritten", () =>
    Effect.gen(function* () {
      const { updates } = yield* seed({ chaptersUrl, fetchedAt: 1 })
      const { json, audio } = spyPublisher()
      try {
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(new Uint8Array(Math.min(bytes, 64)))
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        expect(yield* find(id, { landed: true })).toEqual([])
        expect(readPrefix).toHaveBeenCalledTimes(1)
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        expect(yield* updates).toBe(0)
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("returns fetched Chapters unchanged", () =>
    Effect.gen(function* () {
      const saved = [{ start: 0, title: "Saved", artwork: null, url: null }]
      const { updates } = yield* seed({
        chapters: JSON.stringify(saved),
        chaptersUrl,
        fetchedAt: 1
      })
      const { json, audio } = spyPublisher()
      try {
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(id3.subarray(0, bytes))
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        expect(yield* find(id)).toEqual(saved)
        expect(readPrefix).not.toHaveBeenCalled()
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        expect(yield* updates).toBe(0)
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("looks up unfetched Chapters and saves them as fetched", () =>
    Effect.gen(function* () {
      const { stored } = yield* seed({})
      const { json, audio } = spyPublisher()
      try {
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(id3.subarray(0, bytes))
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        expect(yield* find(id)).toMatchObject(fromFile)
        expect(readPrefix).toHaveBeenCalledTimes(1)
        // No chapters_url, and the stored file answered for the audio.
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        const row = yield* stored
        expect(JSON.parse(row.chapters)).toMatchObject(fromFile)
        expect(row.chapters_fetched_at).not.toBeNull()
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("a downloaded file without Chapters is read once, then final", () =>
    Effect.gen(function* () {
      const { updates, stored } = yield* seed({})
      const { json, audio } = spyPublisher()
      try {
        const readPrefix = vi.fn((_: string, bytes: number) =>
          Effect.succeed(new Uint8Array(16).subarray(0, bytes))
        )
        const find = yield* makeStandaloneChapters(readPrefix)
        expect(yield* find(id)).toEqual([])
        expect(readPrefix).toHaveBeenCalledTimes(1)
        expect(audio).not.toHaveBeenCalled()
        expect((yield* stored).chapters_fetched_at).not.toBeNull()
        const written = yield* updates

        expect(yield* find(id)).toEqual([])
        expect(readPrefix).toHaveBeenCalledTimes(1)
        expect(json).not.toHaveBeenCalled()
        expect(audio).not.toHaveBeenCalled()
        expect(yield* updates).toBe(written)
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("doesn't save an answer for audio replaced during the lookup", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      const { stored } = yield* seed({})
      const { json, audio } = spyPublisher()
      // A refresh replaces the audio at the same URL while the probe is in flight.
      audio.mockImplementation(async () => {
        await Effect.runPromise(
          sql`UPDATE episode SET audio_updated_at = 5, chapters = '[]', chapters_fetched_at = NULL
            WHERE id = ${id}`.pipe(Effect.orDie)
        )
        return []
      })
      try {
        const find = yield* makeStandaloneChapters(() => Effect.succeed(null))
        expect(yield* find(id)).toEqual([])
        expect((yield* stored).chapters_fetched_at).toBeNull()
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect("a network failure that found nothing stays retryable", () =>
    Effect.gen(function* () {
      const { stored } = yield* seed({})
      const { json, audio } = spyPublisher()
      audio.mockRejectedValue(new Error("offline"))
      try {
        const find = yield* makeStandaloneChapters(() => Effect.succeed(null))
        const error = yield* Effect.flip(find(id))
        expect(error).toBeInstanceOf(Offline)
        expect((yield* stored).chapters_fetched_at).toBeNull()

        yield* Effect.flip(find(id))
        expect(audio).toHaveBeenCalledTimes(2)
        expect((yield* stored).chapters_fetched_at).toBeNull()
      } finally {
        json.mockRestore()
        audio.mockRestore()
      }
    }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )

  it.effect(
    "keeps a download's Chapters when the publisher's JSON fails, and asks again next time",
    () =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        yield* upsertSubscriptions([subscription])
        yield* upsertEpisodes([episode])
        yield* sql`UPDATE episode SET chapters_url = 'https://publisher.test/chapters.json' WHERE id = ${id}`
        const json = vi.spyOn(desktopPublisher, "chapters").mockRejectedValue(new Error("offline"))
        const audio = vi.spyOn(desktopPublisher, "audioChapters").mockResolvedValue([])
        try {
          const find = yield* makeStandaloneChapters((_, bytes) =>
            Effect.succeed(id3.subarray(0, bytes))
          )
          const fromFile = vector.chapters.map((c) => ({ start: c.start, title: c.title }))
          expect(yield* find(id)).toMatchObject(fromFile)
          const [stored] = yield* sql<{ chapters: string; chapters_fetched_at: number | null }>`
          SELECT chapters, chapters_fetched_at FROM episode WHERE id = ${id}`
          expect(JSON.parse(stored!.chapters)).toMatchObject(fromFile)
          // Not a complete lookup: the next play or download asks the publisher again.
          expect(stored!.chapters_fetched_at).toBeNull()
          expect(audio).not.toHaveBeenCalled()

          json.mockResolvedValue([
            { start: 0, title: "From the publisher", artwork: null, url: null }
          ])
          expect(yield* find(id)).toMatchObject([{ title: "From the publisher" }])
          expect(json).toHaveBeenCalledTimes(2)
          const [complete] = yield* sql<{ chapters_fetched_at: number | null }>`
          SELECT chapters_fetched_at FROM episode WHERE id = ${id}`
          expect(complete!.chapters_fetched_at).not.toBeNull()
        } finally {
          json.mockRestore()
          audio.mockRestore()
        }
      }).pipe(Effect.provide(LocalDb.layerMemoryStandalone))
  )
})
