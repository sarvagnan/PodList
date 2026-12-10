/// <reference lib="webworker" />
// The SQLite worker: owns the OPFS database file named by the Worker's name.
import * as WaSqlite from "@effect/wa-sqlite"
import SQLiteESMFactory from "@effect/wa-sqlite/dist/wa-sqlite.mjs"
// @ts-expect-error -- untyped VFS module in @effect/wa-sqlite
import { AccessHandlePoolVFS } from "@effect/wa-sqlite/src/examples/AccessHandlePoolVFS.js"
import { createSqliteSession } from "./localDbSession.ts"

declare const self: DedicatedWorkerGlobalScope

type WorkerMessage =
  | readonly ["close"]
  | readonly ["import", number, Uint8Array]
  | readonly ["export", number]
  | readonly ["update_hook"]
  | readonly [number, string, ReadonlyArray<unknown>]

const start = async (port: DedicatedWorkerGlobalScope, dbName: string) => {
  const factory = await SQLiteESMFactory()
  const sqlite3 = WaSqlite.Factory(factory)
  const vfs = await (
    AccessHandlePoolVFS as {
      create: (name: string, module: unknown) => Promise<{ close: () => Promise<void> }>
    }
  ).create("opfs", factory)
  sqlite3.vfs_register(vfs as unknown as SQLiteVFS, false)

  let db: number
  try {
    db = sqlite3.open_v2(dbName, undefined, "opfs")
  } catch (err) {
    await vfs.close().catch(() => undefined)
    throw err
  }

  const session = createSqliteSession(sqlite3, db)

  const onMessage = (event: MessageEvent<WorkerMessage>) => {
    let messageId: number | undefined
    const message = event.data
    try {
      switch (message[0]) {
        case "close": {
          port.removeEventListener("message", onMessage)
          session.close()
          void vfs.close().finally(() => {
            port.postMessage(["closed", undefined, undefined])
            port.close()
          })
          return
        }
        case "import": {
          const [, id, data] = message
          messageId = id
          session.importDatabase(data)
          port.postMessage([id, undefined, undefined])
          return
        }
        case "export": {
          const [, id] = message
          messageId = id
          const data = session.exportDatabase()
          port.postMessage([id, undefined, data], [data.buffer])
          return
        }
        case "update_hook": {
          messageId = -1
          sqlite3.update_hook(db, (_op, _db, table, rowid) => {
            if (!table) return
            port.postMessage(["update_hook", table, Number(rowid)])
          })
          return
        }
        default: {
          const [id, sql, params] = message
          messageId = id
          const payload = session.runStatement(sql, params)
          port.postMessage([id, undefined, payload])
          return
        }
      }
    } catch (e: unknown) {
      const err = e as { message?: string; code?: number }
      const text = typeof err?.message === "string" ? err.message : String(e)
      const error = typeof err?.code === "number" ? { message: text, code: err.code } : text
      port.postMessage([messageId, error, undefined])
    }
  }

  port.addEventListener("message", onMessage)
  port.postMessage(["ready", undefined, undefined])
}

void start(self, self.name || "podlist.db")
