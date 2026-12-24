import Foundation
import PodListCore
import PodListDomain
import Synchronization

/// This Library was handed back, so a handle from before that can't change it.
package struct SharedLibraryClosed: Error, CustomStringConvertible {
    package let description = "This Library has moved. Open it again."
}

/// The app has to use this Library without CoreLibrary.
package struct SharedLibraryUnavailable: Error, CustomStringConvertible {
    package let description: String
}

/// The background work on a Library that Rust has. Handing it back stops all of it first.
final class SharedLibrarySession: Sendable {
    private struct Jobs {
        var closed = false
        var running: [UUID: CoreCancelToken] = [:]
        var waiting: [CheckedContinuation<Void, Never>] = []
    }
    let library: SharedLibrary
    private let jobs = Mutex(Jobs())

    init(_ library: SharedLibrary) { self.library = library }

    var isClosed: Bool { jobs.withLock { $0.closed } }

    /// Runs on a thread of its own, because CoreLibrary blocks. Cancelling the task, or closing this,
    /// cancels the token. What was saved until then stays saved.
    func run<T: Sendable>(qos: DispatchQoS.QoSClass = .userInitiated,
                          _ body: @escaping @Sendable (CoreLibrary, CoreCancelToken) throws -> T) async throws -> T {
        try Task.checkCancellation()
        let id = UUID(), token = CoreCancelToken()
        guard jobs.withLock({ jobs in
            guard !jobs.closed else { return false }
            jobs.running[id] = token
            return true
        }) else { throw SharedLibraryClosed() }
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                DispatchQueue.global(qos: qos).async { [self] in
                    let result = Result { try SharedLibrary.failures { try body(library.core, token) } }
                    finish(id)
                    continuation.resume(with: result)
                }
            }
        } onCancel: { token.cancel() }
    }

    private func finish(_ id: UUID) {
        let waiting = jobs.withLock { jobs -> [CheckedContinuation<Void, Never>] in
            jobs.running[id] = nil
            guard jobs.running.isEmpty else { return [] }
            defer { jobs.waiting = [] }
            return jobs.waiting
        }
        for waiter in waiting { waiter.resume() }
    }

    /// Returns once nothing here uses the Library any more, and nothing new can start.
    func close() async {
        for token in jobs.withLock({ jobs in
            jobs.closed = true
            return Array(jobs.running.values)
        }) { token.cancel() }
        await withCheckedContinuation { waiter in
            let idle = jobs.withLock { jobs in
                if !jobs.running.isEmpty { jobs.waiting.append(waiter) }
                return jobs.running.isEmpty
            }
            if idle { waiter.resume() }
        }
    }
}

/// The writer's part, confined to the actor that has its connection.
final class SharedLibraryWriter {
    struct Edit { let change: Change; let id: String; let at: Int64 }
    let session: SharedLibrarySession
    /// What the current transaction decided. `CoreLibrary` records these together once it has ended.
    var edits: [Edit] = []
    /// While positive, a sync saves pages, and publishing each would have every screen read it all again.
    var importing = 0
    /// The last Episode that a published change included.
    var lastEpisode: Int64
    /// Episodes of a first import are not new ones.
    var catalogueComplete: Bool

    init(_ session: SharedLibrarySession, storage: SQLite) throws {
        self.session = session
        lastEpisode = try storage.number("SELECT coalesce(max(rowid), 0) FROM main.episode")
        catalogueComplete = try session.library.standalone || storage.meta("initialCatalogueComplete") == "true"
    }

    func record() throws {
        guard !session.isClosed else { throw SharedLibraryClosed() }
        let library = session.library, at = edits[0].at
        let step = try edits.map {
            CoreEdit(changeJson: try ProtocolJSON.encode($0.change), id: $0.id, at: $0.at == at ? nil : $0.at)
        }
        _ = try SharedLibrary.failures {
            try library.core.recordEdits(deviceId: library.device, edits: step, at: at, standalone: library.standalone)
        }
    }
}

