import Foundation
import PodListCore
import PodListDomain
import Testing
@testable import PodListData

/// `RustUpgradeRollbackTests` covers whole handoffs. These do one part at a time, and damage what a handoff can't.
@Suite("Bulk work of a Library handoff")
struct SharedLibraryBulkTests {
    private static let columns = ["id", "subscription_id", "guid", "title", "published", "duration", "audio_url"]

    /// A populated Library and its copy, which Rust hasn't indexed.
    private static func lent() async throws -> RustUpgradeProfile {
        let profile = try RustUpgradeProfile()
        try await profile.populate()
        try profile.handoff.lend()
        try profile.withLent { _ in }
        return profile
    }
    private static func copy(_ profile: RustUpgradeProfile) throws -> SQLite {
        let storage = try SQLite(path: profile.handoff.copy)
        try storage.execute("PRAGMA foreign_keys = OFF")
        try storage.execute("ATTACH ? AS swift", [.text(profile.path)])
        try storage.execute("DELETE FROM episode_search_pending")
        try storage.execute("INSERT INTO episode_search_pending SELECT rowid FROM main.episode")
        return storage
    }

    @Test("A copy that lacks Episodes, a place in the index or a count is found", arguments: [
        ("DELETE FROM main.episode WHERE id = 'episode-7'", "23 of 24 Episodes"),
        ("DELETE FROM main.episode_search_pending WHERE episode_rowid IN (SELECT rowid FROM main.episode LIMIT 2)", "2 Episodes can't be searched"),
        ("DELETE FROM main.episode_totals WHERE subscription_id = 'sub-b'", "20 of 24 Episodes were counted"),
    ])
    func problems(damage: String, message: String) async throws {
        let profile = try await Self.lent()
        let storage = try Self.copy(profile)
        #expect(try SharedLibraryBulk.problem(in: storage) == nil)
        try storage.execute(damage)
        #expect(try SharedLibraryBulk.problem(in: storage)?.contains(message) == true)
    }

    // MARK: Lending

    /// An empty Library that Rust made, with Swift's attached, and the Podcasts copied.
    private static func unconverted(_ profile: RustUpgradeProfile) throws -> SQLite {
        let path = profile.directory.appendingPathComponent("\(UUID().uuidString).sqlite").path
        _ = try CoreLibrary.open(dbPath: path, secrets: RustUpgradeSecrets())
        let storage = try SQLite(path: path)
        try storage.execute("PRAGMA foreign_keys = OFF")
        try storage.execute("ATTACH ? AS swift", [.text(profile.path)])
        let names = try storage.columns("subscription", in: "swift").joined(separator: ", ")
        try storage.execute("INSERT INTO main.subscription (rowid, \(names)) SELECT rowid, \(names) FROM swift.subscription")
        return storage
    }
    private static func rows(_ storage: SQLite, _ table: String) throws -> [Row] {
        try storage.query("SELECT \(table == "episode_totals" ? "" : "rowid AS row, ")* FROM main.\(table) ORDER BY 1")
    }
    private static func schema(_ storage: SQLite) throws -> [Row] {
        try storage.query("SELECT type, name, sql FROM main.sqlite_master WHERE tbl_name = 'episode' AND name <> 'unknown' ORDER BY type, name")
    }

