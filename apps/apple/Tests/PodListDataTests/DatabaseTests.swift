import Foundation
import Testing
import PodListDomain
import PodListData
import ProtocolTestSupport
@testable import PodListData

@Test(arguments: try Fixtures.document("views.json")["cases"].array)
func sqliteView(_ example: JSON) async throws {
    let fixture = try Fixtures.document("views.json")
    let db = try LocalDatabase(path: ":memory:")
    try await db.upsertLibrary(subscriptions: fixture["subscriptions"].decode(), episodes: (example.object["episodes"] ?? fixture["episodes"]).decode())
    try await db.saveState(fixture["state"].decode())
    let view = try View(id: "v", name: "Test", filter: example["view"]["filter"].decode(), sort: example["view"]["sort"].decode(), limit: example["view"]["limit"].decode())
    let now = (example.object["now"] ?? fixture["now"]).int
    let expected = try example["expected"].decode([String].self)
    let actual = try await db.evaluate(view, now: now).compactMap { $0["id"]?.string }
    let exact = ViewQuery.compile(view, now: now, useSearchIndex: false)
    let like = try await db.query(exact.sql, exact.params).compactMap { $0["id"]?.string }
    let page = try await db.episodeStore.automationPage(filter: view.filter, sort: view.sort, viewLimit: view.limit,
                                           now: now, offset: 1, limit: 2)
    let list = EpisodeListQuery.view(view, now: now)
    let screen = try await db.episodeStore.firstScreen(list, size: 2, generation: 1)
    #expect(screen.value.map(\.id) == Array(expected.prefix(2)))
    let ids = try await db.episodeStore.order(list, generation: 1)
    let summaries = try await db.episodeStore.summaries(list, rowIDs: ids.value, generation: 1)
    #expect(summaries.value.map(\.id) == expected)
    #expect(try await db.episodeStore.count(list, generation: 1).value == expected.count)
    #expect(actual == expected)
    #expect(like == expected)
    #expect(page.total == expected.count)
    #expect(page.episodes.map(\.id) == Array(expected.dropFirst().prefix(2)))
}

