import Foundation
import PodListCore
import Synchronization

/// This Library is lent to Rust, or a return didn't finish. Settle it before opening it here.
package struct LibraryLent: Error, CustomStringConvertible {
    package let description = "This Library is in use by the shared engine. Take it back before opening it here."
}

/// Keeps every Swift build from changing a Library's own file while Rust has a copy of it.
///
/// The record says which copy, and one trigger per table and kind of write refuses the write itself.
/// Both are in the database, so they also stop a connection that was already open, a second copy of the
/// app, an extension, and a build from before this existed. The last two don't have the function that
/// the triggers ask, which fails the write too. Only the handoff's own connection may pass.
///
/// SQLite can't put a trigger on the search tables. Nothing writes those without also writing a table
/// that has one.
struct LibraryFence: Codable, Equatable {
    /// The same as its `Loan`.
    var id = UUID().uuidString
    /// The copy is complete, so its edits may be the only ones of their kind. Without this, a missing
    /// copy only means that a conversion stopped halfway.
    var lent = false

    static let key = "sharedLibraryOwner"
    private static let prefix = "shared_library_fence"

    static func read(_ storage: SQLite) throws -> Self? {
        guard try storage.number("SELECT count(*) FROM main.sqlite_master WHERE name = 'sync_meta'") > 0,
              let raw = try storage.meta(key) else { return nil }
        // An unreadable record is still someone's claim.
        return try ProtocolJSON.decode(Self.self, from: raw)
    }

    func raise(on storage: SQLite) throws {
        try storage.transaction {
            guard try Self.read(storage) == nil else { throw LibraryLent() }
            try save(in: storage)
            // Neither virtual tables nor the ones that belong to them.
            for table in try storage.read("SELECT name FROM pragma_table_list WHERE schema = 'main' AND type = 'table' AND name NOT GLOB 'sqlite_*'", map: { $0.text(0)! }) {
                for write in ["INSERT", "UPDATE", "DELETE"] {
                    try storage.execute("""
                        CREATE TRIGGER "\(Self.prefix)_\(table)_\(write.lowercased())" BEFORE \(write) ON "\(table)"
                        WHEN podlist_may_pass_fence() = 0 BEGIN SELECT RAISE(ABORT, 'This Library is in use by the shared engine'); END
                        """)
                }
            }
        }
    }

    func save(in storage: SQLite) throws { try storage.setMeta(Self.key, ProtocolJSON.encode(self)) }

    static func lower(on storage: SQLite) throws {
        guard try read(storage) != nil else { return }
        try storage.transaction {
            for name in try storage.read("SELECT name FROM main.sqlite_master WHERE type = 'trigger' AND name GLOB '\(prefix)_*'", map: { $0.text(0)! }) {
                try storage.execute("DROP TRIGGER \"\(name)\"")
            }
            try storage.setMeta(key, nil)
        }
    }
}

/// One process at a time converts, returns or recovers a Library. The system lets go of this when a
/// process ends, however it ends.
final class HandoffLock {
    private let file: Int32

    init(library: String) throws {
        file = open(library + ".handoff-lock", O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        guard file >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        guard flock(file, LOCK_EX | LOCK_NB) == 0 else {
            close(file)
            throw SharedLibraryHandoff.Refused(.busy, "Another copy of PodList is already moving this Library")
        }
    }

    deinit {
        // Closing isn't enough: a process that is just starting has a copy of this file, and the lock with it.
        flock(file, LOCK_UN)
        close(file)
    }
}

/// Held by each process that has a Library open in the shared engine, for as long as it does. Another
/// process then can't take the Library back or give up the copy, which would leave this one with a file
/// that is no longer the Library. The system lets go of this when a process ends, however it ends.
///
/// Any number of processes can use the copy together. One process counts once, whatever it has open, so
/// it can always take back what it uses itself. Only take this, and ask about it, under a `HandoffLock`.
///
/// Builds from before this existed don't ask. `LocalDatabase.releaseIfTakenBack` is for those.
final class SharedCopyUse: Sendable {
    #if os(macOS)
    static let isNeeded = true
    #else
    /// The system runs one copy of the app, and ends an app that is suspended with a file locked
    /// (`0xdead10cc`). Its extensions never open a Library.
    static let isNeeded = false
    #endif

