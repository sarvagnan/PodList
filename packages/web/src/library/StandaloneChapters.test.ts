import { describe, expect, it } from "@effect/vitest"
import { Library } from "@podlist/domain"
import { Effect, Schema } from "effect"
import { SqlClient } from "effect/sql"
import { vi } from "vitest"
import vectors from "../../../domain/protocol/id3-chapters.json" with { type: "json" }
import * as LocalDb from "../platform/LocalDb.ts"
import { upsertEpisodes, upsertSubscriptions } from "../sync/Catalogue.ts"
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

describe("Standalone Chapters", () => {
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
