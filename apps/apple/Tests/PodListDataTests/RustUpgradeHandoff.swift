import CryptoKit
import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListData

/// Lends an Apple Library to Rust as a second file, then merges Rust's changes back. This specifies
/// the upgrade and its rollback. It runs on disposable Libraries only, and no app code does this.
///
/// Rust keeps notes in the Episode row and Swift keeps them apart, folded and packed (ADR 0015), so
/// converting rewrites most of the file either way. A second file leaves Swift's notes and search index
/// as they were: abandoning a trial is deleting a file, and a rollback only writes what Rust changed.
///
/// The copy names its owner. Rust refuses it until ('conversion', 1, 'apple_library') and
/// `nativeProfile` commit with the converted data, and again once they are removed to take it back.
/// Swift's file isn't marked while it is lent, so the caller must keep Swift from writing to it. An
/// edit there is found on return and refused, with both files kept.
struct RustUpgradeHandoff: Sendable {
    let library: String
    let audio: URL
    let standalone: Bool

    var copy: String { library + ".rust" }
    /// Renamed to `copy` once it is complete.
    var unfinished: String { copy + ".unfinished" }

    struct Refused: Error, CustomStringConvertible { let description: String }
    enum LendStep: CaseIterable { case guarded, catalogue, state, metadata, downloads, checked, claimed, committed }
    enum ReturnStep: CaseIterable { case frozen, catalogue, state, metadata, merged, committed, downloads }

    /// What either side has recorded. An edit, pull, catalogue page or feed check changes it.
    struct Position: Codable, Equatable {
        var sequence: Int64
        var catalogueCursor: Int64?
        var userCursor: Int64?
        var outbox: String
        var history: String
        var feeds: String
        var catalogueRevision: Int64
    }

    struct Loan: Codable {
        var id = UUID().uuidString
        let standalone: Bool
        let deviceId: String?
        let position: Position
        let lastHistoryRow: Int64
        /// Stored Downloads, and whether each is manual.
        let downloads: [String: Bool]
        var profile: String { standalone ? "standalone" : "paired" }
    }

    static let stateTables = StateIndex.tables
    static let loanKey = "appleHandoff"
    static let returnedKey = "rustHandoff"
    /// Rust knows nothing of these, or of the confirmed delta they describe.
    static let swiftSyncKeys = "'confirmedDelta', 'userCursorDelta', 'compactedCursor', 'stateTablesUnsynced', 'outboxCoalescedPending'"

    static func exists(_ path: String) -> Bool { FileManager.default.fileExists(atPath: path) }
    static func remove(_ path: String) throws {
        // The database last: without it the others mean nothing.
        for file in ["-shm", "-wal", "-journal", ""].map({ path + $0 }) where exists(file) {
            try FileManager.default.removeItem(atPath: file)
        }
    }

    // MARK: Lending

    /// Repeating this is safe at any point. A copy that Rust may already have edited is kept.
    func lend(reached: (LendStep, SQLite) throws -> Void = { _, _ in }) throws {
        let writer = try LibraryWriter(path: LibraryWriter.canonicalPath(library)!)
        defer { withExtendedLifetime(writer) {} }
        if Self.exists(copy) {
            let storage = try SQLite(path: copy)
            let loan = try Self.loan(in: storage)
            if try SQLite(path: library, readOnly: true).meta(Self.returnedKey) != loan.id {
                return try Self.claim(loan, in: storage)
            }
        }
        try Self.remove(copy)
        try Self.remove(unfinished)
        do {
            // Rust makes its own schema, so none of it is repeated here.
            _ = try CoreLibrary.open(dbPath: unfinished, secrets: RustUpgradeSecrets())
            try convert(reached)
            guard rename(unfinished, copy) == 0 else { throw CocoaError(.fileWriteUnknown) }
        } catch {
            try? Self.remove(unfinished)
            throw error
        }
    }

