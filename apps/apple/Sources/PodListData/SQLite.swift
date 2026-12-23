import Foundation
import os
import PodListCore
import PodListDomain
import SQLite3

public enum SQLValue: Equatable, Sendable {
    case null, integer(Int64), real(Double), text(String), blob(Data)
    public var string: String? { if case let .text(value) = self { value } else { nil } }
    public var int: Int64? { if case let .integer(value) = self { value } else { nil } }
    public var double: Double? {
        switch self { case let .real(value): value; case let .integer(value): Double(value); default: nil }
    }
}
public typealias Row = [String: SQLValue]
public typealias StateRows = [String: [Row]]

public struct DatabaseFailure: Error, Sendable, CustomStringConvertible {
    public let description: String
    /// Another connection kept the lock for as long as this one would wait. Nothing was changed, and
    /// trying again can work.
    let isBusy: Bool
    public init(description: String) { self.init(description: description, isBusy: false) }
    init(description: String, isBusy: Bool) { (self.description, self.isBusy) = (description, isBusy) }
}

/// A paired Library's stored server version is older than a change needs. The stored version
/// can be stale, so callers may ask the server again before refusing the change.
public struct ServerVersionRequired: Error, Sendable, Equatable, CustomStringConvertible {
    public let minimum: Int
    public init(minimum: Int) { self.minimum = minimum }
    public var description: String { "Update the PodList server to save this change." }
}

/// Asks for a lock every millisecond until the limit. `sqlite3_busy_timeout` soon asks only every
/// 100 ms, so another process that commits back to back can lock this one out for its whole wait.
///
/// Rust hears of each wait, and its background work in this process then gives way. While it builds an
/// index after a first import, which can take longer than any limit, this goes on asking until that ends.
final class LockWait {
    var limit: Duration
    /// Hears of each wait for one lock, counted from 0, before the limit is checked.
    var waiting: ((Int32) -> Void)?
    private var deadline = SuspendingClock.now

    init(limit: Duration) { self.limit = limit }

    func install(on connection: OpaquePointer?) {
        sqlite3_busy_handler(connection, { context, count in
            guard let context else { return 0 }
            return Unmanaged<LockWait>.fromOpaque(context).takeUnretainedValue().retry(count) ? 1 : 0
        }, Unmanaged.passUnretained(self).toOpaque())
    }

    private func retry(_ count: Int32) -> Bool {
        if count == 0 { deadline = .now + limit }
        waiting?(count)
        // A limit of zero is for work that is never worth a wait.
        guard limit > .zero else { return false }
        let building = waitingForLibraryLock()
        guard building || .now < deadline else { return false }
        usleep(1_000)
        return true
    }
}

/// Connection use is confined to an actor or one maintenance task.
final class SQLite {
    /// SQLite's busy handler points at this, so it lives as long as the connection.
    let lockWait: LockWait
    fileprivate private(set) var connection: OpaquePointer?
    private var depth = 0
    private(set) var checkpoints: WALCheckpoint?
    private(set) var libraryJournal: LibraryChangeJournal?
    var writerReservation: LibraryWriter?
    private var pendingLibraryChanges: LibraryChanges?
    private var catalogueInserts: [Int64] = []
    private var externalVersion: Int64?
    private var resetChangesOnCommit = false
    private var revisionWrites: Int64 = 0
    var suppressSpotlightWakeup = false
    /// This connection reads Rust's file through `SharedLibraryTables`.
    var readsSharedLibrary = false
    /// Set on the writer while Rust owns this Library.
    var shared: SharedLibraryWriter?
    var episodeCounts = EpisodeCountCache()
    var lastStatementChanges: Int32 { sqlite3_changes(connection) }

    var statementTimings: [String: Duration]?
    var catalogueTimings: [String: Duration]?

    func catalogueTimingStart() -> ContinuousClock.Instant? {
        catalogueTimings == nil ? nil : .now
    }

    func recordCatalogueTime(_ phase: String, since start: inout ContinuousClock.Instant?) {
        guard let began = start else { return }
        let now = ContinuousClock.now
        catalogueTimings?[phase, default: .zero] += began.duration(to: now)
        start = now
    }
    private var statements: [String: OpaquePointer] = [:]

    struct MemoryUsage: Encodable, Sendable {
        let cacheBytes: Int32
        let schemaBytes: Int32
        let statementBytes: Int32
        let tempSpillBytes: Int32?
        let cacheSize: Int64?
        let mmapSize: Int64?
        let tempStore: Int64?
        let pageSize: Int64?
    }

    func memoryUsage() throws -> MemoryUsage {
        func status(_ operation: Int32) -> Int32? {
            var current: Int32 = 0
            var highWater: Int32 = 0
            return sqlite3_db_status(connection, operation, &current, &highWater, 0) == SQLITE_OK ? current : nil
        }
        func pragma(_ name: String) throws -> Int64? {
            try read("PRAGMA \(name)") { $0.int(0) }.first ?? nil
        }
        return try MemoryUsage(cacheBytes: status(SQLITE_DBSTATUS_CACHE_USED) ?? 0,
                               schemaBytes: status(SQLITE_DBSTATUS_SCHEMA_USED) ?? 0,
                               statementBytes: status(SQLITE_DBSTATUS_STMT_USED) ?? 0,
                               tempSpillBytes: status(SQLITE_DBSTATUS_TEMPBUF_SPILL),
                               cacheSize: pragma("cache_size"), mmapSize: pragma("mmap_size"),
                               tempStore: pragma("temp_store"), pageSize: pragma("page_size"))
    }

