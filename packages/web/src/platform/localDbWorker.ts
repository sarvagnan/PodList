/// <reference lib="webworker" />
// The SQLite worker: owns the OPFS database file named by the Worker's name.
import * as WaSqlite from "@effect/wa-sqlite"
import SQLiteESMFactory from "@effect/wa-sqlite/dist/wa-sqlite.mjs"
// @ts-expect-error -- untyped VFS module in @effect/wa-sqlite
import { AccessHandlePoolVFS } from "@effect/wa-sqlite/src/examples/AccessHandlePoolVFS.js"

declare const self: DedicatedWorkerGlobalScope

const STATEMENT_CACHE_MAX = 256
const NON_CACHEABLE_RE = /^\s*(?:CREATE|ALTER|DROP|PRAGMA|VACUUM|ATTACH|DETACH|REINDEX|ANALYZE)\b/i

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

  const statementCache = new Map<string, number>()
  const clearStatementCache = () => {
    for (const stmt of statementCache.values()) {
      sqlite3.finalize(stmt)
    }
    statementCache.clear()
  }

  const execPragma = (pragma: string): ReadonlyArray<ReadonlyArray<unknown>> => {
    const rows: Array<ReadonlyArray<unknown>> = []
    for (const stmt of sqlite3.statements(db, pragma)) {
      while (sqlite3.step(stmt) === WaSqlite.SQLITE_ROW) {
        rows.push(sqlite3.row(stmt))
      }
    }
    return rows
  }

  // AccessHandlePoolVFS exclusively owns its OPFS handles inside this single worker.
  // Exclusive locking keeps SQLite's pager cache hot across transactions and enables
  // WAL mode without shared-memory (-shm) support; fall back to PERSIST if WAL is unavailable.
  execPragma("PRAGMA locking_mode = EXCLUSIVE")
  const journalRows = execPragma("PRAGMA journal_mode = WAL")
  const journalMode = String(journalRows[0]?.[0] ?? "").toLowerCase()
  if (journalMode !== "wal") {
    execPragma("PRAGMA journal_mode = PERSIST")
  }
  execPragma("PRAGMA synchronous = NORMAL")
  execPragma("PRAGMA temp_store = MEMORY")
  execPragma("PRAGMA cache_size = -32000")
  execPragma("PRAGMA analysis_limit = 400")

  const getCachedStatement = (sql: string): number | null => {
    const cached = statementCache.get(sql)
    if (cached !== undefined) {
      // Refresh LRU position.
      statementCache.delete(sql)
      statementCache.set(sql, cached)
      return cached
    }
    const statements = sqlite3.statements(db, sql, {
      unscoped: true,
      flags: WaSqlite.SQLITE_PREPARE_PERSISTENT
    })
    const iterator = statements[Symbol.iterator]()
    const first = iterator.next()
    if (first.done) return null
    const stmt = first.value
    const second = iterator.next()
    if (!second.done) {
      // Multi-statement SQL: finalize and let the uncached path execute all statements.
      sqlite3.finalize(stmt)
      sqlite3.finalize(second.value)
      for (let next = iterator.next(); !next.done; next = iterator.next()) {
        sqlite3.finalize(next.value)
      }
      return null
    }
    if (statementCache.size >= STATEMENT_CACHE_MAX) {
      const oldestKey = statementCache.keys().next().value
      if (oldestKey !== undefined) {
        const oldestStmt = statementCache.get(oldestKey)
        statementCache.delete(oldestKey)
        if (oldestStmt !== undefined) sqlite3.finalize(oldestStmt)
      }
    }
    statementCache.set(sql, stmt)
    return stmt
  }

  const runStatement = (
    sql: string,
    params: ReadonlyArray<unknown>
  ): readonly [Array<ReadonlyArray<string>>, Array<ReadonlyArray<unknown>>] => {
    const results: Array<ReadonlyArray<unknown>> = []
    const columns: Array<ReadonlyArray<string>> = []

    if (NON_CACHEABLE_RE.test(sql)) {
      // DDL or PRAGMA may invalidate schemas or hold table locks across cached statements.
      clearStatementCache()
      for (const stmt of sqlite3.statements(db, sql)) {
        let statementColumns: ReadonlyArray<string> | undefined
        if (params.length > 0) sqlite3.bind_collection(stmt, params as Array<SQLiteCompatibleType>)
        while (sqlite3.step(stmt) === WaSqlite.SQLITE_ROW) {
          statementColumns ??= sqlite3.column_names(stmt)
          results.push(sqlite3.row(stmt))
          columns.push(statementColumns)
        }
      }
      return [columns, results]
    }

    const cached = getCachedStatement(sql)
    if (cached === null) {
      for (const stmt of sqlite3.statements(db, sql)) {
        let statementColumns: ReadonlyArray<string> | undefined
        if (params.length > 0) sqlite3.bind_collection(stmt, params as Array<SQLiteCompatibleType>)
        while (sqlite3.step(stmt) === WaSqlite.SQLITE_ROW) {
          statementColumns ??= sqlite3.column_names(stmt)
          results.push(sqlite3.row(stmt))
          columns.push(statementColumns)
        }
      }
      return [columns, results]
    }

    let failed = false
    try {
      if (params.length > 0) sqlite3.bind_collection(cached, params as Array<SQLiteCompatibleType>)
      let statementColumns: ReadonlyArray<string> | undefined
      while (sqlite3.step(cached) === WaSqlite.SQLITE_ROW) {
        statementColumns ??= sqlite3.column_names(cached)
        results.push(sqlite3.row(cached))
        columns.push(statementColumns)
      }
      return [columns, results]
    } catch (err) {
      failed = true
      statementCache.delete(sql)
      sqlite3.finalize(cached)
      throw err
    } finally {
      if (!failed) {
        sqlite3.reset(cached)
        if (params.length > 0) sqlite3.clear_bindings(cached)
      }
    }
  }

  const onMessage = (event: MessageEvent<WorkerMessage>) => {
    let messageId: number | undefined
    const message = event.data
    try {
      switch (message[0]) {
        case "close": {
          port.removeEventListener("message", onMessage)
          clearStatementCache()
          sqlite3.close(db)
          void vfs.close().finally(() => {
            port.postMessage(["closed", undefined, undefined])
            port.close()
          })
          return
        }
        case "import": {
          const [, id, data] = message
          messageId = id
          clearStatementCache()
          sqlite3.deserialize(db, "main", data, data.length, data.length, 1 | 2)
          port.postMessage([id, undefined, undefined])
          return
        }
        case "export": {
          const [, id] = message
          messageId = id
          const data = sqlite3.serialize(db, "main")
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
          const payload = runStatement(sql, params)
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
