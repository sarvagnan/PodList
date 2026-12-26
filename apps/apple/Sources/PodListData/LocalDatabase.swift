import Foundation
import PodListDomain
import struct PodListDomain.Operation

/// All connection use and multi-table commits are isolated to this actor; HTTP never holds a transaction.
public actor LocalDatabase {
    let storage: SQLite
    let standalone: Bool
    /// Rust owns this Library, and this reads its file. See `SharedLibraryTables`.
    nonisolated let shared: SharedLibrarySession?
    let reader: CatalogueReader?
    let countReader: CatalogueReader?
    let metadataReader: CatalogueReader?
    let catalogueStatistics = CatalogueStatisticsRevision()
    var refreshingCatalogueStatistics = false
    nonisolated let publishedRevision: PublishedLibraryRevision
    #if os(macOS)
    nonisolated let pasteboardLookup: EpisodePasteboardLookup?
    #endif
    private static let launchRepairVersion = "1"
    private static let confirmedDeltaCompactionThreshold = 256
    private var externalChangeObserver: Task<Void, Never>?
    private var lastPlaybackReport: ContinuousClock.Instant?
    /// The finished Downloads that Rust knows, once this told it.
    var recordedDownloads: [String: DownloadStatus]?
    var waitingDownloads: [String: DownloadStatus]?
    var recordingDownloads = false
    private var cachedConfirmedState: State?
    private var cachedConfirmedDelta: [Operation]?
    private var cachedSeenOperations: Set<String>?
    private var cachedDataVersion: Int64?
    private var tablesSyncedWithConfirmed = true
    var activeCataloguePasses = 0
    #if DEBUG
    /// Replaces the measured hold of each successful catalogue page commit, in order, so
    /// sync pacing tests do not depend on machine speed or parallel test load.
    private var catalogueWriterHoldsForTesting: [Duration] = []
    private(set) var passiveCheckpointWaits = 0
    func setCatalogueWriterHoldsForTesting(_ holds: [Duration]) { catalogueWriterHoldsForTesting = holds }
    #endif

    /// Throws `LibraryLent`, changing nothing, while Rust has this Library.
    public init(path: String, standalone: Bool = false) throws {
        try self.init(path: path, standalone: standalone, passingFence: false)
    }

    init(path: String, standalone: Bool, passingFence: Bool) throws {
        let canonical = LibraryWriter.canonicalPath(path)
        let reservation = try canonical.map(LibraryWriter.init(path:))
        let path = canonical ?? path
        let storage = try SQLite(path: path)
        storage.writerReservation = reservation
        if passingFence { try storage.passFence() }
        else if try LibraryFence.read(storage) != nil { throw LibraryLent() }
        try storage.execute("PRAGMA journal_mode = WAL")
        try storage.execute("PRAGMA synchronous = NORMAL")
        // Keep hot write pages across catalogue commits within a fixed 32 MiB budget.
        try storage.execute("PRAGMA cache_size = -32768")
        try storage.execute("PRAGMA foreign_keys = ON")
        // Keep catalogue statistics cheap even on SQLite versions that do
        // not apply a temporary analysis limit for PRAGMA optimize.
        try storage.execute("PRAGMA analysis_limit = 400")
        let hasMigrationTable = try !storage.read("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'apple_migration'") { _ in true }.isEmpty
        var appliedMigrations: Set<String>
        if hasMigrationTable {
            appliedMigrations = Set(try storage.read("SELECT scope, id FROM apple_migration") { "\($0.text(0)!):\($0.int(1)!)" })
        } else {
            try storage.execute("CREATE TABLE IF NOT EXISTS apple_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
            appliedMigrations = []
        }
        for (scope, migrations) in [("shared", SharedSchema.migrations), ("client", SharedSchema.clientMigrations), ("device", SharedSchema.deviceMigrations), ("apple", SharedSchema.appleMigrations)] {
            for migration in migrations {
                let key = "\(scope):\(migration.id)"
                guard !appliedMigrations.contains(key) else { continue }
                try storage.transaction {
                    if try storage.query("SELECT id FROM apple_migration WHERE scope = ? AND id = ?", [.text(scope), .integer(Int64(migration.id))]).isEmpty {
                        for sql in migration.statements { try storage.execute(sql) }
                        if scope == "shared" && migration.id == 4 { try Self.backfillMentions(storage) }
                        if scope == "apple" && migration.id == 6 { try Self.migrateSearchText(storage) }
                        try storage.execute("INSERT INTO apple_migration (scope, id, name) VALUES (?, ?, ?)", [.text(scope), .integer(Int64(migration.id)), .text(migration.name)])
                    }
                }
                appliedMigrations.insert(key)
            }
        }
        self.storage = storage
        let catalogueStatistics = self.catalogueStatistics
        self.reader = path == ":memory:" || path.isEmpty ? nil :
            try CatalogueReader(path: path, cacheKiB: 16 * 1024, statistics: catalogueStatistics)
        // Sidebar and draft COUNTs can scan a large catalogue. Keep the
        // viewport reader available while a count is in flight.
        // Full counts stream through the indexes. Metadata reads mostly reuse
        // the small State and Subscription tables.
        self.countReader = self.reader == nil ? nil :
            try CatalogueReader(path: path, cacheKiB: 8 * 1024, statistics: catalogueStatistics)
        self.metadataReader = self.reader == nil ? nil :
            try CatalogueReader(path: path, cacheKiB: 4 * 1024, statistics: catalogueStatistics)
        self.standalone = standalone
        self.shared = nil
        let publishedRevision = PublishedLibraryRevision(try storage.libraryRevision())
        self.publishedRevision = publishedRevision
        #if os(macOS)
        pasteboardLookup = reader == nil ? nil : try? EpisodePasteboardLookup(path: path)
        #endif
        let repairVersion = try storage.read("SELECT value FROM sync_meta WHERE key = 'launchRepairVersion'") { $0.text(0)! }.first
        if repairVersion != Self.launchRepairVersion {
            try storage.transaction {
                try Self.repairDownloadRules(storage)
                try Self.repairOperationsTable("outbox", in: storage)
                try Self.repairOperationsTable("local_operation", in: storage)
                let confirmedRaw = try storage.read("SELECT value FROM sync_meta WHERE key = 'confirmedState'", map: { $0.text(0)! }).first
                if let raw = confirmedRaw,
                   var confirmed = try? ProtocolJSON.decode(State.self, from: raw) {
                    var changed = false
                    confirmed.downloadRules = confirmed.downloadRules.compactMap { original in
                        var rule = original
                        if let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 {
                            rule.keepAtMost = nil
                            changed = true
                        }
                        if (try? ProtocolValidation.validate(rule)) != nil {
                            return rule
                        }
                        changed = true
                        return nil
                    }
                    if changed {
                        try storage.execute("UPDATE sync_meta SET value = ? WHERE key = 'confirmedState'", [.text(try ProtocolJSON.encodeCompact(confirmed))])
                    }
                }
                let maxLocalSeq = try storage.read("SELECT COALESCE(MAX(seq), 0) FROM local_operation") { $0.int(0)! }.first ?? 0
                try storage.execute("INSERT INTO sync_meta (key, value) VALUES ('launchRepairMaxLocalSeq', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value", [.text(String(maxLocalSeq))])
                try storage.execute("INSERT INTO sync_meta (key, value) VALUES ('launchRepairVersion', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value", [.text(Self.launchRepairVersion)])
            }
        } else {
            // Fast path on steady-state launch: skip confirmedState; check download_rule, pending
            // outbox rows, and any local_operation rows written after launchRepairMaxLocalSeq.
            let hasBadRule = try !storage.read("""
                SELECT 1 FROM download_rule
                WHERE keep_at_most < 1 OR keep_at_most > 9007199254740991
                   OR subscription_id = '' OR device_id = ''
                   OR mode NOT IN ('never', 'onEntry', 'allNew')
                   OR since < 0 OR since > 9007199254740991
                LIMIT 1
                """) { _ in true }.isEmpty
            let pendingOutbox = try storage.read("SELECT id, operation FROM outbox ORDER BY seq") { ($0.text(0)!, $0.text(1)!) }
            var outboxRepairs: [(id: String, replacement: String?)] = []
            for (id, raw) in pendingOutbox {
                guard var operation = try? ProtocolJSON.decode(Operation.self, from: raw) else {
                    outboxRepairs.append((id, nil)); continue
                }
                var modified = false
                if case var .setDownloadRule(rule) = operation.change, let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 {
                    rule.keepAtMost = nil; operation.change = .setDownloadRule(rule: rule); modified = true
                }
                if (try? ProtocolValidation.validate(operation)) != nil {
                    if modified { outboxRepairs.append((id, try ProtocolJSON.encode(operation))) }
                } else {
                    outboxRepairs.append((id, nil))
                }
            }
            let repairedLocalSeq = try storage.read("SELECT value FROM sync_meta WHERE key = 'launchRepairMaxLocalSeq'") { $0.text(0)! }.first.flatMap(Int64.init) ?? 0
            let newLocalOps = try storage.read("SELECT seq, id, operation FROM local_operation WHERE seq > ? ORDER BY seq", [.integer(repairedLocalSeq)]) {
                ($0.int(0)!, $0.text(1)!, $0.text(2)!)
            }
            var localRepairs: [(id: String, replacement: String?)] = []
            for (_, id, raw) in newLocalOps {
                guard var operation = try? ProtocolJSON.decode(Operation.self, from: raw) else {
                    localRepairs.append((id, nil)); continue
                }
                var modified = false
                if case var .setDownloadRule(rule) = operation.change, let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 {
                    rule.keepAtMost = nil; operation.change = .setDownloadRule(rule: rule); modified = true
                }
                if (try? ProtocolValidation.validate(operation)) != nil {
                    if modified { localRepairs.append((id, try ProtocolJSON.encode(operation))) }
                } else {
                    localRepairs.append((id, nil))
                }
            }
            if hasBadRule || !outboxRepairs.isEmpty || !localRepairs.isEmpty || !newLocalOps.isEmpty {
                try storage.transaction {
                    if hasBadRule { try Self.repairDownloadRules(storage) }
                    for repair in outboxRepairs {
                        if let replacement = repair.replacement {
                            try storage.execute("UPDATE outbox SET operation = ? WHERE id = ?", [.text(replacement), .text(repair.id)])
                        } else {
                            try storage.execute("DELETE FROM outbox WHERE id = ?", [.text(repair.id)])
                        }
                    }
                    for repair in localRepairs {
                        if let replacement = repair.replacement {
                            try storage.execute("UPDATE local_operation SET operation = ? WHERE id = ?", [.text(replacement), .text(repair.id)])
                        } else {
                            try storage.execute("DELETE FROM local_operation WHERE id = ?", [.text(repair.id)])
                        }
                    }
                    if let maxSeenSeq = newLocalOps.last?.0 {
                        try storage.execute("INSERT INTO sync_meta (key, value) VALUES ('launchRepairMaxLocalSeq', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value", [.text(String(maxSeenSeq))])
                    }
                }
            }
        }
        let syncMeta = try Dictionary(storage.read(
            "SELECT key, value FROM sync_meta WHERE key IN ('userCursor', 'compactedCursor', 'confirmedDelta', 'userCursorDelta', 'stateTablesUnsynced', 'outboxCoalescedPending')"
        ) { ($0.text(0)!, $0.text(1)!) }, uniquingKeysWith: { _, latest in latest })
        let baseCursor = syncMeta["userCursor"].flatMap(Int64.init)
        let compactedCursor = syncMeta["compactedCursor"].flatMap(Int64.init)
        let hasDeltaKeys = syncMeta["confirmedDelta"] != nil || syncMeta["userCursorDelta"] != nil || syncMeta["compactedCursor"] != nil
        let hasStaleDelta = hasDeltaKeys && (compactedCursor == nil || baseCursor != compactedCursor)
        if hasStaleDelta {
            try storage.transaction {
                try storage.execute("DELETE FROM sync_meta WHERE key IN ('confirmedDelta', 'userCursorDelta', 'compactedCursor')")
            }
        }
        self.tablesSyncedWithConfirmed = syncMeta["stateTablesUnsynced"] != "true" && syncMeta["outboxCoalescedPending"] != "true" && !hasStaleDelta
        self.cachedDataVersion = try? storage.currentDataVersion()
        try storage.startLibraryJournal(publishedRevision: publishedRevision)
        if path != ":memory:", !path.isEmpty { storage.usePassiveCheckpoints(path: path) }
    }

    /// Opens Rust's file for the screens. Rust keeps its own schema, repairs, statistics and checkpoints.
    init(shared library: SharedLibrary) throws {
        guard let path = LibraryWriter.canonicalPath(library.handoff.copy) else { throw SharedLibraryClosed() }
        let reservation = try LibraryWriter(path: path)
        let storage = try SQLite(path: path, create: false)
        storage.writerReservation = reservation
        try storage.execute("PRAGMA synchronous = FULL")
        try storage.execute("PRAGMA cache_size = -32768")
        try SharedLibraryTables.prepare(storage, for: library)
        try SharedLibraryTables.addViews(to: storage)
        try SharedLibraryTables.guardWrites(of: storage, for: library)
        let session = SharedLibrarySession(library)
        self.storage = storage
        shared = session
        standalone = library.standalone
        reader = try CatalogueReader(path: path, cacheKiB: 16 * 1024, shared: true)
        countReader = try CatalogueReader(path: path, cacheKiB: 8 * 1024, shared: true)
        metadataReader = try CatalogueReader(path: path, cacheKiB: 4 * 1024, shared: true)
        publishedRevision = PublishedLibraryRevision(try storage.libraryRevision())
        #if os(macOS)
        pasteboardLookup = try? EpisodePasteboardLookup(path: path)
        #endif
        try storage.startLibraryJournal(publishedRevision: publishedRevision, countingEpisodes: false)
        storage.shared = try SharedLibraryWriter(session, storage: storage)
    }

    private static func repairDownloadRules(_ storage: SQLite) throws {
        // Pre-validation clients offered zero. Preserve All New intent by removing the cap.
        try storage.execute("UPDATE download_rule SET keep_at_most = NULL WHERE keep_at_most < 1 OR keep_at_most > 9007199254740991")
        try storage.execute("DELETE FROM download_rule WHERE subscription_id = '' OR device_id = '' OR mode NOT IN ('never', 'onEntry', 'allNew') OR since < 0 OR since > 9007199254740991")
    }

    private static func repairOperationsTable(_ table: String, in storage: SQLite) throws {
        let rows = try storage.read("SELECT id, operation FROM \(table) ORDER BY seq") { ($0.text(0)!, $0.text(1)!) }
        for (id, raw) in rows {
            guard var operation = try? ProtocolJSON.decode(Operation.self, from: raw) else {
                try storage.execute("DELETE FROM \(table) WHERE id = ?", [.text(id)]); continue
            }
            var modified = false
            if case var .setDownloadRule(rule) = operation.change, let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 {
                rule.keepAtMost = nil; operation.change = .setDownloadRule(rule: rule); modified = true
            }
            if (try? ProtocolValidation.validate(operation)) != nil {
                if modified {
                    try storage.execute("UPDATE \(table) SET operation = ? WHERE id = ?", [.text(try ProtocolJSON.encode(operation)), .text(id)])
                }
            } else {
                try storage.execute("DELETE FROM \(table) WHERE id = ?", [.text(id)])
            }
        }
    }

    private static func backfillMentions(_ storage: SQLite) throws {
        for table in ["subscription", "episode"] {
            var after: String?
            while true {
                let rows = try storage.query("SELECT id, title\(table == "episode" ? ", description" : "") FROM \(table) \(after == nil ? "" : "WHERE id > ?") ORDER BY id LIMIT 128", after.map { [.text($0)] } ?? [])
                if rows.isEmpty { break }
                for row in rows {
                    let title = Mentions.fold(row["title"]!.string!)
                    if table == "episode" {
                        try storage.execute("UPDATE episode SET title_folded = ?, description_folded = ? WHERE id = ?", [.text(title), .text(Mentions.fold(row["description"]!.string!)), row["id"]!])
                    } else { try storage.execute("UPDATE subscription SET title_folded = ? WHERE id = ?", [.text(title), row["id"]!]) }
                    after = row["id"]!.string!
                }
            }
        }
    }
    private static func migrateSearchText(_ storage: SQLite) throws {
        // Databases opened by an earlier stage 2 build already dropped these columns.
        let columns = Set(try storage.query("PRAGMA table_info(episode)").compactMap { $0["name"]?.string })
        for name in ["description", "description_folded"] where !columns.contains(name) {
            try storage.execute("ALTER TABLE episode ADD COLUMN \(name) TEXT NOT NULL DEFAULT ''")
        }

        // SQLite's text replacement stops at NUL. Strip it in Swift, preserving
        // the entire folded value and letting the search triggers update FTS.
        for (table, key, fields) in [
            ("subscription", "id", ["title_folded"]),
            ("episode", "id", ["title_folded"]),
            ("episode_notes", "episode_id", ["title_folded", "description_folded"])
        ] {
            let hasNul = fields.map { "instr(CAST(\($0) AS BLOB), x'00') > 0" }.joined(separator: " OR ")
            let assignments = fields.map { "\($0) = ?" }.joined(separator: ", ")
            let projection = fields.joined(separator: ", ")
            var after: String?
            while true {
                let page = try storage.query("""
                    SELECT \(key), \(projection) FROM \(table)
                    WHERE (\(hasNul)) \(after == nil ? "" : "AND \(key) > ?") ORDER BY \(key) LIMIT 128
                    """, after.map { [.text($0)] } ?? [])
                guard let last = page.last else { break }
                for row in page {
                    let values = fields.map { SQLValue.text(row[$0]!.string!.replacingOccurrences(of: "\0", with: "")) }
                    try storage.execute("UPDATE \(table) SET \(assignments) WHERE \(key) = ?", values + [row[key]!])
                }
                after = last[key]!.string!
            }
        }
    }

    public func execute(_ sql: String, _ params: [SQLValue] = []) throws {
        try storage.withJournal(sql, params) { try storage.execute(sql, params) }
        invalidateSyncCaches(markUnsynced: true)
    }

    public func query(_ sql: String, _ params: [SQLValue] = []) throws -> [Row] {
        try storage.withJournal(sql, params) { try storage.query(sql, params) }
    }

    package func setAutomaticCheckpointPages(_ pages: Int) throws {
        try storage.execute("PRAGMA wal_autocheckpoint = \(max(0, pages))")
    }

    package func truncateCheckpoint() throws { try storage.execute("PRAGMA wal_checkpoint(TRUNCATE)") }

    deinit { externalChangeObserver?.cancel() }

    func watchExternalLibraryChanges() {
        guard reader != nil, externalChangeObserver == nil else { return }
        externalChangeObserver = Task { [weak self] in
            while !Task.isCancelled {
                do { try await Task.sleep(for: .milliseconds(500)) }
                catch { return }
                guard let self else { return }
                await self.refreshExternalLibraryChanges()
            }
        }
    }

    func stopWatchingExternalLibraryChanges() {
        externalChangeObserver?.cancel()
        externalChangeObserver = nil
    }

    func refreshExternalLibraryChanges() { try? storage.refreshExternalChanges() }

    public func initialCatalogueComplete() throws -> Bool {
        if standalone { return true }
        return try getMeta("initialCatalogueComplete") == "true"
    }

    public func resetCatalogueProgress() throws {
        if shared != nil { return try resetSharedCatalogue() }
        try storage.transaction {
            try storage.execute("""
                DELETE FROM sync_meta WHERE key IN (
                    'catalogueCursor', 'catalogueReaderV6', 'initialCatalogueComplete', 'lastCatalogueOptimize',
                    'lastCatalogueOptimizeAttempt', 'lastCatalogueOptimizeDailyAttempt',
                    'lastCatalogueOptimizeIdleAttempt', 'catalogueStatisticsPending'
                )
                """)
            storage.markDownloadScopeReset()
            try setMeta("catalogueReset", UUID().uuidString)
        }
    }

    func catalogueProgress() throws -> (cursor: Int64, reset: String?) {
        try storage.transaction(readOnly: true) {
            let cursor = try getMeta("catalogueReaderV6") == "true" ? getMeta("catalogueCursor").flatMap(Int64.init) ?? 0 : 0
            return (cursor, try getMeta("catalogueReset"))
        }
    }

    var hasRecentPlaybackReport: Bool {
        // ListeningSession normally reports every 15 seconds.
        lastPlaybackReport.map { $0.duration(to: .now) < .seconds(30) } ?? false
    }

    func shouldPaceCatalogue(after writerHold: Duration) -> Bool {
        // Writer-stall target for ADR 0015 catalogue sync.
        writerHold > .milliseconds(100) && hasRecentPlaybackReport
    }

    @discardableResult
    func commitCataloguePage(subscriptions: [Subscription], episodes: [Episode], cursor: Int64?,
                             complete: Bool, reset: String?, measured: Bool = false) throws -> (writerHold: Duration, phases: [String: Duration]) {
        try Task.checkCancellation()
        if measured { storage.catalogueTimings = [:] }
        defer { storage.catalogueTimings = nil }
        // Time the work that occupies this actor, where position reports also write.
        let started = ContinuousClock.now
        try writeLibrary(subscriptions: subscriptions, episodes: episodes, cursor: cursor, catalogueComplete: complete, fromSync: true) {
            guard try getMeta("catalogueReset") == reset else { throw CancellationError() }
        }
        #if DEBUG
        let writerHold = catalogueWriterHoldsForTesting.isEmpty ? started.duration(to: .now) : catalogueWriterHoldsForTesting.removeFirst()
        #else
        let writerHold = started.duration(to: .now)
        #endif
        guard measured else { return (writerHold, [:]) }
        var timing = storage.catalogueTimings ?? [:]
        timing["optimize"] = .zero
        timing["writer"] = writerHold
        timing["longestBatch"] = writerHold
        return (writerHold, timing)
    }

    package func seedGettingStarted(_ views: [View], at: Int64) throws -> Bool {
        if shared != nil {
            // Rust records the Views, so the mark can't be made with them. Interrupted in between, the
            // next launch finds them and only makes the mark.
            guard try getMeta("macGettingStartedSeeded") == nil, try initialCatalogueComplete(),
                  try (standalone || getMeta("userCursor") != nil) else { return false }
            if try storage.query("SELECT 1 FROM view LIMIT 1").isEmpty,
               try storage.query("SELECT 1 FROM subscription LIMIT 1").isEmpty {
                try recordAll(views.map { .saveView(view: $0) }, at: at)
            }
            try storage.transaction { try setMeta("macGettingStartedSeeded", "true") }
            return true
        }
        return try storage.transaction {
            guard try getMeta("macGettingStartedSeeded") == nil, try initialCatalogueComplete(),
                  try (standalone || getMeta("userCursor") != nil) else { return false }
            if try storage.query("SELECT 1 FROM view LIMIT 1").isEmpty,
               try storage.query("SELECT 1 FROM subscription LIMIT 1").isEmpty {
                try recordAll(views.map { .saveView(view: $0) }, at: at)
            }
            try setMeta("macGettingStartedSeeded", "true")
            return true
        }
    }

    private func replaceState(_ state: State) throws {
        storage.markDownloadScopeReset()
        storage.requireStateSnapshot()
        try ProtocolValidation.validateDownloadRules(state)
        let rows = try StateIndex.stateToRows(state)
        for table in StateIndex.tables {
            try storage.execute("DELETE FROM \(table)")
            if storage.lastStatementChanges > 0 { storage.markStatePartChanged(table) }
            for row in rows[table] ?? [] { try storage.insert(table, row) }
        }
    }
    public func saveState(_ state: State) throws {
        let version: Int64 = try storage.transaction {
            try replaceState(state)
            try setMeta("stateTablesUnsynced", "true")
            return try storage.currentDataVersion()
        }
        tablesSyncedWithConfirmed = false
        cachedDataVersion = version
    }
    private func readStateRows(includingEntryIndex: Bool = true) throws -> StateRows {
        try storage.stateRows(includingEntryIndex: includingEntryIndex)
    }
    public func loadState() throws -> State { try StateIndex.rowsToState(readStateRows(includingEntryIndex: false)) }

    /// The caller holds the transaction that read these rows and updates the operation log.
    private func writeStateChanges(_ state: State, from before: StateRows) throws {
        try ProtocolValidation.validateDownloadRules(state)
        try writeStateRows(StateIndex.stateToRows(state), from: before, scoped: false)
    }

    func writeStateRows(_ after: StateRows, from before: StateRows, scoped: Bool) throws {
        storage.markDownloadStateResolved()
        if !scoped { storage.requireStateSnapshot() }
        for (table, columns) in StateIndex.tableKeys {
            func key(_ row: Row) throws -> [Data] {
                // SQLite's TEXT keys compare bytes, including for canonically equivalent strings.
                try columns.map { column in
                    guard let value = row[column]?.string else { throw DatabaseFailure(description: "Missing State key \(table).\(column)") }
                    return Data(value.utf8)
                }
            }
            let predicate = columns.map { "\($0) = ?" }.joined(separator: " AND ")
            var remaining = try Dictionary(uniqueKeysWithValues: (before[table] ?? []).map { (try key($0), $0) })
            for row in after[table] ?? [] {
                guard let previous = remaining.removeValue(forKey: try key(row)) else {
                    if scoped { storage.trackStateMetadata(table, row: row) }
                    storage.trackStateImpact(table: table, old: nil, new: row)
                    try writeState(table) { try storage.insert(table, row) }
                    continue
                }
                let changed = row.keys.filter { column in
                    guard !columns.contains(column) else { return false }
                    let old = previous[column], new = row[column]
                    if case let (.text(old)?, .text(new)?) = (old, new) { return !old.utf8.elementsEqual(new.utf8) }
                    return old != new
                }.sorted()
                guard !changed.isEmpty else { continue }
                if scoped { storage.trackStateMetadata(table, row: row) }
                storage.trackStateImpact(table: table, old: previous, new: row)
                let assignments = changed.map { "\($0) = ?" }.joined(separator: ", ")
                try writeState(table) {
                    try storage.execute("UPDATE \(table) SET \(assignments) WHERE \(predicate)", changed.map { row[$0]! } + columns.map { row[$0]! })
                }
            }
            for row in remaining.values {
                if scoped { storage.trackStateMetadata(table, row: row) }
                storage.trackStateImpact(table: table, old: row, new: nil)
                try writeState(table) { try storage.execute("DELETE FROM \(table) WHERE \(predicate)", columns.map { row[$0]! }) }
            }
        }
    }

    /// Rust writes State from the edits that this transaction queues, so then this only says what changes.
    private func writeState(_ table: String, _ write: () throws -> Void) throws {
        if shared == nil { try write() } else { storage.markStatePartChanged(table) }
    }
    @discardableResult
    public func ensureState(settings: PlaybackSettings = State.initial().playbackSettings) throws -> State {
        try storage.transaction {
            try initializeState(settings: settings)
            return try loadState()
        }
    }

    package func ensureStateExists() throws {
        // Even a transaction that writes nothing counts as a new revision.
        guard try storage.query("SELECT key FROM setting WHERE key = 'activePlaylistId'").isEmpty else { return }
        try storage.transaction { try initializeState(settings: State.initial().playbackSettings) }
    }

    private func initializeState(settings: PlaybackSettings) throws {
        if try storage.query("SELECT key FROM setting WHERE key = 'activePlaylistId'").isEmpty {
            try replaceState(.initial(settings: settings))
        }
    }

    public func evaluate(_ view: View, now: Int64) async throws -> [Row] {
        let compiled = ViewQuery.compile(view, now: now)
        if let reader { return try await reader.query(compiled) }
        return try storage.cancellable { try storage.query(compiled.sql, compiled.params) }
    }

    package func waitForPassiveCheckpoints() async {
        #if DEBUG
        passiveCheckpointWaits += 1
        #endif
        if let checkpoints = storage.checkpoints { await checkpoints.finishCurrentWork() }
    }

    package func writerCacheSpills() -> Int { storage.cacheSpills() }

    package func startStatementTiming() { storage.statementTimings = [:] }

    package func finishStatementTiming() -> [String: Duration] {
        defer { storage.statementTimings = nil }
        return storage.statementTimings ?? [:]
    }

    public func upsertLibrary(subscriptions: [Subscription], episodes: [Episode], cursor: Int64? = nil,
                              catalogueComplete: Bool = false) throws {
        try writeLibrary(subscriptions: subscriptions, episodes: episodes, cursor: cursor, catalogueComplete: catalogueComplete, fromSync: cursor != nil)
    }

    private func writeLibrary(subscriptions: [Subscription], episodes: [Episode], cursor: Int64?,
                              catalogueComplete: Bool, fromSync: Bool, validate: () throws -> Void = {}) throws {
        let interval = PerformanceSignposts.begin("DatabaseUpsertLibrary")
        defer { PerformanceSignposts.end("DatabaseUpsertLibrary", interval) }
        try storage.transaction {
            var timing = storage.catalogueTimingStart()
            try validate()
            if fromSync { storage.markCataloguePage(complete: catalogueComplete) }
            // The first Spotlight rebuild will enumerate these rows after sync.
            // A reset of a previously indexed Library still needs incremental changes.
            let firstCatalogue = if fromSync, !standalone {
                try !initialCatalogueComplete() && spotlightCheckpoint() == nil && getMeta("spotlightRebuildKind") == nil
            } else { false }
            if firstCatalogue { try setMeta("spotlightBulkCatalogue", "true") }
            storage.recordCatalogueTime("prepare", since: &timing)
            for s in subscriptions {
                var row: Row = [
                    "id": .text(s.id), "feed_url": .text(s.feedUrl), "title": .text(s.title), "title_folded": .text(Mentions.fold(s.title)),
                    "author": .optional(s.author), "description": .optional(s.description), "artwork_url": .optional(s.artwork?.url),
                    "subscribed_at": .integer(s.subscribedAt), "unsubscribed_at": .optional(s.unsubscribedAt),
                    "played_threshold": .optional(s.playedThreshold), "playback_settings": .text(try ProtocolJSON.encode(s.playbackSettings))
                ]
                if let websiteUrl = s.websiteUrl { row["website_url"] = .optional(websiteUrl) }
                try storage.insert("subscription", row, upsert: true)
            }
            storage.recordCatalogueTime("subscriptions", since: &timing)
            // Only rows with fetched chapters need a lookup. Fetch them in batches
            // before binding the per-Episode statements.
            var cached = try standalone ? [:] : cachedChapters(for: episodes.map(\.id))
            storage.recordCatalogueTime("chapterLookup", since: &timing)
            for e in episodes {
                let previous = cached[e.id]
                let chapters: String
                if let previous, previous.audioURL == e.audioUrl, previous.audioUpdatedAt == e.audioUpdatedAt {
                    chapters = e.chapters.isEmpty ? previous.chapters : try ProtocolJSON.encode(e.chapters)
                    cached[e.id] = CachedChapters(audioURL: e.audioUrl, audioUpdatedAt: e.audioUpdatedAt, chapters: chapters)
                } else {
                    chapters = e.chapters.isEmpty ? "[]" : try ProtocolJSON.encode(e.chapters)
                    cached.removeValue(forKey: e.id)
                }
                let title = Mentions.fold(e.title)
                // The server never learns of a cover that this Device found in a download.
                let artwork = """
                    coalesce(excluded.artwork_url, CASE WHEN episode.audio_url = excluded.audio_url
                        AND episode.audio_updated_at IS excluded.audio_updated_at
                        AND \(PictureInAudio.isOne("episode.artwork_url")) THEN episode.artwork_url END)
                    """
                try storage.execute("""
                    INSERT INTO episode (id, subscription_id, guid, title, title_folded, published, duration, audio_url,
                        artwork_url, chapters, audio_updated_at, website_url, description)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '')
                    ON CONFLICT(id) DO UPDATE SET
                        subscription_id = excluded.subscription_id, guid = excluded.guid, title = excluded.title,
                        title_folded = excluded.title_folded, published = excluded.published, duration = excluded.duration,
                        description = '', description_folded = '',
                        audio_url = excluded.audio_url, artwork_url = \(artwork), chapters = excluded.chapters,
                        audio_updated_at = excluded.audio_updated_at, website_url = CASE WHEN ?13 THEN excluded.website_url ELSE episode.website_url END,
                        chapters_fetched_at = CASE WHEN episode.audio_url = excluded.audio_url
                            AND episode.audio_updated_at IS excluded.audio_updated_at THEN episode.chapters_fetched_at END
                    WHERE episode.subscription_id IS NOT excluded.subscription_id OR episode.guid IS NOT excluded.guid
                        OR episode.title IS NOT excluded.title OR episode.title_folded IS NOT excluded.title_folded
                        OR episode.published IS NOT excluded.published OR episode.duration IS NOT excluded.duration
                        OR episode.audio_url IS NOT excluded.audio_url OR episode.artwork_url IS NOT \(artwork)
                        OR episode.chapters IS NOT excluded.chapters OR episode.audio_updated_at IS NOT excluded.audio_updated_at
                        OR (?13 AND episode.website_url IS NOT excluded.website_url)
                    """, [
                        .text(e.id), .text(e.subscriptionId), .text(e.guid), .text(e.title), .text(title),
                        .integer(e.published), .optional(e.duration), .text(e.audioUrl), .optional(e.artwork?.url),
                        .text(chapters), .optional(e.audioUpdatedAt), .optional(e.websiteUrl ?? nil), .integer(e.websiteUrl == nil ? 0 : 1)
                    ])
                let metadataChanged = storage.lastStatementChanges > 0
                try storage.execute("""
                    INSERT INTO episode_notes (episode_id, title_folded, description, description_folded) VALUES (?, '', ?, '')
                    ON CONFLICT(episode_id) DO UPDATE SET title_folded = '',
                        description = excluded.description, description_folded = '', search_pending = 1
                    WHERE episode_notes.description IS NOT excluded.description
                    """, [.text(e.id), .text(e.description)])
                if !metadataChanged, storage.lastStatementChanges > 0 { try storage.markEpisodeNotesChanged(e.id) }
            }
            storage.recordCatalogueTime("episodes", since: &timing)
            if firstCatalogue { try storage.execute("DELETE FROM sync_meta WHERE key = 'spotlightBulkCatalogue'") }
            if let cursor {
                try setMeta("catalogueCursor", String(cursor))
                try setMeta("catalogueReaderV6", "true")
                if catalogueComplete { try setMeta("initialCatalogueComplete", "true") }
            }
            storage.recordCatalogueTime("cursor", since: &timing)
        }
    }

    private struct CachedChapters {
        let audioURL: String
        let audioUpdatedAt: Int64?
        let chapters: String
    }

    private func cachedChapters(for ids: [String]) throws -> [String: CachedChapters] {
        var result: [String: CachedChapters] = [:]
        for start in stride(from: 0, to: ids.count, by: 500) {
            let batch = ids[start..<min(start + 500, ids.count)]
            let placeholders = batch.map { _ in "?" }.joined(separator: ",")
            let rows = try storage.read("""
                SELECT id, audio_url, audio_updated_at, chapters FROM episode INDEXED BY episode_chapters_fetched
                WHERE id IN (\(placeholders)) AND chapters_fetched_at IS NOT NULL
                """, batch.map(SQLValue.text)) { row in
                    (row.text(0)!, CachedChapters(audioURL: row.text(1)!, audioUpdatedAt: row.int(2), chapters: row.text(3)!))
                }
            for (id, chapters) in rows { result[id] = chapters }
        }
        return result
    }

    public func getMeta(_ key: String) throws -> String? {
        try storage.query("SELECT value FROM sync_meta WHERE key = ?", [.text(key)]).first?["value"]?.string
    }
    public func setMeta(_ key: String, _ value: String) throws {
        try storage.execute("INSERT INTO sync_meta (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value WHERE sync_meta.value IS NOT excluded.value", [.text(key), .text(value)])
        if (key == "initialCatalogueComplete" || key == "userCursor"), storage.lastStatementChanges > 0 {
            storage.requireStateSnapshot()
        }
    }
    public func installation() throws -> Device {
        try storage.transaction {
            let storedID = try getMeta("deviceId")
            let storedDate = try getMeta("registeredAt")
            let id = storedID ?? UUID().uuidString
            let at = storedDate.flatMap(Int64.init) ?? Int64(Date().timeIntervalSince1970 * 1000)
            if storedID == nil { try setMeta("deviceId", id) }
            if storedDate != String(at) { try setMeta("registeredAt", String(at)) }
            // The shared contract currently has no separate Apple kind.
            return Device(id: id, name: DeviceName.current, kind: .desktop, registeredAt: at)
        }
    }
    @discardableResult
    public func record(_ change: Change, at: Int64, id: String = UUID().uuidString) throws -> Operation {
        try recordAll([change], at: at, ids: [id])[0]
    }
    @discardableResult
    public func recordAll(_ changes: [Change], at: Int64, ids: [String]? = nil) throws -> [Operation] {
        #if PODLIST_STATE_BENCH
        let start = ContinuousClock.now
        defer { StateBenchmarkTrace.current?.add("recordAll", since: start) }
        #endif
        let ids = ids ?? changes.map { _ in UUID().uuidString }
        return try storage.transaction {
            let scope = StateWriteScope(changes, capturingInverse: false)
            let before = try scope.map { try storage.scopedStateRows($0) } ?? readStateRows()
            var state = try StateIndex.rowsToState(before)
            let operations = try appendOperations(changes, at: at, ids: ids) { operation in
                try applyLocalOperation(operation, to: &state, at: at)
            }
            if scope != nil { try writeScopedState(state, from: before) }
            else { try writeStateChanges(state, from: before) }
            return operations
        }
    }

    private func applyLocalOperation(_ operation: Operation, to state: inout State, at: Int64) throws {
        let change = operation.change
        if standalone {
            switch change {
            case .setSubscriptionOverrides where shared == nil: try applySubscriptionMetadata(change)
            case let .markSubscriptionPlayed(id):
                for row in try storage.query("SELECT id FROM episode WHERE subscription_id = ? ORDER BY published ASC", [.text(id)]) {
                    let episodeId = row["id"]!.string!
                    if state.episodeStates[episodeId]?.played == nil {
                        var concrete = operation
                        concrete.id += ":\(episodeId)"; concrete.change = .markPlayed(episodeId: episodeId, source: .user)
                        if shared == nil {
                            try storage.execute("INSERT INTO local_operation (id, operation) VALUES (?, ?)", [.text(concrete.id), .text(try ProtocolJSON.encode(concrete))])
                        }
                        state = StateRules.apply(state, change: concrete.change, at: at)
                    }
                }
            default: break
            }
        }
        state = StateRules.apply(state, change: change, at: at)
    }

    /// Append Operations in the original sequence under the caller's write transaction.
    func appendOperations(_ changes: [Change], at: Int64, ids: [String],
                          apply: (Operation) throws -> Void) throws -> [Operation] {
        guard ids.count == changes.count else { throw DatabaseFailure(description: "Operation ids must match Changes") }
        let device = try installation()
        var sequence = try getMeta(shared == nil ? "sequence" : "nextSequence").flatMap(Int64.init) ?? 0
        var operations: [Operation] = []
        for (index, (change, id)) in zip(changes, ids).enumerated() {
            try requireServerSupport(change)
            let operation = Operation(id: id, deviceId: device.id, sequence: sequence, recordedAt: at, change: change)
            try ProtocolValidation.validate(operation)
            sequence += 1
            if let writer = storage.shared {
                // Rust renames a restored Playlist itself if its name is taken.
                if case let .renamePlaylist(renamed, _) = change, index > 0, changes[index - 1] == .restorePlaylist(playlistId: renamed) {} else {
                    writer.edits.append(.init(change: change, id: id, at: at))
                }
            } else {
                try storage.execute("INSERT INTO \(standalone ? "local_operation" : "outbox") (id, operation) VALUES (?, ?)",
                                    [.text(id), .text(try ProtocolJSON.encode(operation))])
            }
            try apply(operation)
            operations.append(operation)
        }
        if shared == nil { try setMeta("sequence", String(sequence)) }
        return operations
    }

    package func recordPlaybackReport(_ changes: [Change], at: Int64, ids: [String]? = nil,
                                      isPlaying: Bool) throws {
        try recordAll(changes, at: at, ids: ids)
        #if PODLIST_STATE_BENCH
        StateBenchmarkTrace.current?.commit()
        #endif
        if isPlaying, changes.contains(where: {
            switch $0 {
            case .reportPosition, .recordListening: true
            default: false
            }
        }) { lastPlaybackReport = .now }
    }
    /// The confirmation's target must still be in Trash when the operation commits.
    public func purgePlaylist(_ id: String, at: Int64) throws {
        try storage.transaction {
            guard PlaylistRules.availableTrash(try loadState(), at: at).contains(where: { $0.playlist.id == id }) else {
                throw DatabaseFailure(description: "This Playlist is no longer in Trash.")
            }
            try record(.purgePlaylist(playlistId: id), at: at)
        }
    }

    /// Guard every enqueue path, including generic edits and Standalone bring-over.
    func requireServerSupport(_ change: Change) throws {
        guard !standalone else { return }
        let minimum = try SyncProtocol.minimumVersion(change)
        if try minimum > (getMeta("serverProtocolVersion").flatMap(Int.init) ?? SyncProtocol.legacyVersion) {
            throw ServerVersionRequired(minimum: minimum)
        }
    }

    /// Validate names, capture inverses and write all Operations in one local transaction.
    /// The builder sees current State, including edits arriving while UI work was queued.
    public func reversibleEdit(at: Int64, validateNames: Bool = true,
                               build: @Sendable (State) throws -> [Change]) throws -> [Change] {
        try reversibleEditWithRevision(at: at, validateNames: validateNames, build: build).inverse
    }

    package enum PlaylistEditTarget: Sendable {
        case active
        case id(String)
    }

    package func reversibleEditWithRevision(at: Int64, validateNames: Bool = true,
                                            changes: [Change]? = nil, playlistTarget: PlaylistEditTarget? = nil,
                                            build: @Sendable (State) throws -> [Change]) throws -> (inverse: [Change], revision: Int64) {
        let inverse = try applyReversibleEdit(at: at, validateNames: validateNames, reversing: false,
                                             explicit: changes, playlistTarget: playlistTarget, build: build).inverse
        #if PODLIST_STATE_BENCH
        StateBenchmarkTrace.current?.commit()
        #endif
        return (inverse, libraryRevision())
    }

    public struct ReversedEdit: Sendable {
        public let inverse: [Change]
        public let restoredPlaylistNames: [String]
        public let alreadyRestoredPlaylists: [Playlist]
        package let revision: Int64
        package let restoredEntries: [RestoredPlaylistEntries]
    }

    public enum RestoreFailure: Error { case noLongerInTrash }

    /// Apply a history step against current State and capture its opposite step.
    public func reverseEdit(_ changes: [Change], at: Int64, collectRestoredEntries: Bool = true) throws -> ReversedEdit {
        let result = try applyReversibleEdit(at: at, validateNames: true, reversing: true, collectRestoredEntries: collectRestoredEntries, explicit: changes) { _ in changes }
        #if PODLIST_STATE_BENCH
        StateBenchmarkTrace.current?.commit()
        #endif
        return ReversedEdit(inverse: result.inverse, restoredPlaylistNames: result.restoredPlaylistNames,
                            alreadyRestoredPlaylists: result.alreadyRestoredPlaylists, revision: libraryRevision(),
                            restoredEntries: result.restoredEntries)
    }

    private func applyReversibleEdit(at: Int64, validateNames: Bool, reversing: Bool,
                                     collectRestoredEntries: Bool = false, explicit: [Change]? = nil,
                                     playlistTarget: PlaylistEditTarget? = nil, build: @Sendable (State) throws -> [Change])
        throws -> (inverse: [Change], restoredPlaylistNames: [String], alreadyRestoredPlaylists: [Playlist],
                   restoredEntries: [RestoredPlaylistEntries]) {
        try storage.transaction {
            var requested = explicit
            if let playlistTarget {
                var scope = StateWriteScope()
                let id: String
                switch playlistTarget {
                case let .id(playlistID): id = playlistID
                case .active:
                    let rows = try storage.scopedStateRows(scope, includeEntries: false)
                    id = try StateIndex.rowsToState(rows).activePlaylistId
                }
                scope.playlists.insert(id)
                let rows = try storage.scopedStateRows(scope, includeEntries: false)
                requested = try build(StateIndex.rowsToState(rows))
            }
            if let requested, let scope = StateWriteScope(requested, capturingInverse: true) {
                let result = try applyScopedReversibleEdit(requested, scope: scope, at: at,
                                                          collectRestoredEntries: collectRestoredEntries)
                return (result.inverse, [], [], result.restored)
            }

            let beforeRows = try readStateRows()
            let original = try StateIndex.rowsToState(beforeRows)
            let changes = try build(original)
            var state = original
            var inverse: [Change] = []
            var restoredIDs = Set<String>()
            var alreadyRestored: [Playlist] = []
            var appendedAny = false
            for (index, requested) in changes.enumerated() {
                #if PODLIST_STATE_BENCH
                try StateBenchmarkTrace.current?.checkBudget()
                #endif
                let expanded: [Change]
                if case let .restorePlaylist(id) = requested {
                    if reversing, let playlist = state.playlists.first(where: { $0.id == id }) {
                        // The requested restoration is already reflected in State. The
                        // opposite history step still needs to be able to delete it.
                        inverse.insert(.deletePlaylist(playlistId: id), at: 0)
                        alreadyRestored.append(playlist)
                        continue
                    }
                    guard PlaylistRules.availableTrash(state, at: at).contains(where: { $0.playlist.id == id }) else {
                        if reversing { throw RestoreFailure.noLongerInTrash }
                        throw DatabaseFailure(description: "This Playlist is no longer in Trash.")
                    }
                    expanded = PlaylistNames.restoreChanges(state, id: id, at: at)
                    if reversing { restoredIDs.insert(id) }
                } else if case let .reportPosition(id, episode, position, _, listening) = requested {
                    expanded = [.reportPosition(playlistId: id, episodeId: episode, position: position, listenedAt: at, listening: listening)]
                } else { expanded = [requested] }

                let deletedLater: Bool
                if case let .renamePlaylist(id, _) = requested {
                    deletedLater = changes.dropFirst(index + 1).contains(.deletePlaylist(playlistId: id))
                } else { deletedLater = false }
                if validateNames && !deletedLater {
                    switch requested {
                    case let .createPlaylist(_, name, _):
                        if let problem = PlaylistNames.problem(name, playlists: state.playlists) { throw DatabaseFailure(description: problem) }
                    case let .renamePlaylist(id, name):
                        guard let playlist = state.playlists.first(where: { $0.id == id }), !playlist.isDefault else {
                            throw DatabaseFailure(description: "This Playlist cannot be renamed.")
                        }
                        if reversing, playlist.name == name {
                            // A synced name collision does not prevent keeping the current name.
                            inverse.insert(requested, at: 0)
                            continue
                        }
                        if let problem = PlaylistNames.problem(name, playlists: state.playlists, excluding: id) { throw DatabaseFailure(description: problem) }
                    default: break
                    }
                }
                if case let .setSubscriptionOverrides(id, _, _) = requested,
                   let sub = try readSubscription(id: id) {
                    inverse.insert(.setSubscriptionOverrides(subscriptionId: id, playbackSettings: sub.playbackSettings, playedThreshold: sub.playedThreshold), at: 0)
                } else if !deletedLater { inverse = EditUndo.inverse(state, change: requested, at: at) + inverse }
                if !expanded.isEmpty {
                    _ = try appendOperations(expanded, at: at, ids: expanded.map { _ in UUID().uuidString }) { operation in
                        try applyLocalOperation(operation, to: &state, at: at)
                    }
                    appendedAny = true
                }
            }
            if appendedAny {
                try writeStateChanges(state, from: beforeRows)
            }
            let restoredNames = !restoredIDs.isEmpty ? state.playlists.filter { restoredIDs.contains($0.id) }.map(\.name) : []
            let alreadyRestoredIDs = Set(alreadyRestored.map(\.id))
            let entries = collectRestoredEntries ?
                RestoredPlaylistEntries.between(original, and: state).filter { !alreadyRestoredIDs.contains($0.playlistID) } : []
            return (inverse, restoredNames, alreadyRestored, entries)
        }
    }

    private func applySubscriptionMetadata(_ change: Change) throws {
        if case let .setSubscriptionOverrides(id, settings, threshold) = change {
            try storage.execute("""
                UPDATE subscription SET playback_settings = ?1, played_threshold = ?2
                WHERE id = ?3 AND (playback_settings IS NOT ?1 OR played_threshold IS NOT ?2)
                """, [.text(try ProtocolJSON.encode(settings)), .optional(threshold), .text(id)])
        }
    }

    public func outbox() throws -> [Operation] {
        try storage.query("SELECT operation FROM outbox ORDER BY seq").map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!) }
    }

    private struct PositionReport {
        let playlistID: String
        let episodeID: String
        let listenedAt: Int64
        let listening: [ListeningAmount]?

        init?(_ operation: Operation) {
            guard case let .reportPosition(playlistID, episodeID, _, listenedAt, listening) = operation.change else {
                return nil
            }
            self.playlistID = playlistID
            self.episodeID = episodeID
            self.listenedAt = listenedAt
            self.listening = listening
        }
    }

    /// Folds reports between retained Timeline points. The last report in each uninterrupted
    /// run still sets the final position. Listening-only operations can merge with each other.
    public static func coalesceOperations(_ operations: [Operation], initialState: State = .initial()) -> [Operation] {
        coalesceOperations(operations, loadState: { initialState })
    }

    private static func coalesceOperations(
        _ operations: [Operation], loadState: () throws -> State
    ) rethrows -> [Operation] {
        var state: State?
        var result: [Operation] = []
        result.reserveCapacity(operations.count)
        var index = 0
        while index < operations.count {
            let first = operations[index]
            if let report = PositionReport(first) {
                var end = index + 1
                var lastListenedAt = report.listenedAt
                while end < operations.count, let next = PositionReport(operations[end]),
                      operations[end].deviceId == first.deviceId,
                      next.playlistID == report.playlistID, next.episodeID == report.episodeID,
                      next.listenedAt >= lastListenedAt, operations[end].recordedAt >= operations[end - 1].recordedAt {
                    lastListenedAt = next.listenedAt
                    end += 1
                }
                // Load and replay the baseline only when an interior report could be removed.
                if end - index > 2 && state == nil {
                    state = StateRules.replay(try loadState(), operations: Array(operations[..<index])).state
                }
                let playlist = state?.playlists.first { $0.id == report.playlistID }
                let canFold = playlist?.entries.contains { $0.episodeId == report.episodeID } == true
                for offset in index..<end {
                    let operation = operations[offset]
                    let interior = canFold && offset > index && offset < end - 1
                    let before = interior ? state?.playlists.first { $0.id == report.playlistID }?.timeline : nil
                    state = state.map { StateRules.apply($0, change: operation.change, at: operation.recordedAt) }
                    if interior, before == state?.playlists.first(where: { $0.id == report.playlistID })?.timeline {
                        if let amounts = PositionReport(operation)?.listening, !amounts.isEmpty,
                           case let .reportPosition(playlist, episode, position, at, listening) = result[result.count - 1].change {
                            result[result.count - 1].change = .reportPosition(
                                playlistId: playlist, episodeId: episode, position: position, listenedAt: at,
                                listening: Listening.coalesce((listening ?? []) + amounts)
                            )
                        }
                    } else {
                        result.append(operation)
                    }
                }
                index = end
            } else {
                state = state.map { StateRules.apply($0, change: first.change, at: first.recordedAt) }
                if let previous = result.last, previous.deviceId == first.deviceId,
                   case let .recordListening(earlier) = previous.change, case let .recordListening(later) = first.change {
                    var merged = first
                    merged.change = .recordListening(amounts: Listening.coalesce(earlier + later))
                    result[result.count - 1] = merged
                } else {
                    result.append(first)
                }
                index += 1
            }
        }
        return result
    }

    /// Operations at or below `pushedOutboxSeq` are replayed only to establish the prior State.
    /// Their IDs and payloads are kept intact for retries after a failed pull.
    public func coalesceOutbox() throws -> [Operation] {
        let outcome: (ops: [Operation], coalesced: Bool) = try storage.transaction {
            let pushedSeq = try getMeta("pushedOutboxSeq").flatMap(Int64.init) ?? 0
            let rows = try storage.query("SELECT seq, operation FROM outbox ORDER BY seq")
            let entries = try rows.map { row in
                (seq: row["seq"]!.int!, op: try ProtocolJSON.decode(Operation.self, from: row["operation"]!.string!))
            }
            let attempted = entries.prefix { $0.seq <= pushedSeq }
            let pending = entries.dropFirst(attempted.count)
            let compacted = try Self.coalesceOperations(pending.map(\.op)) {
                StateRules.replay(try confirmedState() ?? .initial(), operations: attempted.map(\.op)).state
            }
            let result = attempted.map(\.op) + compacted
            guard compacted.count < pending.count else { return (result, false) }

            let kept = Dictionary(uniqueKeysWithValues: compacted.map { ($0.id, $0) })
            for entry in pending {
                if let operation = kept[entry.op.id] {
                    if operation != entry.op {
                        try storage.execute("UPDATE outbox SET operation = ? WHERE seq = ?",
                                            [.text(try ProtocolJSON.encode(operation)), .integer(entry.seq)])
                    }
                } else {
                    try storage.execute("DELETE FROM outbox WHERE seq = ?", [.integer(entry.seq)])
                }
            }
            try setMeta("outboxCoalescedPending", "true")
            return (result, true)
        }
        if outcome.coalesced {
            tablesSyncedWithConfirmed = false
        }
        return outcome.ops
    }

    /// Marks the given outbox snapshot as having been attempted in a push so subsequent retries
    /// preserve exact Operation IDs and never coalesce already-sent listening amounts into a new ID.
    func markOutboxPushAttempted(_ sent: [Operation]) throws {
        guard !sent.isEmpty else { return }
        try storage.transaction {
            let current = try getMeta("pushedOutboxSeq").flatMap(Int64.init) ?? 0
            var maxSeq = current
            for operation in sent {
                if let seq = try storage.query("SELECT seq FROM outbox WHERE id = ?", [.text(operation.id)]).first?["seq"]?.int,
                   seq > maxSeq {
                    maxSeq = seq
                }
            }
            if maxSeq > current {
                try setMeta("pushedOutboxSeq", String(maxSeq))
            }
        }
    }
    private func invalidateSyncCaches(markUnsynced: Bool) {
        cachedConfirmedState = nil
        cachedConfirmedDelta = nil
        cachedSeenOperations = nil
        if markUnsynced { tablesSyncedWithConfirmed = false }
    }

    /// Returns the effective state sync cursor (`max(userCursor, userCursorDelta)` when an
    /// uncompacted delta is active and consistent with `compactedCursor`, otherwise `userCursor`).
    public func userCursor() throws -> Int64? {
        try storage.transaction(readOnly: true) {
            let baseCursor = try getMeta("userCursor").flatMap(Int64.init)
            let compactedCursor = try getMeta("compactedCursor").flatMap(Int64.init)
            let deltaCursor = try getMeta("userCursorDelta").flatMap(Int64.init)
            if let deltaCursor, let compactedCursor, baseCursor == compactedCursor {
                return max(baseCursor ?? 0, deltaCursor)
            }
            return baseCursor
        }
    }

    private func readConfirmedStateInTransaction(deltaIsValid: Bool, cachedDelta: [Operation]?) throws -> (state: State?, delta: [Operation]) {
        let baseRaw = try getMeta("confirmedState")
        let delta: [Operation]
        if deltaIsValid {
            if let cachedDelta {
                delta = cachedDelta
            } else if let raw = try getMeta("confirmedDelta") {
                delta = try ProtocolJSON.decode([Operation].self, from: raw)
            } else {
                delta = []
            }
        } else {
            delta = []
        }
        if baseRaw == nil && delta.isEmpty { return (nil, []) }
        let base = try baseRaw.map { try ProtocolJSON.decode(State.self, from: $0) } ?? .initial()
        let state = delta.isEmpty ? base : StateRules.replay(base, operations: delta).state
        return (state, delta)
    }

    public func confirmedState() throws -> State? {
        try storage.transaction(readOnly: true) {
            let version = try storage.currentDataVersion()
            if let cachedDataVersion, version != cachedDataVersion {
                invalidateSyncCaches(markUnsynced: true)
            }
            let baseCursor = try getMeta("userCursor").flatMap(Int64.init)
            let compactedCursor = try getMeta("compactedCursor").flatMap(Int64.init)
            let deltaIsValid = compactedCursor != nil && baseCursor == compactedCursor
            if !deltaIsValid && cachedConfirmedDelta?.isEmpty == false {
                invalidateSyncCaches(markUnsynced: true)
            }
            if let cachedConfirmedState {
                cachedDataVersion = version
                return cachedConfirmedState
            }
            let loaded = try readConfirmedStateInTransaction(deltaIsValid: deltaIsValid, cachedDelta: cachedConfirmedDelta)
            cachedConfirmedState = loaded.state
            cachedConfirmedDelta = loaded.delta
            cachedDataVersion = version
            return loaded.state
        }
    }

    public func saveConfirmed(_ state: State, cursor: Int64) throws {
        try ProtocolValidation.validateDownloadRules(state)
        let version: Int64 = try storage.transaction {
            let version = try storage.currentDataVersion()
            try setMeta("confirmedState", ProtocolJSON.encodeCompact(state))
            try storage.execute("DELETE FROM sync_meta WHERE key IN ('confirmedDelta', 'userCursorDelta', 'compactedCursor')")
            try setMeta("userCursor", String(cursor))
            try setMeta("stateTablesUnsynced", "true")
            return version
        }
        cachedConfirmedState = state
        cachedConfirmedDelta = []
        tablesSyncedWithConfirmed = false
        cachedDataVersion = version
    }

    /// Only the outbox snapshot actually sent is acknowledged; edits made during HTTP are replayed.
    public func commitPull(_ page: PullPage, sent: [Operation]) throws {
        // Zero-write idle fast path: verify data_version, baseline, and sync consistency in one read snapshot.
        if page.snapshot == nil && page.operations.isEmpty && sent.isEmpty {
            let canSkipWrite: Bool = try storage.transaction(readOnly: true) {
                let version = try storage.currentDataVersion()
                guard let cachedDataVersion, version == cachedDataVersion, tablesSyncedWithConfirmed else {
                    return false
                }
                guard try getMeta("stateTablesUnsynced") != "true",
                      try getMeta("outboxCoalescedPending") != "true",
                      try getMeta("confirmedState") != nil,
                      let baseCursor = try getMeta("userCursor").flatMap(Int64.init) else {
                    return false
                }
                let compactedCursor = try getMeta("compactedCursor").flatMap(Int64.init)
                let deltaCursor = try getMeta("userCursorDelta").flatMap(Int64.init)
                let hasDeltaRow = try getMeta("confirmedDelta") != nil
                if hasDeltaRow {
                    guard compactedCursor == baseCursor else { return false }
                    return deltaCursor == page.cursor
                } else {
                    guard deltaCursor == nil && compactedCursor == nil else { return false }
                    return baseCursor == page.cursor
                }
            }
            if canSkipWrite { return }
        }

        struct PullCacheUpdate {
            var confirmedState: State?
            var confirmedDelta: [Operation]?
            var seenOperations: Set<String>?
            var tablesSynced: Bool
            var dataVersion: Int64
        }

        let cacheUpdate: PullCacheUpdate = try storage.transaction {
            let version = try storage.currentDataVersion()
            var inMemorySynced = tablesSyncedWithConfirmed
            var localCachedConfirmedState = cachedConfirmedState
            var localCachedConfirmedDelta = cachedConfirmedDelta
            var localCachedSeenOperations = cachedSeenOperations
            if let cachedDataVersion, version != cachedDataVersion {
                invalidateSyncCaches(markUnsynced: true)
                localCachedConfirmedState = nil
                localCachedConfirmedDelta = nil
                localCachedSeenOperations = nil
                inMemorySynced = false
            }

            let baseCursor = try getMeta("userCursor").flatMap(Int64.init)
            let compactedCursor = try getMeta("compactedCursor").flatMap(Int64.init)
            let hasDeltaRow = try getMeta("confirmedDelta") != nil
            let hasDeltaCursor = try getMeta("userCursorDelta") != nil
            let hasDeltaKeys = hasDeltaRow || hasDeltaCursor || compactedCursor != nil
            let deltaStale = hasDeltaKeys && (compactedCursor == nil || baseCursor != compactedCursor)
            let deltaIsValid = hasDeltaRow && !deltaStale
            if deltaStale {
                localCachedConfirmedState = nil
                localCachedConfirmedDelta = nil
                inMemorySynced = false
            }
            let hasConfirmedState = try localCachedConfirmedState != nil || getMeta("confirmedState") != nil
            let hasBaseline = hasConfirmedState && baseCursor != nil
            let unsyncedFlag = try getMeta("stateTablesUnsynced") == "true"
            let coalescedPending = try getMeta("outboxCoalescedPending") == "true"
            let canUseFastPath = inMemorySynced && !unsyncedFlag && !coalescedPending && !deltaStale && hasBaseline

            // Idle cursor-only advance when tables are already reconciled with an established baseline.
            if page.snapshot == nil && page.operations.isEmpty && sent.isEmpty && canUseFastPath {
                if deltaIsValid {
                    try setMeta("userCursorDelta", String(page.cursor))
                } else {
                    try setMeta("userCursor", String(page.cursor))
                }
                return PullCacheUpdate(
                    confirmedState: localCachedConfirmedState,
                    confirmedDelta: localCachedConfirmedDelta,
                    seenOperations: localCachedSeenOperations,
                    tablesSynced: true,
                    dataVersion: version
                )
            }

            let seen: Set<String>
            if page.snapshot != nil {
                seen = []
            } else if let cached = localCachedSeenOperations {
                seen = cached
            } else {
                seen = try getMeta("seenOperations").map { try ProtocolJSON.decode(Set<String>.self, from: $0) } ?? []
            }

            var seenAfter = seen
            var newOps: [Operation] = []
            newOps.reserveCapacity(page.operations.count)
            for op in page.operations {
                if seenAfter.insert(op.id).inserted { newOps.append(op) }
            }

            // Accepted metadata intentions must survive a later catalogue-pull failure too.
            let returnedIDs = Set(page.operations.map(\.id))
            for operation in sent where !returnedIDs.contains(operation.id) { try applySubscriptionMetadata(operation.change) }
            for operation in page.operations { try applySubscriptionMetadata(operation.change) }
            for operation in sent { try storage.execute("DELETE FROM outbox WHERE id = ?", [.text(operation.id)]) }

            let remainingOutbox = try outbox()

            func persistIncrementalDelta(_ ops: [Operation], cursor: Int64) throws -> (state: State?, delta: [Operation]) {
                var nextDelta: [Operation]
                if deltaIsValid {
                    if let cached = localCachedConfirmedDelta {
                        nextDelta = cached
                    } else if let raw = try getMeta("confirmedDelta") {
                        nextDelta = try ProtocolJSON.decode([Operation].self, from: raw)
                    } else {
                        nextDelta = []
                    }
                } else {
                    nextDelta = []
                }
                nextDelta.append(contentsOf: ops)
                var nextCachedState = localCachedConfirmedState
                if let existing = nextCachedState {
                    nextCachedState = StateRules.replay(existing, operations: ops).state
                }
                if nextDelta.count >= Self.confirmedDeltaCompactionThreshold {
                    let compacted: State
                    if let existing = nextCachedState {
                        compacted = existing
                    } else {
                        let base = try getMeta("confirmedState").map { try ProtocolJSON.decode(State.self, from: $0) } ?? .initial()
                        compacted = StateRules.replay(base, operations: nextDelta).state
                    }
                    try setMeta("confirmedState", ProtocolJSON.encodeCompact(compacted))
                    try storage.execute("DELETE FROM sync_meta WHERE key IN ('confirmedDelta', 'userCursorDelta', 'compactedCursor')")
                    try setMeta("userCursor", String(cursor))
                    return (compacted, [])
                } else {
                    try setMeta("compactedCursor", String(baseCursor!))
                    try setMeta("confirmedDelta", ProtocolJSON.encodeCompact(nextDelta))
                    try setMeta("userCursorDelta", String(cursor))
                    return (nextCachedState, nextDelta)
                }
            }

            if page.snapshot == nil && remainingOutbox.isEmpty && canUseFastPath {
                // Sub-case A: Duplicate pull with nothing sent and no unseen operations.
                if sent.isEmpty && newOps.isEmpty {
                    if deltaIsValid {
                        try setMeta("userCursorDelta", String(page.cursor))
                    } else {
                        try setMeta("userCursor", String(page.cursor))
                    }
                    return PullCacheUpdate(
                        confirmedState: localCachedConfirmedState,
                        confirmedDelta: localCachedConfirmedDelta,
                        seenOperations: seenAfter,
                        tablesSynced: true,
                        dataVersion: version
                    )
                }

                // Sub-case B: Exact echo of uncoalesced `sent` — local tables already reflect these operations.
                if !sent.isEmpty && newOps.count == sent.count && newOps == sent {
                    let updated = try persistIncrementalDelta(newOps, cursor: page.cursor)
                    try setMeta("seenOperations", ProtocolJSON.encodeCompact(seenAfter.sorted()))
                    return PullCacheUpdate(
                        confirmedState: updated.state,
                        confirmedDelta: updated.delta,
                        seenOperations: seenAfter,
                        tablesSynced: true,
                        dataVersion: version
                    )
                }

                // Sub-case C: Pure remote scoped operations — read and diff only touched rows.
                if sent.isEmpty, let scope = StateWriteScope(newOps.map(\.change), capturingInverse: false) {
                    let before = try storage.scopedStateRows(scope)
                    let settingKeys = Set((before["setting"] ?? []).compactMap { $0["key"]?.string })
                    if settingKeys.contains("activePlaylistId") && settingKeys.contains("playbackSettings") {
                        let scopedBase = try StateIndex.rowsToState(before)
                        let replayed = StateRules.replay(scopedBase, operations: newOps, applied: seen)
                        try writeScopedState(replayed.state, from: before)
                        let updated = try persistIncrementalDelta(newOps, cursor: page.cursor)
                        try setMeta("seenOperations", ProtocolJSON.encodeCompact(seenAfter.sorted()))
                        return PullCacheUpdate(
                            confirmedState: updated.state,
                            confirmedDelta: updated.delta,
                            seenOperations: seenAfter,
                            tablesSynced: true,
                            dataVersion: version
                        )
                    }
                }
            }

            // Full path: snapshot replacement, unscoped/coalesced changes, unsynced tables, or concurrent edits.
            let base: State
            if let snapshot = page.snapshot {
                base = snapshot
            } else if let cached = localCachedConfirmedState {
                base = cached
            } else {
                base = try readConfirmedStateInTransaction(deltaIsValid: deltaIsValid, cachedDelta: localCachedConfirmedDelta).state ?? .initial()
            }
            let replayed = StateRules.replay(base, operations: page.operations, applied: seen)
            try setMeta("confirmedState", ProtocolJSON.encodeCompact(replayed.state))
            try storage.execute("DELETE FROM sync_meta WHERE key IN ('confirmedDelta', 'userCursorDelta', 'compactedCursor', 'outboxCoalescedPending', 'stateTablesUnsynced')")
            try setMeta("seenOperations", ProtocolJSON.encodeCompact(replayed.applied.sorted()))
            try setMeta("userCursor", String(page.cursor))
            let localState = remainingOutbox.isEmpty ? replayed.state : StateRules.replay(replayed.state, operations: remainingOutbox).state
            try writeStateChanges(localState, from: readStateRows())
            return PullCacheUpdate(
                confirmedState: replayed.state,
                confirmedDelta: [],
                seenOperations: replayed.applied,
                tablesSynced: true,
                dataVersion: version
            )
        }
        cachedConfirmedState = cacheUpdate.confirmedState
        cachedConfirmedDelta = cacheUpdate.confirmedDelta
        cachedSeenOperations = cacheUpdate.seenOperations
        tablesSyncedWithConfirmed = cacheUpdate.tablesSynced
        cachedDataVersion = cacheUpdate.dataVersion
    }
}


extension SQLite {
    func stateRows(includingEntryIndex: Bool, includingEpisodeFacts: Bool = true) throws -> StateRows {
        var rows: StateRows = [:]
        for table in StateIndex.tables where (includingEntryIndex || table != "entry_index") &&
            (includingEpisodeFacts || table != "episode_state") {
            rows[table] = try query("SELECT * FROM \(table) ORDER BY rowid")
        }
        return rows
    }
}