    private struct Lock { let file: Int32; var users = 1 }
    private static let locks = Mutex([String: Lock]())
    private let path: String
    private let held: Mutex<Bool>

    init(library: String) throws {
        path = library + ".in-use"
        held = Mutex(Self.isNeeded)
        guard Self.isNeeded else { return }
        try Self.locks.withLock { locks in
            guard locks[path] == nil else { return locks[path]!.users += 1 }
            let file = try Self.open(path)
            guard flock(file, LOCK_SH | LOCK_NB) == 0 else {
                defer { close(file) }
                throw Self.failure()
            }
            locks[path] = Lock(file: file)
        }
    }

    deinit { release() }

    func release() {
        guard held.withLock({ held in defer { held = false }; return held }) else { return }
        Self.locks.withLock { locks in
            locks[path]!.users -= 1
            guard let lock = locks[path], lock.users == 0 else { return }
            locks[path] = nil
            Self.unlock(lock.file)
        }
    }

    /// Nobody can begin to use the copy after this, because that needs the caller's `HandoffLock`.
    static func requireNoOthers(library: String) throws {
        guard isNeeded else { return }
        let path = library + ".in-use"
        try locks.withLock { locks in
            let own = locks[path]?.file, file = try own ?? open(path)
            defer { if own == nil { unlock(file) } }
            let alone = flock(file, LOCK_EX | LOCK_NB) == 0, refusal = alone ? nil : failure()
            // Asking for the other kind can lose the one that this process had.
            if own != nil, flock(file, LOCK_SH | LOCK_NB) != 0 { throw failure() }
            if let refusal { throw refusal }
        }
    }

    private static func open(_ path: String) throws -> Int32 {
        let file = Darwin.open(path, O_CREAT | O_RDWR | O_CLOEXEC, 0o600)
        guard file >= 0 else { throw POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        return file
    }

    private static func failure() -> any Error {
        guard errno == EWOULDBLOCK else { return POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO) }
        return SharedLibraryHandoff.Refused(.inUse, "Another copy of PodList has this Library open in the shared engine")
    }

    private static func unlock(_ file: Int32) {
        // As for `HandoffLock`.
        flock(file, LOCK_UN)
        close(file)
    }
}

extension SQLite {
    /// Commits reach the drive, not only its cache. Losing power must never leave a deleted copy and an
    /// uncommitted merge.
    func commitDurably() throws {
        try execute("PRAGMA synchronous = FULL")
        try execute("PRAGMA fullfsync = ON")
        try execute("PRAGMA checkpoint_fullfsync = ON")
    }

    func text(_ sql: String, _ params: [SQLValue] = []) throws -> String? { try read(sql, params) { $0.text(0) }.first ?? nil }
    func number(_ sql: String, _ params: [SQLValue] = []) throws -> Int64 { try read(sql, params) { $0.int(0)! }.first! }
    func columns(_ table: String, in schema: String) throws -> [String] {
        try read("SELECT name FROM pragma_table_info(?, ?) ORDER BY cid", [.text(table), .text(schema)]) { $0.text(0)! }
    }
    func meta(_ key: String, in schema: String = "main") throws -> String? {
        try text("SELECT value FROM \(schema).sync_meta WHERE key = ?", [.text(key)])
    }
    func setMeta(_ key: String, _ value: String?) throws {
        guard let value else { return try execute("DELETE FROM main.sync_meta WHERE key = ?", [.text(key)]) }
        try execute("""
            INSERT INTO main.sync_meta (key, value) VALUES (?, ?)
            ON CONFLICT (key) DO UPDATE SET value = excluded.value WHERE sync_meta.value IS NOT excluded.value
            """, [.text(key), .text(value)])
    }
    /// Both clients would read an unreadable value as zero and start again.
    func count(_ key: String, in schema: String = "main") throws -> Int64? {
        guard let raw = try meta(key, in: schema) else { return nil }
        guard let value = Int64(raw), value >= 0 else { throw SharedLibraryHandoff.Refused(.changed, "\(key) isn't a number") }
        return value
    }
}
