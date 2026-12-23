import Foundation
import Testing
@testable import PodListData

/// `RustUpgradeRollbackTests` covers whole handoffs. These damage a finished copy, which a handoff can't.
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

    @Test("A copy that lacks Episodes, notes, folded notes or a place in the index is found", arguments: [
        ("DELETE FROM main.episode WHERE id = 'episode-7'", "23 of 24 Episodes"),
        ("UPDATE main.episode SET description = 'cut' WHERE id = 'episode-3'", "bytes of notes"),
        ("UPDATE main.episode SET description_folded = '' WHERE id = 'episode-3'", "1 Episodes can't be searched"),
        ("DELETE FROM main.episode_search_pending WHERE episode_rowid IN (SELECT rowid FROM main.episode LIMIT 2)", "2 Episodes can't be searched"),
    ])
    func problems(damage: String, message: String) async throws {
        let profile = try await Self.lent()
        let storage = try Self.copy(profile)
        #expect(try SharedLibraryBulk.problem(in: storage) == nil)
        try storage.execute(damage)
        #expect(try SharedLibraryBulk.problem(in: storage)?.contains(message) == true)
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

    @Test("Changed, new and renumbered Episodes are found, and nothing else")
    func changes() async throws {
        let profile = try await Self.lent()
        let copy = try SQLite(path: profile.handoff.copy)
        try copy.execute("PRAGMA foreign_keys = OFF")
        let swift = try SQLite(path: profile.path)
        try swift.execute("ATTACH ? AS rust", [.text(profile.handoff.copy)])
        let changed = {
            let missing = try SharedLibraryBulk.findChangedEpisodes(columns: Self.columns, in: swift)
            let ids = try swift.read("SELECT r.id FROM temp.rust_changed c JOIN rust.episode r ON r.rowid = c.row ORDER BY r.id") { $0.text(0)! }
            return (missing, ids)
        }
        #expect(try changed() == (0, []))
        try copy.execute("UPDATE episode SET title = 'New' WHERE id = 'episode-1'")
        try copy.execute("UPDATE episode SET duration = NULL WHERE id = 'episode-2'")
        try copy.execute("UPDATE episode SET description = description || '.' WHERE id = 'episode-3'")
        try copy.execute("UPDATE episode SET rowid = 900 WHERE id = 'episode-4'")
        try copy.execute("INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url) VALUES ('new', 'sub-a', 'new', 'New', 'Notes', 1, 'https://a.example/n')")
        #expect(try changed() == (0, ["episode-1", "episode-2", "episode-3", "episode-4", "new"]))
        try copy.execute("DELETE FROM episode WHERE id = 'episode-9'")
        #expect(try changed().0 == 1)
    }
}
