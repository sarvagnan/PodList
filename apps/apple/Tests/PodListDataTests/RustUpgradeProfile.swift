import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
@testable import PodListData

/// A populated Apple Library in its own temporary directory. Nothing here reads a real profile.
/// The Library starts at the shared v4 schema and is upgraded by the current Swift code, so it
/// has the row ID gap an old install has after an Episode was removed.
/// A benchmark can name a directory instead, which outlives this object so another process can go on with it.
final class RustUpgradeProfile: Sendable {
    static let now: Int64 = 1_760_000_000_000
    static let userCursor: Int64 = 40
    static let deltaCursor: Int64 = 43
    static let catalogueCursor: Int64 = 917
    static let morning = "morning"
    static let packedNotesEpisode = "episode-3"
    static let sharedEpisode = "episode-1"

    let directory: URL
    let standalone: Bool
    private let temporary: Bool
    var path: String { directory.appendingPathComponent("podlist.sqlite").path }
    var audio: URL { directory.appendingPathComponent("Audio") }

    init(standalone: Bool = false, keptIn kept: URL? = nil) throws {
        directory = kept ?? FileManager.default.temporaryDirectory.appendingPathComponent("PodListRustUpgrade-" + UUID().uuidString)
        temporary = kept == nil
        self.standalone = standalone
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    }

    deinit { if temporary { try? FileManager.default.removeItem(at: directory) } }

    static let subscriptions = [
        Subscription(id: "sub-a", feedUrl: "https://a.example/feed", title: "Čaj a věda", author: "Åsa", description: "Tea",
                     artwork: .init(url: "https://a.example/art.jpg"), subscribedAt: 10, unsubscribedAt: nil, playedThreshold: 30,
                     playbackSettings: .init(speed: 1.4), websiteUrl: "https://a.example"),
        Subscription(id: "sub-b", feedUrl: "https://b.example/feed", title: "Left Behind", author: nil, description: nil,
                     artwork: nil, subscribedAt: 20, unsubscribedAt: 500, playedThreshold: nil, playbackSettings: .init()),
    ]

    static let episodes: [Episode] = (0..<24).map { index in
        let notes = index == 3
            ? String(repeating: "Dlouhé poznámky o oceánu a hlubině. ", count: 400) + "Quasarberry"
            : "Notes \(index): Straße, café and marmalade"
        return Episode(id: "episode-\(index)", subscriptionId: index % 6 == 5 ? "sub-b" : "sub-a", guid: "guid-\(index)",
                       title: "Díl \(index)", description: notes, published: now - Int64(index) * 86_400_000,
                       duration: index == 7 ? nil : Double(600 + index), audioUrl: "https://cdn.example/\(index).mp3",
                       artwork: nil, chapters: [], audioUpdatedAt: nil, websiteUrl: "https://a.example/\(index)")
    }

