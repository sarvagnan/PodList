import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation
import Synchronization
import Testing
@testable import PodListData

/// Who may write to a Library while it moves between Swift and Rust: other processes, processes that
/// end halfway, full disks, and files that were restored from a backup.
@Suite("One owner for a Library that Swift and Rust share")
struct SharedLibraryHandoffTests {
    typealias Profile = RustUpgradeProfile
    typealias Handoff = SharedLibraryHandoff

    private static func populated(standalone: Bool = false) async throws -> Profile {
        let profile = try Profile(standalone: standalone)
        try await profile.populate()
        // Swift notes how far it has checked `local_operation` when it opens a Library.
        _ = try profile.openSwift()
        return profile
    }

    private static func star(_ id: String, _ profile: Profile) throws {
        let device = try #require(try profile.lentContents().meta("deviceId"))
        try profile.withLent {
            _ = try RustUpgradeTests.record(.setStar(episodeId: id, starred: true), with: $0, device: device, standalone: profile.standalone)
        }
    }

    private static func starred(_ profile: Profile) async throws -> Set<String> {
        Set(try await profile.openSwift().loadState().episodeStates.filter { $0.value.starred == true }.keys)
    }

    @discardableResult
    private static func run(_ tool: String, _ arguments: [String]) throws -> (status: Int32, output: String) {
        let process = Process(), pipe = Pipe()
        process.executableURL = URL(fileURLWithPath: tool)
        process.arguments = arguments
        process.standardInput = FileHandle.nullDevice
        (process.standardOutput, process.standardError) = (pipe, pipe)
        try process.run()
        let output = try pipe.fileHandleForReading.readToEnd() ?? Data()
        process.waitUntilExit()
        return (process.terminationStatus, String(decoding: output, as: UTF8.self))
    }

    /// The signal can take a moment to arrive, and nothing may run in it.
    static func die() -> Never {
        kill(getpid(), SIGKILL)
        while true { pause() }
    }

    private static func refusal(_ body: () async throws -> Void) async -> Handoff.Refused.Reason? {
        do { try await body() } catch { return (error as? Handoff.Refused)?.reason }
        return nil
    }

    // MARK: Other processes

    @Test("Another process can't write to a Library that is lent, and can again afterwards")
    func otherProcess() async throws {
        let profile = try await Self.populated()
        let sqlite = "/usr/bin/sqlite3"
        let edit = "UPDATE sync_meta SET value = 'edited' WHERE key = 'serverOrigin'"
        try await profile.openSwift().setMeta("serverOrigin", "original")
        #expect(try Self.run(sqlite, [profile.path, edit]).status == 0)
        try profile.handoff.lend()
        let before = try profile.contents()
        for table in try SQLite(path: profile.path, readOnly: true).read("SELECT name FROM pragma_table_list WHERE type = 'table' AND name NOT GLOB 'sqlite_*'", map: { $0.text(0)! }) {
            let result = try Self.run(sqlite, [profile.path, "DELETE FROM \"\(table)\""])
            // A table without rows has none to refuse.
            // This one has only the fence's functions, not the app's.
            #expect(result.output.contains("podlist_may_pass_fence") || before.tables[table]?.isEmpty == true, "\(table): \(result.output)")
        }
        #expect(try Self.run(sqlite, [profile.path, edit]).status != 0)
        #expect(try Self.run(sqlite, [profile.path, "INSERT INTO sync_meta VALUES ('x', 'y')"]).status != 0)
        #expect(try profile.contents() == before)
        #expect(throws: LibraryLent.self) { try profile.openSwift() }
        #expect(throws: LibraryLent.self) { try LocalDatabase.open(path: profile.path) }

        try await profile.handoff.takeBack()
        #expect(try Self.run(sqlite, [profile.path, edit]).status == 0)
    }

