import CryptoKit
import Foundation
import PodListCore
import PodListDomain
import SQLite3
import Testing
@testable import PodListData

/// Times lists, search and opening on two copies of one synthetic Library, one with Swift's engine and
/// one with the shared one. Every call goes to one and then the other, so both have the same load, and
/// both have to give the same answer. It needs a release build. No real Library is read.
///
/// - PODLIST_LIST_BENCH: a folder with `podlist.sqlite`, a Library that Swift made. It isn't changed. A
///   copy with a finished search index is kept in `indexed`, because Swift takes a while to make one.
/// - PODLIST_LIST_BENCH_ROUNDS (default 11): how often each is timed.
/// - PODLIST_LIST_BENCH_SQL=1 also prints the statements that take longest.
@Suite("List benchmark", .enabled(if: ProcessInfo.processInfo.environment["PODLIST_LIST_BENCH"] != nil))
struct SharedLibraryListBenchmark {
    private static let settings = ProcessInfo.processInfo.environment
    private static let rounds = settings["PODLIST_LIST_BENCH_ROUNDS"].flatMap(Int.init) ?? 11
    private static let now: Int64 = 1_790_000_000_000

    private final class Index: CoreSearchIndexListener { func progressed(progress: CoreSearchIndexProgress) {} }

    private static func milliseconds(_ duration: Duration) -> Double { duration / .milliseconds(1) }
    private static func median(_ values: [Double]) -> Double { values.sorted()[values.count / 2] }
    private static func report(_ name: String, _ swift: [Double], _ shared: [Double]) {
        func cell(_ v: [Double]) -> String { String(format: "%8.2f (%.2f-%.2f)", median(v), v.min()!, v.max()!) }
        print("LIST-BENCH \(name.padding(toLength: 34, withPad: " ", startingAt: 0)) swift \(cell(swift))  shared \(cell(shared))  n=\(swift.count)")
    }

    private static func view(_ filter: ViewFilter, _ sort: ViewSort = .publishedDesc, limit: Int64? = nil) -> View {
        View(id: "bench", name: "bench", filter: filter, sort: sort, limit: limit)
    }

    /// What a screen reads when it opens a list: the first rows, and then the whole order.
    private static func screen(_ db: LocalDatabase, _ list: EpisodeListQuery) async throws -> String {
        let store = db.episodeStore
        let first = try await store.firstScreen(list, size: 50, generation: 0).value
        let order = try await store.order(list, generation: 0).value
        return first.map { "\($0.id)\($0.title)\($0.podcast)\($0.played)\($0.starred)" }.joined() + digest(order.withUnsafeBytes { Data($0) })
    }

    private static func digest(_ data: Data) -> String { SHA256.hash(data: data).prefix(6).map { String(format: "%02x", $0) }.joined() }

    private static func page(_ page: AutomationPage?) -> String {
        "\(page!.total)" + page!.episodes.map { "\($0.id)\($0.title)\($0.played)\($0.starred)" }.joined()
    }

    private static func indexed(_ folder: URL) async throws -> URL {
        let files = FileManager.default, done = folder.appendingPathComponent("indexed"), making = folder.appendingPathComponent("making")
        if files.fileExists(atPath: done.path) { return done }
        try? files.removeItem(at: making)
        try files.createDirectory(at: making, withIntermediateDirectories: true)
        for file in ["podlist.sqlite", "podlist.sqlite-wal"] where files.fileExists(atPath: folder.appendingPathComponent(file).path) {
            try files.copyItem(at: folder.appendingPathComponent(file), to: making.appendingPathComponent(file))
        }
        // Closed before it is moved.
        try await {
            let db = try LocalDatabase(path: making.appendingPathComponent("podlist.sqlite").path)
            while try await db.indexPendingEpisodes(limit: 512, maxBytes: 16 << 20) > 0 {}
        }()
        // One file, without a long log.
        var raw: OpaquePointer?
        defer { sqlite3_close(raw) }
        try #require(sqlite3_open(making.appendingPathComponent("podlist.sqlite").path, &raw) == SQLITE_OK)
        try #require(sqlite3_exec(raw, "PRAGMA wal_checkpoint(TRUNCATE)", nil, nil, nil) == SQLITE_OK)
        try files.moveItem(at: making, to: done)
        return done
    }

