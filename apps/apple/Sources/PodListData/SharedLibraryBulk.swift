import Foundation

/// The parts of a handoff whose cost grows with the Library. `SharedLibraryHandoff` calls these inside its
/// own transactions, and none of them commits anything. `scripts/bench-rust-upgrade.sh` measures them.
enum SharedLibraryBulk {
    /// Leaves Rust's search index to `CoreLibrary.indexSearch`, which works between edits and can stop and go
    /// on. Building it is most of the work of a conversion, and edits wait for the conversion. Until it is
    /// done, searches read the text of the Episodes that wait, so they find the same Episodes more slowly.
    static func deferringSearch(in storage: SQLite, _ copyEpisodes: () throws -> Void) throws {
        try storage.execute("INSERT INTO main.sync_meta (key, value) VALUES ('deferSearch', '1')")
        try copyEpisodes()
        try storage.execute("DELETE FROM main.sync_meta WHERE key = 'deferSearch'")
    }

    /// What is wrong with the converted Episodes, or nil. Reads each side once. `octet_length` finds a long
    /// value's size without reading the value.
    static func problem(in storage: SQLite) throws -> String? {
        let swift = try storage.read("SELECT count(*), coalesce(sum(octet_length(description)), 0) FROM swift.episode_notes") {
            (rows: $0.int(0)!, bytes: $0.int(1)!)
        }.first!
        let rust = try storage.read("""
            SELECT count(*), coalesce(sum(octet_length(description)), 0),
                -- CASE, because AND would fold the notes of every Episode here.
                coalesce(sum(CASE WHEN octet_length(description_folded) = 0 AND octet_length(description) > 0
                                  THEN podlist_fold(description) <> '' ELSE 0 END), 0)
            FROM main.episode
            """) { (rows: $0.int(0)!, bytes: $0.int(1)!, unfolded: $0.int(2)!) }.first!
        guard swift.rows == rust.rows else { return "\(rust.rows) of \(swift.rows) Episodes were converted" }
        guard swift.bytes == rust.bytes else { return "\(rust.bytes) of \(swift.bytes) bytes of notes were converted" }
        // The index is empty, so every Episode has to wait for it.
        let waiting = try storage.read("SELECT count(*) FROM main.episode_search_pending") { $0.int(0)! }.first!
        guard rust.unfolded == 0, waiting == rust.rows else {
            return "\(rust.unfolded + rust.rows - waiting) Episodes can't be searched"
        }
        return nil
    }

    /// Whether every reference has its row, as `PRAGMA foreign_key_check` finds. That would read each Episode
    /// with its notes again.
    static func hasBrokenReferences(in storage: SQLite) throws -> Bool {
        guard try storage.read("""
            SELECT 1 FROM (SELECT DISTINCT subscription_id FROM main.episode) WHERE subscription_id NOT IN (SELECT id FROM main.subscription) LIMIT 1
            """, map: { _ in true }).isEmpty else { return true }
        let tables = try storage.read("""
            SELECT DISTINCT m.name FROM main.sqlite_master m JOIN pragma_foreign_key_list(m.name) WHERE m.type = 'table' AND m.name <> 'episode'
            """) { $0.text(0)! }
        return try tables.contains { try !storage.query("PRAGMA main.foreign_key_check(\"\($0)\")").isEmpty }
    }

    /// Finds what Rust changed in one pass over both catalogues, in the order they are stored, and leaves the
    /// row numbers in `temp.rust_changed`. An Episode whose row number moved counts as changed.
    /// Returns how many of Swift's Episodes the copy lacks.
    static func findChangedEpisodes(columns: [String], in storage: SQLite) throws -> Int64 {
        try storage.execute("CREATE TEMP TABLE IF NOT EXISTS rust_changed (row INTEGER PRIMARY KEY)")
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