    private func convert(_ reached: (LendStep, SQLite) throws -> Void) throws {
        let storage = try SQLite(path: unfinished)
        // A rollback journal only holds pages that existed before, and here almost none did. A write-ahead
        // log would hold the whole Library a second time.
        try storage.execute("PRAGMA journal_mode = DELETE")
        try storage.execute("PRAGMA synchronous = FULL")
        try storage.execute("PRAGMA cache_size = -65536")
        try storage.execute("ATTACH ? AS swift", [.text(URL(fileURLWithPath: library).absoluteString + "?mode=ro")])
        // Swift's journal, on its own first. From here Rust refuses the file.
        try storage.transaction {
            try storage.execute(storage.text("SELECT sql FROM swift.sqlite_master WHERE name = 'apple_migration'")!)
            try storage.execute("INSERT INTO apple_migration SELECT * FROM swift.apple_migration")
        }
        try reached(.guarded, storage)

        try storage.transaction {
            let position = try Self.position(storage, "swift")
            let device = try storage.meta("deviceId", in: "swift")
            try requireSettled(storage, position)

            for table in ["subscription", "episode"] { try copyRows(table, storage) }
            try reached(.catalogue, storage)

            try storage.execute(storage.text("SELECT sql FROM swift.sqlite_master WHERE name = 'local_operation'")!)
            for table in Self.stateTables + ["outbox", "local_operation", "sync_meta"] { try copyRows(table, storage) }
            // A row number that was used and removed must stay used: Swift remembers how far it pushed.
            try storage.execute("DELETE FROM main.sqlite_sequence")
            try storage.execute("""
                INSERT INTO main.sqlite_sequence SELECT * FROM swift.sqlite_sequence WHERE name IN ('outbox', 'local_operation')
                """)
            try reached(.state, storage)

            try storage.setMeta("nextSequence", String(position.sequence))
            try storage.setMeta("libraryCursor", position.catalogueCursor.map(String.init))
            if try storage.meta("initialCatalogueComplete") == "true" { try storage.setMeta("librarySyncCompleted", "true") }
            try storage.setMeta("deviceRegisteredAt", storage.meta("registeredAt"))
            // Rust has no confirmed delta, so fold it in and keep the cursor it reached. Before the first
            // pull Swift starts from an empty State. Rust would start from the optimistic one, and count
            // queued listening twice.
            let confirmed = try standalone ? nil : Self.confirmedState(storage)
            try storage.setMeta("confirmedState", confirmed.map { try ProtocolJSON.encode($0) })
            try storage.setMeta("userCursor", position.userCursor.map(String.init))
            try storage.execute("DELETE FROM sync_meta WHERE key IN (\(Self.swiftSyncKeys))")
            try storage.execute("""
                INSERT INTO feed_poll (subscription_id, checked_at, failures, etag, last_modified)
                SELECT subscription_id, checked_at, failures, etag, last_modified FROM swift.feed_state
                """)
            try reached(.metadata, storage)

            // downloads.json stays Swift's. Rust only records finished Downloads, under the same file names.
            // Nothing writes Swift's own `download` table, so whatever is in it isn't copied.
            let files = try AudioFiles(directory: audio)
            let stored = try DownloadManifest(audio).statuses.filter { files.stored($0, bytes: $1.received) != nil && $1.phase == .stored }
            for (id, status) in stored {
                let saved = try files.target(id).resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate ?? .now
                try storage.execute("INSERT INTO main.download VALUES (?, ?, ?, ?)",
                    [.text(id), .integer(status.manual ? 1 : 0), .integer(status.received), .integer(Int64(saved.timeIntervalSince1970 * 1000))])
            }
            try reached(.downloads, storage)

            try requireComplete(storage)
            try reached(.checked, storage)

            let loan = Loan(standalone: standalone, deviceId: device, position: position,
                            lastHistoryRow: try storage.number("SELECT coalesce(max(seq), 0) FROM local_operation"),
                            downloads: stored.mapValues(\.manual))
            try storage.setMeta(Self.loanKey, ProtocolJSON.encode(loan))
            try Self.claim(loan, in: storage)
            try reached(.claimed, storage)
        }
        try reached(.committed, storage)
    }

    /// Only what has converted the data may write these two, in the same transaction.
    private static func claim(_ loan: Loan, in storage: SQLite) throws {
        try storage.transaction {
            try storage.setMeta("nativeProfile", loan.profile)
            try storage.execute("INSERT OR IGNORE INTO _podlist_migrations VALUES ('conversion', 1, 'apple_library')")
        }
    }

