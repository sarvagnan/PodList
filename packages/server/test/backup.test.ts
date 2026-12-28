import { mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { assert, describe, it } from "@effect/vitest"
import { Effect } from "effect"
import { backupOnce } from "../src/Backup.ts"
import * as Database from "../src/Database.ts"

const backupDirectory = Effect.acquireRelease(
  Effect.sync(() => mkdtempSync(join(tmpdir(), "podlist-backup-"))),
  (directory) => Effect.sync(() => rmSync(directory, { recursive: true, force: true }))
)

describe("backups", () => {
  it.effect("writes a consistent copy and keeps only the newest ones", () =>
    Effect.gen(function* () {
      const directory = yield* backupDirectory
      const manual = "podlist-000.db"
      const older = "podlist-2020-01-01T00-00-00-000Z.db"
      const newer = "podlist-2020-01-02T00-00-00-000Z.db"
      for (const name of [manual, older, newer]) writeFileSync(join(directory, name), "")
      const path = yield* backupOnce(directory, 2)
      assert.deepStrictEqual(readdirSync(directory).sort(), [manual, newer, basename(path)])
      const copy = new DatabaseSync(path, { readOnly: true })
      yield* Effect.addFinalizer(() => Effect.sync(() => copy.close()))
      const tables = copy
        .prepare("SELECT count(*) AS n FROM sqlite_schema WHERE name = 'episode'")
        .get()
      assert.strictEqual(tables?.n, 1)
    }).pipe(Effect.scoped, Effect.provide(Database.layer(":memory:")))
  )

  it.effect("rejects nonpositive retention before writing or rotating copies", () =>
    Effect.gen(function* () {
      const directory = yield* backupDirectory
      const previous = "podlist-2020-01-01T00-00-00-000Z.db"
      writeFileSync(join(directory, previous), "")
      for (const keep of [0, -1]) {
        const error = yield* Effect.flip(backupOnce(directory, keep))
        assert.instanceOf(error, RangeError)
        assert.deepStrictEqual(readdirSync(directory), [previous])
      }
    }).pipe(Effect.scoped, Effect.provide(Database.layer(":memory:")))
  )
})
