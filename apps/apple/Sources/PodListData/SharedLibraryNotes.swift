import Compression
import Foundation
import PodListDomain

/// Reads the notes of every Episode in Swift's file as Rust stores them, in the order of the rows, on a thread
/// of its own. So the next ones are found, unpacked and folded while SQLite writes the last ones. More threads
/// would only wait for each other: in this build of SQLite every connection shares one lock for its cache.
///
/// Nothing may write to Swift's file meanwhile, because this has a connection of its own.
final class SharedLibraryNotes: @unchecked Sendable {
    struct Row {
        let row: Int64
        let id, notes, folded: Range<Int>
    }

    /// The rows after `after`, up to and including `last`.
    final class Part {
        fileprivate(set) var after: Int64 = 0, last: Int64 = 0
        fileprivate(set) var rows: [Row] = []
        private var bytes = UnsafeMutableRawBufferPointer.allocate(byteCount: SharedLibraryNotes.partBytes + (64 << 10), alignment: 16)
        fileprivate private(set) var used = 0

        deinit { bytes.deallocate() }
        func text(_ range: Range<Int>) -> UnsafeRawBufferPointer { UnsafeRawBufferPointer(rebasing: bytes[range]) }

        fileprivate func clear() {
            rows.removeAll(keepingCapacity: true)
            used = 0
        }

        /// `write` gets this much room, and says how much of it it used.
        fileprivate func append(upTo count: Int, _ write: (UnsafeMutableRawBufferPointer) throws -> Int) rethrows -> Range<Int> {
            if bytes.count - used < count {
                let larger = UnsafeMutableRawBufferPointer.allocate(byteCount: 2 * used + count, alignment: 16)
                larger.copyMemory(from: UnsafeRawBufferPointer(rebasing: bytes[..<used]))
                bytes.deallocate()
                bytes = larger
            }
            let start = used
            used += try write(UnsafeMutableRawBufferPointer(rebasing: bytes[start..<start + count]))
            return start..<used
        }

        fileprivate func append(_ row: Int64, of values: SQLiteValues) throws -> Range<Int> {
            let count = try values.move(to: row)
            return try append(upTo: count) {
                try values.read(into: $0)
                return count
            }
        }

        fileprivate func append(_ source: UnsafeRawBufferPointer) -> Range<Int> {
            append(upTo: source.count) {
                $0.copyMemory(from: source)
                return source.count
            }
        }
    }

    private static let partBytes = 1 << 20
    /// Parts that are ready but not written yet. Reading waits when there are more.
    private static let heldParts = 4

    private let library: String
    private let rowsAtOnce: Int
    // Only the reading thread uses these two.
    private let unpacking = UnsafeMutablePointer<UInt8>.allocate(capacity: compression_decode_scratch_buffer_size(COMPRESSION_LZFSE))
    private var packed = UnsafeMutableRawBufferPointer.allocate(byteCount: 64 << 10, alignment: 16)

    private let turn = NSCondition()
    // Everything below is only used with `turn` locked.
    private var ready: [Part] = []
    private var spare = (0..<heldParts).map { _ in Part() }
    private var isRunning = true
    private var stopped = false
    private var failure: (any Error)?

    init(library: String, rowsAtOnce: Int) {
        (self.library, self.rowsAtOnce) = (library, rowsAtOnce)
        let thread = Thread { [self] in
            let result = Result { try readRows() }
            turn.withLock {
                if case let .failure(error) = result { failure = error }
                isRunning = false
                turn.broadcast()
            }
        }
        thread.name = "Library handoff"
        thread.qualityOfService = .userInitiated
        thread.start()
    }

    deinit {
        unpacking.deallocate()
        packed.deallocate()
    }

    /// Returns once nothing here uses Swift's file any more. Call this however the copy ends.
    func stop() {
        turn.withLock {
            stopped = true
            turn.broadcast()
            while isRunning { turn.wait() }
        }
    }

    /// Hands over the next part, or returns false after the last one. The part is used again afterwards.
    func next(_ write: (Part) throws -> Void) throws -> Bool {
        let part: Part? = try turn.withLock {
            while ready.isEmpty, isRunning { turn.wait() }
            if let failure { throw failure }
            return ready.isEmpty ? nil : ready.removeFirst()
        }
        guard let part else { return false }
        try write(part)
        part.clear()
        turn.withLock {
            spare.append(part)
            turn.broadcast()
        }
        return true
    }