extension SharedLibrary {
    /// The errors that the screens know from `LocalDatabase`.
    static func failures<T>(_ body: () throws -> T) throws -> T {
        do { return try body() } catch let error as CoreFfiError {
            switch error {
            case let .Message(detail): throw DatabaseFailure(description: detail)
            case let .UpdateRequired(minimum, _): throw SyncCompatibilityFailure("UpdateRequired", minimumProtocolVersion: minimum.map(Int.init))
            // The Playlist screen asks the server for its version again, and compares it with this one.
            case let .ServerTooOld(minimum?, _, _): throw ServerVersionRequired(minimum: Int(minimum))
            case let .ServerTooOld(nil, server, _): throw SyncCompatibilityFailure("UnsupportedOperation", serverProtocolVersion: server.map(Int.init))
            }
        }
    }
}

/// Lets Swift's queries read Rust's file, and refuses every write that belongs to Rust.
///
/// Both clients keep the same tables, apart from the notes, the feeds and the row numbers of Entries.
/// Each connection gets views under Swift's names for those. What only Swift needs, such as the change
/// journal, is in tables of its own in Rust's file. A return ignores them and they go with the copy.
enum SharedLibraryTables {
    static let own = ["library_revision", "spotlight_pending", "shared_entry_id", "shared_spotlight_known"]
    /// Swift keeps these in `sync_meta`, and Rust doesn't use them for anything it writes.
    private static let ownKeys = "('macGettingStartedSeeded', 'serverProtocolVersion') OR %.key GLOB 'spotlight*'"

    static func addViews(to storage: SQLite) throws {
        storage.readsSharedLibrary = true
        try storage.execute("""
            CREATE TEMP VIEW episode_notes AS
            SELECT e.rowid AS search_id, e.id AS episode_id, e.title_folded, e.description, e.description_folded,
                EXISTS (SELECT 1 FROM main.episode_search_pending p WHERE p.episode_rowid = e.rowid) AS search_pending
            FROM main.episode e
            """)
        try storage.execute("""
            CREATE TEMP VIEW feed_state AS
            SELECT subscription_id, etag, last_modified, checked_at, failures, NULL AS last_error FROM main.feed_poll
            """)
        // Rust writes every Entry again for each edit. The lists know an Entry by its row number.
        try storage.execute("""
            CREATE TEMP VIEW entry_index AS
            SELECT (SELECT i.id FROM main.shared_entry_id i WHERE i.playlist_id = x.playlist_id AND i.episode_id = x.episode_id) AS rowid,
                x.playlist_id, x.episode_id, x.ordinal, x.position
            FROM main.entry_index x
            """)
    }

    /// Where a view would cost an index. `translate` leaves every other query alone.
    static let translations = [
        (" INDEXED BY episode_played", ""),
        ("FROM entry_index INDEXED BY entry_in_progress", "FROM main.entry_index INDEXED BY entry_in_progress"),
        (ViewQuery.pendingSearch, "SELECT episode_rowid FROM main.episode_search_pending"),
        // The view would find the Episode again by its id, for every candidate and every word.
        (ViewQuery.notesMatches, "SELECT rowid AS row_id FROM main.episode_search WHERE episode_search MATCH ?"),
        // Never null, as for an Entry whose Episode isn't here.
        (ViewQuery.notesHaveTerm, "coalesce((\(ownNotes)) LIKE terms.column1 ESCAPE '\\', 0)"),
    ]
    private static let ownNotes = ViewQuery.foldedNotes
        .replacingOccurrences(of: "n.", with: "e.")
        .replacingOccurrences(of: "e.search_pending = 1", with: "EXISTS (SELECT 1 FROM main.episode_search_pending p WHERE p.episode_rowid = e.rowid)")

    static func translate(_ sql: String) -> String {
        guard sql.contains("INDEXED BY") || sql.contains("search_pending") else { return sql }
        return translations.reduce(sql) { $0.replacingOccurrences(of: $1.0, with: $1.1) }
    }

