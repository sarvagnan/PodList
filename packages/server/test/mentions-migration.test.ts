import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import * as SqliteClient from "@effect/sql-sqlite-node/SqliteClient"
import { expect, it } from "@effect/vitest"
import { Sql } from "@podlist/domain"
import { Effect } from "effect"
import { Migrator, SqlClient } from "effect/sql"
import fixture from "../../domain/protocol/migrations.json" with { type: "json" }
import * as Database from "../src/Database.ts"

it.effect("migrates the shared version 3 rows and rebuilds their FTS5 indexes", () => {
  const directory = mkdtempSync(join(tmpdir(), "podlist-mentions-"))
  const filename = join(directory, "library.db")
  const { schemaVersion, subscription, episode, expected } = fixture.mentions
  return Effect.gen(function* () {
    yield* Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      yield* Migrator.make({})({
        loader: Sql.migrationLoader.pipe(
          Effect.map((rows) => rows.filter(([id]) => id <= schemaVersion))
        )
      })
      yield* sql`INSERT INTO subscription ${sql.insert(subscription)}`
      yield* sql`INSERT INTO episode ${sql.insert(episode)}`
    }).pipe(Effect.provide(SqliteClient.layer({ filename })))

    yield* Effect.gen(function* () {
      const sql = yield* SqlClient.SqlClient
      expect(
        yield* sql`SELECT s.id, s.title_folded FROM subscription_search
        JOIN subscription s ON s.rowid = subscription_search.rowid
        WHERE subscription_search MATCH 'strasse'`
      ).toEqual([expected.subscription])
      expect(
        yield* sql`SELECT e.id, e.title_folded, e.description_folded FROM episode_search
        JOIN episode e ON e.rowid = episode_search.rowid
        WHERE episode_search MATCH 'film AND aess'`
      ).toEqual([expected.episode])
    }).pipe(Effect.provide(Database.layer(filename)))
  }).pipe(Effect.ensuring(Effect.sync(() => rmSync(directory, { recursive: true, force: true }))))
})