    /// Copies by name, and refuses a column that Rust would lose.
    private func copyRows(_ table: String, _ storage: SQLite) throws {
        let columns = try storage.columns(table, in: "swift")
        let missing = try Set(columns).subtracting(storage.columns(table, in: "main"))
        guard missing.isEmpty else { throw Refused(description: "Rust's \(table) has no \(missing.sorted().joined(separator: ", "))") }
        guard table == "episode" else {
            // The order of rows breaks ties. An INTEGER PRIMARY KEY already is the row number.
            let names = (columns.contains("seq") ? columns : ["rowid"] + columns).joined(separator: ", ")
            try storage.execute("INSERT INTO main.\(table) (\(names)) SELECT \(names) FROM swift.\(table) ORDER BY rowid")
            return
        }
        let shared = columns.filter { !["description", "description_folded"].contains($0) }
        let copy = """
            INSERT INTO main.episode (rowid, \(shared.joined(separator: ", ")), description, description_folded)
            SELECT e.rowid, \(shared.map { "e." + $0 }.joined(separator: ", ")), n.description,
                CASE WHEN typeof(n.description_folded) = 'blob' THEN podlist_unpack_folded_notes(n.description_folded)
                     -- Still waiting for Swift's search index.
                     WHEN n.description_folded = '' THEN podlist_fold(n.description)
                     ELSE n.description_folded END
            FROM swift.episode e JOIN swift.episode_notes n ON n.episode_id = e.id
            WHERE e.rowid > ? AND e.rowid <= ? ORDER BY e.rowid
            """
        // Unpacking leaves an autoreleased copy of the notes per row, so one statement for every Episode
        // would hold them all in memory.
        var done: Int64 = 0
        while let last = try storage.read("SELECT max(rowid) FROM (SELECT rowid FROM swift.episode WHERE rowid > ? ORDER BY rowid LIMIT 1000)",
                                          [.integer(done)], map: { $0.int(0) }).first ?? nil {
            try autoreleasepool { try storage.execute(copy, [.integer(done), .integer(last)]) }
            done = last
        }
    }

    private func requireSettled(_ storage: SQLite, _ position: Position) throws {
        let paired = try storage.meta("registered", in: "swift") == "true" || position.userCursor != nil ||
            storage.number("SELECT count(*) FROM swift.outbox") > 0
        if standalone, paired { throw Refused(description: "This Library is both standalone and paired") }
        let job = try storage.meta("bringOver", in: "swift").map { try ProtocolJSON.decode(BringOverJob.self, from: $0) }
        if try storage.meta("bringOverCapture", in: "swift") != nil || job?.complete == false {
            throw Refused(description: "A bring-over is still running")
        }
        try Self.requireUnusedSequence(position.sequence, storage, "swift")
    }

    static func requireUnusedSequence(_ next: Int64, _ storage: SQLite, _ schema: String) throws {
        let last = try storage.number("SELECT coalesce(max(json_extract(operation, '$.sequence')), -1) FROM \(schema).outbox")
        guard last < next else { throw Refused(description: "A queued edit already uses sequence \(last)") }
    }

    private func requireComplete(_ storage: SQLite) throws {
        for table in ["subscription", "episode", "outbox", "local_operation"] + Self.stateTables {
            let (swift, rust) = try (storage.number("SELECT count(*) FROM swift.\(table)"), storage.number("SELECT count(*) FROM main.\(table)"))
            guard swift == rust else { throw Refused(description: "\(rust) of \(swift) \(table) rows were converted") }
        }
        // octet_length reads the size of a long value without reading the value.
        let bytes = try (storage.number("SELECT coalesce(sum(octet_length(description)), 0) FROM swift.episode_notes"),
                         storage.number("SELECT coalesce(sum(octet_length(description)), 0) FROM main.episode"))
        guard bytes.0 == bytes.1 else { throw Refused(description: "\(bytes.1) of \(bytes.0) bytes of notes were converted") }
        let unsearchable = try storage.number("""
            SELECT (SELECT count(*) FROM episode_search_pending) + (SELECT count(*) FROM main.episode
                WHERE octet_length(description_folded) = 0 AND octet_length(description) > 0 AND podlist_fold(description) <> '')
            """)
        guard unsearchable == 0 else { throw Refused(description: "\(unsearchable) Episodes can't be searched") }
        guard try storage.query("PRAGMA main.foreign_key_check").isEmpty else { throw Refused(description: "The copy has broken references") }
    }