    /// If this fails after a change to Rust's schema, lending still works but is several times slower.
    /// Bring `insertTriggers` up to date with what the new triggers do.
    @Test("SQLite moves the rows of today's schemas whole, and an unknown trigger gives the same Library row by row", arguments: [
        "CREATE TRIGGER unknown AFTER INSERT ON episode BEGIN SELECT 1; END",
        "CREATE TRIGGER unknown AFTER UPDATE OF description ON episode BEGIN SELECT 1; END",
        "CREATE TRIGGER unknown INSERT ON episode BEGIN SELECT 1; END",
        "ALTER TABLE episode ADD COLUMN unknown TEXT",
    ])
    func movedRows(change: String) async throws {
        let profile = try RustUpgradeProfile()
        try await profile.populate()
        let moved = try Self.unconverted(profile), inserted = try Self.unconverted(profile)
        let schema = try Self.schema(moved)
        let columns = try moved.columns("episode", in: "swift")
        try inserted.execute(change)
        for (storage, moves) in [(moved, true), (inserted, false)] {
            let rows = try SharedLibraryBulk.copyRows(columns: columns, in: storage)
            #expect(rows.moved == moves)
            try SharedLibraryBulk.copyNotes(from: profile.path, into: storage, rowsAtOnce: 5) {}
            try SharedLibraryBulk.restoreTriggers(rows, in: storage)
        }

        #expect(try Self.schema(moved) == schema, "The triggers are back")
        for table in ["episode", "episode_search_pending", "episode_totals", "sync_meta"] {
            let rows = try Self.rows(inserted, table).map { $0.filter { $0.key != "unknown" } }
            #expect(try Self.rows(moved, table) == rows, Comment(rawValue: table))
        }
        // The fixture's rows don't start at 1, so numbering them again would show.
        #expect(try moved.read("SELECT rowid FROM main.episode ORDER BY 1") { $0.int(0)! } == moved.read("SELECT rowid FROM swift.episode ORDER BY 1") { $0.int(0)! })
        #expect(try moved.number("SELECT min(rowid) FROM main.episode") > 1)
        #expect(try moved.text("PRAGMA main.integrity_check") == "ok")
    }

    @Test("Notes arrive byte for byte, whether they are plain, packed, not indexed, long or empty", arguments: [1, 5, 256])
    func notes(rowsAtOnce: Int) async throws {
        let profile = try RustUpgradeProfile()
        try await profile.populate()
        let swift = try SQLite(path: profile.path)
        let long = String(repeating: "Příliš žluťoučký kůň. ", count: 120_000), odd = "Null \0 inside, and É"
        for (id, notes, indexed) in [("episode-14", long, true), ("episode-15", long + "2", false), ("episode-16", "", true), ("episode-17", odd, true), ("episode-18", odd, false)] {
            let folded = indexed ? SQLite.packFoldedNotes(description: notes, folded: Mentions.fold(notes)) : .text("")
            try swift.execute("UPDATE episode_notes SET description = ?, search_pending = 1 WHERE episode_id = ?", [.text(notes), .text(id)])
            try swift.execute("UPDATE episode_notes SET description_folded = ? WHERE episode_id = ?", [folded, .text(id)])
        }
        // Nothing makes sure that notes have their Episode's number.
        for (id, number) in [("episode-3", 9_001), ("episode-4", 9_000)] {
            try swift.execute("UPDATE episode_notes SET search_id = \(number) WHERE episode_id = '\(id)'")
        }
        let storage = try Self.unconverted(profile)
        _ = try SharedLibraryBulk.copyRows(columns: storage.columns("episode", in: "swift"), in: storage)
        var groups = 0
        try SharedLibraryBulk.copyNotes(from: profile.path, into: storage, rowsAtOnce: rowsAtOnce) { groups += 1 }
        // Long notes end a group early.
        #expect(groups >= (24 + rowsAtOnce - 1) / rowsAtOnce && groups > 1)
        let expected = try storage.query("""
            SELECT e.rowid AS row, e.id, n.description, CASE WHEN typeof(n.description_folded) = 'blob' THEN podlist_unpack_folded_notes(n.description_folded)
                WHEN n.description_folded = '' THEN podlist_fold(n.description) ELSE n.description_folded END AS description_folded
            FROM swift.episode e JOIN swift.episode_notes n ON n.episode_id = e.id ORDER BY e.rowid
            """)
        #expect(try storage.query("SELECT rowid AS row, id, description, description_folded FROM main.episode ORDER BY rowid") == expected)
        #expect(expected.count == 24 && expected.contains { $0["description"] == .text(long) } && expected.contains { $0["description"] == .text(odd) })
        #expect(try storage.text("PRAGMA main.integrity_check") == "ok")
    }