@Test(arguments: try Fixtures.vectorNames)
func sqliteStateRoundTrip(_ name: String) async throws {
    let vector = try Fixtures.document(name)
    let states = [vector["initial"], vector["expected"]] + (vector.object["checkpoints"]?.array ?? [])
    let db = try LocalDatabase(path: ":memory:")
    for element in states {
        let state = try element.decode(State.self)
        try await db.saveState(state)
        #expect(try await db.loadState() == state)
        #expect(try StateIndex.rowsToState(StateIndex.stateToRows(state)) == state)
        let expected = try StateIndex.stateToRows(state)["entry_index"]!
        let actual = try await db.query("SELECT * FROM entry_index ORDER BY playlist_id, ordinal")
        #expect(actual.count == expected.count)
        for row in expected { #expect(actual.contains(row)) }
    }
}

private func matches(_ pattern: String, in source: String) throws -> [[String]] {
    let regex = try NSRegularExpression(pattern: pattern)
    return regex.matches(in: source, range: NSRange(source.startIndex..., in: source)).map { match in
        (0..<match.numberOfRanges).map { i in Range(match.range(at: i), in: source).map { String(source[$0]) } ?? "" }
    }
}
private func normalize(_ sql: String) -> String {
    sql.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: #"\s+"#, with: " ", options: .regularExpression)
        .replacingOccurrences(of: "( ", with: "(").replacingOccurrences(of: " )", with: ")")
}

@Test func migrationsMatchSources() throws {
    let repo = Fixtures.protocolURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let source = try String(contentsOf: repo.appendingPathComponent("packages/domain/src/Sql.ts"), encoding: .utf8)
        .components(separatedBy: "export const migrations:")[1].components(separatedBy: "/** Runs the shared")[0]
    let bodies = try matches(#"statements: \[([\s\S]*?)\n    ]"#, in: source).map { $0[1] }
    let statements = try bodies.flatMap { body in
        let clean = body.replacingOccurrences(of: #"//[^\n]*"#, with: "", options: .regularExpression)
        return try matches("`([^`]+)`|\"([^\"\n]+)\"", in: clean).map { $0[1].isEmpty ? $0[2] : $0[1] }
    }
    #expect(statements.map(normalize) == SharedSchema.migrations.flatMap(\.statements).map(normalize))
    let identities = try matches(#"id: (\d+),\s+name: "([^"]+)""#, in: source)
    #expect(identities.map { $0[1] + ":" + $0[2] } == SharedSchema.migrations.map { "\($0.id):\($0.name)" })
    let web = try String(contentsOf: repo.appendingPathComponent("packages/web/src/platform/LocalDb.ts"), encoding: .utf8)
    let clientRecords = try matches(#"(?m)^const sharedClientMigrations = \{\r?\n([\s\S]*?)^\}"#, in: web)
    try #require(clientRecords.count == 1)
    let clientRecord = clientRecords[0][1]
    let client = try matches(#"sql`([^`]+)`"#, in: clientRecord).map { normalize($0[1]) }
    #expect(client == SharedSchema.clientMigrations.flatMap(\.statements).map(normalize))
    let clientIdentities = try matches(#""(\d+)_([^"]+)": Effect\.gen\("#, in: clientRecord)
    #expect(clientIdentities.map { "\(Int($0[1]) ?? -1):\($0[2])" } == SharedSchema.clientMigrations.map { "\($0.id):\($0.name)" })
    let android = try String(contentsOf: repo.appendingPathComponent("apps/android/data/src/main/kotlin/app/podlist/data/SharedSchema.kt"), encoding: .utf8)
    let androidSQL = try matches(#""""([\s\S]*?)"""|"([^"\n]*)""#, in: android)
        .map { $0[1].isEmpty ? $0[2] : $0[1] }.filter { $0.hasPrefix("CREATE ") || $0.hasPrefix("ALTER ") || $0.hasPrefix("UPDATE ") }
    #expect(androidSQL.map(normalize) == (SharedSchema.migrations + SharedSchema.clientMigrations + SharedSchema.platformMigrations + SharedSchema.deviceMigrations).flatMap(\.statements).map(normalize))
}

@Test func mentionsBackfillAndReopen() async throws {
    let path = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".sqlite")
    defer { try? FileManager.default.removeItem(at: path) }
    let fixture = try Fixtures.document("migrations.json")["mentions"]
    func oldDatabase() throws {
        let storage = try SQLite(path: path.path)
        try storage.execute("CREATE TABLE apple_migration (scope TEXT NOT NULL, id INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (scope, id))")
        for (scope, migrations) in [("shared", SharedSchema.migrations.filter { $0.id <= fixture["schemaVersion"].int }), ("client", SharedSchema.clientMigrations)] {
            for migration in migrations {
                for sql in migration.statements { try storage.execute(sql) }
                try storage.execute("INSERT INTO apple_migration VALUES (?, ?, ?)", [.text(scope), .integer(Int64(migration.id)), .text(migration.name)])
            }
        }
        try storage.execute("INSERT INTO subscription (id, feed_url, title, subscribed_at) VALUES ('s', 'f', 'ПОДКАСТ', 0)")
        let sub = fixture["subscription"], ep = fixture["episode"]
        try storage.execute("INSERT INTO subscription (id,feed_url,title,subscribed_at) VALUES (?,?,?,?)",
            [.text(sub["id"].string), .text(sub["feed_url"].string), .text(sub["title"].string), .integer(sub["subscribed_at"].int)])
        try storage.execute("INSERT INTO episode (id,subscription_id,guid,title,description,published,audio_url) VALUES (?,?,?,?,?,?,?)",
            [.text(ep["id"].string), .text(ep["subscription_id"].string), .text(ep["guid"].string), .text(ep["title"].string),
             .text(ep["description"].string), .integer(ep["published"].int), .text(ep["audio_url"].string)])
        for i in 0..<260 {
            try storage.execute("INSERT INTO episode (id, subscription_id, guid, title, description, published, audio_url) VALUES (?, 's', ?, 'Café', 'Straße é', 1, 'audio')", [.text(String(i)), .text(String(i))])
        }
        try storage.execute("INSERT INTO sync_meta VALUES ('ruleSince:s', '123')")
        try storage.execute("INSERT INTO download_rule VALUES ('s', 'phone', 'allNew', NULL)")
        try storage.execute("INSERT INTO download_rule VALUES ('a', 'phone', 'never', NULL)")
    }
    try oldDatabase()
    for _ in 0..<2 {
        let db = try LocalDatabase(path: path.path)
        for table in ["subscription", "episode"] {
            let expected = fixture["expected"][table]
            var row = try #require(try await db.query("SELECT * FROM \(table) WHERE id = ?", [.text(expected["id"].string)]).first)
            // ADR 0015: the Mac keeps folded Episode descriptions in episode_notes.
            if table == "episode" {
                let notes = try #require(try await db.query("SELECT description_folded FROM episode_notes WHERE episode_id = ?",
                                                            [.text(expected["id"].string)]).first)
                row["description_folded"] = notes["description_folded"]
            }
            for (key, value) in expected.object { #expect(row[key]?.string == value.string) }
        }
        let view = View(id: "v", name: "test", filter: .init(text: "CAFE STRASSE ПОДКАСТ É"), sort: .publishedDesc, limit: nil)
        #expect(try await db.evaluate(view, now: 1).count == 260)
        #expect(try await db.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'str'").isEmpty)
        #expect(try await db.readEpisode(id: "0")?.description == "Straße é")
        #expect(try await db.query("SELECT description_folded FROM episode_notes WHERE episode_id = '0'").first?["description_folded"] == .text("strasse e"))
        let legacyRow = try #require(try await db.query("SELECT * FROM episode WHERE id = '0'").first)
        #expect(legacyRow["description"] == .text(""))
        #expect(legacyRow["description_folded"] == .text(""))
        #expect(try await db.getMeta("ruleSince:s") == "123")
        #expect(try await db.query("SELECT since FROM download_rule").first?["since"] == .null)
        #expect(try await db.query("SELECT subscription_id FROM download_rule ORDER BY ordinal").compactMap { $0["subscription_id"]?.string } == ["s", "a"])
        #expect(try await db.query("SELECT title FROM episode WHERE id = '0'").first?["title"] == .text("Café"))
    }
}

@Test func durableEditsAndIndependentCursors() async throws {
    let path = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString + ".sqlite")
    defer { try? FileManager.default.removeItem(at: path) }
    var db: LocalDatabase? = try LocalDatabase(path: path.path)
    let initial = try await db!.ensureState()
    try await db!.saveConfirmed(initial, cursor: 7)
    try await db!.upsertLibrary(subscriptions: [], episodes: [], cursor: 17)
    let first = try await db!.record(.addEntry(playlistId: defaultPlaylistId, episodeId: "a", placement: .last), at: 100, id: "stable-id")
    #expect(first.sequence == 0)
    #expect(try await db!.outbox() == [first])
    #expect(try await db!.confirmedState() == initial)
    let state = try await db!.loadState()
    await #expect(throws: DatabaseFailure.self) { try await db!.record(.setStar(episodeId: "b", starred: true), at: 200, id: "stable-id") }
    #expect(try await db!.loadState() == state)
    #expect(try await db!.getMeta("sequence") == "1")
    db = nil
    let reopened = try LocalDatabase(path: path.path)
    #expect(try await reopened.installation().id == first.deviceId)
    #expect(try await reopened.outbox() == [first])
    #expect(try await reopened.getMeta("userCursor") == "7")
    #expect(try await reopened.getMeta("catalogueCursor") == "17")
    let second = try await reopened.record(.setStar(episodeId: "a", starred: true), at: 200, id: "second-id")
    #expect(second.sequence == 1)
    #expect(second.deviceId == first.deviceId)
    #expect(try await reopened.outbox() == [first, second])
    #expect(try await reopened.loadState().episodeStates["a"]?.starred == true)
    #expect(try await reopened.confirmedState()?.episodeStates.isEmpty == true)
    for (scope, migrations) in [("shared", SharedSchema.migrations), ("client", SharedSchema.clientMigrations),
                                ("device", SharedSchema.deviceMigrations), ("apple", SharedSchema.appleMigrations)] {
        let applied = try await reopened.query("SELECT id FROM apple_migration WHERE scope = ? ORDER BY id", [.text(scope)])
        #expect(applied.compactMap { $0["id"]?.int } == migrations.map { Int64($0.id) }.sorted())
    }
    let columns = try await reopened.query("PRAGMA table_info(episode)").compactMap { $0["name"]?.string }
    #expect(columns.contains("chapters_url"))
    #expect(columns.contains("chapters_fetched_at"))
}

@Test func libraryPageRollsBack() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let state = try await db.ensureState()
    try await db.upsertLibrary(subscriptions: [], episodes: [], cursor: 10)
    let invalid = Episode(id: "missing", subscriptionId: "absent", guid: "g", title: "t", description: "", published: 0,
                          duration: nil, audioUrl: "https://test/audio", artwork: nil, chapters: [], audioUpdatedAt: nil)
    await #expect(throws: DatabaseFailure.self) {
        try await db.upsertLibrary(subscriptions: [], episodes: [invalid], cursor: 11, catalogueComplete: true)
    }
    #expect(try await db.getMeta("catalogueCursor") == "10")
    #expect(try await db.initialCatalogueComplete() == false)
    #expect(try await db.query("SELECT * FROM episode").isEmpty)
    #expect(try await db.loadState() == state)
}

@Test func nestedTransactionsRollBack() throws {
    let db = try SQLite(path: ":memory:")
    try db.execute("CREATE TABLE sample (id INTEGER PRIMARY KEY)")
    struct Stop: Error {}
    do {
        try db.transaction {
            try db.execute("INSERT INTO sample VALUES (1)")
            #expect(throws: Stop.self) {
                try db.transaction { try db.execute("INSERT INTO sample VALUES (2)"); throw Stop() }
            }
            #expect(try db.query("SELECT id FROM sample") == [["id": .integer(1)]])
            throw Stop()
        }
        Issue.record("Outer transaction should throw")
    } catch is Stop {} catch { throw error }
    #expect(try db.query("SELECT * FROM sample").isEmpty)
    try db.transaction { try db.execute("INSERT INTO sample VALUES (3)") }
    #expect(try db.query("SELECT id FROM sample") == [["id": .integer(3)]])
}

@Test func timedSQLiteStatementLeavesTheConnectionUsable() throws {
    let db = try SQLite(path: ":memory:")
    #expect(throws: CancellationError.self) {
        try db.execute("""
            WITH RECURSIVE numbers(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM numbers WHERE n < 1000000)
            SELECT sum(n) FROM numbers
            """, within: 5)
    }
    try db.execute("CREATE TABLE sample (value INTEGER)")
    try db.execute("INSERT INTO sample VALUES (7)")
    #expect(try db.query("SELECT value FROM sample").first?["value"]?.int == 7)
}


@Test func trigramCandidatesMatchExactLikeAcrossGeneratedText() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path)
    let parts = ["café", "résumé", "straße", "ß", "Æsir", "Å", "İstanbul", "Ｆｏｏ", "東京", "한글",
                 "foo_bar", "90%off", #"one"two"#, #"a\b"#, "a", "bb", "😺🧑🏾", "a-b", "x\u{0}tail", "end\u{0}mix"]
    var seed: UInt64 = 23
    func choose(_ count: Int) -> Int {
        seed = seed &* 2862933555777941757 &+ 3037000493
        return Int((seed >> 32) % UInt64(count))
    }
    let subs = (0..<5).map { i in
        Subscription(id: "s-\(i)", feedUrl: "https://example.test/\(i)", title: parts[choose(parts.count)],
                     author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil,
                     playedThreshold: nil, playbackSettings: .init())
    }
    let episodes = (0..<160).map { i in
        Episode(id: "e-\(i)", subscriptionId: subs[choose(subs.count)].id, guid: "g-\(i)", title: parts[choose(parts.count)],
                description: (0..<5).map { _ in parts[choose(parts.count)] }.joined(separator: " "), published: Int64(i % 9),
                duration: i.isMultiple(of: 3) ? nil : Double(i % 10), audioUrl: "https://example.test/audio", artwork: nil,
                chapters: [], audioUpdatedAt: nil)
    }
    try await db.upsertLibrary(subscriptions: subs, episodes: episodes)
    // Differential search exercises dirty and indexed rows within the same query.
    #expect(try await db.indexPendingEpisodes() == 32)
    for index in 0..<130 {
        let source = parts[choose(parts.count)]
        let word = index.isMultiple(of: 2) ? String(source.unicodeScalars.prefix(1 + choose(5))) : source
        let query = index.isMultiple(of: 3) ? word + " " + parts[choose(parts.count)] : word
        let sort: ViewSort = [.publishedAsc, .publishedDesc, .durationAsc, .durationDesc][index % 4]
        let view = View(id: "test", name: "Test", filter: .init(text: query), sort: sort, limit: index.isMultiple(of: 3) ? 10 : nil)
        let like = ViewQuery.compile(view, now: 0, useSearchIndex: false)
        let expected = try await db.query(like.sql, like.params)
        #expect(try await db.evaluate(view, now: 0) == expected, "Search: \(query.debugDescription)")
    }
    var changed = subs[0]
    changed.title = "renamed-podcast"
    var episode = episodes[0]
    episode.description = "newly indexed notes"
    try await db.upsertLibrary(subscriptions: [changed], episodes: [episode])
    let search = View(id: "v", name: "Search", filter: .init(text: "newly notes"), sort: .publishedDesc, limit: nil)
    #expect(try await db.evaluate(search, now: 0).compactMap { $0["id"]?.string } == [episode.id])
    try await db.execute("DELETE FROM episode WHERE id = ?", [.text(episode.id)])
    #expect(try await db.evaluate(search, now: 0).isEmpty)
}