    // MARK: Taking it back

    /// Merges Rust's changes into Swift's file in one transaction, then deletes the copy. If that is
    /// refused, both files stay and Rust can go on. After a crash, call this again before Swift edits.
    func takeBack(reached: @escaping @Sendable (ReturnStep) throws -> Void = { _ in }) async throws {
        guard Self.exists(copy) else { return }
        // Swift opens its own file first. If it can't, Rust's is untouched.
        let db = try LocalDatabase(path: library, standalone: standalone)
        let loan = try freeze()
        do {
            try reached(.frozen)
            try await db.merge(loan, from: copy, reached: reached)
        } catch {
            try? Self.claim(loan, in: SQLite(path: copy))
            throw error
        }
        try reached(.committed)
        try returnDownloads(loan)
        try reached(.downloads)
        try Self.remove(copy)
    }

    static func loan(in storage: SQLite) throws -> Loan {
        guard let raw = try storage.meta(loanKey) else { throw Refused(description: "This file wasn't lent to Rust") }
        return try ProtocolJSON.decode(Loan.self, from: raw)
    }

    /// Rust compares `nativeProfile` under the write lock before each write, so a connection that is
    /// still open either finished its write before this or is refused.
    private func freeze() throws -> Loan {
        let storage = try SQLite(path: copy)
        try storage.execute("PRAGMA synchronous = FULL")
        let loan = try Self.loan(in: storage)
        try storage.transaction {
            try storage.setMeta("nativeProfile", nil)
            try storage.execute("DELETE FROM _podlist_migrations WHERE scope = 'conversion'")
        }
        return loan
    }

    /// Only what Rust changed. Swift's shell may have gone on downloading in the meantime.
    private func returnDownloads(_ loan: Loan) throws {
        let files = try AudioFiles(directory: audio)
        var manifest = try DownloadManifest(audio)
        let rows = try SQLite(path: copy, readOnly: true).read("SELECT episode_id, manual, bytes FROM download") {
            ($0.text(0)!, (manual: $0.int(1)! != 0, bytes: $0.int(2)!))
        }
        let rust = Dictionary(uniqueKeysWithValues: rows)
        for (id, row) in rust where loan.downloads[id] != row.manual {
            // Without the whole file, a queued or failed Download stays as it was.
            guard files.stored(id, bytes: row.bytes) != nil else { continue }
            manifest.statuses[id] = DownloadStatus(phase: .stored, manual: row.manual, received: row.bytes, total: row.bytes)
        }
        for id in loan.downloads.keys where rust[id] == nil {
            try files.remove(id)
            manifest.statuses.removeValue(forKey: id)
            manifest.sources.removeValue(forKey: id)
        }
        try manifest.save(in: audio)
    }

    // MARK: What each side recorded

