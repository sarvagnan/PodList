// Regenerate with the locked Node workspace whenever the contract changes.
import { isDeepStrictEqual } from "node:util"
import { createRequire } from "node:module"
import { readFileSync, writeFileSync } from "node:fs"
import * as Sync from "../server/src/SyncStore.ts"
import * as Library from "../server/src/Library.ts"
import * as Catalogue from "../server/src/Catalogue.ts"
import * as Database from "../server/src/Database.ts"
import { openApiDocument } from "../api/src/OpenApi.ts"
import { Sql, Operation, Device, Playing } from "../domain/src/index.ts"
import { Reads, Subscriptions } from "../api/src/index.ts"
const require = createRequire(new URL("../server/package.json", import.meta.url))
const { Effect, Schema } = await import(require.resolve("effect"))
const { SqlClient } = await import(require.resolve("effect/sql"))
const server = []
for (const [key, migration] of Object.entries({
  ...Sync.migrations,
  ...Library.migrations,
  ...Catalogue.migrations,
  ...Database.searchMigrations,
  ...Sync.performanceMigrations,
  ...Catalogue.performanceMigrations
}).sort(([a], [b]) => a.localeCompare(b))) {
  const statements = []
  const sql = (parts, ...args) => {
    if (args.length) throw Error("parameterized migration requires manual port")
    return sql.unsafe(parts[0])
  }
  sql.unsafe = (statement) => Effect.sync(() => statements.push(statement))
  await Effect.runPromise(Effect.provideService(migration, SqlClient.SqlClient, sql))
  server.push({ id: Number(key.slice(0, 4)), name: key.slice(5), statements })
}
const save = (name, value) => {
  const dest = new URL(name + ".json", import.meta.url)
  const contents = JSON.stringify(value, null, 2) + "\n"
  if (process.argv.includes("--check")) {
    if (!isDeepStrictEqual(JSON.parse(readFileSync(dest, "utf8")), JSON.parse(contents)))
      throw Error(name + ".json is out of date. Run make -C packages/server-rust contracts")
    return
  }
  writeFileSync(dest, contents)
}
save("migrations", { effect_sql_migrations: Sql.migrations, server_migrations: server })
save("openapi", openApiDocument())
const schemas = {}
for (const [key, type] of Object.entries({
  operation: Operation.Operation,
  device: Device.Device,
  playing: Playing.Request,
  filter: Reads.FilterRequest,
  search: Reads.SearchRequest,
  summaries: Reads.SummaryRequest,
  bring: Subscriptions.BringOverRequest,
  podcast: Subscriptions.SubscribeRequest,
  episode: Subscriptions.BringEpisodeRequest,
  import: Subscriptions.ImportRequest
})) {
  const { schema, definitions } = Schema.toJsonSchemaDocument(type)
  schemas[key] = { ...schema, $defs: definitions }
}
save("schemas", schemas)
