import Foundation
import PodListDomain
import struct PodListDomain.Operation

/// All connection use and multi-table commits are isolated to this actor; HTTP never holds a transaction.
public actor LocalDatabase {
    let storage: SQLite
    let standalone: Bool
    let reader: CatalogueReader?
    let countReader: CatalogueReader?
    let metadataReader: CatalogueReader?
    nonisolated let publishedRevision: PublishedLibraryRevision
    #if os(macOS)
    nonisolated let pasteboardLookup: EpisodePasteboardLookup?
    #endif
    private var externalChangeObserver: Task<Void, Never>?

    public init(path: String, standalone: Bool = false) throws {
        let canonical = LibraryWriter.canonicalPath(path)
        let reservation = try canonical.map(LibraryWriter.init(path:))
        let path = canonical ?? path
        let storage = try SQLite(path: path)
        storage.writerReservation = reservation
        try storage.execute("PRAGMA journal_mode = WAL")
        try storage.execute("PRAGMA synchronous = NORMAL")
        try storage.execute("PRAGMA cache_size = -65536")
        try storage.execute("PRAGMA foreign_keys = ON")
        // Keep catalogue statistics cheap even on SQLite versions that do
        // not apply a temporary analysis limit for PRAGMA optimize.
        try storage.execute("PRAGMA analysis_limit = 400")
        try storage.execute("CREATE TABLE IF NOT EXISTS apple_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
        for (scope, migrations) in [("shared", SharedSchema.migrations), ("client", SharedSchema.clientMigrations), ("device", SharedSchema.deviceMigrations), ("apple", SharedSchema.appleMigrations)] {
            for migration in migrations {
                try storage.transaction {
                    if try storage.query("SELECT id FROM apple_migration WHERE scope = ? AND id = ?", [.text(scope), .integer(Int64(migration.id))]).isEmpty {
                        for sql in migration.statements { try storage.execute(sql) }
                        if scope == "shared" && migration.id == 4 { try Self.backfillMentions(storage) }
                        if scope == "apple" && migration.id == 6 { try Self.migrateSearchText(storage) }
                        try storage.execute("INSERT INTO apple_migration (scope, id, name) VALUES (?, ?, ?)", [.text(scope), .integer(Int64(migration.id)), .text(migration.name)])
                    }
                }
            }
        }
        self.storage = storage
        self.reader = path == ":memory:" || path.isEmpty ? nil : try CatalogueReader(path: path)
        // Sidebar and draft COUNTs can scan a large catalogue. Keep the
        // viewport reader available while a count is in flight.
        self.countReader = self.reader == nil ? nil : try CatalogueReader(path: path)
        self.metadataReader = self.reader == nil ? nil : try CatalogueReader(path: path)
        self.standalone = standalone
        let publishedRevision = PublishedLibraryRevision(try storage.libraryRevision())
        self.publishedRevision = publishedRevision
        #if os(macOS)
        pasteboardLookup = reader == nil ? nil : try? EpisodePasteboardLookup(path: path)
        #endif
        try storage.transaction {
            // Pre-validation clients offered zero. Preserve All New intent by removing the cap.
            try storage.execute("UPDATE download_rule SET keep_at_most = NULL WHERE keep_at_most < 1 OR keep_at_most > 9007199254740991")
            try storage.execute("DELETE FROM download_rule WHERE subscription_id = '' OR device_id = '' OR mode NOT IN ('never', 'onEntry', 'allNew') OR since < 0 OR since > 9007199254740991")
            for table in ["outbox", "local_operation"] {
                for row in try storage.query("SELECT id, operation FROM \(table) ORDER BY seq") {
                    guard var operation = try? ProtocolJSON.decode(Operation.self, from: row["operation"]!.string!) else {
                        try storage.execute("DELETE FROM \(table) WHERE id = ?", [row["id"]!]); continue
                    }
                    if case var .setDownloadRule(rule) = operation.change, let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 {
                        rule.keepAtMost = nil; operation.change = .setDownloadRule(rule: rule)
                    }
                    if (try? ProtocolValidation.validate(operation)) != nil {
                        try storage.execute("UPDATE \(table) SET operation = ? WHERE id = ?", [.text(try ProtocolJSON.encode(operation)), row["id"]!])
                    } else { try storage.execute("DELETE FROM \(table) WHERE id = ?", [row["id"]!]) }
                }
            }
            if let raw = try storage.query("SELECT value FROM sync_meta WHERE key = 'confirmedState'").first?["value"]?.string,
               var confirmed = try? ProtocolJSON.decode(State.self, from: raw) {
                confirmed.downloadRules = confirmed.downloadRules.compactMap { original in
                    var rule = original
                    if let cap = rule.keepAtMost, cap < 1 || cap > 9_007_199_254_740_991 { rule.keepAtMost = nil }
                    return (try? ProtocolValidation.validate(rule)) != nil ? rule : nil
                }
                try storage.execute("UPDATE sync_meta SET value = ? WHERE key = 'confirmedState'", [.text(try ProtocolJSON.encode(confirmed))])
            }
        }
        try storage.startLibraryJournal(publishedRevision: publishedRevision)
        if path != ":memory:", !path.isEmpty { storage.usePassiveCheckpoints(path: path) }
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
        try storage.transaction {
            try storage.execute("""
                DELETE FROM sync_meta WHERE key IN (
                    'catalogueCursor', 'catalogueReaderV6', 'initialCatalogueComplete', 'lastCatalogueOptimize'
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

    @discardableResult
    func commitCataloguePage(subscriptions: [Subscription], episodes: [Episode], cursor: Int64?,
                             complete: Bool, reset: String?, measured: Bool = false) async throws -> [String: Duration] {
        let batchSize = 250
        let savedCursor = try getMeta("catalogueCursor")
        var phases: [String: Duration] = [:]
        // Keep the server cursor on the previous complete page until every
        // batch succeeds. A retry can safely upsert a partially saved page.
        for start in stride(from: 0, to: max(1, episodes.count), by: batchSize) {
            // Let pending checkpoint I/O finish before adding more bulk
            // writes. The writer can service position reports while we wait.
            await storage.checkpoints?.finishCurrentWork()
            try Task.checkCancellation()
            let end = min(start + batchSize, episodes.count)
            let last = end == episodes.count
            let timing = try commitCatalogueBatch(subscriptions: start == 0 ? subscriptions : [], episodes: Array(episodes[start..<end]),
                cursor: last ? cursor : nil, complete: last && complete, reset: reset, savedCursor: savedCursor, measured: measured)
            phases.merge(timing, uniquingKeysWith: +)
            if let writer = timing["writer"] { phases["longestBatch"] = max(phases["longestBatch", default: .zero], writer) }
            if !last { await Task.yield() }
        }
        return phases
    }

    private func commitCatalogueBatch(subscriptions: [Subscription], episodes: [Episode], cursor: Int64?,
                                      complete: Bool, reset: String?, savedCursor: String?, measured: Bool) throws -> [String: Duration] {
        let started: ContinuousClock.Instant? = measured ? .now : nil
        if measured { storage.catalogueTimings = [:] }
        defer { storage.catalogueTimings = nil }
        try writeLibrary(subscriptions: subscriptions, episodes: episodes, cursor: cursor, catalogueComplete: complete, fromSync: true) {
            guard try getMeta("catalogueReset") == reset, try getMeta("catalogueCursor") == savedCursor else { throw CancellationError() }
        }
        if !complete, savedCursor == nil, let cursor, cursor > 0 {
            // Seed planner statistics while the first page is still small.
            // The full catalogue may outgrow the maintenance time budget.
            var timing = storage.catalogueTimingStart()
            try? sampleCatalogueStatistics(allTables: true)
            storage.recordCatalogueTime("optimize", since: &timing)
        }
        guard let started else { return [:] }
        var timing = storage.catalogueTimings ?? [:]
        timing["writer"] = started.duration(to: .now)
        return timing
    }

    private func optimizeCatalogue() throws {
        let now = Int64(Date().timeIntervalSince1970)
        let previous = try getMeta("lastCatalogueOptimize").flatMap(Int64.init)
        if let previous, now - previous < 86_400 { return }
        try sampleCatalogueStatistics(allTables: previous == nil)
        try setMeta("lastCatalogueOptimize", String(now))
    }

    private func sampleCatalogueStatistics(allTables: Bool) throws {
        do {
            try storage.execute(allTables ? "PRAGMA optimize=0x10012" : "PRAGMA optimize", within: 20)
        } catch is CancellationError {
            // Some SQLite builds still count whole B-trees with sampled ANALYZE.
            // An interrupted attempt keeps the previous statistics.
        }
    }

    package func seedGettingStarted(_ views: [View], at: Int64) throws -> Bool {
        try storage.transaction {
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
        try ProtocolValidation.validateDownloadRules(state)
        let rows = try StateIndex.stateToRows(state)
        for table in StateIndex.tables {
            try storage.execute("DELETE FROM \(table)")
            if storage.lastStatementChanges > 0 { storage.markStatePartChanged(table) }
            for row in rows[table] ?? [] { try storage.insert(table, row) }
        }
    }
    public func saveState(_ state: State) throws { try storage.transaction { try replaceState(state) } }
    private func readStateRows(includingEntryIndex: Bool = true) throws -> StateRows {
        try storage.stateRows(includingEntryIndex: includingEntryIndex)
    }
    public func loadState() throws -> State { try StateIndex.rowsToState(readStateRows(includingEntryIndex: false)) }

    /// The caller holds the transaction that read these rows and updates the operation log.
    private func writeStateChanges(_ state: State, from before: StateRows) throws {
        try ProtocolValidation.validateDownloadRules(state)
        storage.markDownloadStateResolved()
        let after = try StateIndex.stateToRows(state)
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
                    storage.trackStateImpact(table: table, old: nil, new: row)
                    try storage.insert(table, row)
                    continue
                }
                let changed = row.keys.filter { column in
                    guard !columns.contains(column) else { return false }
                    let old = previous[column], new = row[column]
                    if case let (.text(old)?, .text(new)?) = (old, new) { return !old.utf8.elementsEqual(new.utf8) }
                    return old != new
                }.sorted()
                guard !changed.isEmpty else { continue }
                storage.trackStateImpact(table: table, old: previous, new: row)
                let assignments = changed.map { "\($0) = ?" }.joined(separator: ", ")
                try storage.execute("UPDATE \(table) SET \(assignments) WHERE \(predicate)", changed.map { row[$0]! } + columns.map { row[$0]! })
            }
            for row in remaining.values {
                storage.trackStateImpact(table: table, old: row, new: nil)
                try storage.execute("DELETE FROM \(table) WHERE \(predicate)", columns.map { row[$0]! })
            }
        }
    }
    @discardableResult
    public func ensureState(settings: PlaybackSettings = State.initial().playbackSettings) throws -> State {
        try storage.transaction {
            if try storage.query("SELECT key FROM setting WHERE key = 'activePlaylistId'").isEmpty { try replaceState(.initial(settings: settings)) }
            return try loadState()
        }
    }
    public func evaluate(_ view: View, now: Int64) async throws -> [Row] {
        let compiled = ViewQuery.compile(view, now: now)
        if let reader { return try await reader.query(compiled) }
        return try storage.cancellable { try storage.query(compiled.sql, compiled.params) }
    }

    package func waitForPassiveCheckpoints() async {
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
                try storage.execute("""
                    INSERT INTO episode (id, subscription_id, guid, title, title_folded, published, duration, audio_url,
                        artwork_url, chapters, audio_updated_at, website_url, description)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, '')
                    ON CONFLICT(id) DO UPDATE SET
                        subscription_id = excluded.subscription_id, guid = excluded.guid, title = excluded.title,
                        title_folded = excluded.title_folded, published = excluded.published, duration = excluded.duration,
                        description = '', description_folded = '',
                        audio_url = excluded.audio_url, artwork_url = excluded.artwork_url, chapters = excluded.chapters,
                        audio_updated_at = excluded.audio_updated_at, website_url = CASE WHEN ?13 THEN excluded.website_url ELSE episode.website_url END,
                        chapters_fetched_at = CASE WHEN episode.audio_url = excluded.audio_url
                            AND episode.audio_updated_at IS excluded.audio_updated_at THEN episode.chapters_fetched_at END
                    WHERE episode.subscription_id IS NOT excluded.subscription_id OR episode.guid IS NOT excluded.guid
                        OR episode.title IS NOT excluded.title OR episode.title_folded IS NOT excluded.title_folded
                        OR episode.published IS NOT excluded.published OR episode.duration IS NOT excluded.duration
                        OR episode.audio_url IS NOT excluded.audio_url OR episode.artwork_url IS NOT excluded.artwork_url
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
        var timing = storage.catalogueTimingStart()
        if catalogueComplete { try? optimizeCatalogue() }
        storage.recordCatalogueTime("optimize", since: &timing)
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
            return Device(id: id, name: "PodList Apple", kind: .desktop, registeredAt: at)
        }
    }
    @discardableResult
    public func record(_ change: Change, at: Int64, id: String = UUID().uuidString) throws -> Operation {
        try recordAll([change], at: at, ids: [id])[0]
    }
    @discardableResult
    public func recordAll(_ changes: [Change], at: Int64, ids: [String]? = nil) throws -> [Operation] {
        let ids = ids ?? changes.map { _ in UUID().uuidString }
        guard ids.count == changes.count else { throw DatabaseFailure(description: "Operation ids must match Changes") }
        return try storage.transaction {
            let device = try installation()
            var sequence = try getMeta("sequence").flatMap(Int64.init) ?? 0
            let before = try readStateRows()
            var state = try StateIndex.rowsToState(before)
            var operations: [Operation] = []
            for (change, id) in zip(changes, ids) {
                try requireServerSupport(change)
                let operation = Operation(id: id, deviceId: device.id, sequence: sequence, recordedAt: at, change: change)
                try ProtocolValidation.validate(operation)
                sequence += 1
                try storage.execute("INSERT INTO \(standalone ? "local_operation" : "outbox") (id, operation) VALUES (?, ?)", [.text(id), .text(try ProtocolJSON.encode(operation))])
                if standalone {
                    switch change {
                    case .setSubscriptionOverrides: try applySubscriptionMetadata(change)
                    case let .markSubscriptionPlayed(id):
                        for row in try storage.query("SELECT id FROM episode WHERE subscription_id = ? ORDER BY published ASC", [.text(id)]) {
                            let episodeId = row["id"]!.string!
                            if state.episodeStates[episodeId]?.played == nil {
                                var concrete = operation
                                concrete.id += ":\(episodeId)"; concrete.change = .markPlayed(episodeId: episodeId, source: .user)
                                try storage.execute("INSERT INTO local_operation (id, operation) VALUES (?, ?)", [.text(concrete.id), .text(try ProtocolJSON.encode(concrete))])
                                state = StateRules.apply(state, change: concrete.change, at: at)
                            }
                        }
                    default: break
                    }
                }
                state = StateRules.apply(state, change: change, at: at)
                operations.append(operation)
            }
            try setMeta("sequence", String(sequence))
            try writeStateChanges(state, from: before)
            return operations
        }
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
        if !standalone, try SyncProtocol.minimumVersion(change) > (getMeta("serverProtocolVersion").flatMap(Int.init) ?? SyncProtocol.legacyVersion) {
            throw DatabaseFailure(description: "Update the PodList server to save this change.")
        }
    }

    /// Validate names, capture inverses and write all Operations in one local transaction.
    /// The builder sees current State, including edits arriving while UI work was queued.
    public func reversibleEdit(at: Int64, validateNames: Bool = true,
                               build: @Sendable (State) throws -> [Change]) throws -> [Change] {
        try reversibleEditWithRevision(at: at, validateNames: validateNames, build: build).inverse
    }

    package func reversibleEditWithRevision(at: Int64, validateNames: Bool = true,
                                            build: @Sendable (State) throws -> [Change]) throws -> (inverse: [Change], revision: Int64) {
        let inverse = try applyReversibleEdit(at: at, validateNames: validateNames, reversing: false, build: build).inverse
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
        let result = try applyReversibleEdit(at: at, validateNames: true, reversing: true, collectRestoredEntries: collectRestoredEntries) { _ in changes }
        return ReversedEdit(inverse: result.inverse, restoredPlaylistNames: result.restoredPlaylistNames,
                            alreadyRestoredPlaylists: result.alreadyRestoredPlaylists, revision: libraryRevision(),
                            restoredEntries: result.restoredEntries)
    }

    private func applyReversibleEdit(at: Int64, validateNames: Bool, reversing: Bool,
                                     collectRestoredEntries: Bool = false, build: @Sendable (State) throws -> [Change])
        throws -> (inverse: [Change], restoredPlaylistNames: [String], alreadyRestoredPlaylists: [Playlist],
                   restoredEntries: [RestoredPlaylistEntries]) {
        try storage.transaction {
            let original = try loadState()
            let changes = try build(original)
            var inverse: [Change] = []
            var restoredIDs = Set<String>()
            var alreadyRestored: [Playlist] = []
            for (index, requested) in changes.enumerated() {
                let before = try loadState()
                let expanded: [Change]
                if case let .restorePlaylist(id) = requested {
                    if reversing, let playlist = before.playlists.first(where: { $0.id == id }) {
                        // The requested restoration is already reflected in State. The
                        // opposite history step still needs to be able to delete it.
                        inverse.insert(.deletePlaylist(playlistId: id), at: 0)
                        alreadyRestored.append(playlist)
                        continue
                    }
                    guard PlaylistRules.availableTrash(before, at: at).contains(where: { $0.playlist.id == id }) else {
                        if reversing { throw RestoreFailure.noLongerInTrash }
                        throw DatabaseFailure(description: "This Playlist is no longer in Trash.")
                    }
                    expanded = PlaylistNames.restoreChanges(before, id: id, at: at)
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
                        if let problem = PlaylistNames.problem(name, playlists: before.playlists) { throw DatabaseFailure(description: problem) }
                    case let .renamePlaylist(id, name):
                        guard let playlist = before.playlists.first(where: { $0.id == id }), !playlist.isDefault else {
                            throw DatabaseFailure(description: "This Playlist cannot be renamed.")
                        }
                        if reversing, playlist.name == name {
                            // A synced name collision does not prevent keeping the current name.
                            inverse.insert(requested, at: 0)
                            continue
                        }
                        if let problem = PlaylistNames.problem(name, playlists: before.playlists, excluding: id) { throw DatabaseFailure(description: problem) }
                    default: break
                    }
                }
                if case let .setSubscriptionOverrides(id, _, _) = requested,
                   let sub = try readSubscription(id: id) {
                    inverse.insert(.setSubscriptionOverrides(subscriptionId: id, playbackSettings: sub.playbackSettings, playedThreshold: sub.playedThreshold), at: 0)
                } else if !deletedLater { inverse = EditUndo.inverse(before, change: requested, at: at) + inverse }
                try recordAll(expanded, at: at)
            }
            let final = try collectRestoredEntries || !restoredIDs.isEmpty ? loadState() : nil
            let restoredNames = final?.playlists.filter { restoredIDs.contains($0.id) }.map(\.name) ?? []
            let alreadyRestoredIDs = Set(alreadyRestored.map(\.id))
            let entries = collectRestoredEntries ? final.map {
                RestoredPlaylistEntries.between(original, and: $0).filter { !alreadyRestoredIDs.contains($0.playlistID) }
            } ?? [] : []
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
    public func confirmedState() throws -> State? { try getMeta("confirmedState").map { try ProtocolJSON.decode(State.self, from: $0) } }
    public func saveConfirmed(_ state: State, cursor: Int64) throws {
        try ProtocolValidation.validateDownloadRules(state)
        try storage.transaction { try setMeta("confirmedState", ProtocolJSON.encode(state)); try setMeta("userCursor", String(cursor)) }
    }
    /// Only the outbox snapshot actually sent is acknowledged; edits made during HTTP are replayed.
    public func commitPull(_ page: PullPage, sent: [Operation]) throws {
        try storage.transaction {
            let seen: Set<String> = page.snapshot != nil ? [] : try getMeta("seenOperations").map { try ProtocolJSON.decode(Set<String>.self, from: $0) } ?? []
            let base = try page.snapshot ?? confirmedState() ?? .initial()
            let replayed = StateRules.replay(base, operations: page.operations, applied: seen)
            // Accepted metadata intentions must survive a later catalogue-pull failure too.
            let returnedIDs = Set(page.operations.map(\.id))
            for operation in sent where !returnedIDs.contains(operation.id) { try applySubscriptionMetadata(operation.change) }
            for operation in page.operations { try applySubscriptionMetadata(operation.change) }
            for operation in sent { try storage.execute("DELETE FROM outbox WHERE id = ?", [.text(operation.id)]) }
            try setMeta("confirmedState", ProtocolJSON.encode(replayed.state))
            try setMeta("seenOperations", ProtocolJSON.encode(replayed.applied.sorted()))
            try setMeta("userCursor", String(page.cursor))
            try writeStateChanges(StateRules.replay(replayed.state, operations: outbox()).state, from: readStateRows())
        }
    }
}


extension SQLite {
    func stateRows(includingEntryIndex: Bool) throws -> StateRows {
        var rows: StateRows = [:]
        for table in StateIndex.tables where includingEntryIndex || table != "entry_index" {
            rows[table] = try query("SELECT * FROM \(table) ORDER BY rowid")
        }
        return rows
    }
}
