import { Effect } from "effect"
import { Migrator, SqlClient } from "effect/sql"
import fixture from "../../protocol/migrations.json" with { type: "json" }
import { Sql } from "../../src/index.ts"

// Both TypeScript SQLite drivers run the real shared loader from the same v3 rows.
export const migrateFixture = Effect.gen(function* () {
  const sql = yield* SqlClient.SqlClient
  const run = Migrator.make({})
  const input = fixture.mentions
  yield* run({
    loader: Sql.migrationLoader.pipe(
      Effect.map((rows) => rows.filter(([id]) => id <= input.schemaVersion))
    )
  })
  yield* sql`INSERT INTO subscription ${sql.insert(input.subscription)}`
  yield* sql`INSERT INTO episode ${sql.insert(input.episode)}`
  yield* run({ loader: Sql.migrationLoader })
  const [subscription] = yield* sql`SELECT id,title_folded FROM subscription`
  const [episode] = yield* sql`SELECT id,title_folded,description_folded FROM episode`
  return { subscription, episode }
})
