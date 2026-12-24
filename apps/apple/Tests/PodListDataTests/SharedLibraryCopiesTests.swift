import Foundation
import PodListCore
import PodListDomain
import Synchronization
import Testing
@testable import PodListData

/// Two copies of the app on one Library, each in a process of its own, with the shared engine or without.
@Suite("Two copies of the app on one Library", .timeLimit(.minutes(3)))
struct SharedLibraryCopiesTests {
    typealias Profile = RustUpgradeProfile
    typealias Handoff = SharedLibraryHandoff

    /// Another copy of the app that has the Library open. It does what the files in its folder ask for,
    /// and ends by itself if the test forgets about it.
    private struct OtherCopy: Sendable {
        let folder: URL

        init(_ profile: Profile) throws {
            folder = profile.directory.appendingPathComponent("other-" + UUID().uuidString)
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        }

        private func say(_ name: String, _ text: String) throws {
            try Data(text.utf8).write(to: folder.appendingPathComponent(name), options: .atomic)
        }
        private func heard(_ name: String) -> String? {
            try? String(contentsOf: folder.appendingPathComponent(name), encoding: .utf8)
        }
        private func answer(_ name: String) async throws -> String {
            for _ in 0..<6_000 {
                if let text = heard(name) { return text }
                try await Task.sleep(for: .milliseconds(10))
            }
            throw DatabaseFailure(description: "The other copy never said \(name)")
        }

        /// "shared" or "own", once it has the Library open.
        func opened() async throws -> String { try await answer("opened") }
        func star(_ id: String) async throws -> String {
            try say("star-" + id, id)
            return try await answer("starred-" + id)
        }
        func quit() throws { try say("quit", "") }
        func kill() async throws { Darwin.kill(try #require(Int32(try await answer("process"))), SIGKILL) }

        /// Runs in the other process.
        static func run(folder: URL, library: String, audio: URL, sharing: Bool) async throws {
            let copy = Self(folder: folder), deadline = ContinuousClock.now + .seconds(120)
            let handoff = Handoff(library: library, audio: audio, standalone: false)
            let db = try await LocalDatabase.open(handoff, sharing: sharing, secrets: RustUpgradeSecrets())
            try copy.say("process", "\(getpid())")
            try copy.say("opened", db.isShared ? "shared" : "own")
            var done: Set<String> = []
            while copy.heard("quit") == nil, .now < deadline {
                for name in try FileManager.default.contentsOfDirectory(atPath: folder.path) where name.hasPrefix("star-") && done.insert(name).inserted {
                    let id = String(name.dropFirst(5))
                    var result = "saved"
                    do { _ = try await db.record(.setStar(episodeId: id, starred: true), at: 1_000) } catch { result = "\(error)" }
                    try copy.say("starred-" + id, result)
                }
                try await Task.sleep(for: .milliseconds(5))
            }
        }

        private init(folder: URL) { self.folder = folder }
    }

    /// Returns when the other process has ended.
    private static func run(_ copy: OtherCopy, on profile: Profile, sharing: Bool, killed: Bool = false) async {
        _ = await withTaskExecutorPreference(BlockingThreads.shared) {
            await #expect(processExitsWith: killed ? .signal(SIGKILL) : .success) {
                [folder = copy.folder as URL, library = profile.path as String, audio = profile.audio as URL, sharing = sharing as Bool] in
                try await OtherCopy.run(folder: folder, library: library, audio: audio, sharing: sharing)
            }
        }
    }

    private static func populated() async throws -> Profile {
        let profile = try Profile()
        try await profile.populate()
        return profile
    }

    private static func open(_ profile: Profile, sharing: Bool, declined: @Sendable (any Error) -> Void = { _ in }) async throws -> LocalDatabase {
        try await LocalDatabase.open(profile.handoff, sharing: sharing, secrets: RustUpgradeSecrets(), declined: declined)
    }

    private static func starred(_ db: LocalDatabase) async throws -> Set<String> {
        Set(try await db.loadState().episodeStates.filter { $0.value.starred == true }.keys)
    }