    static func position(_ storage: SQLite, _ schema: String) throws -> Position {
        func digest(_ sql: String) throws -> String {
            let rows = try storage.query(sql).map { row in row.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" } }
            return try SHA256.hash(data: JSONEncoder().encode(rows)).map { String(format: "%02x", $0) }.joined()
        }
        // Without the reader marker Swift replays the catalogue from the start, whatever cursor it saved.
        let reader = try storage.meta("catalogueReaderV6", in: schema) == "true"
        return try Position(
            sequence: storage.count("sequence", in: schema) ?? 0,
            catalogueCursor: reader ? storage.count("catalogueCursor", in: schema) : nil,
            userCursor: userCursor(storage, schema),
            outbox: digest("SELECT seq, id FROM \(schema).outbox ORDER BY seq"),
            history: digest("SELECT count(*) AS n, max(seq) AS last FROM \(schema).local_operation"),
            feeds: digest("SELECT subscription_id, checked_at, failures, etag, last_modified FROM \(schema).feed_state ORDER BY 1"),
            catalogueRevision: storage.number("SELECT catalogue FROM \(schema).library_revision"))
    }

    private static func deltaApplies(_ storage: SQLite, _ schema: String) throws -> Bool {
        let base = try storage.count("userCursor", in: schema)
        return try base != nil && storage.count("compactedCursor", in: schema) == base
    }

    private static func userCursor(_ storage: SQLite, _ schema: String) throws -> Int64? {
        guard let base = try storage.count("userCursor", in: schema) else { return nil }
        return try deltaApplies(storage, schema) ? max(base, storage.count("userCursorDelta", in: schema) ?? 0) : base
    }

    /// As `LocalDatabase.confirmedState()`, which would open the file for writing.
    private static func confirmedState(_ storage: SQLite) throws -> State {
        let base = try storage.meta("confirmedState", in: "swift").map { try ProtocolJSON.decode(State.self, from: $0) } ?? .initial()
        guard try deltaApplies(storage, "swift"), let raw = try storage.meta("confirmedDelta", in: "swift") else { return base }
        return StateRules.replay(base, operations: try ProtocolJSON.decode([Operation].self, from: raw)).state
    }
}

extension LocalDatabase {
    fileprivate func merge(_ loan: RustUpgradeHandoff.Loan, from copy: String,
                           reached: @Sendable (RustUpgradeHandoff.ReturnStep) throws -> Void) throws {
        typealias Refused = RustUpgradeHandoff.Refused
        // A crash came after this committed.
        if try getMeta(RustUpgradeHandoff.returnedKey) == loan.id { return }
        try storage.execute("ATTACH ? AS rust", [.text(copy)])
        defer { try? storage.execute("DETACH rust") }
        try storage.transaction {
            guard try RustUpgradeHandoff.position(storage, "main") == loan.position else {
                throw Refused(description: "Swift changed this Library while it was lent to Rust")
            }
            let rust = { [storage] (key: String) in try storage.meta(key, in: "rust") }
            let sequence = try storage.count("nextSequence", in: "rust") ?? 0
            let catalogue = try storage.count("libraryCursor", in: "rust")
            let user = try storage.count("userCursor", in: "rust")
            guard try loan.deviceId == nil || rust("deviceId") == loan.deviceId else {
                throw Refused(description: "The Library now belongs to another Device")
            }
            // Any of these would replay changes this Library already holds.
            guard sequence >= loan.position.sequence, (catalogue ?? -1) >= (loan.position.catalogueCursor ?? -1),
                  (user ?? -1) >= (loan.position.userCursor ?? -1) else {
                throw Refused(description: "Rust's sequence or a cursor moved backwards")
            }
            try RustUpgradeHandoff.requireUnusedSequence(sequence, storage, "rust")
            try requireWholeHistory(loan, next: sequence)
            guard try storage.query("SELECT 1 FROM rust.episode_search_pending LIMIT 1").isEmpty else {
                throw Refused(description: "Rust hasn't finished indexing Episodes")
            }

            try mergeCatalogue()
            try reached(.catalogue)

            var rows: StateRows = [:]
            for table in RustUpgradeHandoff.stateTables { rows[table] = try storage.query("SELECT * FROM rust.\(table) ORDER BY rowid") }
            let state = try StateIndex.rowsToState(rows)
            try ProtocolValidation.validateDownloadRules(state)
            try writeStateRows(StateIndex.stateToRows(state), from: storage.stateRows(includingEntryIndex: true), scoped: false)
            // Rust only appends to these, and removes what the server accepted. The row numbers stay in order.
            try storage.execute("DELETE FROM main.outbox WHERE id NOT IN (SELECT id FROM rust.outbox)")
            for table in ["outbox", "local_operation"] {
                try storage.execute("INSERT INTO main.\(table) SELECT * FROM rust.\(table) WHERE id NOT IN (SELECT id FROM main.\(table)) ORDER BY seq")
            }
            try reached(.state)

            try storage.setMeta("sequence", String(sequence))
            try storage.setMeta("deviceId", rust("deviceId"))
            if try getMeta("registeredAt") == nil { try storage.setMeta("registeredAt", rust("deviceRegisteredAt")) }
            if let catalogue {
                try storage.setMeta("catalogueCursor", String(catalogue))
                try storage.setMeta("catalogueReaderV6", "true")
                if try rust("librarySyncCompleted") == "true" { try storage.setMeta("initialCatalogueComplete", "true") }
            }
            if !loan.standalone {
                for key in ["registered", "serverProtocolVersion", "confirmedState", "userCursor"] { try storage.setMeta(key, rust(key)) }
                try storage.execute("DELETE FROM sync_meta WHERE key IN (\(RustUpgradeHandoff.swiftSyncKeys))")
                // Have the next pull rebuild State from the confirmed one instead of trusting the tables.
                try storage.setMeta("stateTablesUnsynced", "true")
                // Rust doesn't record what it tried to push. Merging a report the server already has into a
                // later one would count its listening twice, so treat the whole queue as sent.
                let last = try storage.number("SELECT coalesce(max(seq), 0) FROM main.outbox")
                if try last > (storage.count("pushedOutboxSeq") ?? 0) { try storage.setMeta("pushedOutboxSeq", String(last)) }
            }
            // Rust keeps no error text, so only a feed it didn't check again keeps Swift's.
            try storage.execute("""
                INSERT INTO feed_state (subscription_id, checked_at, failures, etag, last_modified)
                SELECT subscription_id, checked_at, failures, etag, last_modified FROM rust.feed_poll WHERE true
                ON CONFLICT (subscription_id) DO UPDATE SET checked_at = excluded.checked_at, failures = excluded.failures,
                    etag = excluded.etag, last_modified = excluded.last_modified, last_error = NULL
                WHERE feed_state.checked_at IS NOT excluded.checked_at OR feed_state.failures IS NOT excluded.failures
                    OR feed_state.etag IS NOT excluded.etag OR feed_state.last_modified IS NOT excluded.last_modified
                """)
            try reached(.metadata)
            try storage.setMeta(RustUpgradeHandoff.returnedKey, loan.id)
            try reached(.merged)
        }
    }

