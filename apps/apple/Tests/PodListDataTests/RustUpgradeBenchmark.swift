import CryptoKit
import Foundation
import PodListCore
import PodListDomain
import Testing
@testable import PodListData

private let benchmarkCount = ProcessInfo.processInfo.environment["PODLIST_RUST_UPGRADE_BENCH"].flatMap(Int.init)

/// Lends a synthetic Library of a chosen size and takes it back, and prints one JSON line of costs.
/// It needs a release build and several times the Library's size in free space. Use
/// `scripts/bench-rust-upgrade.sh`, which runs each stage in a process of its own: filling the Library
/// takes more memory than converting it, and would hide what converting it takes.
///
/// - PODLIST_RUST_UPGRADE_BENCH: how many Episodes.
/// - PODLIST_RUST_UPGRADE_BENCH_STAGE: `seed`, `lend` or `return`.
/// - PODLIST_RUST_UPGRADE_BENCH_DIR: where the stages find each other's files. Nothing deletes it.
/// - PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB (default 25) stops it before the disk runs low.
/// - PODLIST_RUST_UPGRADE_BENCH_BROWSE=0 leaves out the browsing and edits during the work. Without it their
///   instructions and memory count too, and a slower run does more of them. Compare costs with 0.
/// - PODLIST_RUST_UPGRADE_BENCH_QUICK=1 leaves out Rust's search index and the checks that read whole files,
///   to repeat the timings of lending and returning. Nothing else checks the copy, so don't rely on it alone.
@Suite("Rust upgrade benchmark", .enabled(if: benchmarkCount != nil))
struct RustUpgradeBenchmark {
    typealias Handoff = RustUpgradeHandoff
    private static let settings = ProcessInfo.processInfo.environment
    private static func setting(_ name: String) -> String? { settings["PODLIST_RUST_UPGRADE_BENCH_" + name] }
    private static let minimumFree = Int64(setting("MIN_FREE_GB").flatMap(Int.init) ?? 25) << 30
    private static let edited: Int64 = 1_000
    private static let perPodcast = 350

    private struct LowDisk: Error {}

    /// SplitMix64, so every run writes the same Library.
    private struct Random: RandomNumberGenerator {
        var state: UInt64
        mutating func next() -> UInt64 {
            state &+= 0x9E37_79B9_7F4A_7C15
            var z = state
            z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
            z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
            return z ^ (z >> 31)
        }
    }

    /// A vocabulary large enough that notes don't compress, or share search terms, as repeated text would.
    private static let words: [String] = {
        var random = Random(state: 7)
        let syllables = ["ka", "lo", "mi", "ter", "san", "vé", "dro", "pli", "un", "or", "ček", "ha", "be", "ri", "gos", "ny", "ště", "wa", "cu", "fel"]
        return (0..<8_000).map { _ in (0..<Int.random(in: 1...4, using: &random)).map { _ in syllables.randomElement(using: &random)! }.joined() }
    }()

    private static func text(bytes: Int, _ random: inout Random) -> String {
        var text = ""
        while text.utf8.count < bytes { text += words.randomElement(using: &random)! + " " }
        return text
    }

    /// Hashes, as the server's IDs are, so each page touches every index at random.
    private static func id(_ index: Int) -> String {
        SHA256.hash(data: Data("episode-\(index)".utf8)).prefix(16).map { String(format: "%02x", $0) }.joined()
    }

    private static func episode(_ index: Int) -> Episode {
        var random = Random(state: UInt64(index))
        // Three in four have short notes. The rest are long enough for Swift to pack the folded copy.
        let notes = text(bytes: index % 4 == 3 ? 4_000 : 1_200, &random) + (index % 9_973 == 0 ? "quasarberry" : "")
        return Episode(id: id(index), subscriptionId: "sub-\(index / perPodcast)", guid: "guid-\(index)", title: text(bytes: 30, &random),
                       description: notes, published: RustUpgradeProfile.now - Int64(index) * 300_000, duration: Double(180 + index % 4_800),
                       audioUrl: "https://cdn.example/\(index).mp3", artwork: nil, chapters: [], audioUpdatedAt: nil, websiteUrl: nil)
    }

