import CryptoKit
import Foundation
import PodListCore
import PodListDomain
import struct PodListDomain.Operation

/// Lends an Apple Library to Rust as a second file, and merges Rust's changes back.
///
/// Rust keeps notes in the Episode row and Swift keeps them apart, folded and packed (ADR 0015), so
/// converting rewrites most of the file either way. A second file leaves Swift's notes and search index
/// as they were: abandoning a trial is deleting a file, and a rollback only reads and writes what Rust
/// changed, which the copy keeps a list of. `SharedLibraryBulk` has the parts that take time.
///
/// Exactly one of the two files takes edits. `LibraryFence` in Swift's file and Rust's `nativeProfile`
/// in the copy say which, and each file enforces its own:
///
///     Swift owns    no fence                copy absent
///     converting    fence                   `unfinished`
///     lent          fence, lent             copy, claimed
///     returning     fence, lent             copy, not claimed
///     returned      fence, `returnedKey`    copy, not claimed: Downloads still to return
///
/// Every step commits before the next begins, so a crash leaves one of these. `lend`, `takeBack` and
/// `settle` each continue from any of them. A copy and a Library that don't name each other, as after
/// restoring one of them from a backup, are refused, and both are kept.
package struct SharedLibraryHandoff: Sendable {
    let library: String
    let audio: URL
    let standalone: Bool
    var freeSpace: @Sendable (URL) throws -> Int64 = Self.freeSpace
    /// How long to wait for a copy of the app that is still saving to this Library.
    var patience: Duration = .seconds(10)
    /// How long a copy of the app that is quitting can take to close this Library.
    var closing: Duration = .seconds(1)
    /// See `LockWait.waiting`.
    var waiting: (@Sendable (Int32) -> Void)?
    /// How many Episodes get their notes together, and are then compared with what was read.
    var rowsAtOnce = 256
    /// See `SQLiteGatheredWrites`.
    var pagesAtOnce = 1024

    package init(library: String, audio: URL, standalone: Bool) {
        self.library = LibraryWriter.canonicalPath(library) ?? library
        self.audio = audio
        self.standalone = standalone
    }

    var copy: String { library + ".rust" }
    /// Renamed to `copy` once it is complete.
    var unfinished: String { copy + ".unfinished" }

    package struct Refused: Error, CustomStringConvertible {
        package enum Reason: Sendable {
            /// Someone else has it open, or something has to finish first. Trying later can work.
            case busy
            /// Another copy of the app works on Rust's copy. This has to wait until that one quits.
            case inUse
            case space
            /// Rust's copy is gone. Only the user can decide to go on without its edits.
            case missing
            /// The two files don't belong together, or one was changed out of turn.
            case changed
        }
        package let reason: Reason
        package let description: String
        init(_ reason: Reason, _ description: String) { (self.reason, self.description) = (reason, description) }
    }
    enum LendStep: CaseIterable { case fenced, guarded, rows, someNotes, catalogue, tracked, state, metadata, downloads, checked, claimed, committed, published }
    enum ReturnStep: CaseIterable { case frozen, catalogue, state, metadata, merged, committed, downloads, released }

    /// What either side has recorded. An edit, pull, catalogue page or feed check changes it.
    struct Position: Codable, Equatable {
        var sequence: Int64
        var catalogueCursor: Int64?
        var userCursor: Int64?
        var outbox: String
        var history: String
        var feeds: String
        var catalogueRevision: Int64
    }

    struct Loan: Codable {
        /// Its fence's.
        let id: String
        let standalone: Bool
        let deviceId: String?
        let position: Position
        let lastHistoryRow: Int64
        /// Stored Downloads, and whether each is manual.
        let downloads: [String: Bool]
        var profile: String { standalone ? "standalone" : "paired" }
    }

    static let stateTables = StateIndex.tables
    static let loanKey = "appleHandoff"
    static let returnedKey = "rustHandoff"
    /// Rust knows nothing of these, or of the confirmed delta they describe.
    static let swiftSyncKeys = "'confirmedDelta', 'userCursorDelta', 'compactedCursor', 'stateTablesUnsynced', 'outboxCoalescedPending'"

    static func exists(_ path: String) -> Bool { FileManager.default.fileExists(atPath: path) }
    static func remove(_ path: String) throws {
        // The database last: without it the others mean nothing.
        for file in ["-shm", "-wal", "-journal", ""].map({ path + $0 }) where exists(file) {
            try FileManager.default.removeItem(atPath: file)
        }
    }

    /// Swift's own file, past the fence. `alone` fails as busy while anyone else has the file open, and
    /// keeps everyone else out until this is closed.
    private func original(alone: Bool = false) throws -> SQLite {
        let storage = try SQLite(path: library, create: false)
        (storage.lockWait.limit, storage.lockWait.waiting) = (alone ? min(patience, closing) : patience, waiting)
        // Set before anything is read, this locks the whole file. A connection to a file with a write-ahead
        // log otherwise shares that lock for as long as it is open, in builds of any age.
        if alone { try storage.execute("PRAGMA locking_mode = EXCLUSIVE") }
        try storage.passFence()
        try storage.commitDurably()
        return storage
    }

    // MARK: Lending

    /// Repeating this is safe at any point. A copy that Rust may already have edited is kept. No other
    /// process can take the Library back until the result is released.
    @discardableResult
    func lend() throws -> SharedCopyUse { try lend(reached: { _, _ in }) }

    @discardableResult
    func lend(reached: (LendStep, SQLite) throws -> Void) throws -> SharedCopyUse {
        let lock = try HandoffLock(library: library)
        defer { withExtendedLifetime(lock) {} }
        if try resumeLoan() { return try SharedCopyUse(library: library) }
        try Self.remove(unfinished)
        // Brings an older Library up to date, and finds one that is open.
        try Self.refusingContention { _ = try LocalDatabase(path: library, standalone: standalone) }
        let writer = try LibraryWriter(path: library)
        defer { withExtendedLifetime(writer) {} }
        // Before the fence, so that each launch until it ends costs nothing.
        if try Self.isBringingOver(SQLite(path: library, readOnly: true), "main") { throw Self.bringingOver }
        try requireOneEngine()
        // Folded notes are packed in Swift's file and plain in Rust's, so the copy can be larger, but
        // never by more than the notes that both have.
        try requireSpace(2 * Self.size(library))

        var fence = LibraryFence()
        // Another copy of the app that has the Library open on Swift's engine would have every edit refused
        // from here on, and might not know why. So it keeps the Library, and this one can join it there.
        // One that opens it later finds the fence.
        try Self.refusingContention {
            let original = try original(alone: SharedCopyUse.isNeeded)
            // A kill can leave a bring-over that was only half accepted. Nobody is still at it.
            if try original.meta("bringOverCapture") != nil {
                try original.transaction { try LocalDatabase.discardBringOverCapture(in: original) }
            }
            try fence.raise(on: original)
        }
        let original = try original()
        do {
            try reached(.fenced, original)
            // Rust makes its own schema, so none of it is repeated here.
            _ = try CoreLibrary.open(dbPath: unfinished, secrets: NoSecrets())
            try convert(fence.id, reached)
            guard rename(unfinished, copy) == 0 else { throw CocoaError(.fileWriteUnknown) }
        } catch {
            // If this fails too, the fence stays up until the next `settle` or `lend`.
            try? Self.remove(unfinished)
            try? LibraryFence.lower(on: original)
            throw error
        }
        try reached(.published, original)
        try Self.syncDirectory(of: copy)
        fence.lent = true
        try fence.save(in: original)
        return try SharedCopyUse(library: library)
    }

    /// Until the fence is up nothing has changed, so a writer that never lets go only means trying later.
    private static func refusingContention(_ body: () throws -> Void) throws {
        do { try body() } catch let failure as DatabaseFailure where failure.isBusy {
            throw Refused(.busy, "Another copy of PodList has this Library open")
        }
    }

    /// True if Rust has the Library now. False if there is no copy, once an earlier return is finished.
    private func resumeLoan() throws -> Bool {
        try removeEmptyCopy()
        guard Self.exists(library) else {
            guard !Self.exists(copy) else { throw Self.strangers }
            return false
        }
        let original = try original()
        let fence = try LibraryFence.read(original)
        guard Self.exists(copy) else {
            if fence?.lent == true { throw Self.missing }
            try LibraryFence.lower(on: original)
            return false
        }
        let storage = try SQLite(path: copy, create: false)
        let loan = try Self.loan(in: storage)
        if fence.map({ $0.id == loan.id }) ?? true, try original.meta(Self.returnedKey) == loan.id {
            try finishReturn(loan, in: original)
            return false
        }
        // A fence of another loan means that its copy, with its edits, is somewhere else.
        guard var fence, fence.id == loan.id else { throw Self.strangers }
        try storage.commitDurably()
        try Self.claim(loan, in: storage)
        fence.lent = true
        try fence.save(in: original)
        return true
    }

    private static let missing = Refused(.missing, "The shared engine's copy of this Library is missing, and may have held edits that nothing else has")
    private static let bringingOver = Refused(.busy, "A bring-over is still running")
    private static let strangers = Refused(.changed, "This Library and the shared engine's copy of it don't belong together. One may be from a backup. Both were kept")

    /// Two copies of SQLite in a process drop each other's file locks, and both files are open in both
    /// clients during a handoff. See "How To Corrupt An SQLite Database File", 2.2.1.
    private func requireOneEngine() throws {
        let rust = try CoreSqliteDb.openInMemory().query(sql: "SELECT sqlite_source_id()", params: [])
        guard case let .text(source)? = rust.rows.first?.first,
              try SQLite(path: ":memory:").text("SELECT sqlite_source_id()") == source else {
            throw Refused(.busy, "This build of PodList links two versions of SQLite")
        }
    }

    // MARK: Space

    /// What a handoff leaves free for everything else on the device.
    static let reserve: Int64 = 256 << 20

    private static func freeSpace(_ directory: URL) throws -> Int64 {
        var info = statfs()
        guard statfs(directory.path, &info) == 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        return Int64(info.f_bavail) * Int64(info.f_bsize)
    }

    /// A database with its journals.
    static func size(_ path: String) -> Int64 {
        ["", "-wal", "-journal"].reduce(0) {
            $0 + ((try? FileManager.default.attributesOfItem(atPath: path + $1)[.size] as? Int64) ?? 0)
        }
    }

    private func requireSpace(_ bytes: Int64) throws {
        let free = try freeSpace(URL(fileURLWithPath: library, isDirectory: false).deletingLastPathComponent())
        guard free >= bytes + Self.reserve else {
            let needed = (bytes + Self.reserve).formatted(.byteCount(style: .file)), has = free.formatted(.byteCount(style: .file))
            throw Refused(.space, "Moving this Library needs \(needed) free, and \(has) is")
        }
    }

    private static func syncDirectory(of path: String) throws {
        let directory = open(URL(fileURLWithPath: path).deletingLastPathComponent().path, O_RDONLY | O_CLOEXEC)
        guard directory >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        defer { close(directory) }
        guard fcntl(directory, F_FULLFSYNC) == 0 || fsync(directory) == 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
    }

    private func convert(_ id: String, _ reached: (LendStep, SQLite) throws -> Void) throws {
        // A rollback journal only holds pages that existed before, and here almost none did. A write-ahead
        // log would hold the whole Library a second time.
        try SQLite(path: unfinished).execute("PRAGMA journal_mode = DELETE")
        let storage = try SQLite(path: unfinished, vfs: SQLiteGatheredWrites.vfs(pages: pagesAtOnce))
        try storage.commitDurably()
        // `requireComplete` checks every reference at once. For each new row, it would keep SQLite from
        // moving whole records.
        try storage.execute("PRAGMA foreign_keys = OFF")
        // Everything below goes through each file in order, so a larger cache wouldn't be used.
        try storage.execute("PRAGMA cache_size = -16384")
        try storage.execute("ATTACH ? AS swift", [.text(URL(fileURLWithPath: library).absoluteString + "?mode=ro&vfs=" + SQLite.standardFiles)])
        // Swift's journal, on its own first. From here Rust refuses the file.
        try storage.transaction {
            try storage.execute(storage.text("SELECT sql FROM swift.sqlite_master WHERE name = 'apple_migration'")!)
            try storage.execute("INSERT INTO apple_migration SELECT * FROM swift.apple_migration")
        }
        try reached(.guarded, storage)

        try storage.transaction {
            let position = try Self.position(storage, "swift")
            let device = try storage.meta("deviceId", in: "swift")
            try requireSettled(storage, position)

            try copyRows("subscription", storage)
            let indexes = try storage.read("SELECT name FROM pragma_index_list('episode', 'main') ORDER BY seq") { $0.text(0)! }
            let ahead = SharedLibraryReadAhead.leaves(of: ["episode"] + indexes, in: library)
            defer { ahead.stop() }
            let rows = try SharedLibraryBulk.copyRows(columns: convertibleColumns("episode", storage), in: storage)
            ahead.stop()
            try reached(.rows, storage)
            var began = false
            try SharedLibraryBulk.copyNotes(from: library, into: storage, rowsAtOnce: rowsAtOnce) {
                // Something else can fill the disk in the time that a large Library takes.
                try requireSpace(0)
                if !began { try reached(.someNotes, storage) }
                began = true
            }
            try SharedLibraryBulk.restoreTriggers(rows, in: storage)
            // `requireComplete` counts these.
            let counted = SharedLibraryReadAhead.leaves(of: ["sqlite_autoindex_episode_notes_1"], in: library)
            defer { counted.stop() }
            try reached(.catalogue, storage)
            try SharedLibraryBulk.trackChanges(in: storage)
            try reached(.tracked, storage)

            try storage.execute(storage.text("SELECT sql FROM swift.sqlite_master WHERE name = 'local_operation'")!)
            for table in Self.stateTables + ["outbox", "local_operation", "sync_meta"] { try copyRows(table, storage) }
            // A row number that was used and removed must stay used: Swift remembers how far it pushed.
            try storage.execute("DELETE FROM main.sqlite_sequence")
            try storage.execute("""
                INSERT INTO main.sqlite_sequence SELECT * FROM swift.sqlite_sequence WHERE name IN ('outbox', 'local_operation')
                """)
            try reached(.state, storage)

            try storage.setMeta("nextSequence", String(position.sequence))
            try storage.setMeta("libraryCursor", position.catalogueCursor.map(String.init))
            if try storage.meta("initialCatalogueComplete") == "true" { try storage.setMeta("librarySyncCompleted", "true") }
            try storage.setMeta("deviceRegisteredAt", storage.meta("registeredAt"))
            // Rust has no confirmed delta, so fold it in and keep the cursor it reached. Before the first
            // pull Swift starts from an empty State. Rust would start from the optimistic one, and count
            // queued listening twice.
            let confirmed = try standalone ? nil : Self.confirmedState(storage)
            try storage.setMeta("confirmedState", confirmed.map { try ProtocolJSON.encode($0) })
            try storage.setMeta("userCursor", position.userCursor.map(String.init))
            try storage.execute("DELETE FROM sync_meta WHERE key IN (\(Self.swiftSyncKeys))")
            try storage.setMeta(LibraryFence.key, nil)
            try storage.execute("""
                INSERT INTO feed_poll (subscription_id, checked_at, failures, etag, last_modified)
                SELECT subscription_id, checked_at, failures, etag, last_modified FROM swift.feed_state
                """)
            try reached(.metadata, storage)

            // downloads.json stays Swift's. Rust only records finished Downloads, under the same file names.
            // Nothing writes Swift's own `download` table, so whatever is in it isn't copied.
            let files = try AudioFiles(directory: audio)
            let stored = try DownloadManifest(audio).statuses.filter { files.stored($0, bytes: $1.received) != nil && $1.phase == .stored }
            for (id, status) in stored {
                let saved = try files.target(id).resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate ?? .now
                try storage.execute("INSERT INTO main.download VALUES (?, ?, ?, ?)",
                    [.text(id), .integer(status.manual ? 1 : 0), .integer(status.received), .integer(Int64(saved.timeIntervalSince1970 * 1000))])
            }
            try reached(.downloads, storage)

            try requireComplete(storage)
            try reached(.checked, storage)

            let loan = Loan(id: id, standalone: standalone, deviceId: device, position: position,
                            lastHistoryRow: try storage.number("SELECT coalesce(max(seq), 0) FROM local_operation"),
                            downloads: stored.mapValues(\.manual))
            try storage.setMeta(Self.loanKey, ProtocolJSON.encode(loan))
            try Self.claim(loan, in: storage)
            try reached(.claimed, storage)
        }
        try reached(.committed, storage)
    }

    /// Only what has converted the data may write these two, in the same transaction.
    private static func claim(_ loan: Loan, in storage: SQLite) throws {
        try storage.transaction {
            try storage.setMeta("nativeProfile", loan.profile)
            try storage.execute("INSERT OR IGNORE INTO _podlist_migrations VALUES ('conversion', 1, 'apple_library')")
        }
    }

    /// Refuses a column that Rust would lose.
    private func convertibleColumns(_ table: String, _ storage: SQLite) throws -> [String] {
        let columns = try storage.columns(table, in: "swift")
        let missing = try Set(columns).subtracting(storage.columns(table, in: "main"))
        guard missing.isEmpty else { throw Refused(.changed, "Rust's \(table) has no \(missing.sorted().joined(separator: ", "))") }
        return columns
    }

    /// Copies by name.
    private func copyRows(_ table: String, _ storage: SQLite) throws {
        let columns = try convertibleColumns(table, storage)
        // The order of rows breaks ties. An INTEGER PRIMARY KEY already is the row number.
        let names = (columns.contains("seq") ? columns : ["rowid"] + columns).joined(separator: ", ")
        try storage.execute("INSERT INTO main.\(table) (\(names)) SELECT \(names) FROM swift.\(table) ORDER BY rowid")
    }

    private func requireSettled(_ storage: SQLite, _ position: Position) throws {
        let paired = try storage.meta("registered", in: "swift") == "true" || position.userCursor != nil ||
            storage.number("SELECT count(*) FROM swift.outbox") > 0
        if standalone, paired { throw Refused(.changed, "This Library is both standalone and paired") }
        if try storage.meta("bringOverCapture", in: "swift") != nil || Self.isBringingOver(storage, "swift") { throw Self.bringingOver }
        try Self.requireUnusedSequence(position.sequence, storage, "swift")
    }

    /// A bring-over writes to Swift's file: what it staged, how far it is, and edits under the other Library's Device.
    private static func isBringingOver(_ storage: SQLite, _ schema: String) throws -> Bool {
        try storage.meta("bringOver", in: schema).map { try ProtocolJSON.decode(BringOverJob.self, from: $0) }?.complete == false
    }

    static func requireUnusedSequence(_ next: Int64, _ storage: SQLite, _ schema: String) throws {
        let last = try storage.number("SELECT coalesce(max(json_extract(operation, '$.sequence')), -1) FROM \(schema).outbox")
        guard last < next else { throw Refused(.changed, "A queued edit already uses sequence \(last)") }
    }

    private func requireComplete(_ storage: SQLite) throws {
        // Counts Episodes too: what follows counts the notes.
        for table in ["subscription", "episode", "outbox", "local_operation"] + Self.stateTables {
            let (swift, rust) = try (storage.number("SELECT count(*) FROM swift.\(table)"), storage.number("SELECT count(*) FROM main.\(table)"))
            guard swift == rust else { throw Refused(.changed, "\(rust) of \(swift) \(table) rows were converted") }
        }
        if let problem = try SharedLibraryBulk.problem(in: storage) { throw Refused(.changed, problem) }
        guard try !SharedLibraryBulk.hasBrokenReferences(in: storage) else { throw Refused(.changed, "The copy has broken references") }
    }

    // MARK: Taking it back

    /// Merges Rust's changes into Swift's file in one transaction, then deletes the copy. If that is
    /// refused, both files stay and Rust can go on. Repeating this is safe at any point.
    /// `keepingDownloads` leaves them to a `DownloadStore` that still runs, and knows more than Rust does.
    package func takeBack(keepingDownloads: Bool = false) async throws { try await takeBack(keepingDownloads: keepingDownloads, reached: { _ in }) }

    func takeBack(keepingDownloads: Bool = false, reached: @escaping @Sendable (ReturnStep) throws -> Void) async throws {
        guard try isUnsettled() else { return }
        let lock = try HandoffLock(library: library)
        defer { withExtendedLifetime(lock) {} }
        try SharedCopyUse.requireNoOthers(library: library)
        try removeEmptyCopy()
        guard Self.exists(copy) else {
            try Self.remove(unfinished)
            let original = try original()
            if try LibraryFence.read(original)?.lent == true { throw Self.missing }
            return try LibraryFence.lower(on: original)
        }
        guard Self.exists(library) else { throw Self.strangers }
        let loan = try Self.loan(in: SQLite(path: copy, create: false))
        do {
            let original = try original()
            let fence = try LibraryFence.read(original), returned = try original.meta(Self.returnedKey) == loan.id
            guard fence?.id == loan.id || (fence == nil && returned) else { throw Self.strangers }
            if returned { return try finishReturn(loan, in: original, keepingDownloads: keepingDownloads, reached: reached) }
        }
        // The merge is one transaction, so its log holds every page it changes. A quarter of the Library
        // is an estimate. If it's too little, the transaction is rolled back.
        try requireSpace(Self.size(library) / 4)
        do {
            // Swift opens its own file first. If it can't, Rust's is untouched.
            let db = try LocalDatabase(path: library, standalone: standalone, passingFence: true)
            try freeze()
            do {
                try reached(.frozen)
                try await db.merge(loan, from: copy, reached: reached)
            } catch {
                try? Self.claim(loan, in: SQLite(path: copy, create: false))
                throw error
            }
        }
        try reached(.committed)
        try finishReturn(loan, in: original(), keepingDownloads: keepingDownloads, reached: reached)
    }

    /// The merge has committed, and nothing here can open the Library until its Downloads are back too.
    private func finishReturn(_ loan: Loan, in original: SQLite, keepingDownloads: Bool = false,
                              reached: (ReturnStep) throws -> Void = { _ in }) throws {
        // Without the fence this was already done, and Swift may have changed its Downloads since.
        if try LibraryFence.read(original) != nil {
            if !keepingDownloads { try returnDownloads(loan) }
            try reached(.downloads)
            try LibraryFence.lower(on: original)
            try reached(.released)
        }
        try Self.remove(copy)
    }

    /// Continues whatever a crash interrupted, and leaves the Library with Swift. Call this before
    /// opening it. Does nothing, and costs a few file checks, when it was never lent.
    ///
    /// A copy that isn't this Library's is left alone if this Library is whole without it.
    package func settle() async throws {
        do { try await takeBack() } catch let refusal as Refused {
            guard refusal.reason == .changed, Self.exists(library), try !isFenced() else { throw refusal }
        }
    }

    private func isFenced() throws -> Bool {
        try Self.exists(library) && LibraryFence.read(SQLite(path: library, readOnly: true)) != nil
    }

    private func isUnsettled() throws -> Bool { try Self.exists(copy) || Self.exists(unfinished) || isFenced() }

    /// Builds from before `SharedCopyUse` can take a Library back while another copy of the app uses it.
    /// Rust's next connection there then makes an empty file, which would look like a damaged copy.
    private func removeEmptyCopy() throws {
        guard Self.exists(copy), try !isFenced(),
              try SQLite(path: copy, create: false).number("SELECT count(*) FROM sqlite_master") == 0 else { return }
        try Self.remove(copy)
    }

    /// Gives up on edits that only the copy may have, so that a Library whose copy is lost or damaged
    /// can be opened again. Only for a user who was told so. What is left of the copy is kept beside it.
    package func abandonCopy() throws { try abandonCopy(keeping: true) }

    func abandonCopy(keeping: Bool) throws {
        let lock = try HandoffLock(library: library)
        defer { withExtendedLifetime(lock) {} }
        try SharedCopyUse.requireNoOthers(library: library)
        let writer = try LibraryWriter(path: library)
        defer { withExtendedLifetime(writer) {} }
        let original = try Self.exists(library) ? original() : nil
        // Named after the loan, so that a crash halfway through this can't separate the log.
        let id = try? original.flatMap(LibraryFence.read)?.id
        let kept = "\(library).abandoned-\(id ?? UUID().uuidString)"
        // A handle that is still open must not go on writing to it.
        if Self.exists(copy) { try? freeze() }
        for file in ["", "-wal", "-journal"] where keeping && Self.exists(copy + file) {
            guard rename(copy + file, kept + file) == 0 else { throw CocoaError(.fileWriteUnknown) }
        }
        try Self.remove(copy)
        try Self.remove(unfinished)
        if let original { try LibraryFence.lower(on: original) }
    }

    static func loan(in storage: SQLite) throws -> Loan {
        guard let raw = try storage.meta(loanKey) else { throw Refused(.changed, "This file wasn't lent to Rust") }
        return try ProtocolJSON.decode(Loan.self, from: raw)
    }

    /// Rust compares `nativeProfile` under the write lock before each write, so a connection that is
    /// still open either finished its write before this or is refused.
    private func freeze() throws {
        let storage = try SQLite(path: copy, create: false)
        try storage.commitDurably()
        try storage.transaction {
            try storage.setMeta("nativeProfile", nil)
            try storage.execute("DELETE FROM _podlist_migrations WHERE scope = 'conversion'")
        }
    }

    /// Only what Rust changed. Swift's shell may have gone on downloading in the meantime.
    private func returnDownloads(_ loan: Loan) throws {
        let files = try AudioFiles(directory: audio)
        var manifest = try DownloadManifest(audio)
        let rows = try SQLite(path: copy, readOnly: true).read("SELECT episode_id, manual, bytes FROM download") {
            ($0.text(0)!, (manual: $0.int(1)! != 0, bytes: $0.int(2)!))
        }
        let rust = Dictionary(uniqueKeysWithValues: rows)
        for (id, row) in rust where loan.downloads[id] != row.manual {
            // Without the whole file, a queued or failed Download stays as it was.
            guard files.stored(id, bytes: row.bytes) != nil else { continue }
            manifest.statuses[id] = DownloadStatus(phase: .stored, manual: row.manual, received: row.bytes, total: row.bytes)
        }
        for id in loan.downloads.keys where rust[id] == nil {
            try files.remove(id)
            manifest.statuses.removeValue(forKey: id)
            manifest.sources.removeValue(forKey: id)
        }
        try manifest.save(in: audio)
    }

    // MARK: What each side recorded

    static func position(_ storage: SQLite, _ schema: String) throws -> Position {
        func digest(_ sql: String) throws -> String {
            let rows = try storage.query(sql).map { row in row.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" } }
            return try SHA256.hash(data: JSONEncoder().encode(rows)).map { String(format: "%02x", $0) }.joined()
        }
        // Without the reader marker Swift replays the catalogue from the start, whatever cursor it saved.
        let reader = try storage.meta("catalogueReaderV6", in: schema) == "true"
        return try Position(
            sequence: storage.count("sequence", in: schema) ?? 0,
            catalogueCursor: reader ? storage.count("catalogueCursor", in: schema) : nil,
            userCursor: userCursor(storage, schema),
            outbox: digest("SELECT seq, id FROM \(schema).outbox ORDER BY seq"),
            history: digest("SELECT count(*) AS n, max(seq) AS last FROM \(schema).local_operation"),
            feeds: digest("SELECT subscription_id, checked_at, failures, etag, last_modified FROM \(schema).feed_state ORDER BY 1"),
            catalogueRevision: storage.number("SELECT catalogue FROM \(schema).library_revision"))
    }

    private static func deltaApplies(_ storage: SQLite, _ schema: String) throws -> Bool {
        let base = try storage.count("userCursor", in: schema)
        return try base != nil && storage.count("compactedCursor", in: schema) == base
    }

    private static func userCursor(_ storage: SQLite, _ schema: String) throws -> Int64? {
        guard let base = try storage.count("userCursor", in: schema) else { return nil }
        return try deltaApplies(storage, schema) ? max(base, storage.count("userCursorDelta", in: schema) ?? 0) : base
    }

    /// As `LocalDatabase.confirmedState()`, which would open the file for writing.
    private static func confirmedState(_ storage: SQLite) throws -> State {
        let base = try storage.meta("confirmedState", in: "swift").map { try ProtocolJSON.decode(State.self, from: $0) } ?? .initial()
        guard try deltaApplies(storage, "swift"), let raw = try storage.meta("confirmedDelta", in: "swift") else { return base }
        return StateRules.replay(base, operations: try ProtocolJSON.decode([Operation].self, from: raw)).state
    }
}

extension LocalDatabase {
    fileprivate func merge(_ loan: SharedLibraryHandoff.Loan, from copy: String,
                           reached: @Sendable (SharedLibraryHandoff.ReturnStep) throws -> Void) throws {
        typealias Refused = SharedLibraryHandoff.Refused
        // The copy is deleted once this commits.
        try storage.commitDurably()
        try storage.execute("ATTACH ? AS rust", [.text(copy)])
        defer { try? storage.execute("DETACH rust") }
        try storage.transaction {
            guard try SharedLibraryHandoff.position(storage, "main") == loan.position else {
                throw Refused(.changed, "Swift changed this Library while it was lent to Rust")
            }
            let rust = { [storage] (key: String) in try storage.meta(key, in: "rust") }
            let sequence = try storage.count("nextSequence", in: "rust") ?? 0
            let catalogue = try storage.count("libraryCursor", in: "rust")
            let user = try storage.count("userCursor", in: "rust")
            guard try loan.deviceId == nil || rust("deviceId") == loan.deviceId else {
                throw Refused(.changed, "The Library now belongs to another Device")
            }
            // Any of these would replay changes this Library already holds.
            guard sequence >= loan.position.sequence, (catalogue ?? -1) >= (loan.position.catalogueCursor ?? -1),
                  (user ?? -1) >= (loan.position.userCursor ?? -1) else {
                throw Refused(.changed, "Rust's sequence or a cursor moved backwards")
            }
            try SharedLibraryHandoff.requireUnusedSequence(sequence, storage, "rust")
            try requireWholeHistory(loan, next: sequence)

            try mergeCatalogue()
            try reached(.catalogue)

            var rows: StateRows = [:]
            for table in SharedLibraryHandoff.stateTables { rows[table] = try storage.query("SELECT * FROM rust.\(table) ORDER BY rowid") }
            let state = try StateIndex.rowsToState(rows)
            try ProtocolValidation.validateDownloadRules(state)
            try writeStateRows(StateIndex.stateToRows(state), from: storage.stateRows(includingEntryIndex: true), scoped: false)
            // Rust only appends to these, and removes what the server accepted. The row numbers stay in order.
            try storage.execute("DELETE FROM main.outbox WHERE id NOT IN (SELECT id FROM rust.outbox)")
            for table in ["outbox", "local_operation"] {
                try storage.execute("INSERT INTO main.\(table) SELECT * FROM rust.\(table) WHERE id NOT IN (SELECT id FROM main.\(table)) ORDER BY seq")
            }
            try reached(.state)

            try storage.setMeta("sequence", String(sequence))
            try storage.setMeta("deviceId", rust("deviceId"))
            if try getMeta("registeredAt") == nil { try storage.setMeta("registeredAt", rust("deviceRegisteredAt")) }
            if let catalogue {
                try storage.setMeta("catalogueCursor", String(catalogue))
                try storage.setMeta("catalogueReaderV6", "true")
                if try rust("librarySyncCompleted") == "true" { try storage.setMeta("initialCatalogueComplete", "true") }
            }
            if !loan.standalone {
                for key in ["registered", "serverProtocolVersion", "confirmedState", "userCursor"] { try storage.setMeta(key, rust(key)) }
                try storage.execute("DELETE FROM sync_meta WHERE key IN (\(SharedLibraryHandoff.swiftSyncKeys))")
                // Have the next pull rebuild State from the confirmed one instead of trusting the tables.
                try storage.setMeta("stateTablesUnsynced", "true")
                // Rust doesn't record what it tried to push. Merging a report the server already has into a
                // later one would count its listening twice, so treat the whole queue as sent.
                let last = try storage.number("SELECT coalesce(max(seq), 0) FROM main.outbox")
                if try last > (storage.count("pushedOutboxSeq") ?? 0) { try storage.setMeta("pushedOutboxSeq", String(last)) }
            }
            // Rust keeps no error text, so only a feed it didn't check again keeps Swift's.
            try storage.execute("""
                INSERT INTO feed_state (subscription_id, checked_at, failures, etag, last_modified)
                SELECT subscription_id, checked_at, failures, etag, last_modified FROM rust.feed_poll WHERE true
                ON CONFLICT (subscription_id) DO UPDATE SET checked_at = excluded.checked_at, failures = excluded.failures,
                    etag = excluded.etag, last_modified = excluded.last_modified, last_error = NULL
                WHERE feed_state.checked_at IS NOT excluded.checked_at OR feed_state.failures IS NOT excluded.failures
                    OR feed_state.etag IS NOT excluded.etag OR feed_state.last_modified IS NOT excluded.last_modified
                """)
            try reached(.metadata)
            try storage.setMeta(SharedLibraryHandoff.returnedKey, loan.id)
            try reached(.merged)
        }
    }

    /// Only rows that differ are written, so other Episodes keep their packed notes and search entries.
    /// Swift's triggers queue the rest for its own index worker and for Spotlight.
    private func mergeCatalogue() throws {
        // Neither client deletes these, so a gap means the copy is damaged.
        let columns = try (podcasts: storage.columns("subscription", in: "main"),
                           episodes: storage.columns("episode", in: "main").filter { !["description", "description_folded"].contains($0) })
        for (table, missing) in try [
            ("subscription", storage.number("SELECT count(*) FROM main.subscription WHERE id NOT IN (SELECT id FROM rust.subscription)")),
            ("episode", SharedLibraryBulk.findChangedEpisodes(columns: columns.episodes, in: storage)),
        ] where missing > 0 { throw SharedLibraryHandoff.Refused(.changed, "Rust's copy is missing \(missing) \(table) rows") }

        func merge(_ table: String, _ columns: [String], from rows: String, notes: Bool) throws {
            try storage.execute("""
                INSERT INTO main.\(table) (\(columns.joined(separator: ", "))\(notes ? ", description" : ""))
                SELECT \(columns.map { "r." + $0 }.joined(separator: ", "))\(notes ? ", ''" : "")
                FROM \(rows) LEFT JOIN main.\(table) m ON m.id = r.id
                WHERE \(columns.map { "m.\($0) IS NOT r.\($0)" }.joined(separator: " OR "))
                ON CONFLICT (id) DO UPDATE SET \(columns.filter { $0 != "id" }.map { "\($0) = excluded.\($0)" }.joined(separator: ", "))
                """)
        }
        let changed = "temp.rust_changed c CROSS JOIN rust.episode r ON r.rowid = c.row"
        try merge("subscription", columns.podcasts, from: "rust.subscription r", notes: false)
        // Episodes can have passed their GUIDs on to each other, which no order of the rows allows for.
        try storage.execute("""
            UPDATE main.episode SET guid = 'given up by ' || id WHERE id IN (
                SELECT r.id FROM \(changed) JOIN main.episode m ON m.id = r.id WHERE m.guid IS NOT r.guid)
            """)
        try merge("episode", columns.episodes, from: changed, notes: true)
        try storage.execute("""
            INSERT INTO main.episode_notes (episode_id, title_folded, description, description_folded)
            SELECT r.id, '', r.description, '' FROM \(changed) LEFT JOIN main.episode_notes n ON n.episode_id = r.id
            WHERE n.description IS NOT r.description
            ON CONFLICT (episode_id) DO UPDATE SET title_folded = '', description = excluded.description,
                description_folded = '', search_pending = 1
            """)
    }

    /// Bring-over must find each of Rust's edits once and in order, or it would send the server a
    /// different Library from the one on this Device.
    private func requireWholeHistory(_ loan: SharedLibraryHandoff.Loan, next: Int64) throws {
        typealias Refused = SharedLibraryHandoff.Refused
        let older = try storage.number("""
            SELECT count(*) FROM (SELECT * FROM main.local_operation EXCEPT SELECT * FROM rust.local_operation WHERE seq <= ?)
            """, [.integer(loan.lastHistoryRow)])
        guard older == 0 else { throw Refused(.changed, "Older standalone edits changed while Rust had the Library") }
        let added = try storage.read("SELECT id, operation FROM rust.local_operation WHERE seq > ? ORDER BY seq", [.integer(loan.lastHistoryRow)]) {
            ($0.text(0)!, try ProtocolJSON.decode(Operation.self, from: $0.text(1)!))
        }
        guard loan.standalone else {
            guard added.isEmpty else { throw Refused(.changed, "Rust made standalone edits in a paired Library") }
            return
        }
        guard try storage.meta("registered", in: "rust") != "true", try storage.meta("userCursor", in: "rust") == nil,
              try storage.number("SELECT count(*) FROM rust.outbox") == 0 else {
            throw Refused(.changed, "Rust used a standalone Library as a paired one")
        }
        let device = try storage.meta("deviceId", in: "rust")
        var expected = loan.position.sequence
        var requested: Operation?
        for (id, edit) in added {
            guard edit.id == id, edit.deviceId == device else { throw Refused(.changed, "A standalone edit by Rust isn't this Device's") }
            // Marking a Podcast Played also records each Episode it marked, under the same sequence.
            if case let .markPlayed(episode, _) = edit.change, let requested, case .markSubscriptionPlayed = requested.change,
               edit.sequence == requested.sequence, edit.id == "\(requested.id):\(episode)" { continue }
            guard edit.sequence == expected else { throw Refused(.changed, "A standalone edit by Rust is missing or repeated") }
            requested = edit
            expected += 1
        }
        guard expected == next else { throw Refused(.changed, "A standalone edit by Rust is missing") }
    }
}

/// Converting a Library has nothing to do with its server.
final class NoSecrets: CoreSecretsStore {
    func read(account: String) throws -> String? { nil }
    func write(account: String, secret: String) throws { throw CoreFfiError.Message(detail: "A handoff must not change credentials") }
    func delete(account: String) throws { throw CoreFfiError.Message(detail: "A handoff must not change credentials") }
}