    /// The name of SQLite's own file code, for a file that is attached to a connection with another one.
    static var standardFiles: String { String(cString: sqlite3_vfs_find(nil).pointee.zName) }

    init(path: String, readOnly: Bool = false, create: Bool = true, busyTimeout: Int32 = 2_000, vfs: String? = nil) throws {
        let mode = readOnly ? SQLITE_OPEN_READONLY : SQLITE_OPEN_READWRITE | (create ? SQLITE_OPEN_CREATE : 0)
        lockWait = LockWait(limit: .milliseconds(Int(busyTimeout)))
        let status = sqlite3_open_v2(path, &connection, mode | SQLITE_OPEN_FULLMUTEX, vfs)
        guard status == SQLITE_OK else {
            let error = failure()
            sqlite3_close(connection)
            connection = nil
            throw error
        }
        lockWait.install(on: connection)
        do { try registerSearchFunctions() }
        catch {
            sqlite3_close(connection)
            connection = nil
            throw error
        }
    }

    func startLibraryJournal(publishedRevision: PublishedLibraryRevision, countingEpisodes: Bool = true) throws {
        let revision = try libraryRevision()
        publishedRevision.publish(revision)
        libraryJournal = LibraryChangeJournal(revision: revision, publishedRevision: publishedRevision)
        externalVersion = try dataVersion()
        sqlite3_update_hook(connection, { context, operation, database, table, rowID in
            guard let context, let database, let table, strcmp(database, "main") == 0 else { return }
            Unmanaged<SQLite>.fromOpaque(context).takeUnretainedValue()
                .captureLibraryChange(operation, table: table, rowID: rowID)
        }, Unmanaged.passUnretained(self).toOpaque())
        if countingEpisodes { try startEpisodeCountTracking() }
    }

    func libraryRevision() throws -> Int64 {
        try read("SELECT revision FROM library_revision WHERE singleton = 1") { $0.int(0)! }.first!
    }

    func markCataloguePage(complete: Bool) {
        pendingLibraryChanges?.cataloguePage = true
        pendingLibraryChanges?.catalogueComplete = complete
    }

    func markStatePartChanged(_ table: String) { pendingLibraryChanges?.stateParts.insert(table) }

    func requireStateSnapshot() { pendingLibraryChanges?.requiresStateSnapshot = true }

    func trackStateMetadata(_ table: String, row: Row) {
        if pendingLibraryChanges?.stateMetadataKeys == nil { pendingLibraryChanges?.stateMetadataKeys = StateMetadataKeys() }
        switch table {
        case "episode_state":
            pendingLibraryChanges?.stateMetadataKeys?.episodes.insert(row["episode_id"]!.string!)
        case "playlist":
            pendingLibraryChanges?.stateMetadataKeys?.playlists.insert(row["id"]!.string!)
        case "setting":
            pendingLibraryChanges?.stateMetadataKeys?.settings.insert(row["key"]!.string!)
        default: break
        }
    }

    func markDownloadScopeReset() { pendingLibraryChanges?.downloadScopeReset = true }
    func markDownloadStateResolved() { pendingLibraryChanges?.downloadStateResolved = true }

    func trackStateImpact(table: String, old: Row?, new: Row?) {
        switch table {
        case "entry_index":
            let crossedZero = ((old?["position"]?.double ?? 0) > 0) != ((new?["position"]?.double ?? 0) > 0)
            let changedMembership = old == nil || new == nil
            if let id = (new ?? old)?["episode_id"]?.string {
                if crossedZero { pendingLibraryChanges?.countChanges.progress.insert(id) }
                if changedMembership, let playlist = (new ?? old)?["playlist_id"]?.string {
                    pendingLibraryChanges?.countChanges.entryDeltas[id, default: 0] += old == nil ? 1 : -1
                    pendingLibraryChanges?.countChanges.playlists.insert(playlist)
                }
            }
            if old == nil || new == nil || crossedZero { pendingLibraryChanges?.episodeListFactsChanged = true }
            if shared != nil, old == nil || new == nil { pendingLibraryChanges?.spotlightChanged = true }
        case "episode_state":
            let played = (old?["played_at"]?.int != nil) != (new?["played_at"]?.int != nil)
            let starred = (old?["starred"]?.int == 1) != (new?["starred"]?.int == 1)
            if played || starred {
                pendingLibraryChanges?.episodeListFactsChanged = true
                if shared != nil, starred { pendingLibraryChanges?.spotlightChanged = true }
                if let id = (new ?? old)?["episode_id"]?.string {
                    if played { pendingLibraryChanges?.countChanges.played.insert(id) }
                    if starred, pendingLibraryChanges?.countChanges.starredBefore[id] == nil {
                        pendingLibraryChanges?.countChanges.starredBefore[id] = old?["starred"]?.int == 1
                    }
                }
            }
        case "playlist" where shared != nil:
            func name(_ row: Row?) -> String? {
                (row?["doc"]?.string).flatMap { try? ProtocolJSON.decode(Playlist.self, from: $0).name }
            }
            if name(old) != name(new) { pendingLibraryChanges?.spotlightChanged = true }
        default: break
        }
        switch table {
        case "entry_index" where old == nil || new == nil,
             "episode_state" where (old?["played_at"]?.int != nil) != (new?["played_at"]?.int != nil)
                || old?["starred"]?.int != new?["starred"]?.int:
            if let id = (new ?? old)?["episode_id"]?.string { pendingLibraryChanges?.downloadEpisodeIDs.insert(id) }
        case "download_rule":
            if let id = (new ?? old)?["subscription_id"]?.string { pendingLibraryChanges?.downloadSubscriptionIDs.insert(id) }
        default: break
        }
    }