    @Test func lists() async throws {
        let source = try await Self.indexed(URL(fileURLWithPath: Self.settings["PODLIST_LIST_BENCH"]!)), work = source.appendingPathComponent("run-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: work) }
        func handoff(_ name: String) throws -> SharedLibraryHandoff {
            let folder = work.appendingPathComponent(name), audio = folder.appendingPathComponent("Audio")
            try FileManager.default.createDirectory(at: audio, withIntermediateDirectories: true)
            for file in ["podlist.sqlite", "podlist.sqlite-wal"] where FileManager.default.fileExists(atPath: source.appendingPathComponent(file).path) {
                try FileManager.default.copyItem(at: source.appendingPathComponent(file), to: folder.appendingPathComponent(file))
            }
            return SharedLibraryHandoff(library: folder.appendingPathComponent("podlist.sqlite").path, audio: audio, standalone: false)
        }
        let handoffs = try (swift: handoff("swift"), shared: handoff("shared")), clock = ContinuousClock()
        func open(_ shared: Bool) async throws -> LocalDatabase {
            try await LocalDatabase.open(shared ? handoffs.shared : handoffs.swift, sharing: shared, secrets: RustUpgradeSecrets()) { Issue.record($0) }
        }
        try await {
            let took = try await clock.measure { _ = try await open(true).shared!.run { try $0.indexSearch(cancel: $1, listener: Index()) } }
            print("LIST-BENCH handover and search index \(took)")
            _ = try await open(false)
        }()

        var starts: [Bool: [Double]] = [false: [], true: []]
        for round in 0...Self.rounds {
            for shared in round % 2 == 0 ? [false, true] : [true, false] {
                let took = try await clock.measure {
                    let db = try await open(shared)
                    _ = try await db.episodeStore.automationViewList(offset: 0, limit: 1, now: Self.now)
                }
                if round > 0 { starts[shared]!.append(Self.milliseconds(took)) }
            }
        }
        Self.report("open until the first answer", starts[false]!, starts[true]!)

        // What the shared engine's part of a start takes.
        var parts: [[Double]] = [[], [], [], []]
        for _ in 0..<Self.rounds {
            try await {
                let file = handoffs.shared
                parts[0].append(Self.milliseconds(try clock.measure { try file.lend() }))
                let core = try clock.measure { _ = try CoreLibrary.open(dbPath: file.copy, secrets: RustUpgradeSecrets()) }
                parts[1].append(Self.milliseconds(core))
                let library = try await SharedLibrary.open(file, secrets: RustUpgradeSecrets())
                var db: LocalDatabase!
                parts[2].append(Self.milliseconds(try clock.measure { db = try LocalDatabase(shared: library) }))
                parts[3].append(Self.milliseconds(try await clock.measure { _ = try await db.episodeStore.automationViewList(offset: 0, limit: 1, now: Self.now) }))
                await db.shared!.close()
            }()
        }
        for (name, part) in zip(["check of the loan", "CoreLibrary", "Swift's connections", "first answer"], parts) {
            print("LIST-BENCH   \(name.padding(toLength: 32, withPad: " ", startingAt: 0)) \(String(format: "%.2f", Self.median(part)))")
        }

        let swift = try await open(false), shared = try await open(true)
        #expect(shared.isShared)
        let words = ["railways", "unique71179", "market prices", "größe", "copper", "weather 27890", "tramline", "wood", "podcast 007", "orchard harbours"]
        let typed = ["m", "ma", "mar", "mark", "marke", "market", "market ", "market p"]
        let podcast = try await swift.query("SELECT id FROM subscription ORDER BY id LIMIT 1")[0]["id"]!.string!
        typealias Read = @Sendable (LocalDatabase, Int) async throws -> String
        let cases: [(String, Read)] = [
            ("command line: 50 rows of Unplayed", { Self.page(try await $0.episodeStore.automationPage(filter: .init(played: .unplayed), sort: .publishedDesc, viewLimit: nil, now: Self.now, offset: ($1 * 977) % 70_000, limit: 50)) }),
            ("command line: by length", { Self.page(try await $0.episodeStore.automationPage(filter: .init(maxDuration: 1200), sort: .durationAsc, viewLimit: nil, now: Self.now, offset: $1 % 9 * 50, limit: 50)) }),
            ("command line: search", { Self.page(try await $0.episodeStore.automationPage(filter: .init(text: words[$1 % words.count]), sort: .publishedDesc, viewLimit: nil, now: Self.now, offset: 0, limit: 50)) }),
            ("screen: everything", { db, _ in try await Self.screen(db, .search("")) }),
            ("screen: Unplayed", { db, _ in try await Self.screen(db, .view(Self.view(.init(played: .unplayed)), now: Self.now)) }),
            ("screen: Unplayed, oldest first", { db, _ in try await Self.screen(db, .view(Self.view(.init(played: .unplayed), .publishedAsc), now: Self.now)) }),
            ("screen: shortest first, at most", { db, _ in try await Self.screen(db, .view(Self.view(.init(maxDuration: 1200), .durationAsc), now: Self.now)) }),
            ("screen: longest first", { db, _ in try await Self.screen(db, .view(Self.view(.init(), .durationDesc), now: Self.now)) }),
            ("screen: Starred", { db, _ in try await Self.screen(db, .view(Self.view(.init(starred: true)), now: Self.now)) }),
            ("screen: Played", { db, _ in try await Self.screen(db, .view(Self.view(.init(played: .played)), now: Self.now)) }),
            ("screen: in progress", { db, _ in try await Self.screen(db, .view(Self.view(.init(played: .inProgress)), now: Self.now)) }),
            ("screen: last 7 days", { db, _ in try await Self.screen(db, .view(Self.view(.init(published: .lastDays(days: 7))), now: Self.now)) }),
            ("screen: in no Playlist", { db, _ in try await Self.screen(db, .view(Self.view(.init(notInAnyPlaylist: true)), now: Self.now)) }),
            ("screen: a Podcast", { db, _ in try await Self.screen(db, .podcast(podcast)) }),
            ("screen: a Playlist", { db, _ in try await Self.screen(db, .playlist(defaultPlaylistId)) }),
            ("screen: search, 8 letters", { db, _ in
                var all = ""
                for text in typed { all += try await Self.screen(db, .search(text)) }
                return all
            }),
            ("screen: search, last letter", { db, _ in try await Self.screen(db, .search("tramline")) }),
            ("screen: search, rare", { db, _ in try await Self.screen(db, .search("unique71179")) }),
            ("screen: search, nothing", { db, _ in try await Self.screen(db, .search("qqqxxjj")) }),
            ("screen: search in a View", { db, _ in try await Self.screen(db, .view(Self.view(.init(played: .unplayed)), now: Self.now, search: "market prices")) }),
            ("counts of 4 Views", { db, _ in
                var all = ""
                for filter in [ViewFilter(played: .unplayed), .init(starred: true), .init(maxDuration: 1200), .init(notInAnyPlaylist: true)] {
                    let query = ViewQuery.compile(filter: filter, sort: .publishedDesc, limit: nil, now: Self.now, mode: .count)
                    all += try await "\(db.episodeStore.tagged(0, count: true) { try $0.number(query.sql, query.params) }.value) "
                }
                return all
            }),
        ]
        let wantsSQL = Self.settings["PODLIST_LIST_BENCH_SQL"] != nil
        for (name, read) in cases {
            var times: [Bool: [Double]] = [false: [], true: []], given = Data()
            if wantsSQL { for db in [swift, shared] { try await db.episodeStore.read { $0.statementTimings = [:] } } }
            for round in 0...Self.rounds {
                var answers: [Bool: String] = [:]
                for isShared in round % 2 == 0 ? [false, true] : [true, false] {
                    let db = isShared ? shared : swift
                    let took = try await clock.measure { answers[isShared] = try await read(db, round) }
                    if round > 0 { times[isShared]!.append(Self.milliseconds(took)) }
                }
                #expect(answers[false] == answers[true], "\(name)")
                given.append(contentsOf: answers[true]!.utf8)
            }
            Self.report(name, times[false]!, times[true]!)
            if wantsSQL { print("    answers \(Self.digest(given))") }
            guard wantsSQL else { continue }
            for (label, db) in [("swift", swift), ("shared", shared)] {
                let slow = try await db.episodeStore.read { ($0.statementTimings ?? [:]).sorted { $0.value > $1.value }.prefix(2).map { ($0.key, $0.value) } }
                for (sql, time) in slow {
                    print("    \(label) \(String(format: "%.2f", Self.milliseconds(time) / Double(Self.rounds + 1))) ms a round: \(sql.split(whereSeparator: \.isWhitespace).joined(separator: " ").prefix(230))")
                }
            }
        }
        for (label, db) in [("swift", swift), ("shared", shared)] {
            let used = try await [db.reader, db.countReader, db.metadataReader].compactMap { $0 }.asyncSum { try Int(await $0.memoryUsage().cacheBytes) }
            print("LIST-BENCH \(label) readers' caches \(used >> 20) MB")
        }
        await shared.shared!.close()
    }
}

private extension Array {
    func asyncSum(_ value: (Element) async throws -> Int) async throws -> Int {
        var sum = 0
        for element in self { sum += try await value(element) }
        return sum
    }
}
