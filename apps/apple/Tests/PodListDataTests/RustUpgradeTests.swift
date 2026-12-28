import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
import Testing
@testable import PodListData

/// Opens populated Apple Libraries with the real Rust CoreLibrary. Swift still owns the live
/// database: these tests record why Rust can't use that file, and what it does with a converted copy.
/// `RustUpgradeRollbackTests` covers failures and the way back.
@Suite("Rust Library on Apple databases")
struct RustUpgradeTests {
    typealias Profile = RustUpgradeProfile

    private static let filters: [ViewFilter] = [
        .init(), .init(played: .unplayed), .init(played: .played), .init(played: .inProgress), .init(starred: true),
        .init(notInAnyPlaylist: true), .init(minDuration: 605, maxDuration: 612),
        .init(podcasts: .init(mode: .exclude, subscriptionIds: ["sub-b"])),
    ]
    /// Plain, accented, packed (LZFSE) and Podcast title text, several words, a short word and a miss.
    private static let searches = ["marmalade", "strasse CAFÉ", "quasarberry", "hlubině", "čaj", "left behind", "věda marmalade", "7", "zzzz"]

    static func input(_ filter: ViewFilter) throws -> String {
        #"{"filter":\#(try ProtocolJSON.encode(filter)),"sort":"publishedDesc","limit":null}"#
    }

    static func swiftIDs(_ db: LocalDatabase, _ filter: ViewFilter) async throws -> [String] {
        try await db.evaluate(View(id: "v", name: "v", filter: filter, sort: .publishedDesc, limit: nil), now: Profile.now)
            .compactMap { $0["id"]?.string }
    }

    private static func positions(_ rust: CoreLibrary, playlist: String) throws -> Double? {
        let json = try rust.summariesByIdsJson(ids: [Profile.sharedEpisode], playlistId: playlist)
        struct Summary: Decodable { let entryPosition: Double? }
        return try JSONDecoder().decode([Summary].self, from: Data(json.utf8)).first?.entryPosition
    }

    static func downloads(_ rust: CoreLibrary) throws -> [String: Bool] {
        struct Download: Decodable { let episodeId: String; let manual: Bool }
        let list = try JSONDecoder().decode([Download].self, from: Data(rust.listDownloadsJson().utf8))
        return Dictionary(uniqueKeysWithValues: list.map { ($0.episodeId, $0.manual) })
    }

    static func record(_ change: Change, with rust: CoreLibrary, device: String, standalone: Bool = false) throws -> State {
        try ProtocolJSON.decode(from: rust.recordEditJson(deviceId: device, changeJson: ProtocolJSON.encode(change),
                                                          at: 900, standalone: standalone))
    }