    /// Only fields used by COUNT predicates contribute to this part of the feed.
    /// The triggers are private to this writer connection, including bulk upserts.
    private func startEpisodeCountTracking() throws {
        let context = Unmanaged.passUnretained(self).toOpaque()
        let status = sqlite3_create_function_v2(connection, "podlist_count_impact", 2, SQLITE_UTF8, context, { ctx, _, args in
            guard let context = sqlite3_user_data(ctx), let args, let id = SQLite.textArgument(args) else { return }
            let db = Unmanaged<SQLite>.fromOpaque(context).takeUnretainedValue()
            let impact = EpisodeCountFields(rawValue: Int(sqlite3_value_int(args[1])))
            db.pendingLibraryChanges?.countChanges.catalogue[id, default: []].formUnion(impact)
        }, nil, nil, nil)
        guard status == SQLITE_OK else { throw failure() }

        let fields = EpisodeCountFields.self
        try execute("""
            CREATE TEMP TRIGGER count_episode_update AFTER UPDATE OF subscription_id, title_folded, published, duration ON episode
            WHEN old.subscription_id IS NOT new.subscription_id OR old.title_folded IS NOT new.title_folded
                 OR old.published IS NOT new.published OR old.duration IS NOT new.duration
            BEGIN
                SELECT podlist_count_impact(old.subscription_id, \(fields.membership.rawValue))
                WHERE old.subscription_id IS NOT new.subscription_id;
                SELECT podlist_count_impact(new.subscription_id, CASE WHEN old.subscription_id IS NOT new.subscription_id
                    THEN \(fields.membership.rawValue) ELSE
                    (old.title_folded IS NOT new.title_folded) * \(fields.text.rawValue) +
                    (old.published IS NOT new.published) * \(fields.date.rawValue) +
                    (old.duration IS NOT new.duration) * \(fields.duration.rawValue) END);
            END
            """)
        try execute("""
            CREATE TEMP TRIGGER count_subscription_update AFTER UPDATE OF title_folded, unsubscribed_at ON subscription
            WHEN old.title_folded IS NOT new.title_folded OR (old.unsubscribed_at IS NULL) != (new.unsubscribed_at IS NULL)
            BEGIN
                SELECT podlist_count_impact(new.id, CASE WHEN (old.unsubscribed_at IS NULL) != (new.unsubscribed_at IS NULL)
                    THEN \(fields.membership.rawValue) ELSE \(fields.text.rawValue) END);
            END
            """)
        try execute("""
            CREATE TEMP TRIGGER count_notes_update AFTER UPDATE OF description ON episode_notes
            WHEN old.description IS NOT new.description
            BEGIN
                SELECT podlist_count_impact(subscription_id, \(fields.text.rawValue)) FROM episode WHERE id = new.episode_id;
            END
            """)
    }

    func refreshExternalChanges() throws {
        if let shared {
            guard shared.importing == 0, try libraryRevision() != libraryJournal?.revision else { return }
            return try transaction {}
        }
        let version = try dataVersion()
        guard version != externalVersion, let journal = libraryJournal else { return }
        let revision = try libraryRevision()
        if revision > journal.revision {
            // A different PodList process already journaled this commit. Adopting
            // it without another write prevents observers waking each other.
            externalVersion = version
            journal.reset(to: revision)
        } else {
            try transaction { resetChangesOnCommit = true }
        }
    }

    func currentDataVersion() throws -> Int64 {
        try dataVersion()
    }

    private func dataVersion() throws -> Int64 {
        try read("PRAGMA data_version") { $0.int(0)! }.first!
    }

    func markEpisodeNotesChanged(_ id: String) throws {
        if let rowID = try read("SELECT rowid FROM episode WHERE id = ?", [.text(id)], map: { $0.int(0)! }).first,
           pendingLibraryChanges?.insertedEpisodes.contains(rowID) == false {
            pendingLibraryChanges?.updatedEpisodes.insert(rowID)
        }
    }

    private static let stateParts = Set(StateIndex.tables)

    private func captureLibraryChange(_ operation: Int32, table: UnsafePointer<CChar>, rowID: Int64) {
        guard pendingLibraryChanges != nil else { return }
        if strcmp(table, "episode") == 0 {
            switch operation {
            case SQLITE_INSERT:
                if pendingLibraryChanges?.cataloguePage == true {
                    catalogueInserts.append(rowID)
                } else {
                    pendingLibraryChanges?.deletedEpisodes.remove(rowID)
                    pendingLibraryChanges?.insertedEpisodes.insert(rowID)
                }
            case SQLITE_UPDATE:
                if pendingLibraryChanges?.insertedEpisodes.contains(rowID) == false {
                    pendingLibraryChanges?.updatedEpisodes.insert(rowID)
                }
            case SQLITE_DELETE:
                pendingLibraryChanges?.insertedEpisodes.formUnion(catalogueInserts)
                catalogueInserts.removeAll(keepingCapacity: true)
                pendingLibraryChanges?.updatedEpisodes.remove(rowID)
                if pendingLibraryChanges?.insertedEpisodes.remove(rowID) == nil {
                    pendingLibraryChanges?.deletedEpisodes.insert(rowID)
                }
            default: break
            }
        } else if strcmp(table, "episode_notes") == 0 {
            // The notes upsert reports description changes separately. Search maintenance
            // writes folded text in this table without changing any logical Episode data.
            return
        } else if strcmp(table, "subscription") == 0 {
            pendingLibraryChanges?.subscriptions.insert(rowID)
        } else if strcmp(table, "spotlight_pending") == 0 {
            if operation != SQLITE_DELETE, !suppressSpotlightWakeup { pendingLibraryChanges?.spotlightChanged = true }
        } else {
            switch String(cString: table) {
            case let part where Self.stateParts.contains(part):
                pendingLibraryChanges?.stateParts.insert(part)
            default: break
            }
        }
    }