@Test func readConnectionCancelsWorkAndCanRunTheNextQuery() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let db = try LocalDatabase(path: directory.appendingPathComponent("library.sqlite").path)
    let reader = try #require(await db.reader)
    let long = CompiledQuery(sql: """
        WITH RECURSIVE work(n) AS (VALUES(1) UNION ALL SELECT n + 1 FROM work WHERE n < 1000000000)
        SELECT sum(n) FROM work
        """, params: [])
    let task = Task { try await reader.query(long) }
    await Task.yield()
    task.cancel()
    await #expect(throws: CancellationError.self) { try await task.value }
    #expect(try await reader.query(CompiledQuery(sql: "SELECT 1 AS ready", params: [])) == [["ready": .integer(1)]])
}


@Test func earlierStageTwoDatabaseRestoresLegacyColumnsAndRepairsNulSearch() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    func writeEarlierDatabase() async throws {
        let db = try LocalDatabase(path: path)
        let (sub, original) = searchFixture()
        try await db.upsertLibrary(subscriptions: [sub], episodes: [original])
        try await db.execute("DELETE FROM apple_migration WHERE scope = 'apple' AND id = 6")
        try await db.execute("ALTER TABLE episode DROP COLUMN description")
        try await db.execute("ALTER TABLE episode DROP COLUMN description_folded")
        let old = .text("audio\0suffix") as SQLValue
        try await db.execute("UPDATE episode_notes SET description = ?, description_folded = ?", [old, old])
    }
    try await writeEarlierDatabase()
    let db = try LocalDatabase(path: path)
    let legacyRow = try #require(try await db.query("SELECT * FROM episode WHERE id = 'a'").first)
    #expect(legacyRow["description"] == .text(""))
    #expect(legacyRow["description_folded"] == .text(""))
    #expect(try await db.readEpisode(id: "a")?.description == "audio\0suffix")
    #expect(try await db.evaluate(searchView("suffix"), now: 0).first?["id"] == .text("a"))
}

