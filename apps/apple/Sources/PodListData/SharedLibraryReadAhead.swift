import Foundation
import SQLite3

/// Asks for the parts of Swift's file that a handoff is about to read, so that they are in memory by then.
///
/// SQLite reads a page only when it needs it. A table that grew over years, and its indexes, are spread over
/// the whole file, and one at a time those reads take longer than all the work on them. The disk can do many
/// at once. Nothing depends on what this reads, or on whether it can.
final class SharedLibraryReadAhead: @unchecked Sendable {
    private struct Piece {
        let from: Int64
        var count: Int
    }

    /// SQLite's own file code can't be asked for 128 KB or more at once.
    private static let readBytes = 64 << 10
    /// They only wait for the disk. While the copy is written, fewer wouldn't get their share of it.
    private static let threads = 8
    private static let areaBytes = 1 << 20
    /// How far to be ahead of whoever reads the notes. 64 MB of them.
    private static let areasAhead = 64

    private let library: String
    /// How many pieces a thread takes. Leaves that follow each other are mostly near each other, and the
    /// system reads ahead for a thread that stays in one area. One at a time is three times slower.
    private let atOnce: Int
    private let pieces: [Piece]
    private let turn = NSCondition()
    // Everything below is only used with `turn` locked.
    private var next = 0
    private var limit: Int
    private var running: Int

    /// These tables and indexes, one after another, without what is in overflow pages.
    static func leaves(of names: [String], in library: String) -> SharedLibraryReadAhead {
        SharedLibraryReadAhead(library, names, atOnce: 64) { leaves, pageSize in
            var pieces: [Piece] = []
            for leaf in leaves {
                if let last = pieces.last, last.from + Int64(last.count) == leaf, last.count + pageSize <= readBytes {
                    pieces[pieces.count - 1].count += pageSize
                } else { pieces.append(Piece(from: leaf, count: pageSize)) }
            }
            return (pieces, pieces.count)
        }
    }

    /// The notes, in the order of their rows. `reached` says how far their reader is. Long notes are mostly
    /// beside the page that they begin in, so this reads all around it.
    static func notes(of library: String) -> SharedLibraryReadAhead {
        SharedLibraryReadAhead(library, ["episode_notes"], atOnce: 1) { leaves, _ in
            var seen: Set<Int64> = []
            let areas = leaves.map { $0 / Int64(areaBytes) }.filter { seen.insert($0).inserted }
            return (areas.map { Piece(from: $0 * Int64(areaBytes), count: areaBytes) }, areasAhead)
        }
    }

    private init(_ library: String, _ names: [String], atOnce: Int, _ plan: ([Int64], Int) -> ([Piece], Int)) {
        (self.library, self.atOnce) = (library, atOnce)
        let found = try? Self.findLeaves(of: names, in: library)
        (pieces, limit) = found.map { plan($0.offsets, $0.pageSize) } ?? ([], 0)
        running = pieces.isEmpty ? 0 : Self.threads
        for _ in 0..<running {
            let thread = Thread { [self] in
                try? read()
                turn.withLock {
                    running -= 1
                    turn.broadcast()
                }
            }
            thread.name = "Library handoff"
            thread.qualityOfService = .userInitiated
            thread.start()
        }
    }

    /// `part` of the reading is done, from 0 to 1.
    func reached(_ part: Double) {
        turn.withLock {
            limit = max(limit, Int(part * Double(pieces.count)) + Self.areasAhead)
            turn.broadcast()
        }
    }

    /// Returns once no thread uses the file any more. Each first finishes the pieces that it took.
    func stop() {
        turn.withLock {
            next = pieces.count
            turn.broadcast()
            while running > 0 { turn.wait() }
        }
    }

    private func read() throws {
        // A connection for each thread, because SQLite's open files aren't made for more than one. A file
        // opened without SQLite would take SQLite's locks with it when it is closed.
        let storage = try SQLite(path: library, readOnly: true)
        let buffer = UnsafeMutableRawPointer.allocate(byteCount: Self.readBytes, alignment: 16)
        defer { buffer.deallocate() }
        while case let claimed = claim(), !claimed.isEmpty {
            for piece in claimed { for start in stride(from: 0, to: piece.count, by: Self.readBytes) {
                try storage.readFile(into: buffer, count: min(Self.readBytes, piece.count - start), at: piece.from + Int64(start))
            } }
        }
    }

    private func claim() -> ArraySlice<Piece> {
        turn.withLock {
            while next >= limit, next < pieces.count { turn.wait() }
            let first = next
            next = min(first + atOnce, pieces.count)
            return pieces[first..<next]
        }
    }

    // MARK: B-trees

    /// Where the leaves of these tables and indexes are, each in order. Only the pages above them are read.
    /// See "Database File Format", 1.6. This looks past the write-ahead log, so a page may be an old one.
    private static func findLeaves(of names: [String], in library: String) throws -> (offsets: [Int64], pageSize: Int) {
        let storage = try SQLite(path: library, readOnly: true)
        let pageSize = Int(try storage.number("PRAGMA page_size")), pages = try storage.number("PRAGMA page_count")
        let page = UnsafeMutableRawBufferPointer.allocate(byteCount: pageSize, alignment: 16)
        defer { page.deallocate() }
        let number = { (at: Int) in Int64(UInt32(bigEndian: page.loadUnaligned(fromByteOffset: at, as: UInt32.self))) }
        var offsets: [Int64] = []
        for name in names {
            var level = try storage.read("SELECT rootpage FROM sqlite_master WHERE name = ?", [.text(name)]) { $0.int(0)! }
            // Every leaf is at the same depth, and none is this deep.
            for _ in 0..<20 {
                var below: [Int64] = []
                for current in level where current > 0 && current <= pages {
                    try storage.readFile(into: page.baseAddress!, count: pageSize, at: (current - 1) * Int64(pageSize))
                    let header = current == 1 ? 100 : 0
                    guard [2, 5].contains(page[header]) else { break }
                    let cells = Int(page[header + 3]) << 8 | Int(page[header + 4])
                    guard header + 12 + 2 * cells <= pageSize else { continue }
                    for cell in 0..<cells {
                        let at = Int(page[header + 12 + 2 * cell]) << 8 | Int(page[header + 13 + 2 * cell])
                        if at + 4 <= pageSize { below.append(number(at)) }
                    }
                    below.append(number(header + 8))
                }
                if below.isEmpty { break }
                level = below
            }
            offsets += level.map { ($0 - 1) * Int64(pageSize) }
        }
        return (offsets, pageSize)
    }
}