    private typealias ScalarFunction = @convention(c) (OpaquePointer?, Int32, UnsafeMutablePointer<OpaquePointer?>?) -> Void
    private static let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

    static func packFoldedNotes(description: String, folded: String) -> SQLValue {
        // Keep short notes plain. Pack the folded copy when both values
        // together would likely spill out of a 4 KiB SQLite page.
        if description.utf8.count + folded.utf8.count >= 3_800 {
            let bytes = Data(folded.utf8) as NSData
            if let packed = try? bytes.compressed(using: .lzfse), packed.length < bytes.length {
                return .blob(packed as Data)
            }
        }
        return .text(folded)
    }

    static func unpackFoldedNotes(_ data: Data) throws -> String {
        guard let plain = try? (data as NSData).decompressed(using: .lzfse) else {
            throw DatabaseFailure(description: "Invalid packed Episode notes")
        }
        return String(decoding: plain as Data, as: UTF8.self)
    }

    private func registerSearchFunctions() throws {
        try register("podlist_fold") { context, _, values in
            guard let input = SQLite.textArgument(values) else { sqlite3_result_null(context); return }
            SQLite.resultText(Mentions.fold(input), context: context)
        }
        try register("podlist_contains", arguments: 2) { context, _, values in
            guard let haystack = SQLite.textArgument(values), let needle = SQLite.textArgument(values?.advanced(by: 1)) else {
                sqlite3_result_int(context, 0)
                return
            }
            sqlite3_result_int(context, haystack.contains(needle) ? 1 : 0)
        }
        try register("podlist_may_pass_fence", arguments: 0) { context, _, _ in sqlite3_result_int(context, 0) }
        try register("podlist_store_folded_notes") { context, _, values in
            guard let input = SQLite.textArgument(values) else { sqlite3_result_null(context); return }
            let folded = Mentions.fold(input)
            switch SQLite.packFoldedNotes(description: input, folded: folded) {
            case let .blob(packed):
                packed.withUnsafeBytes {
                    sqlite3_result_blob(context, $0.baseAddress, Int32(packed.count), SQLite.transient)
                }
            case let .text(text):
                SQLite.resultText(text, context: context)
            default:
                sqlite3_result_null(context)
            }
        }
        try register("podlist_unpack_folded_notes") { context, _, values in
            guard let value = values?[0], let bytes = sqlite3_value_blob(value) else {
                sqlite3_result_null(context)
                return
            }
            let packed = Data(bytes: bytes, count: Int(sqlite3_value_bytes(value)))
            guard let plain = try? SQLite.unpackFoldedNotes(packed) else {
                sqlite3_result_error(context, "Invalid packed Episode notes", -1)
                return
            }
            SQLite.resultText(plain, context: context)
        }
    }

    /// For the connection that moves a Library to or from Rust. See `LibraryFence`.
    func passFence() throws {
        try register("podlist_may_pass_fence", arguments: 0) { context, _, _ in sqlite3_result_int(context, 1) }
    }

    private func register(_ name: String, arguments: Int32 = 1, _ function: ScalarFunction) throws {
        guard sqlite3_create_function_v2(connection, name, arguments, SQLITE_UTF8 | SQLITE_DETERMINISTIC,
                                         nil, function, nil, nil, nil) == SQLITE_OK else { throw failure() }
    }

    private static func textArgument(_ values: UnsafeMutablePointer<OpaquePointer?>?) -> String? {
        guard let value = values?[0], let bytes = sqlite3_value_text(value) else { return nil }
        return String(decoding: UnsafeBufferPointer(start: bytes, count: Int(sqlite3_value_bytes(value))), as: UTF8.self)
    }

    private static func resultText(_ text: String, context: OpaquePointer?) {
        text.withCString { sqlite3_result_text(context, $0, Int32(text.utf8.count), transient) }
    }

    func usePassiveCheckpoints(path: String) {
        let checkpointer = WALCheckpoint(path: path)
        self.checkpoints = checkpointer
        // Registering the hook replaces the default checkpoint on this connection.
        sqlite3_wal_hook(connection, { context, _, _, frames in
            if let context {
                Unmanaged<WALCheckpoint>.fromOpaque(context).takeUnretainedValue().committed(frames: frames)
            }
            return SQLITE_OK
        }, Unmanaged.passUnretained(checkpointer).toOpaque())
    }