    /// Adds what Swift needs to Rust's file. Everything was read anew by whoever opens it now, so all
    /// revisions move on. `swift` is Swift's own file.
    static func prepare(_ storage: SQLite, for library: SharedLibrary) throws {
        try storage.execute("ATTACH ? AS swift", [.text(URL(fileURLWithPath: library.handoff.library).absoluteString + "?mode=ro")])
        defer { try? storage.execute("DETACH swift") }
        try storage.transaction {
            guard try storage.meta("nativeProfile") == library.profile else { throw SharedLibraryClosed() }
            let known = Set(try storage.read("SELECT name FROM main.sqlite_master WHERE type = 'table'") { $0.text(0)! })
            for table in ["library_revision", "spotlight_pending"] where !known.contains(table) {
                try storage.execute(storage.text("SELECT sql FROM swift.sqlite_master WHERE type = 'table' AND name = ?", [.text(table)])!)
                try storage.execute("INSERT INTO main.\(table) SELECT * FROM swift.\(table)")
            }
            if !known.contains("shared_entry_id") {
                try storage.execute("""
                    CREATE TABLE main.shared_entry_id (id INTEGER PRIMARY KEY, playlist_id TEXT NOT NULL, episode_id TEXT NOT NULL,
                        UNIQUE (playlist_id, episode_id))
                    """)
                try storage.execute("INSERT INTO main.shared_entry_id SELECT rowid, playlist_id, episode_id FROM main.entry_index ORDER BY rowid")
            }
            if !known.contains("shared_spotlight_known") {
                try storage.execute("CREATE TABLE main.shared_spotlight_known (kind TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (kind, id))")
                try storage.execute("INSERT INTO main.shared_spotlight_known \(spotlightState)")
            }
            // An older build may have made others.
            let there = try storage.read("SELECT name, sql FROM main.sqlite_master WHERE type = 'trigger' AND (name GLOB 'shared_*' OR name GLOB 'spotlight_*')") { ($0.text(0)!, $0.text(1)!) }
            let wanted = try triggers(storage)
            if Set(there.map(\.1)) != Set(wanted) {
                for (name, _) in there { try storage.execute("DROP TRIGGER main.\"\(name)\"") }
                for trigger in wanted { try storage.execute(trigger) }
            }
            if try storage.meta("initialCatalogueComplete") == "true" || library.standalone {
                try storage.setMeta("spotlightBulkCatalogue", nil)
            }
            try storage.execute("""
                UPDATE main.library_revision SET revision = revision + 1, catalogue = revision + 1, episode_state = revision + 1,
                    entries = revision + 1, episode_lists = revision + 1
                """)
        }
    }

    private static func triggers(_ storage: SQLite) throws -> [String] {
        let moved = "UPDATE library_revision SET revision = revision + 1;"
        // One of these changes in every edit, pull and catalogue page.
        let keys = "new.key IN ('nextSequence', 'userCursor', 'confirmedState', 'libraryCursor', 'librarySyncCompleted')"
        let complete = """
            INSERT INTO sync_meta (key, value) VALUES ('initialCatalogueComplete', new.value)
                ON CONFLICT (key) DO UPDATE SET value = excluded.value;
            """
        func differs(_ table: String, except: Set<String> = []) throws -> String {
            try storage.columns(table, in: "main").filter { !except.contains($0) }.map { "old.\($0) IS NOT new.\($0)" }.joined(separator: " OR ")
        }
        // Spotlight's own for Podcasts and Episodes. Those for State would queue everything after each edit.
        let spotlight = SharedSchema.appleMigrations.filter { $0.id == 4 || $0.id == 8 }.flatMap(\.statements).filter { sql in
            ["episode", "podcast"].contains { sql.hasPrefix("CREATE TRIGGER spotlight_\($0)_") }
        }
        // The later migration replaced two of the earlier one.
        let latest = Dictionary(spotlight.map { (String($0.prefix { $0 != "\n" }.split(separator: " ")[2]), $0) }, uniquingKeysWith: { $1 })
        return try latest.values + [
            "CREATE TRIGGER shared_meta_insert AFTER INSERT ON sync_meta WHEN \(keys) BEGIN \(moved) END",
            "CREATE TRIGGER shared_meta_update AFTER UPDATE ON sync_meta WHEN \(keys) AND old.value IS NOT new.value BEGIN \(moved) END",
            "CREATE TRIGGER shared_complete_insert AFTER INSERT ON sync_meta WHEN new.key = 'librarySyncCompleted' BEGIN \(complete) END",
            "CREATE TRIGGER shared_complete_update AFTER UPDATE ON sync_meta WHEN new.key = 'librarySyncCompleted' BEGIN \(complete) END",
            """
            CREATE TRIGGER shared_complete_delete AFTER DELETE ON sync_meta WHEN old.key = 'librarySyncCompleted' BEGIN
                DELETE FROM sync_meta WHERE key = 'initialCatalogueComplete';
                \(moved)
            END
            """,
            "CREATE TRIGGER shared_podcast_insert AFTER INSERT ON subscription BEGIN \(moved) END",
            "CREATE TRIGGER shared_podcast_delete AFTER DELETE ON subscription BEGIN \(moved) END",
            "CREATE TRIGGER shared_podcast_update AFTER UPDATE ON subscription WHEN \(differs("subscription")) BEGIN \(moved) END",
            "CREATE TRIGGER shared_episode_insert AFTER INSERT ON episode BEGIN \(moved) END",
            "CREATE TRIGGER shared_episode_delete AFTER DELETE ON episode BEGIN \(moved) END",
            // `saveChapters` says itself which Episode it was.
            """
            CREATE TRIGGER shared_episode_update AFTER UPDATE ON episode
            WHEN \(differs("episode", except: ["chapters", "chapters_fetched_at"])) BEGIN \(moved) END
            """,
            """
            CREATE TRIGGER shared_entry_insert AFTER INSERT ON entry_index BEGIN
                INSERT OR IGNORE INTO shared_entry_id (playlist_id, episode_id) VALUES (new.playlist_id, new.episode_id);
            END
            """,
        ]
    }