    private static func refusal(_ body: () async throws -> Void) async -> Handoff.Refused.Reason? {
        do { try await body() } catch { return (error as? Handoff.Refused)?.reason }
        return nil
    }

    @Test("A copy without the shared engine leaves the Library to one that has it, until that one quits or is killed", arguments: [false, true])
    func inUse(killed: Bool) async throws {
        let profile = try await Self.populated(), other = try OtherCopy(profile)
        async let running: Void = Self.run(other, on: profile, sharing: true, killed: killed)
        #expect(try await other.opened() == "shared")
        #expect(try await other.star("episode-14") == "saved")

        // Not as a lost copy either, which the app would offer to go on without.
        #expect(await Self.refusal { _ = try await Self.open(profile, sharing: false) } == .inUse)
        #expect(await Self.refusal { try await profile.handoff.settleOrReportLoss() } == .inUse)
        #expect(await Self.refusal { try profile.handoff.abandonCopy() } == .inUse)
        #expect(await Self.refusal { _ = try await profile.handoff.rehearse() } == .inUse)
        #expect(try await other.star("episode-15") == "saved")

        if killed { try await other.kill() } else { try other.quit() }
        await running
        let db = try await Self.open(profile, sharing: false)
        #expect(!db.isShared && !Handoff.exists(profile.handoff.copy))
        #expect(try await Self.starred(db).isSuperset(of: ["episode-14", "episode-15"]))
    }

    @Test("A copy that is in use isn't given up, even if its file was deleted meanwhile")
    func deletedInUse() async throws {
        let profile = try await Self.populated(), other = try OtherCopy(profile)
        async let running: Void = Self.run(other, on: profile, sharing: true, killed: true)
        #expect(try await other.opened() == "shared")
        try Handoff.remove(profile.handoff.copy)
        #expect(await Self.refusal { _ = try await Self.open(profile, sharing: false) } == .inUse)
        try await other.kill()
        await running
        await #expect(throws: SharedCopyLost.self) { try await profile.handoff.settleOrReportLoss() }
    }

    @Test("Two copies with the shared engine both edit, and either can end first", arguments: [false, true])
    func together(killed: Bool) async throws {
        let profile = try await Self.populated(), other = try OtherCopy(profile)
        async let running: Void = Self.run(other, on: profile, sharing: true, killed: killed)
        #expect(try await other.opened() == "shared")
        let db = try await Self.open(profile, sharing: true)
        #expect(db.isShared)
        _ = try await db.record(.setStar(episodeId: "episode-13", starred: true), at: 1_000)
        #expect(try await other.star("episode-14") == "saved")
        #expect(try await Self.starred(db).isSuperset(of: ["episode-13", "episode-14"]))

        // This one is done with it, and the other one isn't.
        #expect(await Self.refusal { try await db.handBack() } == .inUse)
        #expect(try await other.star("episode-15") == "saved")
        let again = try await Self.open(profile, sharing: true)
        #expect(again.isShared && again !== db)
        if killed { try await other.kill() } else { try other.quit() }
        await running
        _ = try await again.record(.setStar(episodeId: "episode-16", starred: true), at: 1_010)
        try await again.handBack()
        #expect(try await Self.starred(profile.openSwift()).isSuperset(of: ["episode-13", "episode-14", "episode-15", "episode-16"]))
    }

    /// The other copy doesn't use anything here that an older build lacks.
    @Test("A copy with the shared engine joins one that has the Library open without it, and moves the Library once it is alone")
    func reversed() async throws {
        let profile = try await Self.populated(), other = try OtherCopy(profile), reasons = Mutex<[Handoff.Refused.Reason?]>([])
        async let running: Void = Self.run(other, on: profile, sharing: false)
        #expect(try await other.opened() == "own")
        do {
            let db = try await Self.open(profile, sharing: true) { error in reasons.withLock { $0.append((error as? Handoff.Refused)?.reason) } }
            #expect(!db.isShared && reasons.withLock { $0 } == [.busy])
            #expect(!Handoff.exists(profile.handoff.copy) && !Handoff.exists(profile.handoff.unfinished))
            #expect(try await other.star("episode-14") == "saved")
            _ = try await db.record(.setStar(episodeId: "episode-15", starred: true), at: 1_000)
            #expect(try await other.star("episode-16") == "saved")
            #expect(try await Self.starred(db).isSuperset(of: ["episode-14", "episode-15", "episode-16"]))
        }
        try other.quit()
        await running
        let db = try await Self.open(profile, sharing: true)
        #expect(db.isShared)
        #expect(try await Self.starred(db).isSuperset(of: ["episode-14", "episode-15", "episode-16"]))
    }