    deinit {
        for statement in statements.values { sqlite3_finalize(statement) }
        sqlite3_close(connection)
    }
    fileprivate func failure() -> DatabaseFailure {
        DatabaseFailure(description: connection.map { String(cString: sqlite3_errmsg($0)) } ?? "SQLite is closed",
                        isBusy: connection.map { sqlite3_errcode($0) & 0xff == SQLITE_BUSY } ?? false)
    }
    private func withStatement<T>(_ sql: String, _ params: [SQLValue], _ body: (OpaquePointer) throws -> T) throws -> T {
        let started = statementTimings == nil ? nil : ContinuousClock.now
        defer {
            if let started { statementTimings?[sql, default: .zero] += started.duration(to: .now) }
        }
        let statement: OpaquePointer
        if let prepared = statements[sql] {
            statement = prepared
        } else {
            var prepared: OpaquePointer?
            let text = readsSharedLibrary ? SharedLibraryTables.translate(sql) : sql
            // The deadline also covers SQL compilation, before the first step.
            let status = sqlite3_prepare_v2(connection, text, -1, &prepared, nil)
            if status == SQLITE_INTERRUPT { throw CancellationError() }
            guard status == SQLITE_OK, let prepared else { throw failure() }
            // Bound the cache, including statements with dynamically sized IN clauses.
            if statements.count >= 128, let key = statements.keys.first,
               let evicted = statements.removeValue(forKey: key) {
                sqlite3_finalize(evicted)
            }
            statements[sql] = prepared
            statement = prepared
        }
        defer {
            sqlite3_reset(statement)
            sqlite3_clear_bindings(statement)
        }
        guard sqlite3_bind_parameter_count(statement) == params.count else { throw DatabaseFailure(description: "SQLite parameter count mismatch") }
        for (index, value) in params.enumerated() {
            let i = Int32(index + 1)
            let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
            let status: Int32
            switch value {
            case .null: status = sqlite3_bind_null(statement, i)
            case let .integer(n): status = sqlite3_bind_int64(statement, i, n)
            case let .real(n): status = sqlite3_bind_double(statement, i, n)
            case let .text(text): status = text.withCString { sqlite3_bind_text(statement, i, $0, Int32(text.utf8.count), transient) }
            case let .blob(data): status = data.withUnsafeBytes { sqlite3_bind_blob(statement, i, $0.baseAddress, Int32(data.count), transient) }
            }
            guard status == SQLITE_OK else { throw failure() }
        }
        return try body(statement)
    }

    func read<T>(_ sql: String, _ params: [SQLValue] = [], map: (SQLiteColumns) throws -> T) throws -> [T] {
        var rows: [T] = []
        try scan(sql, params) { rows.append(try map($0)) }
        return rows
    }

    func readRowIDs(_ sql: String, _ params: [SQLValue]) throws -> [Int64] {
        var rows: [Int64] = []
        try scan(sql, params) { row in
            // Once an order is large, avoid doubling its unused capacity.
            if rows.count >= 16_384, rows.count == rows.capacity {
                rows.reserveCapacity(rows.count + rows.count / 4)
            }
            rows.append(row.int(0)!)
        }
        return rows
    }

    func scan(_ sql: String, _ params: [SQLValue], consume: (SQLiteColumns) throws -> Void) throws {
        try withStatement(sql, params) { statement in
            while true {
                let status = sqlite3_step(statement)
                if status == SQLITE_DONE { return }
                if status == SQLITE_INTERRUPT { throw CancellationError() }
                guard status == SQLITE_ROW else { throw failure() }
                try consume(SQLiteColumns(statement: statement))
            }
        }
    }

    func cancellable<T>(_ body: () throws -> T) throws -> T {
        try Task.checkCancellation()
        sqlite3_progress_handler(connection, 1024, { _ in Task.isCancelled ? 1 : 0 }, nil)
        defer { sqlite3_progress_handler(connection, 0, nil, nil) }
        let result = try body()
        try Task.checkCancellation()
        return result
    }

    func query(_ sql: String, _ params: [SQLValue] = []) throws -> [Row] {
        try read(sql, params) { columns in
            let statement = columns.statement
            var row: Row = [:]
            for i in 0..<sqlite3_column_count(statement) {
                let name = String(cString: sqlite3_column_name(statement, i))
                switch sqlite3_column_type(statement, i) {
                case SQLITE_INTEGER: row[name] = .integer(sqlite3_column_int64(statement, i))
                case SQLITE_FLOAT: row[name] = .real(sqlite3_column_double(statement, i))
                case SQLITE_TEXT:
                    row[name] = .text(columns.text(i)!)
                case SQLITE_BLOB:
                    row[name] = .blob(Data(bytes: sqlite3_column_blob(statement, i), count: Int(sqlite3_column_bytes(statement, i))))
                default: row[name] = .null
                }
            }
            return row
        }
    }
    /// Execute caller SQL with the same journal as typed mutations.
    func withJournal<T>(_ sql: String, _ params: [SQLValue], _ body: () throws -> T) throws -> T {
        if depth > 0 { return try body() }
        let readonly = try withStatement(sql, params) { sqlite3_stmt_readonly($0) != 0 }
        if readonly { return try body() }
        return try transaction {
            pendingLibraryChanges?.catalogueNeedsReload = true
            pendingLibraryChanges?.downloadScopeReset = true
            return try body()
        }
    }

    func execute(_ sql: String, _ params: [SQLValue] = []) throws {
        try withStatement(sql, params) { statement in
            while true {
                let status = sqlite3_step(statement)
                if status == SQLITE_DONE { return }
                if status == SQLITE_INTERRUPT { throw CancellationError() }
                guard status == SQLITE_ROW else { throw failure() }
            }
        }
    }

    /// Runs one statement for many rows. Text is bound where it is, so it has to stay there until `run` returns.
    func withBulkStatement<T>(_ sql: String, _ body: (SQLiteBulkStatement) throws -> T) throws -> T {
        var prepared: OpaquePointer?
        guard sqlite3_prepare_v2(connection, sql, -1, &prepared, nil) == SQLITE_OK, let prepared else { throw failure() }
        defer { sqlite3_finalize(prepared) }
        return try body(SQLiteBulkStatement(statement: prepared))
    }

    /// How many rows it changed.
    func run(_ bulk: SQLiteBulkStatement) throws -> Int32 {
        let status = sqlite3_step(bulk.statement)
        guard status == SQLITE_DONE else {
            let error = failure()
            sqlite3_reset(bulk.statement)
            throw error
        }
        sqlite3_reset(bulk.statement)
        return sqlite3_changes(connection)
    }

    /// Reads one column of many rows without a copy of each value in SQLite's memory.
    func values(of table: String, _ column: String) -> SQLiteValues { SQLiteValues(storage: self, table: table, column: column) }