@Test func nulSearchMatchesLiteralSwiftSubstringOverTheWholeFoldedValue() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let (sub, original) = searchFixture()
    var marked = original
    marked.description = "audio\0suffix xyz"
    var unmarked = original
    unmarked.id = "b"
    unmarked.guid = "b"
    unmarked.description = "audio only"
    let episodes = [marked, unmarked]
    try await db.upsertLibrary(subscriptions: [sub], episodes: episodes)
    for text in ["\0xyz", "suffix", "audio\0suffix", "\0", "xyz suffix", "\0missing"] {
        let words = text.replacingOccurrences(of: "\0", with: "").split(separator: " ").map(String.init)
        let expected = episodes.filter { episode in
            let fields = [episode.title, episode.description, sub.title].map { $0.replacingOccurrences(of: "\0", with: "") }
            return words.allSatisfy { word in fields.contains { $0.range(of: word, options: .literal) != nil } }
        }.map(\.id)
        #expect(try await db.evaluate(searchView(text), now: 0).compactMap { $0["id"]?.string } == expected)
    }
}

@Test func longSearchHandlesRepeatedAndDistinctWordsWithinTheMcpLimit() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let (sub, original) = searchFixture()
    let words = (0..<1_100).map { String(UnicodeScalar(0x4E00 + $0)!) }
    var complete = original
    complete.description = "a " + words.joined(separator: " ")
    var incomplete = original
    incomplete.id = "b"
    incomplete.guid = "b"
    incomplete.description = words.dropLast().joined(separator: " ")
    try await db.upsertLibrary(subscriptions: [sub], episodes: [complete, incomplete])
    for text in [Array(repeating: "a", count: 1_100).joined(separator: " "), words.joined(separator: " ")] {
        #expect(text.utf8.count <= 8_192)
        let view = searchView(text)
        #expect(try await db.evaluate(view, now: 0).compactMap { $0["id"]?.string } == ["a"])
        let page = try await db.episodeStore.automationPage(filter: view.filter, sort: view.sort, viewLimit: nil, now: 0, offset: 0, limit: 1)
        #expect(page.total == 1 && page.episodes.map(\.id) == ["a"])
    }
}

