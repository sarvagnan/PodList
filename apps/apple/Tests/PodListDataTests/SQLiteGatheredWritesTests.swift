import Foundation
import os
import SQLite3
import Testing
@testable import PodListData

@Suite("Gathered writes of a new file", .serialized)
struct SQLiteGatheredWritesTests {
    private static func directory() throws -> URL {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent("gathered-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory
    }
    private static func open(_ url: URL, vfs: String?, pageSize: Int) throws -> SQLite {
        let storage = try SQLite(path: url.path, vfs: vfs)
        for setting in ["page_size = \(pageSize)", "journal_mode = DELETE", "synchronous = FULL", "cache_size = 8"] { try storage.execute("PRAGMA \(setting)") }
        return storage
    }

    /// Work that grows, moves, shrinks and takes back pages, with a cache so small that nearly every page is
    /// written and read again within its transaction.
    @Test("A file is the same as without it, byte for byte", arguments: zip([1, 7, 1024, 64, 7], [4096, 4096, 4096, 512, 16384]))
    func sameFile(pages: Int, pageSize: Int) throws {
        let directory = try Self.directory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let files = ["plain", "gathered"].map { directory.appendingPathComponent($0) }
        let both = try [Self.open(files[0], vfs: nil, pageSize: pageSize), Self.open(files[1], vfs: SQLiteGatheredWrites.vfs(pages: pages), pageSize: pageSize)]
        var random = Seeded(state: UInt64(pages * pageSize))
        let run = { (sql: String) in for storage in both { try storage.execute(sql) } }
        try run("CREATE TABLE notes (id INTEGER PRIMARY KEY, key TEXT UNIQUE, body BLOB)")
        for round in 0..<8 {
            try run("BEGIN IMMEDIATE")
            for _ in 0..<60 {
                let id = Int.random(in: 1...400, using: &random), size = Int.random(in: 0...(id % 9 == 0 ? 60_000 : 900), using: &random)
                switch Int.random(in: 0..<10, using: &random) {
                case 0: try run("DELETE FROM notes WHERE id BETWEEN \(id) AND \(id + 5)")
                case 1: try run("SAVEPOINT part"); try run("UPDATE notes SET body = zeroblob(\(size)) WHERE id > \(id)"); try run("ROLLBACK TO part"); try run("RELEASE part")
                case 2...4: try run("UPDATE notes SET body = CAST(printf('%.*c', \(size), 'u') AS BLOB) WHERE id BETWEEN \(id) AND \(id + 9)")
                default: try run("INSERT OR REPLACE INTO notes VALUES (\(id), 'key \(id * 7919 % 401)', CAST(printf('%.*c', \(size), 'i') AS BLOB))")
                }
            }
            #expect(try both[0].query("SELECT id, key, length(body), hex(substr(body, 1, 4)) FROM notes ORDER BY key") == both[1].query("SELECT id, key, length(body), hex(substr(body, 1, 4)) FROM notes ORDER BY key"))
            try run(round % 3 == 2 ? "ROLLBACK" : "COMMIT")
            #expect(try both[1].text("PRAGMA integrity_check") == "ok")
            // What a commit has written is in the file, not still here.
            #expect(try Data(contentsOf: files[0]) == Data(contentsOf: files[1]), "round \(round)")
        }
        try run("DELETE FROM notes WHERE id > 20")
        try run("VACUUM")
        #expect(try Data(contentsOf: files[0]) == Data(contentsOf: files[1]))
    }

    @Test("A crash before the commit leaves what was there, however little of the rest was written", arguments: [1, 16, 1024])
    func crash(pages: Int) throws {
        let directory = try Self.directory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appendingPathComponent("library"), crashed = directory.appendingPathComponent("crashed")
        let storage = try Self.open(file, vfs: SQLiteGatheredWrites.vfs(pages: pages), pageSize: 4096)
        try storage.execute("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)")
        try storage.execute("""
            INSERT INTO notes WITH RECURSIVE n(value) AS (SELECT 1 UNION ALL SELECT value + 1 FROM n WHERE value < 200)
            SELECT value, printf('%.*c', 3000, 'a') FROM n
            """)
        try storage.execute("BEGIN IMMEDIATE")
        try storage.execute("UPDATE notes SET body = printf('%.*c', 9000, 'b')")
        for end in ["", "-journal"] { try FileManager.default.copyItem(atPath: file.path + end, toPath: crashed.path + end) }
        try storage.execute("ROLLBACK")
        let after = try SQLite(path: crashed.path)
        #expect(try after.text("PRAGMA integrity_check") == "ok")
        #expect(try after.number("SELECT count(*) FROM notes WHERE body = printf('%.*c', 3000, 'a')") == 200)
    }

    @Test("A write that fails later still fails the transaction, and the file can be recovered", arguments: [1, 16, 1024])
    func failedWrite(pages: Int) throws {
        let directory = try Self.directory()
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appendingPathComponent("library")
        do {
            let storage = try Self.open(file, vfs: SQLiteGatheredWrites.vfs(pages: pages, over: FullDisk.vfs), pageSize: 4096)
            try storage.execute("CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT)")
            try storage.execute("INSERT INTO notes VALUES (1, 'kept')")
            FullDisk.isFull.withLock { $0 = true }
            defer { FullDisk.isFull.withLock { $0 = false } }
            #expect(throws: DatabaseFailure.self) {
                try storage.execute("BEGIN IMMEDIATE")
                for _ in 0..<200 { try storage.execute("INSERT INTO notes (body) VALUES (printf('%.*c', 9000, 'b'))") }
                try storage.execute("COMMIT")
            }
        }
        let after = try SQLite(path: file.path)
        #expect(try after.text("PRAGMA integrity_check") == "ok")
        #expect(try after.query("SELECT body FROM notes") == [["body": .text("kept")]])
    }
}