    /// Only rows that differ are written, so other Episodes keep their packed notes and search entries.
    /// Swift's triggers queue the rest for its own index worker and for Spotlight.
    private func mergeCatalogue() throws {
        // Neither client deletes these, so a gap means the copy is damaged.
        for table in ["subscription", "episode"] {
            let missing = try storage.number("SELECT count(*) FROM main.\(table) WHERE id NOT IN (SELECT id FROM rust.\(table))")
            guard missing == 0 else { throw RustUpgradeHandoff.Refused(description: "Rust's copy is missing \(missing) \(table) rows") }
            let columns = try storage.columns(table, in: "main").filter {
                table != "episode" || !["description", "description_folded"].contains($0)
            }
            let names = columns.joined(separator: ", ")
            try storage.execute("""
                INSERT INTO main.\(table) (\(names)\(table == "episode" ? ", description" : ""))
                SELECT \(columns.map { "r." + $0 }.joined(separator: ", "))\(table == "episode" ? ", ''" : "")
                FROM rust.\(table) r LEFT JOIN main.\(table) m ON m.id = r.id
                WHERE \(columns.map { "m.\($0) IS NOT r.\($0)" }.joined(separator: " OR "))
                ON CONFLICT (id) DO UPDATE SET \(columns.filter { $0 != "id" }.map { "\($0) = excluded.\($0)" }.joined(separator: ", "))
                """)
        }
        try storage.execute("""
            INSERT INTO main.episode_notes (episode_id, title_folded, description, description_folded)
            SELECT r.id, '', r.description, '' FROM rust.episode r LEFT JOIN main.episode_notes n ON n.episode_id = r.id
            WHERE n.description IS NOT r.description
            ON CONFLICT (episode_id) DO UPDATE SET title_folded = '', description = excluded.description,
                description_folded = '', search_pending = 1
            """)
    }