private func searchFixture() -> (Subscription, Episode) {
    let sub = Subscription(id: "s", feedUrl: "https://example.test/feed", title: "pod", author: nil, description: nil,
                           artwork: nil, subscribedAt: 0, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    let episode = Episode(id: "a", subscriptionId: sub.id, guid: "a", title: "clip", description: "original", published: 1,
                          duration: nil, audioUrl: "https://example.test/audio", artwork: nil, chapters: [], audioUpdatedAt: nil)
    return (sub, episode)
}

private func searchView(_ text: String) -> View {
    View(id: "search", name: "Search", filter: .init(text: text), sort: .publishedDesc, limit: nil)
}

@Test func deferredSearchMatchesBeforeDuringAndAfterIndexingAndReopen() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("library.sqlite").path
    var db: LocalDatabase? = try LocalDatabase(path: path)
    var (sub, first) = searchFixture()
    sub.title = "Science club"
    first.title = "Acoustic recordings"
    first.description = "Une étude \u{0}suffix"
    var second = first
    second.id = "b"; second.guid = "b"; second.title = "Weather"; second.description = "faint thunders"
    try await db!.upsertLibrary(subscriptions: [sub], episodes: [first, second])
    // The notes/FTS keys are independent of Episode rowids.
    try await db!.execute("UPDATE episode_notes SET search_id = search_id + 100")
    #expect(try await db!.query("SELECT description_folded FROM episode_notes").allSatisfy { $0["description_folded"] == .text("") })
    #expect(try await db!.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'etu'").isEmpty)

    func check(_ db: LocalDatabase, _ text: String, _ ids: [String]) async throws {
        let view = searchView(text)
        let exact = ViewQuery.compile(view, now: 0, useSearchIndex: false)
        #expect(try await db.query(exact.sql, exact.params).compactMap { $0["id"]?.string } == ids)
        #expect(try await db.evaluate(view, now: 0).compactMap { $0["id"]?.string } == ids)
    }
    try await check(db!, "ÉTUDE suffix Acoust Science", ["a"])
    #expect(try await db!.indexPendingEpisodes(limit: 1) == 1)
    try await check(db!, "ÉTUDE suffix Acoust Science", ["a"])
    try await check(db!, "thunders", ["b"])
    #expect(try await db!.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'etu'").count == 1)

    first.title = "Broadcast record"
    first.description = "A completely different sound"
    try await db!.upsertLibrary(subscriptions: [], episodes: [first])
    db = nil
    let reopened = try LocalDatabase(path: path)
    try await check(reopened, "étude", [])
    try await check(reopened, "broadcast different", ["a"])
    #expect(try await reopened.indexPendingEpisodes() == 2)
    #expect(try await reopened.indexPendingEpisodes() == 0)
    try await check(reopened, "étude", [])
    try await check(reopened, "broadcast different", ["a"])
    try await check(reopened, "thunders", ["b"])
    #expect(try await reopened.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'etu'").isEmpty)

    try await reopened.execute("DELETE FROM episode WHERE id = 'a'")
    #expect(try await reopened.query("SELECT rowid FROM episode_search WHERE episode_search MATCH 'bro'").isEmpty)
}

