import Foundation

/// The parts of a handoff whose cost grows with the Library. `SharedLibraryHandoff` calls these inside its
/// own transactions, and none of them commits anything. `scripts/bench-rust-upgrade.sh` measures them.
///
/// Lending writes the Episodes twice. First the rows without their notes: SQLite moves those, and the entries
/// of the indexes that both files have, in the order they are stored. Then the notes, in the order of the
/// rows. Together with the notes, the index entries would go to a random place each, long after that page was
/// written and forgotten, and a large Library would write most of its indexes again for every few Episodes.
enum SharedLibraryBulk {
    typealias Refused = SharedLibraryHandoff.Refused

    // MARK: Lending

    /// What Rust's triggers do for each new Episode, for all of them at once. Rust's search index is left to
    /// `CoreLibrary.indexSearch`, which works between edits and can stop and go on. Until it is done,
    /// searches read the text of the Episodes that wait, so they find the same Episodes more slowly.
    static let insertTriggers = [
        "episode_search_insert": (
            sql: """
                CREATE TRIGGER episode_search_insert AFTER INSERT ON episode BEGIN
                INSERT INTO episode_search_pending SELECT new.rowid WHERE EXISTS (SELECT 1 FROM sync_meta WHERE key='deferSearch');
                INSERT INTO episode_search(rowid,title_folded,description_folded) SELECT new.rowid,new.title_folded,new.description_folded
                WHERE NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid); END
                """,
            all: "INSERT INTO main.episode_search_pending SELECT rowid FROM main.episode ORDER BY rowid"),
        "episode_total_insert": (
            sql: """
                CREATE TRIGGER episode_total_insert AFTER INSERT ON episode BEGIN INSERT INTO episode_totals VALUES(new.subscription_id, 1)
                ON CONFLICT(subscription_id) DO UPDATE SET episodes=episodes+1; END
                """,
            all: "INSERT INTO main.episode_totals SELECT subscription_id, count(*) FROM main.episode GROUP BY subscription_id"),
    ]

    /// New notes run this one. It does nothing for an Episode that waits for the index, which
    /// they all do by then, but asking a million times takes seconds.
    private static let notesTrigger = """
        CREATE TRIGGER episode_search_update AFTER UPDATE OF title_folded, description_folded ON episode
        WHEN (old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded)
            AND NOT EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid) BEGIN
            INSERT INTO episode_search(episode_search,rowid,title_folded,description_folded)
                VALUES ('delete',old.rowid,old.title_folded,old.description_folded);
            INSERT INTO episode_search(rowid,title_folded,description_folded)
                VALUES (new.rowid,new.title_folded,new.description_folded);
        END
        """

    /// Counts changes to text while Rust's search index is being built from it. Nothing builds one from a copy
    /// that isn't finished.
    private static let waitingTrigger = """
        CREATE TRIGGER episode_search_waiting_update AFTER UPDATE OF title_folded, description_folded ON episode
        WHEN (old.title_folded IS NOT new.title_folded OR old.description_folded IS NOT new.description_folded)
            AND EXISTS (SELECT 1 FROM episode_search_pending WHERE episode_rowid=new.rowid) BEGIN
            UPDATE episode_search_build SET changes=changes+1;
        END
        """

    /// Notes don't run this one.
    private static let totalTrigger = """
        CREATE TRIGGER episode_total_move AFTER UPDATE OF subscription_id ON episode
        WHEN old.subscription_id IS NOT new.subscription_id BEGIN
            UPDATE episode_totals SET episodes=episodes-1 WHERE subscription_id=old.subscription_id;
            DELETE FROM episode_totals WHERE subscription_id=old.subscription_id AND episodes=0;
            INSERT INTO episode_totals VALUES(new.subscription_id, 1)
            ON CONFLICT(subscription_id) DO UPDATE SET episodes=episodes+1;
        END
        """

    /// How `copyRows` did it, and what `restoreTriggers` still has to make once the notes are there.
    struct CopiedRows {
        let moved: Bool
        fileprivate let triggers: [String]
    }

    /// Copies every Episode without its notes. If SQLite can move the records as they are, it does. If this
    /// finds a trigger or a column that it doesn't know, it inserts row by row, and Rust's triggers see each
    /// one. That is slower, and gives the same Library.
    static func copyRows(columns: [String], in storage: SQLite) throws -> CopiedRows {
        let triggers = try storage.read("SELECT name, sql FROM main.sqlite_master WHERE type = 'trigger' AND tbl_name = 'episode' ORDER BY rowid") {
            (name: $0.text(0)!, sql: $0.text(1)!)
        }
        if triggers.allSatisfy(isKnown), try storage.columns("episode", in: "main") == columns {
            // SQLite only does this for an empty table without triggers, and with foreign keys off.
            for trigger in triggers { try storage.execute("DROP TRIGGER main.\"\(trigger.name)\"") }
            let move = "INSERT INTO main.episode SELECT * FROM swift.episode"
            if try movesRecords(move, in: storage) {
                try storage.execute(move)
                for trigger in triggers { if let known = insertTriggers[trigger.name] { try storage.execute(known.all) } }
                return CopiedRows(moved: true, triggers: triggers.map(\.sql))
            }
            for trigger in triggers { try storage.execute(trigger.sql) }
        }
        let shared = columns.filter { !["description", "description_folded"].contains($0) }.joined(separator: ", ")
        try storage.execute("INSERT INTO main.sync_meta (key, value) VALUES ('deferSearch', '1')")
        try storage.execute("""
            INSERT INTO main.episode (rowid, \(shared), description, description_folded)
            SELECT rowid, \(shared), '', '' FROM swift.episode ORDER BY rowid
            """)
        try storage.execute("DELETE FROM main.sync_meta WHERE key = 'deferSearch'")
        return CopiedRows(moved: false, triggers: [])
    }