    /// Bring-over must find each of Rust's edits once and in order, or it would send the server a
    /// different Library from the one on this Device.
    private func requireWholeHistory(_ loan: RustUpgradeHandoff.Loan, next: Int64) throws {
        typealias Refused = RustUpgradeHandoff.Refused
        let older = try storage.number("""
            SELECT count(*) FROM (SELECT * FROM main.local_operation EXCEPT SELECT * FROM rust.local_operation WHERE seq <= ?)
            """, [.integer(loan.lastHistoryRow)])
        guard older == 0 else { throw Refused(description: "Older standalone edits changed while Rust had the Library") }
        let added = try storage.read("SELECT id, operation FROM rust.local_operation WHERE seq > ? ORDER BY seq", [.integer(loan.lastHistoryRow)]) {
            ($0.text(0)!, try ProtocolJSON.decode(Operation.self, from: $0.text(1)!))
        }
        guard loan.standalone else {
            guard added.isEmpty else { throw Refused(description: "Rust made standalone edits in a paired Library") }
            return
        }
        guard try storage.meta("registered", in: "rust") != "true", try storage.meta("userCursor", in: "rust") == nil,
              try storage.number("SELECT count(*) FROM rust.outbox") == 0 else {
            throw Refused(description: "Rust used a standalone Library as a paired one")
        }
        let device = try storage.meta("deviceId", in: "rust")
        var expected = loan.position.sequence
        var requested: Operation?
        for (id, edit) in added {
            guard edit.id == id, edit.deviceId == device else { throw Refused(description: "A standalone edit by Rust isn't this Device's") }
            // Marking a Podcast Played also records each Episode it marked, under the same sequence.
            if case let .markPlayed(episode, _) = edit.change, let requested, case .markSubscriptionPlayed = requested.change,
               edit.sequence == requested.sequence, edit.id == "\(requested.id):\(episode)" { continue }
            guard edit.sequence == expected else { throw Refused(description: "A standalone edit by Rust is missing or repeated") }
            requested = edit
            expected += 1
        }
        guard expected == next else { throw Refused(description: "A standalone edit by Rust is missing") }
    }
}

extension SQLite {
    func text(_ sql: String, _ params: [SQLValue] = []) throws -> String? { try read(sql, params) { $0.text(0) }.first ?? nil }
    func number(_ sql: String, _ params: [SQLValue] = []) throws -> Int64 { try read(sql, params) { $0.int(0)! }.first! }
    func columns(_ table: String, in schema: String) throws -> [String] {
        try read("SELECT name FROM pragma_table_info(?, ?) ORDER BY cid", [.text(table), .text(schema)]) { $0.text(0)! }
    }
    func meta(_ key: String, in schema: String = "main") throws -> String? {
        try text("SELECT value FROM \(schema).sync_meta WHERE key = ?", [.text(key)])
    }
    func setMeta(_ key: String, _ value: String?) throws {
        guard let value else { return try execute("DELETE FROM main.sync_meta WHERE key = ?", [.text(key)]) }
        try execute("""
            INSERT INTO main.sync_meta (key, value) VALUES (?, ?)
            ON CONFLICT (key) DO UPDATE SET value = excluded.value WHERE sync_meta.value IS NOT excluded.value
            """, [.text(key), .text(value)])
    }
    /// Both clients would read an unreadable value as zero and start again.
    func count(_ key: String, in schema: String = "main") throws -> Int64? {
        guard let raw = try meta(key, in: schema) else { return nil }
        guard let value = Int64(raw), value >= 0 else { throw RustUpgradeHandoff.Refused(description: "\(key) isn't a number") }
        return value
    }
}

/// The contents of downloads.json, which `DownloadStore` keeps to itself.
struct DownloadManifest: Codable, Equatable {
    var statuses: [String: DownloadStatus] = [:]
    var sources: [String: [URL]] = [:]
    var legacySince: [String: Int64] = [:]

    init(_ directory: URL) throws {
        let file = directory.appendingPathComponent("downloads.json")
        if FileManager.default.fileExists(atPath: file.path) { self = try JSONDecoder().decode(Self.self, from: Data(contentsOf: file)) }
    }

    func save(in directory: URL) throws {
        guard try self != Self(directory) else { return }
        try JSONEncoder().encode(self).write(to: directory.appendingPathComponent("downloads.json"), options: .atomic)
    }
}

final class RustUpgradeSecrets: CoreSecretsStore {
    func read(account: String) throws -> String? { nil }
    func write(account: String, secret: String) throws { throw CoreFfiError.Message(detail: "An upgrade must not change credentials") }
    func delete(account: String) throws { throw CoreFfiError.Message(detail: "An upgrade must not change credentials") }
}
