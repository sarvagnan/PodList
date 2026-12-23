import CryptoKit
import Darwin
import Foundation
import PodListCore
import PodListDomain
import Synchronization
import Testing
@testable import PodListData

private let benchmarkCount = ProcessInfo.processInfo.environment["PODLIST_RUST_UPGRADE_BENCH"].flatMap(Int.init)

/// Lends a synthetic Library of a chosen size and takes it back, and prints one JSON line of times and
/// sizes. It needs a release build and several times the Library's size in free space:
///
///     PODLIST_RUST_UPGRADE_BENCH=90000 swift test -c release -Xswiftc -enable-testing --filter RustUpgradeBenchmark
///
/// PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB (default 25) stops it before the disk runs low.
@Suite("Rust upgrade benchmark", .enabled(if: benchmarkCount != nil))
struct RustUpgradeBenchmark {
    typealias Handoff = RustUpgradeHandoff
    private static let minimumFree = Int64(ProcessInfo.processInfo.environment["PODLIST_RUST_UPGRADE_BENCH_MIN_FREE_GB"].flatMap(Int.init) ?? 25) << 30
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
        try await db.truncateCheckpoint()
    }

    private static func requireSpace(_ profile: RustUpgradeProfile) throws {
        guard try free(profile) > minimumFree else { throw LowDisk() }
    }
    private static func free(_ profile: RustUpgradeProfile) throws -> Int64 {
        var info = statfs()
        guard statfs(profile.directory.path, &info) == 0 else { throw POSIXError(.EIO) }
        return Int64(info.f_bavail) * Int64(info.f_bsize)
    }
    private static func megabytes(_ paths: String...) -> Double {
        let bytes = paths.reduce(0) { $0 + ((try? FileManager.default.attributesOfItem(atPath: $1)[.size] as? Int) ?? 0) }
        return (Double(bytes) / 10_485.76).rounded() / 100
    }
    /// The highest footprint so far, which is what iOS limits.
    private static func peakMemory() -> Double {
        var info = task_vm_info_data_t()
        var size = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<natural_t>.size)
        let status = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(size)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &size) }
        }
        return status == KERN_SUCCESS ? (Double(info.ledger_phys_footprint_peak) / 10_485.76).rounded() / 100 : -1
    }

    private final class Laps: Sendable {
        private let state = Mutex((last: ContinuousClock.now, seconds: [String: Double](), peaks: [String: Double]()))
        func lap(_ name: String) {
            state.withLock { state in
                let now = ContinuousClock.now
                state.seconds[name] = ((now - state.last) / .milliseconds(1)).rounded() / 1_000
                state.peaks[name] = peakMemory()
                state.last = now
            }
        }
        var seconds: [String: Double] { state.withLock { $0.seconds } }
        /// The peak so far as each step ended, so a rise belongs to that step.
        var peaks: [String: Double] { state.withLock { $0.peaks } }
    }

    @Test func roundTrip() async throws {
        let count = try #require(benchmarkCount)
        let profile = try RustUpgradeProfile()
        try Self.requireSpace(profile)
        let laps = Laps()
        var sizes: [String: Double] = [:]
        try await Self.populate(profile, count: count)
        laps.lap("0 populate")
        sizes["swift"] = Self.megabytes(profile.path)
        // Filling the Library can leave a log behind, which the return's log then includes.
        sizes["log before"] = Self.megabytes(profile.path + "-wal")
        let handoff = profile.handoff

        var phase = 1
        try handoff.lend { step, _ in
            laps.lap("\(phase) lend \(step)")
            phase += 1
            sizes["journal"] = max(sizes["journal"] ?? 0, Self.megabytes(handoff.unfinished + "-journal"))
            try Self.requireSpace(profile)
        }
        laps.lap("9 lend published")
        sizes["rust"] = Self.megabytes(handoff.copy)

        // A small trial: an edit, and notes and titles that arrive for 1,000 Episodes.
        let device = try #require(try SQLite(path: handoff.copy).meta("deviceId"))
        let (matches, state) = try profile.withLent { rust in
            laps.lap("a rust open")
            let matches = try rust.queryViewIds(inputJson: RustUpgradeTests.input(.init(text: "quasarberry")), now: RustUpgradeProfile.now, useFts5: true)
            laps.lap("b rust search")
            _ = try RustUpgradeTests.record(.setStar(episodeId: Self.id(5), starred: true), with: rust, device: device)
            return (matches, try ProtocolJSON.decode(State.self, from: rust.loadStateJson()))
        }
        #expect(matches.count == (count - 1) / 9_973 + 1)
        try SQLite(path: handoff.copy).execute("""
            UPDATE episode SET description = description || ' persimmon', description_folded = description_folded || ' persimmon'
            WHERE rowid IN (SELECT rowid FROM episode ORDER BY id LIMIT 1000)
            """)
        laps.lap("c rust changes")
        let log = Mutex(0.0)
        try await handoff.takeBack { step in
            laps.lap("d return \(step)")
            if step == .committed { log.withLock { $0 = Self.megabytes(profile.path + "-wal") } }
        }
        laps.lap("e return cleaned up")
        sizes["return log"] = log.withLock { $0 }
        sizes["swift after"] = Self.megabytes(profile.path, profile.path + "-wal")

        let db = try profile.openSwift()
        #expect(try await db.loadState() == state)
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "quasarberry")) == matches)
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "persimmon")).count == min(1_000, count))
        let pending = try await db.query("SELECT count(*) AS n FROM episode_notes WHERE search_pending = 1").first?["n"]?.int
        #expect(pending == Int64(min(1_000, count)))
        laps.lap("f swift checks")

        struct Report: Encodable { let episodes: Int; let seconds: [String: Double]; let megabytes: [String: Double]; let peakMemoryMB: [String: Double] }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let report = Report(episodes: count, seconds: laps.seconds, megabytes: sizes,
                            peakMemoryMB: laps.peaks)
        print("RUST-UPGRADE-BENCH " + String(decoding: try encoder.encode(report), as: UTF8.self))
    }
}