    static func restoreTriggers(_ rows: CopiedRows, in storage: SQLite) throws {
        for trigger in rows.triggers { try storage.execute(trigger) }
    }

    /// Triggers on deletes have nothing to do with a copy.
    private static func isKnown(_ trigger: (name: String, sql: String)) -> Bool {
        let words = { (sql: String) in sql.split(whereSeparator: \.isWhitespace).map { $0.uppercased() } }
        let sql = words(trigger.sql), known = [
            "episode_total_move": totalTrigger, "episode_search_update": notesTrigger, "episode_search_waiting_update": waitingTrigger,
        ]
        if let known = insertTriggers[trigger.name]?.sql ?? known[trigger.name] { return words(known) == sql }
        return !sql.prefix { $0 != "ON" }.contains { ["INSERT", "UPDATE"].contains($0) }
    }

    /// Whether SQLite would move whole records, for the table and each of its indexes. Otherwise it would give
    /// the rows new numbers.
    private static func movesRecords(_ insert: String, in storage: SQLite) throws -> Bool {
        let indexes = try storage.number("SELECT count(*) FROM pragma_index_list('episode', 'main')")
        let moves = try storage.read("EXPLAIN " + insert) { $0.text(1)! }.count { ["RowData", "RowCell"].contains($0) }
        return moves == indexes + 1
    }

    /// Adds the notes to the rows, and compares what the copy then has with what was read, before SQLite lets
    /// go of those pages. `written` hears about each group of rows.
    static func copyNotes(from library: String, into storage: SQLite, rowsAtOnce: Int, written: () throws -> Void) throws {
        let notes = SharedLibraryNotes(library: library, rowsAtOnce: rowsAtOnce)
        defer { notes.stop() }
        try storage.withBulkStatement("UPDATE main.episode SET description = ?1, description_folded = ?2 WHERE rowid = ?3 AND id = ?4") { update in
            while try notes.next({ part in
                var expected = NotesSize()
                for row in part.rows {
                    update.bind(text: part.text(row.notes), at: 1)
                    update.bind(text: part.text(row.folded), at: 2)
                    update.bind(row.row, at: 3)
                    update.bind(text: part.text(row.id), at: 4)
                    guard try storage.run(update) == 1 else { throw Refused(.changed, "An Episode isn't where it was in the copy") }
                    expected.add(notes: row.notes.count, folded: row.folded.count)
                }
                let stored = try size(after: part.after, upTo: part.last, in: storage)
                guard stored == expected else { throw Refused(.changed, "\(stored) of \(expected) was converted") }
                try written()
            }) {}
        }
    }

    struct NotesSize: Equatable, CustomStringConvertible {
        var episodes: Int64 = 0, notes: Int64 = 0, folded: Int64 = 0
        var description: String { "\(episodes) Episodes with \(notes) bytes of notes, \(folded) folded," }
        mutating func add(notes: Int, folded: Int) {
            episodes += 1
            self.notes += Int64(notes)
            self.folded += Int64(folded)
        }
    }

    /// `octet_length` finds a long value's size without reading the value.
    static func size(after: Int64, upTo last: Int64, in storage: SQLite) throws -> NotesSize {
        try storage.read("""
            SELECT count(*), coalesce(sum(octet_length(description)), 0), coalesce(sum(octet_length(description_folded)), 0)
            FROM main.episode WHERE rowid > ? AND rowid <= ?
            """, [.integer(after), .integer(last)]) { NotesSize(episodes: $0.int(0)!, notes: $0.int(1)!, folded: $0.int(2)!) }.first!
    }

    /// What is wrong with the converted Episodes, or nil. `copyNotes` has compared the notes. This reads
    /// indexes only.
    static func problem(in storage: SQLite) throws -> String? {
        let count = { (table: String) in try storage.number("SELECT count(*) FROM \(table)") }
        let (swift, rust) = try (count("swift.episode_notes"), count("main.episode"))
        guard swift == rust else { return "\(rust) of \(swift) Episodes were converted" }
        // The index is empty, so every Episode has to wait for it.
        let waiting = try count("main.episode_search_pending")
        guard waiting == rust else { return "\(rust - waiting) Episodes can't be searched" }
        let counted = try storage.number("SELECT coalesce(sum(episodes), 0) FROM main.episode_totals")
        guard counted == rust else { return "\(counted) of \(rust) Episodes were counted" }
        return nil
    }