private struct Seeded: RandomNumberGenerator {
    var state: UInt64
    mutating func next() -> UInt64 {
        state = state &* 6364136223846793005 &+ 1442695040888963407
        return (state ^ (state >> 29)) &* 0xbf58476d1ce4e5b9
    }
}

/// SQLite's own file code, except that a database can't be written while `isFull`.
private enum FullDisk {
    static let isFull = OSAllocatedUnfairLock(initialState: false)
    nonisolated(unsafe) private static var full: UnsafePointer<sqlite3_io_methods>?
    nonisolated(unsafe) private static var write: (@convention(c) (UnsafeMutablePointer<sqlite3_file>?, UnsafeRawPointer?, Int32, Int64) -> Int32)?
    nonisolated(unsafe) static let vfs: UnsafeMutablePointer<sqlite3_vfs> = {
        let vfs = UnsafeMutablePointer<sqlite3_vfs>.allocate(capacity: 1)
        vfs.initialize(to: sqlite3_vfs_find(nil).pointee)
        vfs.pointee.zName = UnsafePointer(strdup("full-disk"))
        vfs.pointee.xOpen = { _, path, file, flags, outFlags in
            let base = sqlite3_vfs_find(nil)!
            let status = base.pointee.xOpen(base, path, file, flags, outFlags)
            guard status == SQLITE_OK, flags & SQLITE_OPEN_MAIN_DB != 0 else { return status }
            if full == nil {
                write = file!.pointee.pMethods.pointee.xWrite
                let methods = UnsafeMutablePointer<sqlite3_io_methods>.allocate(capacity: 1)
                methods.initialize(to: file!.pointee.pMethods.pointee)
                methods.pointee.xWrite = { isFull.withLock { $0 } ? SQLITE_FULL : write!($0, $1, $2, $3) }
                full = UnsafePointer(methods)
            }
            file!.pointee.pMethods = full
            return status
        }
        return vfs
    }()
}