    /// Reads the main database's file itself, past the write-ahead log.
    func readFile(into target: UnsafeMutableRawPointer, count: Int, at offset: Int64) throws {
        var file: UnsafeMutablePointer<sqlite3_file>?
        guard sqlite3_file_control(connection, "main", SQLITE_FCNTL_FILE_POINTER, &file) == SQLITE_OK, let file, let methods = file.pointee.pMethods else { throw failure() }
        let status = methods.pointee.xRead(file, target, Int32(count), offset)
        // The rest of the target is filled with zeros after the end of the file.
        let shortRead = SQLITE_IOERR | 2 << 8 // SQLITE_IOERR_SHORT_READ, which Swift does not import.
        guard status == SQLITE_OK || status == shortRead else { throw DatabaseFailure(description: "SQLite can't read its file: \(status)") }
    }

    func execute(_ sql: String, within milliseconds: Int) throws {
        guard let connection else { throw failure() }
        guard milliseconds > 0 else { throw CancellationError() }
        let deadline = DispatchTime.now() + .milliseconds(milliseconds)
        let target = OSAllocatedUnfairLock<UInt?>(initialState: UInt(bitPattern: connection))
        // A single SQLite opcode can walk an entire B-tree. Interrupt from
        // outside the statement as well as checking between opcodes.
        DispatchQueue.global(qos: .userInitiated).asyncAfter(deadline: deadline) {
            target.withLock { address in
                if let address { sqlite3_interrupt(OpaquePointer(bitPattern: address)) }
            }
        }
        // Disarm before the next statement can start or the connection closes.
        defer { target.withLock { $0 = nil } }

        var deadlineNanos = deadline.uptimeNanoseconds
        try withUnsafeMutablePointer(to: &deadlineNanos) { context in
            sqlite3_progress_handler(connection, 16, { context in
                guard let context else { return 0 }
                return Task.isCancelled || DispatchTime.now().uptimeNanoseconds >= context.load(as: UInt64.self) ? 1 : 0
            }, context)
            defer { sqlite3_progress_handler(connection, 0, nil, nil) }
            try execute(sql)
        }
    }

    func cacheSpills() -> Int {
        var current: Int32 = 0
        var highWater: Int32 = 0
        sqlite3_db_status(connection, SQLITE_DBSTATUS_CACHE_SPILL, &current, &highWater, 0)
        return Int(current)
    }

    struct ChangeStamp: Equatable, Sendable {
        let otherWriters: Int64
        let localChanges: Int64
    }

    func changeStamp() throws -> ChangeStamp {
        let otherWriters = try dataVersion()
        // A capture can read its stamp inside its own transaction. The revision
        // row written at COMMIT does not modify the captured Library.
        return ChangeStamp(otherWriters: otherWriters, localChanges: sqlite3_total_changes64(connection) - revisionWrites)
    }

    /// Rust owns this Library, so only it records edits: `body` decides them, and they are recorded once its
    /// own transaction has ended. Rust can't write while that lasts, so they are decided on current State.
    private func transaction<T>(_ shared: SharedLibraryWriter, _ body: () throws -> T) throws -> T {
        try execute("BEGIN IMMEDIATE")
        var open = true
        depth += 1
        pendingLibraryChanges = LibraryChanges(revision: 0)
        shared.edits = []
        defer {
            depth -= 1
            pendingLibraryChanges = nil
            catalogueInserts.removeAll(keepingCapacity: true)
            shared.edits = []
        }
        do {
            let previous = libraryJournal!.revision, base = try libraryRevision(), written = sqlite3_total_changes64(connection)
            let result = try body()
            let wrote = sqlite3_total_changes64(connection) != written || pendingLibraryChanges?.updatedEpisodes.isEmpty == false
            if !shared.edits.isEmpty {
                // These two can't be made together.
                guard !wrote else { throw DatabaseFailure(description: "An edit can't share a transaction with another write") }
                try execute("COMMIT")
                open = false
                try shared.record()
                // It is recorded, so nothing from here on may say that it failed. Without a description the
                // next change covers this one too, because the revision has moved.
                do {
                    try execute("BEGIN IMMEDIATE")
                    open = true
                    try describe(shared, after: previous, missed: try base != previous || libraryRevision() != base + 1)
                    open = false
                } catch { if open { try? execute("ROLLBACK") } }
                return result
            }
            guard wrote || base != previous else {
                try execute("COMMIT")
                return result
            }
            if wrote { try execute("UPDATE library_revision SET revision = revision + 1") }
            try describe(shared, after: previous, missed: base != previous)
            open = false
            return result
        } catch {
            if open { try? execute("ROLLBACK") }
            throw error
        }
    }

    /// Tells the screens to read one Episode again, after Rust changed it without moving the revision.
    func publishEpisode(_ id: String) throws {
        try transaction {
            guard let row = try read("SELECT rowid FROM main.episode WHERE id = ?", [.text(id)], map: { $0.int(0)! }).first else { return }
            pendingLibraryChanges?.updatedEpisodes.insert(row)
        }
    }