    @Test("Notes that can't be read, or an Episode that isn't where it was, stop the copy", arguments: [
        ("swift", "UPDATE swift.episode_notes SET description_folded = x'00112233' WHERE episode_id = 'episode-20'", "packed"),
        ("swift", "UPDATE swift.episode_notes SET description_folded = x'' WHERE episode_id = 'episode-20'", "packed"),
        ("swift", "DELETE FROM swift.episode_notes WHERE episode_id = 'episode-20'", "no notes"),
        ("rust", "UPDATE main.episode SET rowid = 900 WHERE id = 'episode-20'", "isn't where it was"),
        ("rust", "INSERT INTO main.episode (rowid, id, subscription_id, guid, title, description, published, audio_url) VALUES (1, 'x', 'sub-a', 'x', '', '', 1, '')", "was converted"),
    ])
    func unreadableNotes(side: String, damage: String, message: String) async throws {
        let profile = try RustUpgradeProfile()
        try await profile.populate()
        let storage = try Self.unconverted(profile)
        _ = try SharedLibraryBulk.copyRows(columns: storage.columns("episode", in: "swift"), in: storage)
        try storage.execute(damage)
        let error = #expect(throws: (any Error).self) {
            try SharedLibraryBulk.copyNotes(from: profile.path, into: storage, rowsAtOnce: 5) {}
        }
        #expect(error.map { "\($0)".contains(message) } == true, "\(String(describing: error))")
    }

    @Test("What will be read soon is read first, and stopping doesn't wait for the rest")
    func readAhead() async throws {
        let profile = try RustUpgradeProfile()
        try await profile.populate()
        for stops in [true, false] {
            let rows = SharedLibraryReadAhead.leaves(of: ["episode", "episode_published", "gone"], in: profile.path), notes = SharedLibraryReadAhead.notes(of: profile.path)
            if !stops { notes.reached(1) }
            rows.stop()
            notes.stop()
        }
        // There is nothing to find in these, and nothing goes wrong.
        let odd = profile.directory.appendingPathComponent("odd.sqlite").path
        SharedLibraryReadAhead.leaves(of: ["episode"], in: odd).stop()
        try SQLite(path: odd).execute("CREATE TABLE episode (id)")
        SharedLibraryReadAhead.leaves(of: ["episode"], in: odd).stop()
        SharedLibraryReadAhead.notes(of: odd).stop()
    }

    @Test("A Library without Episodes is lent and comes back")
    func noEpisodes() async throws {
        let profile = try RustUpgradeProfile()
        try await profile.openSwift().ensureState()
        try profile.handoff.lend()
        #expect(try SQLite(path: profile.handoff.copy).text("PRAGMA integrity_check") == "ok")
        try await profile.handoff.takeBack()
        #expect(try profile.contents().integrity == ["ok"])
    }

    @Test("A reference to a missing row is found, from an Episode or another table", arguments: [
        "UPDATE main.episode SET subscription_id = 'gone' WHERE id = 'episode-4'",
        "UPDATE main.feed_poll SET subscription_id = 'gone'",
    ])
    func references(damage: String) async throws {
        let profile = try await Self.lent()
        let storage = try Self.copy(profile)
        #expect(try !SharedLibraryBulk.hasBrokenReferences(in: storage))
        try storage.execute(damage)
        #expect(try SharedLibraryBulk.hasBrokenReferences(in: storage))
        #expect(try !storage.query("PRAGMA main.foreign_key_check").isEmpty)
    }

    // MARK: What Rust changed

    @Test("Changed, new, replaced and renumbered Episodes are found, and nothing else", arguments: [true, false])
    func changes(tracked: Bool) async throws {
        let profile = try await Self.lent()
        let copy = try SQLite(path: profile.handoff.copy)
        try copy.execute("PRAGMA foreign_keys = OFF")
        // As in a copy from before it kept a list. Then both catalogues are compared.
        if !tracked { try copy.execute("DROP TRIGGER apple_changed_episode_update") }
        let swift = try SQLite(path: profile.path)
        try swift.execute("ATTACH ? AS rust", [.text(profile.handoff.copy)])
        let changed = {
            let missing = try SharedLibraryBulk.findChangedEpisodes(columns: Self.columns, in: swift)
            let ids = try swift.read("SELECT r.id FROM temp.rust_changed c JOIN rust.episode r ON r.rowid = c.row ORDER BY r.id") { $0.text(0)! }
            return (missing, ids)
        }
        let insert = "INTO episode (id, subscription_id, guid, title, description, published, audio_url)"
        #expect(try changed() == (0, []))
        try copy.execute("UPDATE episode SET title = 'New' WHERE id = 'episode-1'")
        try copy.execute("UPDATE episode SET duration = NULL WHERE id = 'episode-2'")
        // Each conflict clause also applies to what a trigger writes.
        for write in ["UPDATE", "UPDATE OR ABORT", "UPDATE OR FAIL", "UPDATE OR ROLLBACK"] {
            try copy.execute("\(write) episode SET description = description || '.' WHERE id = 'episode-3'")
        }
        try copy.execute("UPDATE episode SET rowid = 900 WHERE id = 'episode-4'")
        try copy.execute("INSERT \(insert) VALUES ('new', 'sub-a', 'new', 'New', 'Notes', 1, 'https://a.example/n')")
        try copy.execute("INSERT \(insert) VALUES ('episode-5', 'sub-b', 'guid-5', 'Upserted', 'Notes', 1, 'https://a.example/5') ON CONFLICT (id) DO UPDATE SET title = excluded.title")
        #expect(try changed() == (0, ["episode-1", "episode-2", "episode-3", "episode-4", "episode-5", "new"]))
        try copy.execute("INSERT OR REPLACE \(insert) VALUES ('episode-6', 'sub-a', 'guid-6', 'Replaced', 'Notes', 1, 'https://a.example/6')")
        #expect(try changed() == (0, ["episode-1", "episode-2", "episode-3", "episode-4", "episode-5", "episode-6", "new"]))
        try copy.execute("DELETE FROM episode WHERE id = 'episode-9'")
        #expect(try changed().0 == 1)
        // Takes the place of another Episode, which no trigger on deletes has to hear about.
        try copy.execute("INSERT OR REPLACE \(insert) VALUES ('other', 'sub-a', 'guid-10', 'Other', 'Notes', 1, 'https://a.example/10')")
        #expect(try changed().0 == 2)
    }

    @Test("A return reads only what the copy lists, and compares everything if the list can't be complete")
    func listedChanges() async throws {
        let profile = try await Self.lent()
        let copy = try SQLite(path: profile.handoff.copy)
        let swift = try SQLite(path: profile.path)
        try swift.execute("ATTACH ? AS rust", [.text(profile.handoff.copy)])
        let changed = {
            _ = try SharedLibraryBulk.findChangedEpisodes(columns: Self.columns, in: swift)
            return try swift.read("SELECT r.id FROM temp.rust_changed c JOIN rust.episode r ON r.rowid = c.row ORDER BY r.id") { $0.text(0)! }
        }
        // Written with what it already had, and still listed, so this didn't compare it.
        try copy.execute("UPDATE episode SET title = title WHERE id = 'episode-1'")
        #expect(try changed() == ["episode-1"])
        // An Episode that is there without being listed.
        try copy.execute("PRAGMA recursive_triggers = OFF")
        try copy.execute("INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url) VALUES ('new', 'sub-a', 'new', 'New', 'Notes', 1, 'https://a.example/n')")
        try copy.execute("DELETE FROM apple_changed_episode")
        #expect(try changed() == ["new"])
        // As a migration that makes the table again would leave it.
        try copy.execute("DROP TRIGGER apple_changed_episode_insert")
        try copy.execute("UPDATE episode SET title = 'New' WHERE id = 'episode-2'")
        try copy.execute("DELETE FROM apple_changed_episode")
        #expect(try changed() == ["episode-2", "new"])
    }

    @Test("A copy that was lent before it kept a list still comes back with everything")
    func olderCopy() async throws {
        let profile = try await Self.lent()
        let copy = try SQLite(path: profile.handoff.copy)
        for write in ["insert", "update"] { try copy.execute("DROP TRIGGER apple_changed_episode_\(write)") }
        try copy.execute("DROP TABLE apple_changed_episode")
        try copy.execute("UPDATE episode SET description = 'A note about bergamot' WHERE id = 'episode-2'")
        try await profile.handoff.takeBack()
        let db = try profile.openSwift()
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "bergamot")) == ["episode-2"])
        #expect(try profile.contents().integrity == ["ok"])
    }
}