    /// Everything of State that decides what Spotlight shows.
    private static let spotlightState = """
        SELECT 'episode' AS kind, episode_id AS id, '' AS name FROM
            (SELECT episode_id FROM main.episode_state WHERE starred = 1 UNION SELECT episode_id FROM main.entry_index)
        UNION ALL SELECT 'playlist', id, coalesce(json_extract(doc, '$.name'), '') FROM main.playlist
        """

    /// Queues what State changed for Spotlight since the last time.
    static func queueSpotlight(_ storage: SQLite) throws {
        let changed = """
            SELECT kind, id FROM (SELECT * FROM (\(spotlightState)) EXCEPT SELECT * FROM shared_spotlight_known)
            UNION SELECT kind, id FROM (SELECT * FROM shared_spotlight_known EXCEPT SELECT * FROM (\(spotlightState)))
            """
        guard try !storage.read("SELECT 1 FROM (\(changed)) LIMIT 1", map: { _ in true }).isEmpty else { return }
        try storage.transaction {
            storage.suppressSpotlightWakeup = true
            defer { storage.suppressSpotlightWakeup = false }
            try storage.execute("""
                INSERT INTO spotlight_pending (kind, id) SELECT kind, id FROM (\(changed)) WHERE true
                ON CONFLICT (kind, id) DO UPDATE SET seq = excluded.seq
                """)
            try storage.execute("DELETE FROM shared_spotlight_known")
            try storage.execute("INSERT INTO shared_spotlight_known \(spotlightState)")
        }
    }

    /// Only this connection has these triggers, so they bind Swift and not Rust. A feature that still
    /// writes for itself fails here instead of changing Rust's file behind its back. The rest checks the
    /// claim under the write lock, as Rust does.
    static func guardWrites(of storage: SQLite, for library: SharedLibrary) throws {
        let refuse = "BEGIN SELECT RAISE(ABORT, 'Only the shared engine can change this'); END"
        let returned = "(SELECT value FROM main.sync_meta WHERE key = 'nativeProfile') IS NOT '\(library.profile)'"
        func add(_ table: String, _ write: String, when condition: String? = nil) throws {
            try storage.execute("""
                CREATE TEMP TRIGGER "shared_guard_\(table)_\(write.lowercased())" BEFORE \(write) ON main."\(table)"
                \(condition.map { "WHEN \($0)" } ?? "") \(refuse)
                """)
        }
        // Neither virtual tables nor the ones that belong to them, as for `LibraryFence`.
        for table in try storage.read("SELECT name FROM pragma_table_list WHERE schema = 'main' AND type = 'table' AND name NOT GLOB 'sqlite_*'", map: { $0.text(0)! }) {
            for write in ["INSERT", "UPDATE", "DELETE"] {
                switch (table, write) {
                case _ where own.contains(table): try add(table, write, when: returned)
                case ("sync_meta", _):
                    let row = write == "INSERT" ? "new" : "old"
                    let key = "\(row).key IN " + ownKeys.replacingOccurrences(of: "%", with: row)
                    try add(table, write, when: "\(returned) OR NOT (\(key))\(write == "UPDATE" ? " OR new.key IS NOT old.key" : "")")
                default: try add(table, write)
                }
            }
        }
    }
}