    @Test("One process can take back what it has open itself, and then nothing of it keeps others out")
    func ownProcess() async throws {
        let profile = try await Self.populated()
        let one = try await SharedLibrary.open(profile.handoff, secrets: RustUpgradeSecrets())
        let two = try await Self.open(profile, sharing: true)
        _ = try await two.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
        let own = try await Self.open(profile, sharing: false)
        #expect(!own.isShared)
        #expect(try await Self.starred(own).contains("episode-14"))
        one.use.release()
        let file = Darwin.open(profile.path + ".in-use", O_RDWR | O_CLOEXEC)
        defer { close(file) }
        #expect(file >= 0 && flock(file, LOCK_EX | LOCK_NB) == 0)
    }

    // MARK: Builds from before this lock

    /// A take-back in this process skips the lock, as one by an older build does.
    @Test("A copy whose Library an older build took back notices, lets go of it and opens it again")
    func takenBack() async throws {
        let profile = try await Self.populated()
        let db = try await Self.open(profile, sharing: true)
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
        #expect(await !db.releaseIfTakenBack())
        #expect(await !db.isLosingLibrary)
        try await withTaskExecutorPreference(BlockingThreads.shared) {
            try await profile.handoff.takeBack { [db] step in
                guard step == .frozen else { return }
                // Still under way, and it can still fail.
                #expect(!SharedLibraryCopiesTests.wait { await db.releaseIfTakenBack() })
                #expect(SharedLibraryCopiesTests.wait { await db.isLosingLibrary })
            }
        }
        await #expect(throws: (any Error).self) { try await db.record(.setStar(episodeId: "episode-15", starred: true), at: 1_010) }
        #expect(await db.releaseIfTakenBack())
        // Once is enough.
        #expect(await !db.releaseIfTakenBack())
        let next = try await Self.open(profile, sharing: true)
        #expect(next.isShared && next !== db)
        _ = try await next.record(.setStar(episodeId: "episode-16", starred: true), at: 1_020)
        #expect(try await Self.starred(next).isSuperset(of: ["episode-14", "episode-16"]))
    }

    @Test("A return that fails leaves the copy that was using the Library as it was")
    func failedReturn() async throws {
        struct Stop: Error {}
        let profile = try await Self.populated()
        let db = try await Self.open(profile, sharing: true)
        await #expect(throws: Stop.self) { try await profile.handoff.takeBack { if $0 == .merged { throw Stop() } } }
        #expect(await !db.releaseIfTakenBack())
        #expect(await !db.isLosingLibrary)
        _ = try await db.record(.setStar(episodeId: "episode-14", starred: true), at: 1_000)
        #expect(try await Self.starred(db).contains("episode-14"))
    }

    @Test("An empty file that the shared engine made after a return isn't taken for a damaged copy", arguments: [false, true])
    func emptyCopy(sharing: Bool) async throws {
        let profile = try await Self.populated()
        try profile.handoff.lend()
        try await profile.handoff.takeBack()
        try SQLite(path: profile.handoff.copy).execute("PRAGMA journal_mode = WAL")
        #expect(Handoff.exists(profile.handoff.copy))
        let db = try await Self.open(profile, sharing: sharing)
        #expect(db.isShared == sharing && Handoff.exists(profile.handoff.copy) == sharing)
    }

    /// The steps of a return can't wait for an actor themselves. For `BlockingThreads` only.
    private static func wait(_ body: @escaping @Sendable () async -> Bool) -> Bool {
        let done = DispatchSemaphore(value: 0), result = Mutex(false)
        Task.detached {
            let value = await body()
            result.withLock { $0 = value }
            done.signal()
        }
        done.wait()
        return result.withLock { $0 }
    }
}