    /// Commits and publishes what `pendingLibraryChanges` has. `missed` says that Rust committed something too.
    private func describe(_ shared: SharedLibraryWriter, after previous: Int64, missed: Bool) throws {
        var changes = pendingLibraryChanges!
        changes.follows = previous
        changes.insertedEpisodes.formUnion(catalogueInserts)
        var lastEpisode = shared.lastEpisode, complete = shared.catalogueComplete
        if missed {
            changes.catalogueNeedsReload = true
            changes.downloadScopeReset = true
            changes.downloadStateResolved = false
            changes.requiresStateSnapshot = true
            changes.episodeListFactsChanged = true
            changes.spotlightChanged = true
            changes.stateParts = Self.stateParts
            complete = try shared.session.library.standalone || meta("initialCatalogueComplete") == "true"
            changes.catalogueComplete = complete
            if shared.catalogueComplete {
                try changes.insertedEpisodes.formUnion(read("SELECT rowid FROM main.episode WHERE rowid > ?", [.integer(lastEpisode)]) { $0.int(0)! })
            }
            lastEpisode = try number("SELECT coalesce(max(rowid), 0) FROM main.episode")
        }
        let catalogue = changes.catalogueNeedsReload || !changes.updatedEpisodes.isEmpty
        changes.revision = try read("""
            UPDATE library_revision SET
                catalogue = CASE WHEN ? THEN revision ELSE catalogue END,
                episode_state = CASE WHEN ? THEN revision ELSE episode_state END,
                entries = CASE WHEN ? THEN revision ELSE entries END,
                episode_lists = CASE WHEN ? THEN revision ELSE episode_lists END
            WHERE singleton = 1 RETURNING revision
            """, [.integer(catalogue ? 1 : 0),
                   .integer(changes.catalogueNeedsReload || changes.stateParts.contains("episode_state") ? 1 : 0),
                   .integer(changes.catalogueNeedsReload || changes.stateParts.contains("entry_index") ? 1 : 0),
                   .integer(changes.affectsEpisodeRows ? 1 : 0)]) { $0.int(0)! }.first!
        try execute("COMMIT")
        (shared.lastEpisode, shared.catalogueComplete) = (lastEpisode, complete)
        libraryJournal?.publish(changes)
    }

    func transaction<T>(readOnly: Bool = false, _ body: () throws -> T) throws -> T {
        let outer = depth == 0
        if outer, !readOnly, let shared { return try transaction(shared, body) }
        let queuedEdits = shared?.edits.count ?? 0
        let savepoint = "apple_nested_\(depth)"
        var timing = outer ? catalogueTimingStart() : nil
        try execute(outer ? (readOnly ? "BEGIN" : "BEGIN IMMEDIATE") : "SAVEPOINT \(savepoint)")
        recordCatalogueTime("begin", since: &timing)
        let previousChanges = outer ? nil : pendingLibraryChanges
        let priorCatalogueInsertCount = catalogueInserts.count
        if outer, !readOnly, libraryJournal != nil {
            pendingLibraryChanges = LibraryChanges(revision: 0)
        }
        depth += 1
        defer {
            depth -= 1
            if outer {
                pendingLibraryChanges = nil
                catalogueInserts.removeAll(keepingCapacity: true)
                resetChangesOnCommit = false
            }
        }
        do {
            let result = try body()
            if outer, var changes = pendingLibraryChanges {
                timing = catalogueTimingStart()
                let version = try dataVersion()
                let reset = resetChangesOnCommit || version != externalVersion
                changes.insertedEpisodes.formUnion(catalogueInserts)
                changes.updatedEpisodes.subtract(changes.insertedEpisodes)
                changes.revision = try read("""
                    UPDATE library_revision SET revision = revision + 1,
                        catalogue = CASE WHEN ? THEN revision + 1 ELSE catalogue END,
                        episode_state = CASE WHEN ? THEN revision + 1 ELSE episode_state END,
                        entries = CASE WHEN ? THEN revision + 1 ELSE entries END,
                        episode_lists = CASE WHEN ? THEN revision + 1 ELSE episode_lists END
                    WHERE singleton = 1 RETURNING revision
                    """, [.integer(reset || changes.catalogueNeedsReload || !changes.insertedEpisodes.isEmpty || !changes.updatedEpisodes.isEmpty ||
                                    !changes.deletedEpisodes.isEmpty || !changes.subscriptions.isEmpty ? 1 : 0),
                           .integer(reset || changes.catalogueNeedsReload || changes.stateParts.contains("episode_state") ? 1 : 0),
                           .integer(reset || changes.catalogueNeedsReload || changes.stateParts.contains("entry_index") ? 1 : 0),
                           .integer(reset || changes.affectsEpisodeRows ? 1 : 0)]) { $0.int(0)! }.first!
                revisionWrites += 1
                recordCatalogueTime("revision", since: &timing)
                try execute("COMMIT")
                recordCatalogueTime("commit", since: &timing)
                externalVersion = version
                if reset { libraryJournal?.reset(to: changes.revision) }
                else { libraryJournal?.publish(changes) }
                recordCatalogueTime("publish", since: &timing)
            } else {
                try execute(outer ? "COMMIT" : "RELEASE SAVEPOINT \(savepoint)")
            }
            return result
        } catch {
            pendingLibraryChanges = previousChanges
            if let shared, shared.edits.count > queuedEdits { shared.edits.removeLast(shared.edits.count - queuedEdits) }
            if !outer, catalogueInserts.count > priorCatalogueInsertCount {
                catalogueInserts.removeLast(catalogueInserts.count - priorCatalogueInsertCount)
            }
            if outer { try? execute("ROLLBACK") }
            else { try? execute("ROLLBACK TO SAVEPOINT \(savepoint)"); try? execute("RELEASE SAVEPOINT \(savepoint)") }
            throw error
        }
    }
    func insert(_ table: String, _ row: Row, upsert: Bool = false) throws {
        let columns = row.keys.sorted()
        var sql = "INSERT INTO \(table) (\(columns.joined(separator: ", "))) VALUES (\(columns.map { _ in "?" }.joined(separator: ", ")))"
        if upsert {
            let fields = columns.filter { $0 != "id" }
            sql += " ON CONFLICT (id) DO UPDATE SET " + fields.map { "\($0) = excluded.\($0)" }.joined(separator: ", ")
            sql += " WHERE " + fields.map { "\(table).\($0) IS NOT excluded.\($0)" }.joined(separator: " OR ")
        }
        try execute(sql, columns.map { row[$0]! })
    }
}

