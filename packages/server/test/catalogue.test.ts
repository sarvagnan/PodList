import { readFileSync } from "node:fs"
import { assert, describe, it } from "@effect/vitest"
import { Effect, Layer } from "effect"
import { HttpClient, HttpClientResponse } from "effect/http"
import { SqlClient } from "effect/sql"
import { Catalogue } from "../src/Catalogue.ts"
import * as Database from "../src/Database.ts"
import { parseFeed } from "../src/FeedParser.ts"
import { Library } from "../src/Library.ts"
import { Subscriptions } from "../src/Subscriptions.ts"

const xml = readFileSync(new URL("fixtures/night-shift.xml", import.meta.url), "utf8")
const network = Layer.succeed(
  HttpClient.HttpClient,
  HttpClient.make((request) =>
    Effect.succeed(HttpClientResponse.fromWeb(request, new Response(xml)))
  )
)
const services = Layer.mergeAll(Subscriptions.layer, Catalogue.layer).pipe(
  Layer.provideMerge(Library.layer),
  Layer.provide(network),
  Layer.provideMerge(Database.layer(":memory:"))
)

describe("catalogue changes", () => {
  it.effect("returns new Subscriptions and Episodes, then nothing until something changes", () =>
    Effect.gen(function* () {
      const subs = yield* Subscriptions
      const catalogue = yield* Catalogue
      const library = yield* Library
      const sub = yield* subs.subscribe("https://example.test/night.xml")

      const first = yield* catalogue.changes(0)
      assert.deepStrictEqual(
        first.subscriptions.map((s) => s.id),
        [sub.id]
      )
      assert.strictEqual(first.episodes.length, 2)
      assert.isFalse(first.more)
      assert.strictEqual(first.episodes[0]?.title.length !== 0, true)

      // An unchanged feed refresh produces no catalogue changes.
      yield* library.refresh(sub.id)
      const quiet = yield* catalogue.changes(first.cursor)
      assert.deepStrictEqual([quiet.subscriptions.length, quiet.episodes.length], [0, 0])

      // Unsubscribing changes the Subscription row, which clients must learn about.
      yield* subs.unsubscribe(sub.id)
      const after = yield* catalogue.changes(first.cursor)
      assert.isNotNull(after.subscriptions[0]?.unsubscribedAt)
    }).pipe(Effect.provide(services))
  )

  it.effect("pages through large catalogues", () =>
    Effect.gen(function* () {
      const subs = yield* Subscriptions
      const catalogue = yield* Catalogue
      yield* subs.subscribe("https://example.test/night.xml")
      const pageOne = yield* catalogue.changes(0, 2)
      assert.isTrue(pageOne.more)
      const pageTwo = yield* catalogue.changes(pageOne.cursor, 2)
      assert.isFalse(pageTwo.more)
      assert.strictEqual(
        pageOne.subscriptions.length +
          pageOne.episodes.length +
          pageTwo.subscriptions.length +
          pageTwo.episodes.length,
        3
      )
    }).pipe(Effect.provide(services))
  )

  it.effect(
    "publishes link-only changes and clears removed links without changing Episode identity",
    () =>
      Effect.gen(function* () {
        const subs = yield* Subscriptions
        const catalogue = yield* Catalogue
        const library = yield* Library
        const sub = yield* subs.subscribe("https://example.test/night.xml")
        const first = yield* catalogue.changes(0)
        const feed = parseFeed(xml)
        const [episode] = feed.episodes
        assert.isDefined(episode)
        assert.strictEqual(first.subscriptions[0]?.websiteUrl, feed.link)
        assert.strictEqual(
          first.episodes.find((e) => e.guid === episode.guid)?.websiteUrl,
          episode.link
        )

        const revised = {
          ...feed,
          link: "https://example.test/new-site",
          episodes: [{ ...episode, link: null }]
        }
        assert.deepStrictEqual(yield* library.store(sub.id, revised), { added: 0, changed: 1 })
        const next = yield* catalogue.changes(first.cursor)
        assert.deepStrictEqual(
          next.subscriptions.map((row) => row.websiteUrl),
          [revised.link]
        )
        assert.deepStrictEqual(
          next.episodes.map((row) => [row.guid, row.websiteUrl, row.audioUpdatedAt]),
          [[episode.guid, null, null]]
        )
        assert.strictEqual(
          next.episodes[0]?.id,
          first.episodes.find((e) => e.guid === episode.guid)?.id
        )
      }).pipe(Effect.provide(services))
  )

  it.effect("bumps catalogue_change.seq on INSERT OR IGNORE after a delete tombstone", () =>
    Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('sub-tomb', 'https://example.test/tomb.xml', 'Tomb', 0)`
      yield* sql`DELETE FROM subscription WHERE id = 'sub-tomb'`
      const [before] = yield* sql<{ seq: number }>`
        SELECT seq FROM catalogue_change WHERE kind = 'subscription' AND row_id = 'sub-tomb'`
      yield* sql`INSERT OR IGNORE INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('sub-tomb', 'https://example.test/tomb.xml', 'Tomb Again', 1)`
      const [after] = yield* sql<{ seq: number }>`
        SELECT seq FROM catalogue_change WHERE kind = 'subscription' AND row_id = 'sub-tomb'`
      assert.isAbove(after!.seq, before!.seq)
    }).pipe(Effect.provide(services))
  )

  for (const order of ["original first", "original last", "original absent"]) {
    it.effect(`keeps both Episodes when a publisher reuses a GUID (${order})`, () =>
      Effect.gen(function* () {
        const sql = yield* SqlClient.SqlClient
        const library = yield* Library
        yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
          VALUES ('s', 'https://example.test/feed.xml', 'Small', 0)`
        const feed = parseFeed(xml)
        const [original, other] = feed.episodes
        assert.isDefined(original)
        assert.isDefined(other)
        const read = sql<{ id: string; guid: string; audio_url: string }>`
          SELECT id, guid, audio_url FROM episode ORDER BY published DESC`
        yield* library.store("s", { ...feed, episodes: [original] })
        const [before] = yield* read
        assert.isDefined(before)
        const renamed = { ...original, guid: "renamed" }
        yield* library.store("s", { ...feed, episodes: [renamed] })

        const heir = { ...other, guid: original.guid }
        const episodes = order === "original first" ? [renamed, heir] : [heir]
        if (order === "original last") episodes.push(renamed)
        assert.deepStrictEqual(yield* library.store("s", { ...feed, episodes }), {
          added: 1,
          changed: 0
        })
        const rows = yield* read
        assert.strictEqual(rows.length, 2)
        assert.deepStrictEqual(rows[0], { ...before, guid: renamed.guid })
        assert.strictEqual(rows[1]?.guid, original.guid)
        assert.strictEqual(rows[1]?.audio_url, other.audioUrl)
        assert.deepStrictEqual(yield* library.store("s", { ...feed, episodes: [heir, renamed] }), {
          added: 0,
          changed: 0
        })
        assert.deepStrictEqual(yield* read, rows)
      }).pipe(Effect.provide(services))
    )
  }

  it.effect("keeps episode identity on a unique fallback match and inserts when ambiguous", () =>
    Effect.gen(function* () {
      const library = yield* Library
      const sql = yield* SqlClient.SqlClient
      yield* sql`INSERT INTO subscription (id, feed_url, title, subscribed_at)
        VALUES ('sub-small', 'https://example.test/small.xml', 'Small', 0)`

      assert.deepStrictEqual(
        yield* library.store("sub-small", {
          title: "Small",
          author: null,
          description: "",
          artworkUrl: null,
          link: null,
          episodes: []
        }),
        { added: 0, changed: 0 }
      )

      const first = yield* library.store("sub-small", {
        title: "Small",
        author: null,
        description: "",
        artworkUrl: null,
        link: null,
        episodes: [
          {
            guid: "g-1",
            title: "Ep 1",
            description: "Original notes",
            published: 1000,
            duration: 600,
            audioUrl: "https://example.test/1.mp3",
            link: null,
            artworkUrl: null,
            chaptersUrl: null
          }
        ]
      })
      assert.deepStrictEqual(first, { added: 1, changed: 0 })

      // Fallback match by audioUrl when guid changes, preserving row identity & updating description.
      const renamed = yield* library.store("sub-small", {
        title: "Small",
        author: null,
        description: "",
        artworkUrl: null,
        link: null,
        episodes: [
          {
            guid: "g-1-renamed",
            title: "Ep 1",
            description: "Updated notes",
            published: 1000,
            duration: 600,
            audioUrl: "https://example.test/1.mp3",
            link: null,
            artworkUrl: null,
            chaptersUrl: null
          }
        ]
      })
      assert.deepStrictEqual(renamed, { added: 0, changed: 1 })
      const rows = yield* sql<{ guid: string; description: string }>`
        SELECT guid, description FROM episode WHERE subscription_id = 'sub-small'`
      assert.deepStrictEqual(rows, [{ guid: "g-1-renamed", description: "Updated notes" }])

      const [updated] = yield* sql<{
        id: string
      }>`SELECT id FROM episode WHERE guid = 'g-1-renamed'`
      yield* sql`INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url)
        VALUES ('ep-other', 'sub-small', 'g-other', 'Other episode', '', 2000, 'https://example.test/1.mp3')`
      const ambiguous = parseFeed(`<rss><channel><title>Small</title><item><guid>g-new</guid>
        <title>Latest episode</title><enclosure url="https://example.test/1.mp3" type="audio/mpeg"/>
        </item></channel></rss>`)
      assert.deepStrictEqual(yield* library.store("sub-small", ambiguous), { added: 1, changed: 0 })
      assert.deepStrictEqual(
        yield* sql`SELECT id, guid FROM episode WHERE id IN (${updated!.id}, 'ep-other') ORDER BY guid`,
        [
          { id: updated!.id, guid: "g-1-renamed" },
          { id: "ep-other", guid: "g-other" }
        ]
      )
    }).pipe(Effect.provide(services))
  )
})