@Test func bootstrapLeavesEpisodeSpotlightQueueToRebuildButResetKeepsIncrementalChanges() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let (sub, original) = searchFixture()
    try await db.upsertLibrary(subscriptions: [sub], episodes: [original], cursor: 1, catalogueComplete: true)
    #expect(try await db.episodeStore.spotlightChanges().allSatisfy { $0.kind != .episode })
    try await db.prepareSpotlightRebuild()
    while try await db.seedSpotlightRebuildChunk() {}
    let batch = try await db.episodeStore.spotlightChanges()
    #expect(batch.contains { $0.kind == .episode && $0.id == original.id })
    try await db.commitSpotlightCheckpoint("indexed", through: batch.last?.sequence)

    try await db.resetCatalogueProgress()
    var changed = original
    changed.title = "New title"
    try await db.upsertLibrary(subscriptions: [], episodes: [changed], cursor: 1, catalogueComplete: true)
    #expect(try await db.episodeStore.spotlightChanges().contains { $0.kind == .episode && $0.record?.title == changed.title })
}


@Test func packedFoldedNotesStillSupportExactLikeAndFts() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let (sub, original) = searchFixture()
    var episode = original
    episode.description = String(repeating: "Recording a café interview in the valley. ", count: 65)
    try await db.upsertLibrary(subscriptions: [sub], episodes: [episode])
    #expect(try await db.readEpisode(id: episode.id)?.description == episode.description)
    let view = searchView("CAFE interview")
    #expect(try await db.evaluate(view, now: 0).count == 1)
    #expect(try await db.indexPendingEpisodes() == 1)
    #expect(try await db.query("SELECT typeof(description_folded) AS format FROM episode_notes").first?["format"] == .text("blob"))
    #expect(try await db.evaluate(view, now: 0).count == 1)
    let exact = ViewQuery.compile(view, now: 0, useSearchIndex: false)
    #expect(try await db.query(exact.sql, exact.params).count == 1)
}