    /// Create the file as a shared v4 client did, before any Apple-specific migration ran.
    static func createSharedSchema(at path: String, appleMigrations: Int = 0) throws {
        let storage = try SQLite(path: path)
        try storage.execute("PRAGMA journal_mode = WAL")
        try storage.execute("CREATE TABLE apple_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
        for (scope, migrations) in [("shared", SharedSchema.migrations), ("client", SharedSchema.clientMigrations),
                                    ("apple", Array(SharedSchema.appleMigrations.prefix(appleMigrations)))] {
            for migration in migrations {
                for sql in migration.statements { try storage.execute(sql) }
                try storage.execute("INSERT INTO apple_migration VALUES (?, ?, ?)",
                                    [.text(scope), .integer(Int64(migration.id)), .text(migration.name)])
            }
        }
        try storage.execute("INSERT INTO subscription (id, feed_url, title, title_folded, subscribed_at) VALUES ('sub-a', 'https://a.example/feed', 'Old', 'old', 10)")
        for (id, notes) in [("removed", "gone"), ("episode-0", "old notes"), ("episode-1", "old notes")] {
            try storage.execute("""
                INSERT INTO episode (id, subscription_id, guid, title, title_folded, description, description_folded, published, audio_url)
                VALUES (?1, 'sub-a', ?1, ?1, ?1, ?2, ?2, 1, 'https://cdn.example/old.mp3')
                """, [.text(id), .text(notes)])
        }
        try storage.execute("DELETE FROM episode WHERE id = 'removed'")
    }

    static func populated(standalone: Bool = false) async throws -> RustUpgradeProfile {
        let profile = try RustUpgradeProfile(standalone: standalone)
        try await profile.populate()
        return profile
    }

    /// Swift notes how far it has checked `local_operation` when it opens a Library. Comparisons start after that.
    static func relaunched(standalone: Bool = false) async throws -> RustUpgradeProfile {
        let profile = try await populated(standalone: standalone)
        _ = try profile.openSwift()
        return profile
    }

    /// Fill every kind of row an upgrade must keep.
    func populate() async throws {
        try Self.createSharedSchema(at: path)
        let db = try LocalDatabase(path: path, standalone: standalone)
        try await db.ensureState()
        try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
        let device = try await db.installation()
        try await db.upsertLibrary(subscriptions: Self.subscriptions, episodes: Self.episodes,
                                   cursor: standalone ? nil : Self.catalogueCursor, catalogueComplete: true)

        // One Episode has a different Position in each Playlist (ADR 0001).
        let shared: [Change] = [
            .createPlaylist(playlistId: Self.morning, name: "Ráno", clearOnPlayed: true),
            .addEntry(playlistId: defaultPlaylistId, episodeId: Self.sharedEpisode, placement: .last),
            .addEntry(playlistId: defaultPlaylistId, episodeId: "episode-2", placement: .last),
            .addEntry(playlistId: Self.morning, episodeId: Self.sharedEpisode, placement: .last),
            .reportPosition(playlistId: defaultPlaylistId, episodeId: Self.sharedEpisode, position: 120.5, listenedAt: 250),
            .reportPosition(playlistId: Self.morning, episodeId: Self.sharedEpisode, position: 455.25, listenedAt: 260),
            .setStar(episodeId: "episode-5", starred: true),
            .markPlayed(episodeId: "episode-8", source: .user),
            .saveView(view: View(id: "view", name: "Starred", filter: .init(starred: true), sort: .publishedDesc, limit: 50)),
            .setDownloadRule(rule: .init(subscriptionId: "sub-a", deviceId: device.id, mode: .allNew, keepAtMost: 3, since: 90)),
        ]
        if standalone {
            try await db.recordAll(shared, at: 200)
        } else {
            try await db.setMeta("registered", "true")
            let confirmed = shared.reduce(State.initial()) { StateRules.apply($0, change: $1, at: 200) }
            try await db.commitPull(.init(cursor: Self.userCursor, snapshot: confirmed, operations: []), sent: [])
            // Leaves a confirmed delta, so the base cursor and the effective cursor differ.
            let remote = Operation(id: "remote-star", deviceId: "other-device", sequence: 5, recordedAt: 300,
                                   change: .setStar(episodeId: "episode-9", starred: true))
            try await db.commitPull(.init(cursor: Self.deltaCursor, snapshot: nil, operations: [remote]), sent: [])
        }
        try await db.recordAll([
            .setStar(episodeId: "episode-4", starred: true),
            .reportPosition(playlistId: Self.morning, episodeId: Self.sharedEpisode, position: 470.75, listenedAt: 400,
                            listening: [.init(day: "2025-10-09", subscriptionId: "sub-a", seconds: 15.5)]),
            .addEntry(playlistId: Self.morning, episodeId: "episode-6", placement: .next),
        ], at: 400, ids: ["pending-star", "pending-position", "pending-entry"])

        // Tables only the Apple clients have, and the download table no Apple client writes.
        try await db.execute("INSERT INTO feed_state VALUES ('sub-a', '\"etag\"', 'Mon', 350, 2, 'timeout')")
        try await db.execute("INSERT INTO bring_over_episodes VALUES ('sub-a', '[]')")
        try await db.execute("INSERT INTO download VALUES ('episode-2', 1, 64, 360)")
        try await db.execute("""
            UPDATE episode SET chapters = '[{"start":5,"title":"Úvod","artwork":null,"url":null}]',
                chapters_url = 'https://a.example/chapters', chapters_fetched_at = 370 WHERE id = 'episode-2'
            """)
        // Leave the rest pending. An upgrade can interrupt the index worker.
        try await db.indexPendingEpisodes(limit: 12)
        try await storeAudio()
    }

    private struct UnusedTransport: AudioDownloadTransport {
        func recover() async {}
        func fetch(_ url: URL, progress: @escaping @Sendable (Int64, Int64) -> Void) async throws -> AudioTransfer {
            throw URLError(.notConnectedToInternet)
        }
    }

    func downloads() throws -> DownloadStore {
        try DownloadStore(directory: audio, identifier: "rust-upgrade", transport: UnusedTransport())
    }

    /// A Download in every phase, as downloads.json has them after a relaunch.
    private func storeAudio() async throws {
        let source = directory.appendingPathComponent("source.mp3")
        try Data(repeating: 7, count: 64).write(to: source)
        let store = try downloads()
        for id in ["episode-1", "episode-10"] { try await store.importStored(source, id: id, bytes: 64) }
        var manifest = try DownloadManifest(audio)
        manifest.statuses["episode-10"]?.manual = false
        manifest.statuses["episode-6"] = .init(phase: .queued, manual: true)
        manifest.statuses["episode-9"] = .init(phase: .transferring, manual: false, received: 10, total: 100)
        manifest.statuses["episode-7"] = .init(phase: .failed, manual: true, error: "timed out")
        // Its file is gone, as when someone clears the folder.
        manifest.statuses["episode-12"] = .init(phase: .stored, manual: true, received: 64, total: 64)
        for id in ["episode-6", "episode-7", "episode-9"] { manifest.sources[id] = [URL(string: "https://cdn.example/\(id).mp3")!] }
        manifest.legacySince = ["sub-a": 80]
        try manifest.save(in: audio)
    }

    func openSwift() throws -> LocalDatabase { try LocalDatabase(path: path, standalone: standalone) }

    /// Every table row, and every file next to the database, compared byte for byte.
    func contents() throws -> RustUpgradeContents {
        let storage = try SQLite(path: path, readOnly: true)
        return try RustUpgradeContents(storage, audio: audio)
    }

    /// The bytes of the database and its log.
    func diskFiles() throws -> [Data] {
        try [path, path + "-wal"].map { try Data(contentsOf: URL(fileURLWithPath: $0)) }
    }

    /// Every file as it is on disk now, as after a crash. A crash also loses the shared memory of the
    /// write-ahead log.
    func crashCopy() throws -> RustUpgradeProfile {
        let copy = try RustUpgradeProfile(standalone: standalone)
        for file in try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        where !file.lastPathComponent.hasSuffix("-shm") {
            try FileManager.default.copyItem(at: file, to: copy.directory.appendingPathComponent(file.lastPathComponent))
        }
        return copy
    }

    /// The journal row by which a conversion tells Rust that the Library is now its own, without a
    /// conversion. This gets what Rust refuses otherwise: the Libraries that older Rust builds changed.
    /// `SharedLibraryHandoff` writes it properly.
    func claimConversion() throws {
        try Self.record("conversion", 1, "apple_library", in: SQLite(path: path))
    }

    func withdrawConversion() throws {
        try SQLite(path: path).execute("DELETE FROM _podlist_migrations WHERE scope = 'conversion'")
    }

    /// Skips the two migrations that would change the Apple search tables. The tests use this to
    /// show why skipping them is not a fix.
    func skipPortableSearchMigrations() throws {
        let storage = try SQLite(path: path)
        try storage.transaction {
            try storage.execute("CREATE TABLE episode_search_pending (episode_rowid INTEGER PRIMARY KEY)")
            try Self.record("portable", 5, "resumable_catalogue_search", in: storage)
            try Self.record("portable", 8, "compact_episode_candidates", in: storage)
        }
    }

    var handoff: SharedLibraryHandoff { .init(library: path, audio: audio, standalone: standalone) }

    /// Opens the real CoreLibrary on the lent copy, and closes it before returning.
    func withLent<T>(_ body: (CoreLibrary) throws -> T) throws -> T {
        try body(CoreLibrary.open(dbPath: handoff.copy, secrets: RustUpgradeSecrets()))
    }

    func lentContents() throws -> RustUpgradeContents {
        try RustUpgradeContents(SQLite(path: handoff.copy, readOnly: true), audio: audio)
    }

    private static func record(_ scope: String, _ id: Int, _ name: String, in storage: SQLite) throws {
        try storage.execute("CREATE TABLE IF NOT EXISTS _podlist_migrations (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
        try storage.execute("INSERT INTO _podlist_migrations VALUES (?, ?, ?)", [.text(scope), .integer(Int64(id)), .text(name)])
    }

    /// Opens the real CoreLibrary and closes it before returning. The two writers never overlap.
    func withRust<T>(_ body: (CoreLibrary) throws -> T) throws -> T {
        try body(CoreLibrary.open(dbPath: path, secrets: RustUpgradeSecrets()))
    }
}

struct RustUpgradeContents: Equatable {
    var schema: [String: String] = [:]
    var tables: [String: [Row]] = [:]
    var files: [String: Data] = [:]
    var integrity: [String] = []
    var foreignKeyProblems = 0
    var userVersion: Int64?

    init(_ storage: SQLite, audio: URL) throws {
        for (name, type, sql) in try storage.read("SELECT name, type, sql FROM sqlite_master WHERE sql IS NOT NULL", map: {
            ($0.text(0)!, $0.text(1)!, $0.text(2)!)
        }) {
            schema[name] = sql
            guard type == "table", !sql.hasPrefix("CREATE VIRTUAL") else { continue }
            // FTS shadow tables are included. Their bytes are the search index.
            var columns = try storage.read("SELECT name FROM pragma_table_info(?)", [.text(name)]) { $0.text(0)! }
            let keyed = sql.contains("WITHOUT ROWID")
            if !keyed { columns.insert("rowid", at: 0) }
            let projection = columns.map { "\"\($0)\"" }.joined(separator: ", ")
            tables[name] = try storage.read("SELECT \(projection) FROM \"\(name)\"\(keyed ? "" : " ORDER BY rowid")") { row in
                Dictionary(columns.enumerated().map { ($1, row.value(Int32($0))) }, uniquingKeysWith: { first, _ in first })
            }
        }
        integrity = try storage.read("PRAGMA integrity_check") { $0.text(0)! }
        foreignKeyProblems = try storage.query("PRAGMA foreign_key_check").count
        userVersion = try storage.read("PRAGMA user_version") { $0.int(0)! }.first
        for file in (try? FileManager.default.contentsOfDirectory(at: audio, includingPropertiesForKeys: nil)) ?? [] {
            files[file.lastPathComponent] = try Data(contentsOf: file)
        }
    }

    /// Names of the tables and other schema objects that differ, for readable failures.
    func changed(from before: Self) -> [String] {
        var names = Set(schema.keys).union(before.schema.keys).filter { schema[$0] != before.schema[$0] }
        names.formUnion(Set(tables.keys).union(before.tables.keys).filter { tables[$0] != before.tables[$0] })
        if files != before.files { names.insert("downloaded audio") }
        if userVersion != before.userVersion { names.insert("user_version") }
        return names.sorted()
    }

    func meta(_ key: String) -> String? { tables["sync_meta"]?.first { $0["key"] == .text(key) }?["value"]?.string }
}