    // MARK: Reading

    private struct Stopped: Error {}

    private func readRows() throws {
        let ahead = SharedLibraryReadAhead.notes(of: library)
        defer { ahead.stop() }
        let storage = try SQLite(path: library, readOnly: true)
        try storage.execute("PRAGMA cache_size = -2048")
        let first = try storage.number("SELECT coalesce(min(rowid), 0) FROM episode"), last = try storage.number("SELECT coalesce(max(rowid), 0) FROM episode")
        var part = try take(after: .min)
        // SQLite's memory has one lock for the whole process, so a copy of each value there would hold up the
        // writer too.
        let notes = storage.values(of: "episode_notes", "description"), folded = storage.values(of: "episode_notes", "description_folded")
        // Swift gives an Episode and its notes the same number, but nothing makes sure of that. By number they
        // are in order, and by ID they would be anywhere.
        try storage.scan("""
            SELECT e.rowid, e.id, n.search_id, typeof(n.description_folded) = 'blob' FROM episode e LEFT JOIN episode_notes n ON n.search_id = coalesce(
                (SELECT search_id FROM episode_notes WHERE search_id = e.rowid AND episode_id = e.id),
                (SELECT search_id FROM episode_notes WHERE episode_id = e.id))
            ORDER BY e.rowid
            """, []) { row in
            if part.rows.count == rowsAtOnce || part.used >= Self.partBytes {
                hand(over: part)
                ahead.reached(Double(part.last - first) / Double(max(1, last - first)))
                part = try take(after: part.last)
            }
            guard let stored = row.int(2) else { throw SharedLibraryHandoff.Refused(.changed, "An Episode has no notes") }
            part.last = row.int(0)!
            let id = part.append(row.bytes(1)), text = try part.append(stored, of: notes)
            let foldedText = row.int(3) == 1 ? try unpack(stored, of: folded, notes: text.count, into: part) : try fold(stored, of: folded, notes: text, into: part)
            part.rows.append(Row(row: part.last, id: id, notes: text, folded: foldedText))
        }
        if !part.rows.isEmpty { hand(over: part) }
    }

    private func take(after: Int64) throws -> Part {
        try turn.withLock {
            while spare.isEmpty, !stopped { turn.wait() }
            guard !stopped, let part = spare.popLast() else { throw Stopped() }
            part.after = after
            return part
        }
    }

    private func hand(over part: Part) {
        turn.withLock {
            ready.append(part)
            turn.broadcast()
        }
    }

    /// Swift leaves the folded notes empty until it has indexed an Episode.
    private func fold(_ row: Int64, of values: SQLiteValues, notes: Range<Int>, into part: Part) throws -> Range<Int> {
        let stored = try part.append(row, of: values)
        guard stored.isEmpty, !notes.isEmpty else { return stored }
        return autoreleasepool {
            var folded = Mentions.fold(String(decoding: part.text(notes), as: UTF8.self))
            return folded.withUTF8 { part.append(UnsafeRawBufferPointer($0)) }
        }
    }

    /// It packs those of a long one.
    private func unpack(_ row: Int64, of values: SQLiteValues, notes: Int, into part: Part) throws -> Range<Int> {
        let count = try values.move(to: row)
        if packed.count < count {
            packed.deallocate()
            packed = .allocate(byteCount: 2 * count, alignment: 16)
        }
        try values.read(into: UnsafeMutableRawBufferPointer(rebasing: packed[..<count]))
        var room = 2 * notes + 256
        while count > 0 {
            var unpacked = 0
            let range = part.append(upTo: room) { target in
                unpacked = compression_decode_buffer(target.baseAddress!.assumingMemoryBound(to: UInt8.self), room,
                                                     packed.baseAddress!.assumingMemoryBound(to: UInt8.self), count, unpacking, COMPRESSION_LZFSE)
                // A full buffer can mean that there was more.
                return unpacked < room ? unpacked : 0
            }
            guard unpacked > 0 else { break }
            if unpacked < room { return range }
            room *= 2
        }
        throw DatabaseFailure(description: "Invalid packed Episode notes")
    }
}