    private static func populate(_ profile: RustUpgradeProfile, count: Int) async throws {
        let db = try LocalDatabase(path: profile.path)
        try await db.ensureState()
        try await db.setMeta("serverProtocolVersion", String(SyncProtocol.version))
        try await db.setMeta("registered", "true")
        let subscriptions = (0...(count - 1) / perPodcast).map { index in
            Subscription(id: "sub-\(index)", feedUrl: "https://feeds.example/\(index)", title: "Podcast \(words[index % words.count]) \(index)", author: nil,
                         description: nil, artwork: nil, subscribedAt: Int64(index), unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
        }
        try await db.upsertLibrary(subscriptions: subscriptions, episodes: [], cursor: 0)
        for start in stride(from: 0, to: count, by: 1_000) {
            if start % 50_000 == 0 { try requireSpace(profile) }
            let page = (start..<min(start + 1_000, count)).map(episode)
            try await db.upsertLibrary(subscriptions: [], episodes: page, cursor: Int64(start + page.count), catalogueComplete: start + page.count == count)
            while try await db.indexPendingEpisodes(limit: 256) > 0 {}
        }
        var state = State.initial()
        for index in stride(from: 0, to: count, by: 30) {
            state.episodeStates[id(index)] = EpisodeState(episodeId: id(index), played: .init(at: 100, source: .user), starred: index % 600 == 0)
        }
        for index in 0..<200 { state = StateRules.apply(state, change: .addEntry(playlistId: defaultPlaylistId, episodeId: id(index * 7 + 1), placement: .last), at: 200) }
        try await db.commitPull(.init(cursor: 40, snapshot: state, operations: []), sent: [])
        for index in 0..<500 {
            try await db.record(.setStar(episodeId: id(index * 11 + 3), starred: true), at: 300 + Int64(index))
        }
    }

    private static func requireSpace(_ profile: RustUpgradeProfile) throws {
        guard try rustUpgradeFreeBytes(profile.directory.path) > minimumFree else { throw LowDisk() }
    }

    private struct Report: Encodable {
        let stage: String
        let episodes: Int
        let steps: [RustUpgradeCost]
        let megabytes: [String: Double]
        /// How long browsing and edits took while each stage worked.
        var meanwhile: [String: RustUpgradeProbe.Report] = [:]
    }
    private static func write(_ report: Report) throws {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        print("RUST-UPGRADE-BENCH " + String(decoding: try encoder.encode(report), as: UTF8.self))
    }

    /// Until a list can show rows, and not until all of it is read.
    private static func firstRows(_ browser: CoreLibraryBrowser, _ query: String) throws {
        var update = try browser.open(list: .search(query: query), near: 0, source: .device)
        var requests = update.requests
        while update.blocks.isEmpty, !requests.isEmpty {
            update = try browser.apply(answer: browser.load(request: requests.removeFirst()), keep: 0)
            requests += update.requests
        }
        #expect(update.failure == nil && !update.blocks.isEmpty)
        browser.cancelAll()
    }

    private final class Quiet: CoreSearchIndexListener { func progressed(progress: CoreSearchIndexProgress) {} }

    /// What the return has to preserve, written when the Library is lent.
    private struct Expected: Codable {
        let matches: [String]
        let state: State
        let unedited: String
    }
    private static let editedRows = "SELECT rowid FROM episode ORDER BY id LIMIT \(edited)"
    /// Everything Swift stores of the notes that Rust doesn't edit, packed or not, and whether they are indexed.
    private static func uneditedNotes(_ storage: SQLite) throws -> String {
        try storage.digest("""
            SELECT n.search_id, n.episode_id, n.title_folded, n.description, n.description_folded, n.search_pending
            FROM episode_notes n JOIN episode e ON e.id = n.episode_id
            WHERE e.rowid NOT IN (\(editedRows)) ORDER BY n.search_id
            """, columns: 6)
    }

    private static var quick: Bool { setting("QUICK") == "1" }
    private static var probes: Bool { setting("BROWSE") != "0" }
    private static func browser(_ profile: RustUpgradeProfile, growing: [String: String]) -> RustUpgradeProbe? {
        guard probes else { return nil }
        return .browsing(profile, growing: growing)
    }

    @Test func stage() async throws {
        let count = try #require(benchmarkCount)
        let directory = try #require(Self.setting("DIR"), "Use scripts/bench-rust-upgrade.sh")
        let profile = try RustUpgradeProfile(keptIn: URL(fileURLWithPath: directory))
        try Self.requireSpace(profile)
        switch Self.setting("STAGE") {
        case "seed": try await Self.seed(profile, count: count)
        case "lend": try await Self.lend(profile, count: count)
        case "return": try await Self.takeBack(profile, count: count)
        case let stage: Issue.record("There is no stage \(stage ?? "without a name")")
        }
    }

    private static func seed(_ profile: RustUpgradeProfile, count: Int) async throws {
        let meter = RustUpgradeMeter()
        try await populate(profile, count: count)
        // A log left here would count as the return's. The Library's own checkpointer can still be at work.
        let storage = try SQLite(path: profile.path)
        let deadline = ContinuousClock.now + .seconds(120)
        while try storage.query("PRAGMA wal_checkpoint(TRUNCATE)").first?["busy"]?.int != 0 {
            try #require(ContinuousClock.now < deadline, "The log can't be emptied")
            try await Task.sleep(for: .milliseconds(200))
        }
        meter.lap("seed")
        try write(.init(stage: "seed", episodes: count, steps: meter.costs,
                        megabytes: ["swift": rustUpgradeMegabytes(profile.path), "log": rustUpgradeMegabytes(profile.path + "-wal")]))
    }

    private static func lend(_ profile: RustUpgradeProfile, count: Int) async throws {
        let handoff = profile.handoff
        let growing = ["copy": handoff.unfinished, "journal": handoff.unfinished + "-journal", "copy log": handoff.unfinished + "-wal"]
        // The same reads with nothing else going on, to compare with.
        let idle = browser(profile, growing: growing)
        if idle != nil { try await Task.sleep(for: .seconds(5)) }
        let before = try await idle?.stop()

        let browser = browser(profile, growing: growing)
        let meter = RustUpgradeMeter()
        try handoff.lend { step, _ in
            meter.lap("lend \(step)")
            try requireSpace(profile)
        }
        meter.lap("lend finished")
        let during = try await browser?.stop()

        // A small trial: edits, and notes that arrive for some Episodes.
        let device = try #require(try SQLite(path: handoff.copy).meta("deviceId"))
        let rust = try CoreLibrary.open(dbPath: handoff.copy, secrets: RustUpgradeSecrets())
        meter.lap("rust open")
        let first = #"{"filter":\#(try ProtocolJSON.encode(ViewFilter())),"sort":"publishedDesc","limit":40}"#
        let search = try RustUpgradeTests.input(.init(text: "quasarberry"))
        #expect(try rust.queryViewIds(inputJson: first, now: RustUpgradeProfile.now, useFts5: true).count == min(40, count))
        meter.lap("rust first screen")
        let matches = try rust.queryViewIds(inputJson: search, now: RustUpgradeProfile.now, useFts5: true)
        meter.lap("rust search")
        _ = try RustUpgradeTests.record(.setStar(episodeId: id(5), starred: true), with: rust, device: device)
        meter.lap("rust edit")
        let using = !probes ? nil : RustUpgradeProbe(directory: profile.directory, growing: ["copy log": handoff.copy + "-wal"]) {
            // As a client browses, on Rust's own reading connection. The searches are for a common and a rare word.
            let browser = try rust.browser(server: nil)
            var next = 6
            return [
                ("list", { try firstRows(browser, "") }),
                ("search", { try firstRows(browser, "ka") }),
                ("rare search", { try firstRows(browser, "quasarberry") }),
                ("edit", {
                    _ = try RustUpgradeTests.record(.setStar(episodeId: id(next), starred: true), with: rust, device: device)
                    next = (next + 7) % count
                }),
            ]
        }
        if !quick { #expect(try rust.indexSearch(cancel: CoreCancelToken(), listener: Quiet()).waiting == 0) }
        meter.lap("rust search index")
        let indexing = try await using?.stop()
        meter.lap("rust stopped")
        #expect(try rust.queryViewIds(inputJson: search, now: RustUpgradeProfile.now, useFts5: true) == matches)
        meter.lap("rust search, indexed")
        try firstRows(rust.browser(server: nil), "quasarberry")
        meter.lap("rust first rows, indexed")
        let state = try ProtocolJSON.decode(State.self, from: rust.loadStateJson())
        #expect(matches.count == (count - 1) / 9_973 + 1)

        // Checks from here. They read both files whole, and aren't part of the upgrade.
        let swift = try SQLite(path: profile.path, readOnly: true)
        // The notes are changed below, on this connection.
        let copy = try SQLite(path: handoff.copy)
        if !quick {
            #expect(try swift.digest("SELECT e.rowid, e.id, e.title, n.description, \(ViewQuery.foldedNotes) FROM episode e JOIN episode_notes n ON n.episode_id = e.id ORDER BY e.rowid", columns: 5)
                == copy.digest("SELECT rowid, id, title, description, description_folded FROM episode ORDER BY rowid", columns: 5))
            #expect(try copy.text("PRAGMA quick_check") == "ok")
        }
        let indexes = "SELECT name, tbl_name, sql FROM sqlite_master WHERE type IN ('index', 'trigger') AND tbl_name = 'episode' AND name NOT GLOB 'apple_*' ORDER BY name"
        let fresh = try RustUpgradeProfile()
        _ = try CoreLibrary.open(dbPath: fresh.path, secrets: RustUpgradeSecrets())
        let schema = try SQLite(path: fresh.path).query(indexes)
        #expect(try copy.query(indexes) == schema, "Episodes keep the indexes and triggers Rust made")
        try JSONEncoder().encode(Expected(matches: matches, state: state, unedited: quick ? "" : uneditedNotes(swift)))
            .write(to: profile.directory.appendingPathComponent("expected.json"))
        meter.lap("checks")
        try copy.execute("""
            UPDATE episode SET description = description || ' persimmon', description_folded = description_folded || ' persimmon'
            WHERE rowid IN (\(editedRows))
            """)
        meter.lap("rust changes")
        #expect(try copy.number("SELECT count(*) FROM apple_changed_episode") == min(edited, Int64(count)), "Only what Rust wrote is listed")
        var report = Report(stage: "lend", episodes: count, steps: meter.costs,
                            megabytes: ["swift": rustUpgradeMegabytes(profile.path), "copy": rustUpgradeMegabytes(handoff.copy)])
        report.meanwhile["idle"] = before
        report.meanwhile["lend"] = during
        if !Self.quick { report.meanwhile["rust search index"] = indexing }
        try write(report)
    }

    private static func takeBack(_ profile: RustUpgradeProfile, count: Int) async throws {
        let expected = try JSONDecoder().decode(Expected.self, from: Data(contentsOf: profile.directory.appendingPathComponent("expected.json")))
        let handoff = profile.handoff
        let browser = browser(profile, growing: ["log": profile.path + "-wal"])
        let meter = RustUpgradeMeter()
        try await handoff.takeBack { step in meter.lap("return \(step)") }
        meter.lap("return finished")
        let during = try await browser?.stop()
        let sizes = ["swift": rustUpgradeMegabytes(profile.path), "log left": rustUpgradeMegabytes(profile.path + "-wal")]

        let db = try profile.openSwift()
        meter.lap("swift open")
        #expect(try await db.loadState() == expected.state)
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "quasarberry")) == expected.matches)
        meter.lap("swift search")
        let changed = min(Int(edited), count)
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "persimmon")).count == changed)
        let pending = try await db.query("SELECT count(*) AS n FROM episode_notes WHERE search_pending = 1").first?["n"]?.int
        #expect(pending == Int64(changed))
        while try await db.indexPendingEpisodes(limit: 256) > 0 {}
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "persimmon")).count == changed)
        meter.lap("swift indexes the changes")
        let storage = try SQLite(path: profile.path, readOnly: true)
        if !quick {
            #expect(try uneditedNotes(storage) == expected.unedited, "Other notes keep their bytes")
            #expect(try storage.text("PRAGMA quick_check") == "ok")
        }
        meter.lap("checks")
        var report = Report(stage: "return", episodes: count, steps: meter.costs, megabytes: sizes)
        report.meanwhile["return"] = during
        try write(report)
    }
}