    /// Whether every reference has its row, as `PRAGMA foreign_key_check` finds. That would read each Episode
    /// with its notes again. The totals name every Podcast that has Episodes, and `problem` has compared them.
    static func hasBrokenReferences(in storage: SQLite) throws -> Bool {
        guard try storage.read("""
            SELECT 1 FROM main.episode_totals WHERE subscription_id NOT IN (SELECT id FROM main.subscription) LIMIT 1
            """, map: { _ in true }).isEmpty else { return true }
        let tables = try storage.read("""
            SELECT DISTINCT m.name FROM main.sqlite_master m JOIN pragma_foreign_key_list(m.name) WHERE m.type = 'table' AND m.name <> 'episode'
            """) { $0.text(0)! }
        return try tables.contains { try !storage.query("PRAGMA main.foreign_key_check(\"\($0)\")").isEmpty }
    }

    // MARK: What Rust changed

    /// These run in Rust's own transactions, so the list is as complete as the changes. An `OR IGNORE` here
    /// would give way to the conflict clause of the write that ran the trigger.
    private static let changes = ["INSERT", "UPDATE"].map { write in
        let name = "apple_changed_episode_\(write.lowercased())"
        return (name: name, sql: """
            CREATE TRIGGER \(name) AFTER \(write) ON episode BEGIN
                INSERT INTO apple_changed_episode SELECT new.rowid WHERE NOT EXISTS (SELECT 1 FROM apple_changed_episode WHERE episode_rowid = new.rowid);
            END
            """)
    }

    /// From here the copy itself notes the row of each Episode that is written, for `findChangedEpisodes`.
    static func trackChanges(in storage: SQLite) throws {
        try storage.execute("CREATE TABLE main.apple_changed_episode (episode_rowid INTEGER PRIMARY KEY)")
        for trigger in changes { try storage.execute(trigger.sql) }
    }

    /// False for a copy from before this existed, or one whose Episode table was made again since.
    private static func hasTrackedChanges(in storage: SQLite) throws -> Bool {
        let found = try storage.read("SELECT sql FROM rust.sqlite_master WHERE type = 'trigger' AND tbl_name = 'episode' AND name GLOB 'apple_changed_episode_*'") {
            $0.text(0)!
        }
        return try Set(found) == Set(changes.map(\.sql)) && !storage.columns("apple_changed_episode", in: "rust").isEmpty
    }

    /// Leaves the row numbers of the Episodes that Rust may have changed in `temp.rust_changed`, and returns
    /// how many of Swift's Episodes the copy lacks.
    static func findChangedEpisodes(columns: [String], in storage: SQLite) throws -> Int64 {
        try storage.execute("CREATE TEMP TABLE IF NOT EXISTS rust_changed (row INTEGER PRIMARY KEY)")
        try storage.execute("DELETE FROM temp.rust_changed")
        if try hasTrackedChanges(in: storage) {
            try storage.execute("""
                INSERT INTO temp.rust_changed
                SELECT c.episode_rowid FROM rust.apple_changed_episode c CROSS JOIN rust.episode r ON r.rowid = c.episode_rowid
                """)
            let added = try storage.number("""
                SELECT count(*) FROM temp.rust_changed c CROSS JOIN rust.episode r ON r.rowid = c.row
                WHERE NOT EXISTS (SELECT 1 FROM main.episode m WHERE m.id = r.id)
                """)
            let missing = try storage.number("SELECT (SELECT count(*) FROM main.episode) - (SELECT count(*) FROM rust.episode)") + added
            // Fewer than none means that something was added without a note of it.
            if missing >= 0 { return missing }
        }
        return try compareEpisodes(columns: columns, in: storage)
    }

    /// Finds the changes in one pass over both catalogues, in the order they are stored. An Episode whose row
    /// number moved counts as changed.
    static func compareEpisodes(columns: [String], in storage: SQLite) throws -> Int64 {
        try storage.execute("DELETE FROM temp.rust_changed")
        try storage.execute("""
            INSERT INTO temp.rust_changed
            SELECT r.rowid FROM rust.episode r LEFT JOIN main.episode m ON m.rowid = r.rowid AND m.id = r.id
                LEFT JOIN main.episode_notes n ON n.episode_id = r.id
            WHERE m.id IS NULL OR \(columns.map { "m.\($0) IS NOT r.\($0)" }.joined(separator: " OR ")) OR n.description IS NOT r.description
            """)
        // Both in the order of the IDs, so this reads only the two indexes, each once.
        return try storage.read("SELECT count(*) FROM (SELECT id FROM main.episode ORDER BY id) WHERE id NOT IN (SELECT id FROM rust.episode)") {
            $0.int(0)!
        }.first!
    }
}