    private static func expectRefusal(of profile: Profile, _ location: SourceLocation = #_sourceLocation) {
        let error = #expect(throws: CoreFfiError.self, sourceLocation: location) { try profile.withRust { _ in } }
        #expect(error.map { "\($0)".contains("belongs to the PodList app for Mac, iPhone or iPad") && "\($0)".contains("Nothing in it was changed") } == true,
                sourceLocation: location)
    }

    // MARK: The current schema

    @Test("Rust and Swift share one SQLite engine in this process")
    func oneEngine() throws {
        // Two copies of SQLite in a process drop each other's file locks. See "How To Corrupt", 2.2.1.
        let rust = try CoreSqliteDb.openInMemory().query(sql: "SELECT sqlite_source_id()", params: [])
        let swift = try SQLite(path: ":memory:").read("SELECT sqlite_source_id()") { $0.text(0)! }
        guard case let .text(source) = rust.rows[0][0] else { Issue.record("No SQLite source ID"); return }
        #expect([source] == swift)
    }

    @Test("Rust refuses an Apple Library and leaves it usable", arguments: [false, true])
    func refusalPreservesTheLibrary(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        let before = try profile.contents()
        #expect(before.integrity == ["ok"] && before.foreignKeyProblems == 0)
        // The fixture has to exercise the parts that differ, or the comparison proves little.
        let notes = try #require(before.tables["episode_notes"])
        #expect(notes.contains { if case .blob = $0["description_folded"] { true } else { false } })
        #expect(Set(notes.compactMap { $0["search_pending"]?.int }) == [0, 1])
        let positions = before.tables["entry_index"]?.filter { $0["episode_id"] == .text(Profile.sharedEpisode) }.compactMap { $0["position"]?.double }
        #expect(positions == [120.5, 470.75])
        #expect(before.tables["spotlight_pending"]?.isEmpty == false && before.files.count == 3)
        #expect(before.tables[standalone ? "local_operation" : "outbox"]?.isEmpty == false)

        for _ in 0..<2 {
            Self.expectRefusal(of: profile)
            #expect(try profile.contents() == before)
        }

        let db = try profile.openSwift()
        #expect(try await db.readEpisode(id: Profile.packedNotesEpisode)?.description == Profile.episodes[3].description)
        #expect(try await Self.swiftIDs(db, .init(text: "quasarberry")) == [Profile.packedNotesEpisode])
        try await db.record(.setStar(episodeId: "episode-10", starred: true), at: 500)
        #expect(try await db.loadState().episodeStates["episode-10"]?.starred == true)
        #expect(try await profile.downloads().stored("episode-1") != nil)
    }

    @Test("A refused open keeps edits that are only in the write-ahead log")
    func refusalKeepsTheLog() async throws {
        let profile = try Profile()
        try await profile.populate()
        let db = try profile.openSwift()
        let edit = try await db.record(.reportPosition(playlistId: Profile.morning, episodeId: Profile.sharedEpisode,
                                                       position: 512.5, listenedAt: 600), at: 600)
        let expected = try await db.loadState()
        let copy = try profile.crashCopy()
        // The database file alone does not have the edit yet.
        let main = copy.directory.appendingPathComponent("main.sqlite").path
        try FileManager.default.copyItem(atPath: copy.path, toPath: main)
        #expect(try SQLite(path: main).query("SELECT 1 FROM outbox WHERE id = ?", [.text(edit.id)]).isEmpty)

        // Rust is the only connection here, so closing it could move the log into the database.
        let files = try copy.diskFiles()
        Self.expectRefusal(of: copy)
        #expect(try copy.diskFiles() == files)
        // It is also refused while Swift has the Library open and keeps writing.
        Self.expectRefusal(of: profile)
        try await db.record(.setStar(episodeId: "episode-11", starred: true), at: 700)
        #expect(try await db.loadState().episodeStates["episode-11"]?.starred == true)

        let recovered = try copy.openSwift()
        #expect(try await recovered.outbox().last == edit)
        #expect(try await recovered.loadState() == expected)
        #expect(try await recovered.userCursor() == Profile.deltaCursor)
        try await recovered.record(.setStar(episodeId: "episode-10", starred: true), at: 700)
        #expect(try await recovered.loadState().episodeStates["episode-10"]?.starred == true)
    }

    @Test("Rust refuses an older Library, and Swift can still upgrade it", arguments: 0...SharedSchema.appleMigrations.count)
    func refusalKeepsOlderLibraries(appleMigrations: Int) async throws {
        let profile = try Profile()
        try Profile.createSharedSchema(at: profile.path, appleMigrations: appleMigrations)
        try SQLite(path: profile.path).execute("PRAGMA user_version = 3")
        let before = try profile.contents()
        #expect(before.userVersion == 3)
        Self.expectRefusal(of: profile)
        #expect(try profile.contents() == before)

        let db = try profile.openSwift()
        try await db.ensureState()
        try await db.record(.setStar(episodeId: "episode-1", starred: true), at: 500)
        #expect(try await db.loadState().episodeStates["episode-1"]?.starred == true)
        #expect(try profile.contents().tables["episode"]?.compactMap { $0["id"]?.string } == ["episode-0", "episode-1"])
    }

    /// Before Rust refused these, it upgraded them. Its own journal is then complete and Swift can't open
    /// the file, but the cursors, sequences and queued edits were never converted. Nothing in the file
    /// says which side is right, so Rust leaves it for a backup or a repair.
    @Test("Rust also refuses an older Library that an earlier Rust upgraded", arguments: [0, 2])
    func refusalCoversLibrariesRustChanged(appleMigrations: Int) throws {
        let profile = try Profile()
        try Profile.createSharedSchema(at: profile.path, appleMigrations: appleMigrations)
        try profile.claimConversion()
        try profile.withRust { _ in }
        try profile.withdrawConversion()
        let before = try profile.contents()

        Self.expectRefusal(of: profile)
        #expect(try profile.contents() == before)
        #expect(throws: DatabaseFailure.self) { try profile.openSwift() }
        #expect(before.tables["episode"]?.compactMap { $0["description"]?.string } == ["old notes", "old notes"])
    }

    @Test("Swift failing to open a Rust Library does not lock Rust out of it")
    func rustKeepsItsOwnLibrary() throws {
        let profile = try Profile()
        try profile.withRust { try $0.setMeta(key: "deviceId", value: "rust") }
        #expect(throws: DatabaseFailure.self) { try profile.openSwift() }
        #expect(try profile.contents().tables["apple_migration"] == [])
        #expect(try profile.withRust { try $0.getMeta(key: "deviceId") } == "rust")
    }

    @Test("Skipping the failing migration opens the Library but loses notes, search, cursors and order", arguments: [false, true])
    func skippingIsNotEnough(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        try profile.skipPortableSearchMigrations()
        // Rust's journal alone doesn't make the Library Rust's.
        let skipped = try profile.contents()
        Self.expectRefusal(of: profile)
        #expect(try profile.contents() == skipped)
        // Claiming a conversion that never happened opens it. This is what the claim must not be used for.
        try profile.claimConversion()
        let before = try profile.contents()
        let device = try #require(before.meta("deviceId"))
        let state = try await profile.openSwift().loadState()

        try profile.withRust { (rust) throws in
            // Shared State is the part that already agrees.
            #expect(try ProtocolJSON.decode(State.self, from: rust.loadStateJson()) == state)

            #expect(try rust.episodeDetailJson(episodeId: Profile.packedNotesEpisode)?.contains(#""description":"""#) == true)
            #expect(try rust.queryViewIds(inputJson: Self.input(.init(text: "marmalade")), now: Profile.now, useFts5: false).isEmpty)
            let error = #expect(throws: CoreFfiError.self) {
                try rust.queryViewIds(inputJson: Self.input(.init(text: "marmalade")), now: Profile.now, useFts5: true)
            }
            #expect(error.map { "\($0)".contains("phrase queries are not supported") } == true)
            #expect(try rust.getMeta(key: "libraryCursor") == nil)
            #expect(try rust.listDownloadsJson().contains("episode-1") == false)
            _ = try Self.record(.setStar(episodeId: "episode-10", starred: true), with: rust, device: device, standalone: standalone)
        }

        let after = try profile.contents()
        if standalone {
            // Bring-over sends local_operation. An edit made by Rust would never reach the server.
            #expect(after.tables["local_operation"] == before.tables["local_operation"])
        } else {
            let sequences = try #require(after.tables["outbox"]).map { try ProtocolJSON.decode(Operation.self, from: $0["operation"]!.string!).sequence }
            #expect(sequences == [0, 1, 2, 0])
        }
        #expect(after.tables["episode_notes"] == before.tables["episode_notes"])
    }

    // MARK: A converted Library

    @Test("After conversion Rust reads everything Swift did", arguments: [false, true])
    func convertedLibraryReadsTheSame(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        var expected: [(filter: ViewFilter, ids: [String])] = []
        let state: State
        let episodes: [Episode]
        let subscriptions: [Subscription]
        do {
            let db = try profile.openSwift()
            for filter in Self.filters + Self.searches.map({ ViewFilter(text: $0) }) {
                expected.append((filter, try await Self.swiftIDs(db, filter)))
            }
            state = try await db.loadState()
            let catalogue = try await db.readCatalogueFixture()
            (episodes, subscriptions) = (catalogue.episodes, catalogue.subscriptions)
        }
        #expect(expected.filter { $0.ids.isEmpty }.map(\.filter.text) == ["zzzz"])
        let before = try profile.contents()
        try profile.handoff.lend()

        for _ in 0..<2 {
            try profile.withLent { (rust) throws in
                #expect(try ProtocolJSON.decode(State.self, from: rust.loadStateJson()) == state)
                #expect(try Self.positions(rust, playlist: defaultPlaylistId) == 120.5)
                #expect(try Self.positions(rust, playlist: Profile.morning) == 470.75)
                for (filter, ids) in expected {
                    for fts in [true, false] {
                        let context = Comment(rawValue: "\(filter), fts \(fts)")
                        #expect(try rust.queryViewIds(inputJson: Self.input(filter), now: Profile.now, useFts5: fts) == ids, context)
                        #expect(try rust.queryViewCount(inputJson: Self.input(filter), now: Profile.now, useFts5: fts) == Int64(ids.count), context)
                    }
                }
                struct Detail: Decodable { let episode: Episode }
                for episode in episodes {
                    let json = try #require(try rust.episodeDetailJson(episodeId: episode.id))
                    let read = try ProtocolJSON.decode(Detail.self, from: json).episode
                    #expect(read.description == episode.description && read.title == episode.title)
                    #expect(read.chapters == episode.chapters && read.duration == episode.duration)
                    #expect(read.published == episode.published && read.audioUrl == episode.audioUrl)
                }
                let read = try ProtocolJSON.decode([Subscription].self, from: rust.listSubscriptionsJson(includeUnsubscribed: true))
                #expect(read.map(\.id).sorted() == subscriptions.map(\.id).sorted())
                #expect(read.first { $0.id == "sub-a" }?.playbackSettings.speed == 1.4)
                // Only finished Downloads whose file is there.
                #expect(try Self.downloads(rust) == ["episode-1": true, "episode-10": false])
            }
        }

        let after = try profile.lentContents()
        #expect(after.integrity == ["ok"] && after.foreignKeyProblems == 0)
        #expect(after.meta("nativeProfile") == (standalone ? "standalone" : "paired"))
        #expect(after.tables["_podlist_migrations"]?.contains {
            $0["scope"] == .text("conversion") && $0["id"] == .integer(1) && $0["name"] == .text("apple_library")
        } == true)
        for table in ["outbox", "local_operation", "apple_migration"] + SharedLibraryHandoff.stateTables {
            #expect(after.tables[table] == before.tables[table], Comment(rawValue: table))
        }
        #expect(after.tables["feed_poll"]?.first?["etag"] == .text("\"etag\""))
        // Lending only fences Swift's file, and Swift can't take the copy for its own.
        #expect(try profile.contents().unfenced == before.unfenced)
        #expect(throws: DatabaseFailure.self) { try LocalDatabase(path: profile.handoff.copy, standalone: standalone) }
        #expect(try profile.lentContents() == after)
    }

    @Test("A converted Library syncs from its saved cursors and pushes its pending edits once")
    func convertedLibrarySyncs() async throws {
        let profile = try Profile()
        try await profile.populate()
        let pending = try await profile.openSwift().outbox()
        let state = try await profile.openSwift().loadState()
        try profile.handoff.lend()
        let device = try #require(try profile.contents().meta("deviceId"))

        var updated = Profile.episodes[1]
        updated.description = "Rewritten with tamarind"
        let library = LibraryPage(cursor: 920, subscriptions: [], episodes: [updated], more: false)
        let remote = Operation(id: "remote-late", deviceId: "other-device", sequence: 6, recordedAt: 950,
                               change: .setStar(episodeId: "episode-11", starred: true))
        let server = try RustUpgradeServer(library: library, remote: [remote])

        try profile.withLent { (rust) throws in
            _ = try Self.record(.setStar(episodeId: "episode-10", starred: true), with: rust, device: device)
            let json = try rust.syncServerAs(origin: server.origin, deviceName: "Test", deviceKind: "desktop",
                                             userAgent: "PodList Test", allowInsecureLocalhost: true)
            var expected = StateRules.apply(state, change: .setStar(episodeId: "episode-10", starred: true), at: 900)
            expected = StateRules.apply(expected, change: remote.change, at: 950)
            #expect(try ProtocolJSON.decode(State.self, from: json) == expected)
            #expect(try rust.queryViewIds(inputJson: Self.input(.init(text: "tamarind")), now: Profile.now, useFts5: true) == [updated.id])
        }

        // No fresh sync: both cursors continue where Swift stopped, and registration is not repeated.
        #expect(server.paths == ["/api/sync/push", "/api/sync/pull?since=\(Profile.deltaCursor)",
                                 "/api/library/changes?since=\(Profile.catalogueCursor)"])
        let sent = server.pushed
        #expect(Array(sent.prefix(pending.count)) == pending)
        #expect(sent.map(\.sequence) == [0, 1, 2, 3])
        #expect(sent.allSatisfy { $0.deviceId == device })
        let after = try profile.lentContents()
        #expect(after.tables["outbox"]?.isEmpty == true)
        #expect(after.meta("userCursor") == "\(server.cursor)" && after.meta("libraryCursor") == "920")
    }

    @Test("A failed Rust edit changes nothing, and committed edits survive a crash", arguments: [false, true])
    func convertedLibraryKeepsEdits(standalone: Bool) async throws {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        try profile.handoff.lend()
        let device = try #require(try profile.contents().meta("deviceId"))
        try SQLite(path: profile.handoff.copy).execute("""
            CREATE TRIGGER fail_entry BEFORE INSERT ON entry_index WHEN new.position > 900
            BEGIN SELECT RAISE(ABORT, 'disk refused the entry'); END
            """)
        func report(_ position: Double) -> Change {
            .reportPosition(playlistId: Profile.morning, episodeId: Profile.sharedEpisode, position: position, listenedAt: 900)
        }

        let before = try profile.lentContents()
        // By now Rust has queued the Operation and emptied the State tables. All of it must come back.
        let error = #expect(throws: CoreFfiError.self) {
            try profile.withLent { try Self.record(report(950), with: $0, device: device, standalone: standalone) }
        }
        #expect(error.map { "\($0)".contains("disk refused the entry") } == true)
        #expect(try profile.lentContents().changed(from: before) == [])

        let (copy, state) = try profile.withLent { (rust) throws in
            let state = try Self.record(report(600.5), with: rust, device: device, standalone: standalone)
            return (try profile.crashCopy(), state)
        }
        try copy.withLent { (rust) throws in
            #expect(try ProtocolJSON.decode(State.self, from: rust.loadStateJson()) == state)
            #expect(try Self.positions(rust, playlist: Profile.morning) == 600.5)
            #expect(try Self.positions(rust, playlist: defaultPlaylistId) == 120.5)
        }
        let after = try copy.lentContents()
        #expect(after.integrity == ["ok"])
        // A bring-over sends local_operation, so that is where a standalone edit has to be.
        for (table, added) in [("outbox", standalone ? 0 : 1), ("local_operation", standalone ? 1 : 0)] {
            let existing = try #require(before.tables[table]), queued = try #require(after.tables[table])
            #expect(Array(queued.prefix(existing.count)) == existing && queued.count == existing.count + added)
        }
    }
}