    @Test("A second copy of the app that has the Library open keeps every edit, and lending waits until it has ended", .timeLimit(.minutes(2)))
    func racingWriter() async throws {
        let profile = try await Self.populated()
        let log = profile.directory.appendingPathComponent("accepted"), stop = profile.directory.appendingPathComponent("stop")
        try Data().write(to: log)
        async let writer: Void = {
            _ = await withTaskExecutorPreference(BlockingThreads.shared) {
                await #expect(processExitsWith: .success) { [path = profile.path as String, log = log.path as String, stop = stop.path as String] in
                    let db = try LocalDatabase(path: path)
                    let accepted = try #require(FileHandle(forWritingAtPath: log))
                    for count in 0..<100_000 {
                        if FileManager.default.fileExists(atPath: stop) { return }
                        // The test fails if this throws.
                        try await db.record(.setStar(episodeId: "episode-14", starred: count.isMultiple(of: 2)), at: 1_000, id: "race-\(count)")
                        try accepted.write(contentsOf: Data("race-\(count)\n".utf8))
                    }
                    exit(2)
                }
            }
        }()
        func accepted() throws -> [String] { try String(contentsOf: log, encoding: .utf8).split(separator: "\n").map(String.init) }
        while try accepted().count < 5 { try await Task.sleep(for: .milliseconds(5)) }
        #expect(await Self.refusal { try profile.handoff.lend() } == .busy)
        #expect(!Handoff.exists(profile.handoff.copy) && !Handoff.exists(profile.handoff.unfinished))
        let refused = try accepted().count
        while try accepted().count < refused + 5 { try await Task.sleep(for: .milliseconds(5)) }
        try Data().write(to: stop)
        await writer
        try profile.handoff.lend()
        let ids = try accepted()
        let queue = try #require(try profile.lentContents().tables["outbox"]).compactMap { $0["id"]?.string }.filter { $0.hasPrefix("race-") }
        #expect(queue == ids)
        try Self.star("episode-15", profile)
        try await profile.handoff.takeBack()
        #expect(try await Self.starred(profile).contains("episode-15"))
        #expect(try await profile.openSwift().outbox().map(\.id).filter { $0.hasPrefix("race-") } == ids)
    }

    /// A second connection to a Library, which has it locked while an edit waits to be committed.
    private final class Holder: Sendable {
        private let storage: Mutex<SQLite?>
        init(_ path: String) throws { storage = Mutex(try SQLite(path: path, create: false)) }
        func edit(_ value: String) throws {
            try storage.withLock {
                try $0!.execute("BEGIN IMMEDIATE")
                try $0!.setMeta("heldEdit", value)
            }
        }
        /// And closes the Library, as a copy of the app that quits does.
        func commit() throws {
            try storage.withLock {
                try $0!.execute("COMMIT")
                $0 = nil
            }
        }
    }

    @Test("Lending gets its turn from a writer that hardly ever lets go, and keeps the writer's edit")
    func starvingWriter() async throws {
        let profile = try await Self.populated()
        let holder = try Holder(profile.path)
        try holder.edit("accepted")
        // In two seconds `sqlite3_busy_timeout` asks about 30 times. This lets go only after more.
        let turns = Mutex(0)
        var handoff = profile.handoff
        handoff.patience = .seconds(2)
        handoff.waiting = { count in
            turns.withLock { $0 += 1 }
            if count == 40 { #expect(throws: Never.self) { try holder.commit() } }
        }
        try handoff.lend()
        #expect(turns.withLock { $0 } >= 41)
        #expect(try profile.lentContents().meta("heldEdit") == "accepted")
        #expect(throws: DatabaseFailure.self) { try SQLite(path: profile.path).setMeta("heldEdit", "late") }
        try await profile.handoff.takeBack()
        #expect(try profile.contents().meta("heldEdit") == "accepted")
    }

    @Test("Lending gives up on a writer that never lets go, changes nothing, and works afterwards", .timeLimit(.minutes(1)))
    func stuckWriter() async throws {
        let profile = try await Self.populated()
        let holder = try Holder(profile.path)
        try holder.edit("accepted")
        let before = try profile.contents()
        var handoff = profile.handoff
        handoff.patience = .milliseconds(50)
        #expect(await Self.refusal { try handoff.lend() } == .busy)
        #expect(try profile.contents() == before)
        #expect(!Handoff.exists(handoff.copy) && !Handoff.exists(handoff.unfinished))
        // Not a lost or damaged copy: the app can go on, and the edit still commits.
        try await handoff.settleOrReportLoss()
        try holder.commit()
        try handoff.lend()
        #expect(try profile.lentContents().meta("heldEdit") == "accepted")
        try await handoff.takeBack()
    }

    @Test("Only one process at a time moves a Library")
    func oneMove() async throws {
        let profile = try await Self.populated()
        do {
            let lock = try HandoffLock(library: profile.path)
            defer { withExtendedLifetime(lock) {} }
            #expect(await Self.refusal { try profile.handoff.lend() } == .busy)
        }
        try profile.handoff.lend()
        do {
            let lock = try HandoffLock(library: profile.path)
            defer { withExtendedLifetime(lock) {} }
            #expect(await Self.refusal { try await profile.handoff.takeBack() } == .busy)
            #expect(await Self.refusal { try await profile.handoff.settle() } == .busy)
            #expect(await Self.refusal { try profile.handoff.abandonCopy() } == .busy)
        }
        try await profile.handoff.takeBack()
    }

    @Test("A move that has ended doesn't stay locked by a process that was starting meanwhile")
    func startingProcess() async throws {
        let profile = try await Self.populated()
        var inherited: Int32 = -1
        defer { close(inherited) }
        do {
            let lock = try HandoffLock(library: profile.path)
            defer { withExtendedLifetime(lock) {} }
            // Until it runs its own program, a new process has a copy of every open file, like this one.
            let name = URL(fileURLWithPath: profile.path).lastPathComponent + ".handoff-lock"
            let directory = profile.directory.lastPathComponent
            let file = try #require((0..<getdtablesize()).first { file in
                var path = [CChar](repeating: 0, count: Int(MAXPATHLEN))
                return fcntl(file, F_GETPATH, &path) == 0 && String(cString: path).hasSuffix("\(directory)/\(name)")
            })
            inherited = dup(file)
            #expect(await Self.refusal { try profile.handoff.lend() } == .busy)
        }
        try #require(inherited >= 0)
        try profile.handoff.lend()
        try await profile.handoff.takeBack()
    }

    // MARK: Processes that end

    @Test("A process killed while it lends leaves a Library that settles or lends again", arguments: Handoff.LendStep.allCases.indices)
    func killedLoan(at index: Int) async throws {
        let profile = try await Self.populated()
        let before = try profile.contents(), state = try await profile.openSwift().loadState()
        await #expect(processExitsWith: .signal(SIGKILL)) { [path = profile.path as String, audio = profile.audio as URL, index = index as Int] in
            var handoff = SharedLibraryHandoff(library: path, audio: audio, standalone: false)
            handoff.rowsAtOnce = 5
        handoff.pagesAtOnce = 3
            try handoff.lend { step, _ in
                if step == SharedLibraryHandoff.LendStep.allCases[index] { SharedLibraryHandoffTests.die() }
            }
        }
        #expect(throws: LibraryLent.self) { try profile.openSwift() }
        let settled = try profile.crashCopy()
        try await settled.handoff.settle()
        #expect(try await settled.openSwift().loadState() == state)
        if Handoff.LendStep.allCases[index] != .published { #expect(try settled.contents() == before) }
        #expect(try FileManager.default.contentsOfDirectory(atPath: settled.directory.path).filter { $0.contains(".rust") } == [])

        try profile.handoff.lend()
        try Self.star("episode-15", profile)
        try await profile.handoff.takeBack()
        #expect(try await Self.starred(profile).contains("episode-15"))
    }

    @Test("A process killed while it takes a Library back loses no edit or Download", arguments: Handoff.ReturnStep.allCases.indices, [false, true])
    func killedReturn(at index: Int, standalone: Bool) async throws {
        let profile = try await Self.populated(standalone: standalone)
        try profile.handoff.lend()
        try Self.star("episode-15", profile)
        try profile.withLent { try $0.deleteDownload(episodeId: "episode-1") }
        await #expect(processExitsWith: .signal(SIGKILL)) { [path = profile.path as String, audio = profile.audio as URL, index = index as Int, standalone = standalone as Bool] in
            try await SharedLibraryHandoff(library: path, audio: audio, standalone: standalone).takeBack { step in
                if step == SharedLibraryHandoff.ReturnStep.allCases[index] { SharedLibraryHandoffTests.die() }
            }
        }
        let step = Handoff.ReturnStep.allCases[index]
        #expect(((try? profile.openSwift()) != nil) == (step == .released))
        // The next launch either settles it, or goes on with the trial and settles it later.
        let resumed = try profile.crashCopy()
        try resumed.handoff.lend()
        try Self.star("episode-16", resumed)
        for (profile, stars) in [(profile, ["episode-15"]), (resumed, ["episode-15", "episode-16"])] {
            try await profile.handoff.settle()
            #expect(try await Self.starred(profile).isSuperset(of: stars))
            #expect(try DownloadManifest(profile.audio).statuses["episode-1"] == nil)
            #expect(try AudioFiles(directory: profile.audio).stored("episode-1", bytes: 64) == nil)
            let contents = try profile.contents()
            #expect(contents.integrity == ["ok"] && contents.foreignKeyProblems == 0)
            #expect(!Handoff.exists(profile.handoff.copy) && contents.unfenced == contents)
        }
    }

    // MARK: Space

    @Test("Neither direction starts without room for both files and their journals")
    func noSpace() async throws {
        let profile = try await Self.populated()
        let before = try profile.contents()
        var handoff = profile.handoff
        handoff.freeSpace = { _ in Handoff.reserve }
        #expect(await Self.refusal { try handoff.lend() } == .space)
        // Something else filled the disk after the conversion began.
        let calls = Mutex(0)
        handoff.freeSpace = { _ in calls.withLock { $0 += 1; return $0 == 1 ? .max : 0 } }
        #expect(await Self.refusal { try handoff.lend() } == .space)
        #expect(calls.withLock { $0 } == 2)
        #expect(try profile.contents() == before)
        #expect(!Handoff.exists(handoff.copy) && !Handoff.exists(handoff.unfinished))

        try profile.handoff.lend()
        try Self.star("episode-15", profile)
        handoff.freeSpace = { _ in Handoff.reserve }
        #expect(await Self.refusal { try await handoff.takeBack() } == .space)
        try Self.star("episode-16", profile)
        try await profile.handoff.takeBack()
        #expect(try await Self.starred(profile).isSuperset(of: ["episode-15", "episode-16"]))
    }

    @Test("A volume that fills up during either direction loses nothing", .timeLimit(.minutes(2)))
    func fullVolume() async throws {
        let source = try await Self.populated()
        let image = source.directory.appendingPathComponent("disk.dmg").path, volume = source.directory.appendingPathComponent("volume")
        try #require(try Self.run("/usr/bin/hdiutil", ["create", "-quiet", "-size", "24m", "-fs", "HFS+", "-volname", "PodListTest", image]).status == 0)
        try #require(try Self.run("/usr/bin/hdiutil", ["attach", "-quiet", "-nobrowse", "-mountpoint", volume.path, image]).status == 0)
        defer { _ = try? Self.run("/usr/bin/hdiutil", ["detach", "-quiet", "-force", volume.path]) }
        let library = volume.appendingPathComponent("podlist.sqlite").path, audio = volume.appendingPathComponent("Audio")
        for file in ["", "-wal"] where Handoff.exists(source.path + file) {
            try FileManager.default.copyItem(atPath: source.path + file, toPath: library + file)
        }
        try FileManager.default.copyItem(at: source.audio, to: audio)
        var handoff = Handoff(library: library, audio: audio, standalone: false)
        // The check passes, and then the space is gone.
        handoff.freeSpace = { _ in .max }
        let filler = volume.appendingPathComponent("filler")
        let fill = { @Sendable (left: Int) throws in
            var info = statfs()
            guard statfs(volume.path, &info) == 0 else { throw POSIXError(.EIO) }
            try Data(count: max(0, Int(info.f_bavail) * Int(info.f_bsize) - left)).write(to: filler)
        }
        func contents() throws -> RustUpgradeContents { try RustUpgradeContents(SQLite(path: library, readOnly: true), audio: audio) }
        let before = try contents()

        #expect(throws: (any Error).self) { try handoff.lend { step, _ in if step == .guarded { try fill(64 << 10) } } }
        try FileManager.default.removeItem(at: filler)
        #expect(!Handoff.exists(handoff.copy) && !Handoff.exists(handoff.unfinished))
        try await handoff.settle()
        #expect(try contents() == before)

        try handoff.lend()
        let device = try #require(before.meta("deviceId"))
        let rust = { try CoreLibrary.open(dbPath: handoff.copy, secrets: RustUpgradeSecrets()) }
        _ = try RustUpgradeTests.record(.setStar(episodeId: "episode-15", starred: true), with: rust(), device: device)
        // Enough changed notes that the merge can't fit in what is left.
        try SQLite(path: handoff.copy).execute("UPDATE episode SET description = description || hex(randomblob(40000))")
        let fenced = try contents()
        await #expect(throws: (any Error).self) { try await handoff.takeBack { step in if step == .frozen { try fill(64 << 10) } } }
        try FileManager.default.removeItem(at: filler)
        #expect(try contents() == fenced)
        #expect(Handoff.exists(handoff.copy))
        try await handoff.settle()
        #expect(try await LocalDatabase(path: library).loadState().episodeStates["episode-15"]?.starred == true)
    }

    // MARK: Files that don't belong together

    @Test("A Library restored from before the loan is refused with a copy, opens without it, and keeps both")
    func restoredLibrary() async throws {
        let profile = try await Self.populated()
        let backup = try profile.crashCopy()
        try profile.handoff.lend()
        try Self.star("episode-15", profile)
        try Handoff.remove(profile.path)
        for file in ["", "-wal"] where Handoff.exists(backup.path + file) {
            try FileManager.default.copyItem(atPath: backup.path + file, toPath: profile.path + file)
        }
        let copy = try profile.lentContents()
        #expect(await Self.refusal { try profile.handoff.lend() } == .changed)
        #expect(await Self.refusal { try await profile.handoff.takeBack() } == .changed)
        #expect(try profile.lentContents() == copy)
        // Swift has a whole Library, so a launch goes on with it. The edit in the copy isn't thrown away.
        try await profile.handoff.settle()
        #expect(try await !Self.starred(profile).contains("episode-15"))
        #expect(try profile.lentContents() == copy)
        try profile.handoff.abandonCopy()
        #expect(!Handoff.exists(profile.handoff.copy))
        try profile.handoff.lend()
    }

    @Test("A copy from an earlier loan is refused, and only giving it up opens the Library")
    func restoredCopy() async throws {
        let profile = try await Self.populated()
        try profile.handoff.lend()
        let earlier = try profile.crashCopy()
        try await profile.handoff.takeBack()
        try profile.handoff.lend()
        try Self.star("episode-15", profile)
        try Handoff.remove(profile.handoff.copy)
        try FileManager.default.copyItem(atPath: earlier.handoff.copy, toPath: profile.handoff.copy)
        let files = try (profile.contents(), profile.lentContents())
        #expect(await Self.refusal { try profile.handoff.lend() } == .changed)
        #expect(await Self.refusal { try await profile.handoff.takeBack() } == .changed)
        #expect(await Self.refusal { try await profile.handoff.settle() } == .changed)
        #expect(try profile.contents() == files.0 && profile.lentContents() == files.1)
        #expect(throws: LibraryLent.self) { try profile.openSwift() }

        try profile.handoff.abandonCopy()
        _ = try profile.openSwift()
        let kept = try FileManager.default.contentsOfDirectory(atPath: profile.directory.path).filter { $0.contains(".abandoned-") }
        #expect(kept.filter { !$0.hasSuffix("-wal") }.count == 1)
    }

    @Test("A lent Library without its copy stays closed until the user gives the copy up")
    func missingCopy() async throws {
        let profile = try await Self.populated()
        let state = try await profile.openSwift().loadState()
        try profile.handoff.lend()
        try Handoff.remove(profile.handoff.copy)
        #expect(await Self.refusal { try profile.handoff.lend() } == .missing)
        #expect(await Self.refusal { try await profile.handoff.takeBack() } == .missing)
        #expect(await Self.refusal { try await profile.handoff.settle() } == .missing)
        #expect(throws: LibraryLent.self) { try profile.openSwift() }
        try profile.handoff.abandonCopy()
        #expect(try await profile.openSwift().loadState() == state)
    }

    @Test("A copy without its Library is kept, and nothing opens an empty Library over it")
    func missingLibrary() async throws {
        let profile = try await Self.populated()
        try profile.handoff.lend()
        try Handoff.remove(profile.path)
        #expect(await Self.refusal { try profile.handoff.lend() } == .changed)
        #expect(await Self.refusal { try await profile.handoff.settle() } == .changed)
        #expect(!Handoff.exists(profile.path) && Handoff.exists(profile.handoff.copy))
        try profile.handoff.abandonCopy()
        try await profile.handoff.settle()
        #expect(!Handoff.exists(profile.path))
    }

    @Test("Settling a Library that was never lent changes no file")
    func nothingToSettle() async throws {
        let profile = try await Self.populated()
        let names = { try FileManager.default.contentsOfDirectory(atPath: profile.directory.path).filter { !$0.hasSuffix("-shm") && !$0.hasSuffix("-wal") }.sorted() }
        let before = try (profile.contents(), names())
        try await profile.handoff.settle()
        #expect(try profile.contents() == before.0 && names() == before.1)
    }

    private final class Quiet: CoreSearchIndexListener { func progressed(progress: CoreSearchIndexProgress) {} }

    @Test("A new copy finds the same Episodes before and after Rust indexes them, and comes back either way", arguments: [false, true])
    func indexedLater(first: Bool) async throws {
        let profile = try await Self.populated()
        let searches = ["marmalade", "quasarberry", "hlubině", "strasse CAFÉ", "zzzz"]
        let expected = try await { let db = try profile.openSwift(); var ids: [[String]] = []
            for text in searches { ids.append(try await RustUpgradeTests.swiftIDs(db, .init(text: text))) }
            return ids }()
        try profile.handoff.lend()
        try profile.withLent { (rust) throws in
            let find = { try searches.map { try rust.queryViewIds(inputJson: RustUpgradeTests.input(.init(text: $0)), now: Profile.now, useFts5: true) } }
            #expect(try rust.searchIndexProgress().waiting == UInt64(Profile.episodes.count))
            #expect(try find() == expected)
            guard first else { return }
            #expect(try rust.indexSearch(cancel: CoreCancelToken(), listener: Quiet()).waiting == 0)
            #expect(try find() == expected)
        }
        try Self.star("episode-15", profile)
        try await profile.handoff.takeBack()
        let db = try profile.openSwift()
        for (text, ids) in zip(searches, expected) { #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: text)) == ids) }
        #expect(try await db.loadState().episodeStates["episode-15"]?.starred == true)
    }

    @Test("An Episode without its notes stops the conversion instead of being left out")
    func missingNotes() async throws {
        let profile = try await Self.populated()
        try SQLite(path: profile.path).execute("DELETE FROM episode_notes WHERE episode_id = 'episode-7'")
        let before = try profile.contents()
        #expect(await Self.refusal { try profile.handoff.lend() } == .changed)
        #expect(try profile.contents() == before)
        #expect(!Handoff.exists(profile.handoff.copy) && !Handoff.exists(profile.handoff.unfinished))
    }

    @Test("Episodes that Rust hasn't indexed yet come back, and Swift indexes them")
    func unindexed() async throws {
        let profile = try await Self.populated()
        try profile.handoff.lend()
        let storage = try SQLite(path: profile.handoff.copy)
        try storage.execute("UPDATE episode SET description = 'A note about bergamot' WHERE id = 'episode-2'")
        try storage.execute("INSERT OR IGNORE INTO episode_search_pending SELECT rowid FROM episode")
        try await profile.handoff.takeBack()
        let db = try profile.openSwift()
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "bergamot")) == ["episode-2"])
        while try await db.indexPendingEpisodes(limit: 256) > 0 {}
        #expect(try await RustUpgradeTests.swiftIDs(db, .init(text: "bergamot")) == ["episode-2"])
    }

    @Test("Episodes that swapped their GUIDs while Rust had the Library come back")
    func swappedGuids() async throws {
        let profile = try await Self.populated()
        let guids = { (path: String) in
            try SQLite(path: path).read("SELECT id, guid FROM episode ORDER BY id") { [$0.text(0)!, $0.text(1)!] }
        }
        let podcast = "SELECT subscription_id FROM episode WHERE id = 'episode-2'"
        try profile.handoff.lend()
        let storage = try SQLite(path: profile.handoff.copy)
        let pair = try storage.read("SELECT id, guid FROM episode WHERE subscription_id = (\(podcast)) ORDER BY rowid LIMIT 2") { ($0.text(0)!, $0.text(1)!) }
        #expect(pair.count == 2)
        for (id, guid) in [(pair[0].0, "neither"), (pair[1].0, pair[0].1), (pair[0].0, pair[1].1)] {
            try storage.execute("UPDATE episode SET guid = ? WHERE id = ?", [.text(guid), .text(id)])
        }
        let expected = try guids(profile.handoff.copy)
        try await profile.handoff.takeBack()
        #expect(try guids(profile.path) == expected)
    }
}