@Test(arguments: [false, true])
func largeWalCommitIsCheckpointedByTheMaintenanceConnection(duringCatalogue: Bool) async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let file = directory.appendingPathComponent("library.sqlite")
    var db: LocalDatabase? = try LocalDatabase(path: file.path)
    try await db!.execute("CREATE TABLE checkpoint_probe (bytes BLOB)")
    if duringCatalogue { await db!.beginCatalogueChanges() }
    try await db!.execute("INSERT INTO checkpoint_probe VALUES (zeroblob(5242880))")
    await db!.waitForPassiveCheckpoints()
    if duringCatalogue {
        let before = try FileManager.default.attributesOfItem(atPath: file.path)
        #expect(((before[.size] as? NSNumber)?.intValue ?? 0) < 5_242_880)
        await db!.finishCatalogueChanges()
        await db!.waitForPassiveCheckpoints()
    }

    let mainFile = try FileManager.default.attributesOfItem(atPath: file.path)
    #expect(((mainFile[.size] as? NSNumber)?.intValue ?? 0) >= 5_242_880)
    db = nil
    let reopened = try LocalDatabase(path: file.path)
    #expect(try await reopened.query("SELECT length(bytes) AS n FROM checkpoint_probe").first?["n"] == .integer(5_242_880))
}