extension SQLValue {
    static func optional(_ value: String?) -> SQLValue { value.map(Self.text) ?? .null }
    static func optional(_ value: Int64?) -> SQLValue { value.map(Self.integer) ?? .null }
    static func optional(_ value: Double?) -> SQLValue { value.map(Self.real) ?? .null }
}

/// Text and blobs of one column.
final class SQLiteValues {
    /// SQLite can't close a connection that still has a value open.
    private let storage: SQLite
    private let table: String, column: String
    private var value: OpaquePointer?

    fileprivate init(storage: SQLite, table: String, column: String) {
        (self.storage, self.table, self.column) = (storage, table, column)
    }
    deinit { sqlite3_blob_close(value) }

    /// How many bytes this row has.
    func move(to row: Int64) throws -> Int {
        let status = value.map { sqlite3_blob_reopen($0, row) } ?? sqlite3_blob_open(storage.connection, "main", table, column, row, 0, &value)
        guard status == SQLITE_OK else { throw storage.failure() }
        return Int(sqlite3_blob_bytes(value))
    }

    func read(into target: UnsafeMutableRawBufferPointer) throws {
        guard sqlite3_blob_read(value, target.baseAddress, Int32(target.count), 0) == SQLITE_OK else { throw storage.failure() }
    }
}

struct SQLiteBulkStatement {
    fileprivate let statement: OpaquePointer

    func bind(_ value: Int64, at index: Int32) { sqlite3_bind_int64(statement, index, value) }

    func bind(text: UnsafeRawBufferPointer, at index: Int32) {
        // Without an address SQLite would bind NULL.
        let bytes = text.baseAddress ?? UnsafeRawPointer(bitPattern: 1)!
        sqlite3_bind_text(statement, index, bytes.assumingMemoryBound(to: CChar.self), Int32(text.count), nil)
    }
}

struct SQLiteColumns {
    fileprivate let statement: OpaquePointer

    /// Valid until the next row.
    func bytes(_ index: Int32) -> UnsafeRawBufferPointer {
        let bytes = sqlite3_column_blob(statement, index)
        return UnsafeRawBufferPointer(start: bytes, count: bytes == nil ? 0 : Int(sqlite3_column_bytes(statement, index)))
    }

    func text(_ index: Int32) -> String? {
        guard let bytes = sqlite3_column_text(statement, index) else { return nil }
        return String(decoding: UnsafeBufferPointer(start: bytes, count: Int(sqlite3_column_bytes(statement, index))), as: UTF8.self)
    }

    func withTextBytes<T>(_ index: Int32, _ body: (UnsafeBufferPointer<UInt8>) throws -> T) rethrows -> T? {
        guard let bytes = sqlite3_column_text(statement, index) else { return nil }
        let buffer = UnsafeBufferPointer(start: bytes, count: Int(sqlite3_column_bytes(statement, index)))
        return try body(buffer)
    }

    func int(_ index: Int32) -> Int64? {
        sqlite3_column_type(statement, index) == SQLITE_NULL ? nil : sqlite3_column_int64(statement, index)
    }

    func double(_ index: Int32) -> Double? {
        sqlite3_column_type(statement, index) == SQLITE_NULL ? nil : sqlite3_column_double(statement, index)
    }

    func value(_ index: Int32) -> SQLValue {
        switch sqlite3_column_type(statement, index) {
        case SQLITE_INTEGER: return .integer(sqlite3_column_int64(statement, index))
        case SQLITE_FLOAT: return .real(sqlite3_column_double(statement, index))
        case SQLITE_TEXT: return .text(text(index)!)
        case SQLITE_BLOB:
            guard let bytes = sqlite3_column_blob(statement, index) else { return .blob(Data()) }
            return .blob(Data(bytes: bytes, count: Int(sqlite3_column_bytes(statement, index))))
        default: return .null
        }
    }
}

actor CatalogueReader {
    private(set) var storage: SQLite
    private let path: String
    private let cacheKiB: Int
    private let statistics: CatalogueStatisticsRevision?
    private var statisticsRevision: Int

    private let shared: Bool

    init(path: String, cacheKiB: Int, statistics: CatalogueStatisticsRevision? = nil, shared: Bool = false) throws {
        self.path = path
        self.cacheKiB = cacheKiB
        self.statistics = statistics
        self.shared = shared
        statisticsRevision = statistics?.value ?? 0
        storage = try Self.open(path, cacheKiB: cacheKiB, shared: shared)
    }

    private static func open(_ path: String, cacheKiB: Int, shared: Bool) throws -> SQLite {
        let connection = try SQLite(path: path, readOnly: true)
        try connection.execute("PRAGMA cache_size = -\(cacheKiB)")
        if shared { try SharedLibraryTables.addViews(to: connection) }
        return connection
    }

    func refreshStatistics() throws {
        guard let current = statistics?.value, current != statisticsRevision else { return }
        storage = try Self.open(path, cacheKiB: cacheKiB, shared: shared)
        statisticsRevision = current
    }

    func memoryUsage() throws -> SQLite.MemoryUsage { try storage.memoryUsage() }

    func query(_ compiled: CompiledQuery) throws -> [Row] {
        try refreshStatistics()
        return try storage.cancellable { try storage.query(compiled.sql, compiled.params) }
    }
}
