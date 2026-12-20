import * as WaSqlite from "@effect/wa-sqlite"

const STATEMENT_CACHE_MAX = 256
const NON_CACHEABLE_RE =
  /(?:^|;)\s*(?:CREATE|ALTER|DROP|PRAGMA|VACUUM|ATTACH|DETACH|REINDEX|ANALYZE)\b/i

export interface SqliteSession {
  readonly runStatement: (
    sql: string,
    params: ReadonlyArray<unknown>
  ) => readonly [Array<ReadonlyArray<string>>, Array<ReadonlyArray<unknown>>]
  readonly clearStatementCache: () => void
  readonly exportDatabase: () => Uint8Array
  readonly importDatabase: (data: Uint8Array) => void
  readonly close: () => void
}

/**
 * Stateful prepared-statement cache, sequential multi-statement runner, and
 * deserialize-compatible WAL exporter for a single wa-sqlite database handle.
 */
export const createSqliteSession = (
  sqlite3: ReturnType<typeof WaSqlite.Factory>,
  db: number
): SqliteSession => {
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
  const rawJournalMode = journalRows[0]?.[0]
  const journalMode = (typeof rawJournalMode === "string" ? rawJournalMode : "").toLowerCase()
  if (journalMode !== "wal") {
    execPragma("PRAGMA journal_mode = PERSIST")
  }
  // Full durability for WAL databases holding user edits.
  execPragma("PRAGMA synchronous = FULL")
  execPragma("PRAGMA temp_store = MEMORY")
  execPragma("PRAGMA cache_size = -32000")
  execPragma("PRAGMA analysis_limit = 400")

  const putCachedStatement = (sql: string, stmt: number) => {
    if (statementCache.size >= STATEMENT_CACHE_MAX) {
      const oldestKey = statementCache.keys().next().value
      if (oldestKey !== undefined) {
        const oldestStmt = statementCache.get(oldestKey)
        statementCache.delete(oldestKey)
        if (oldestStmt !== undefined) sqlite3.finalize(oldestStmt)
      }
    }
    statementCache.set(sql, stmt)
  }

  const runStatement = (
    sql: string,
    params: ReadonlyArray<unknown>
  ): readonly [Array<ReadonlyArray<string>>, Array<ReadonlyArray<unknown>>] => {
    const results: Array<ReadonlyArray<unknown>> = []
    const columns: Array<ReadonlyArray<string>> = []

    const executeOne = (stmt: number) => {
      let statementColumns: ReadonlyArray<string> | undefined
      if (params.length > 0) sqlite3.bind_collection(stmt, params as Array<SQLiteCompatibleType>)
      while (sqlite3.step(stmt) === WaSqlite.SQLITE_ROW) {
        statementColumns ??= sqlite3.column_names(stmt)
        results.push(sqlite3.row(stmt))
        columns.push(statementColumns)
      }
    }

    if (NON_CACHEABLE_RE.test(sql)) {
      // DDL or PRAGMA may invalidate schemas or hold table locks across cached statements.
      clearStatementCache()
      for (const stmt of sqlite3.statements(db, sql)) {
        executeOne(stmt)
      }
      return [columns, results]
    }

    const cached = statementCache.get(sql)
    if (cached !== undefined) {
      // Refresh LRU position.
      statementCache.delete(sql)
      statementCache.set(sql, cached)
      let failed = false
      try {
        executeOne(cached)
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

    // Execute statements sequentially without pre-preparing later statements;
    // only cache verified single-statement SQL after it finishes cleanly.
    const statements = sqlite3.statements(db, sql, {
      unscoped: true,
      flags: WaSqlite.SQLITE_PREPARE_PERSISTENT
    })
    const iterator = statements[Symbol.iterator]()

    let firstStmt: number | null = null
    let currentStmt: number | null = null
    let keepFirstInCache = false
    try {
      const first = iterator.next()
      if (first.done) return [columns, results]
      firstStmt = first.value
      currentStmt = firstStmt
      executeOne(firstStmt)

      const second = iterator.next()
      if (second.done) {
        sqlite3.reset(firstStmt)
        if (params.length > 0) sqlite3.clear_bindings(firstStmt)
        putCachedStatement(sql, firstStmt)
        keepFirstInCache = true
        return [columns, results]
      }

      sqlite3.finalize(firstStmt)
      firstStmt = null
      currentStmt = second.value
      executeOne(currentStmt)
      sqlite3.finalize(currentStmt)
      currentStmt = null

      for (let next = iterator.next(); !next.done; next = iterator.next()) {
        currentStmt = next.value
        executeOne(currentStmt)
        sqlite3.finalize(currentStmt)
        currentStmt = null
      }
      return [columns, results]
    } finally {
      if (currentStmt !== null && currentStmt !== firstStmt) {
        sqlite3.finalize(currentStmt)
      }
      if (firstStmt !== null && !keepFirstInCache) {
        sqlite3.finalize(firstStmt)
      }
      iterator.return?.()
    }
  }

  const exportDatabase = (): Uint8Array => {
    const rawMode = execPragma("PRAGMA journal_mode")[0]?.[0]
    const mode = (typeof rawMode === "string" ? rawMode : "").toLowerCase()
    if (mode !== "wal") {
      return sqlite3.serialize(db, "main")
    }
    // Checkpoint WAL and switch to rollback-journal (DELETE) mode so exported bytes
    // carry header format version 1/1 and can be queried after sqlite3_deserialize.
    clearStatementCache()
    execPragma("PRAGMA wal_checkpoint(TRUNCATE)")
    execPragma("PRAGMA journal_mode = DELETE")
    try {
      return sqlite3.serialize(db, "main")
    } finally {
      execPragma("PRAGMA journal_mode = WAL")
    }
  }

  const importDatabase = (data: Uint8Array) => {
    clearStatementCache()
    sqlite3.deserialize(db, "main", data, data.length, data.length, 1 | 2)
  }

  const close = () => {
    clearStatementCache()
    sqlite3.close(db)
  }

  return {
    runStatement,
    clearStatementCache,
    exportDatabase,
    importDatabase,
    close
  }
}
