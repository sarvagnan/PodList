import Foundation
import SQLite3

/// Lets SQLite write a large new file in long pieces, on a thread of its own.
///
/// SQLite writes one page at a time, and each write to a growing file costs far more than its 4 KB. This sits
/// between SQLite and its own file code. It keeps changed pages, and once it has enough of them writes them in
/// the order of the file, neighbours together. A page that changes twice in that time is written once.
///
/// It promises SQLite what a file does. Reads see every write. `xSync` returns when everything written before
/// it is on the disk, so a commit is as durable as without this. SQLite syncs its rollback journal before it
/// writes the first page that the journal covers, and pages only arrive later here, never earlier. If a write
/// fails, this and every later call fails, and the transaction can't commit.
///
/// It has no shared memory, so it can't open a file with a write-ahead log.
enum SQLiteGatheredWrites {
    /// The name to open a connection with. `pages` are kept before they are written.
    static func vfs(pages: Int = 1024, over base: UnsafeMutablePointer<sqlite3_vfs> = sqlite3_vfs_find(nil)) -> String {
        let name = "podlist-gathered-\(pages)-\(String(cString: base.pointee.zName))"
        registering.withLock {
            guard sqlite3_vfs_find(name) == nil else { return }
            // SQLite keeps both for as long as the process runs.
            let vfs = UnsafeMutablePointer<sqlite3_vfs>.allocate(capacity: 1)
            let settings = UnsafeMutablePointer<Settings>.allocate(capacity: 1)
            settings.initialize(to: Settings(base: base, pages: pages))
            vfs.initialize(to: base.pointee)
            vfs.pointee.zName = UnsafePointer(strdup(name))
            vfs.pointee.pNext = nil
            vfs.pointee.szOsFile = max(base.pointee.szOsFile, Int32(MemoryLayout<OpenFile>.size))
            vfs.pointee.pAppData = UnsafeMutableRawPointer(settings)
            vfs.pointee.xOpen = open
            sqlite3_vfs_register(vfs, 0)
        }
        return name
    }

    private static let registering = NSLock()
    private struct Settings {
        let base: UnsafeMutablePointer<sqlite3_vfs>
        let pages: Int
    }
    /// What SQLite has for an open file. It starts with SQLite's own part.
    private struct OpenFile {
        var file: sqlite3_file
        let pages: Unmanaged<GatheredPages>
    }

    private static func pages(_ file: UnsafeMutablePointer<sqlite3_file>?) -> GatheredPages {
        UnsafeRawPointer(file!).assumingMemoryBound(to: OpenFile.self).pointee.pages.takeUnretainedValue()
    }

    private static let open: @convention(c) (UnsafeMutablePointer<sqlite3_vfs>?, UnsafePointer<CChar>?, UnsafeMutablePointer<sqlite3_file>?,
                                             Int32, UnsafeMutablePointer<Int32>?) -> Int32 = { vfs, path, file, flags, outFlags in
        let settings = vfs!.pointee.pAppData.assumingMemoryBound(to: Settings.self).pointee
        // Journals are written in order already, and are what makes the rest safe.
        guard flags & SQLITE_OPEN_MAIN_DB != 0 else { return settings.base.pointee.xOpen(settings.base, path, file, flags, outFlags) }
        let real = UnsafeMutableRawPointer.allocate(byteCount: Int(settings.base.pointee.szOsFile), alignment: 16)
        memset(real, 0, Int(settings.base.pointee.szOsFile))
        let realFile = real.assumingMemoryBound(to: sqlite3_file.self)
        file!.pointee.pMethods = nil
        let status = settings.base.pointee.xOpen(settings.base, path, realFile, flags, outFlags)
        guard status == SQLITE_OK else {
            if realFile.pointee.pMethods != nil { _ = realFile.pointee.pMethods.pointee.xClose(realFile) }
            real.deallocate()
            return status
        }
        UnsafeMutableRawPointer(file!).assumingMemoryBound(to: OpenFile.self).initialize(
            to: OpenFile(file: sqlite3_file(pMethods: methods), pages: .passRetained(GatheredPages(realFile, holding: settings.pages))))
        return SQLITE_OK
    }

    /// Calls that only have to reach the real file.
    private static func real(_ file: UnsafeMutablePointer<sqlite3_file>?) -> (UnsafeMutablePointer<sqlite3_file>, sqlite3_io_methods) {
        let file = pages(file).file
        return (file, file.pointee.pMethods.pointee)
    }

    nonisolated(unsafe) private static let methods: UnsafePointer<sqlite3_io_methods> = {
        var methods = sqlite3_io_methods()
        methods.iVersion = 1
        methods.xClose = { file in
            let pages = SQLiteGatheredWrites.pages(file)
            let written = pages.close(), (real, methods) = SQLiteGatheredWrites.real(file)
            let closed = methods.xClose(real)
            UnsafeMutableRawPointer(real).deallocate()
            UnsafeRawPointer(file!).assumingMemoryBound(to: OpenFile.self).pointee.pages.release()
            file!.pointee.pMethods = nil
            return written == SQLITE_OK ? closed : written
        }
        methods.xRead = { pages($0).read(into: $1!, count: Int($2), at: $3) }
        methods.xWrite = { pages($0).write($1!, count: Int($2), at: $3) }
        methods.xTruncate = { file, size in
            let written = pages(file).writeAll(), (real, methods) = SQLiteGatheredWrites.real(file)
            return written == SQLITE_OK ? methods.xTruncate(real, size) : written
        }
        methods.xSync = { file, flags in
            let written = pages(file).writeAll(), (real, methods) = SQLiteGatheredWrites.real(file)
            return written == SQLITE_OK ? methods.xSync(real, flags) : written
        }
        methods.xFileSize = { pages($0).size($1!) }
        methods.xLock = { let (real, methods) = SQLiteGatheredWrites.real($0); return methods.xLock(real, $1) }
        methods.xUnlock = { file, level in
            // Whoever gets the lock next has to find it all in the file.
            let written = pages(file).writeAll(), (real, methods) = SQLiteGatheredWrites.real(file)
            let unlocked = methods.xUnlock(real, level)
            return written == SQLITE_OK ? unlocked : written
        }
        methods.xCheckReservedLock = { let (real, methods) = SQLiteGatheredWrites.real($0); return methods.xCheckReservedLock(real, $1) }
        methods.xFileControl = { let (real, methods) = SQLiteGatheredWrites.real($0); return methods.xFileControl(real, $1, $2) }
        methods.xSectorSize = { let (real, methods) = SQLiteGatheredWrites.real($0); return methods.xSectorSize(real) }
        methods.xDeviceCharacteristics = { let (real, methods) = SQLiteGatheredWrites.real($0); return methods.xDeviceCharacteristics(real) }
        let pointer = UnsafeMutablePointer<sqlite3_io_methods>.allocate(capacity: 1)
        pointer.initialize(to: methods)
        return UnsafePointer(pointer)
    }()
}

/// The pages of one open file that aren't written yet. SQLite's thread makes every call. The other thread only
/// writes the group that is on its way out, which doesn't change until that is done.
private final class GatheredPages: @unchecked Sendable {
    private struct Group {
        let bytes: UnsafeMutableRawPointer
        var places: [Int64: Int] = [:]
        mutating func clear() { places.removeAll(keepingCapacity: true) }
    }

    /// SQLite's own file code can't write 128 KB or more at once.
    private static let pieceBytes = 64 << 10
    private static let syncedBytes = 64 << 20

    let file: UnsafeMutablePointer<sqlite3_file>
    private let pages: Int
    private var pageSize = 0
    private var filling: Group?
    private var leaving: Group?
    /// The end of the file, once everything is written.
    private var end: Int64 = 0

    /// The part of the file that was read last, kept the same as the file with both groups.
    private let ahead = UnsafeMutableRawPointer.allocate(byteCount: pieceBytes, alignment: 16)
    private var aheadFrom: Int64 = 0, aheadCount = 0
    private var lastRead = Int64.min / 2

    private let turn = NSCondition()
    // These three are only used with `turn` locked.
    private var isWriting = false
    private var isClosed = false
    private var status = SQLITE_OK

    init(_ file: UnsafeMutablePointer<sqlite3_file>, holding pages: Int) {
        (self.file, self.pages) = (file, pages)
    }

    deinit {
        filling?.bytes.deallocate()
        leaving?.bytes.deallocate()
        ahead.deallocate()
    }

    private var methods: sqlite3_io_methods { file.pointee.pMethods.pointee }

    // MARK: SQLite's calls

    func write(_ bytes: UnsafeRawPointer, count: Int, at offset: Int64) -> Int32 {
        if count != pageSize || offset % Int64(count) != 0 {
            // SQLite only writes whole pages to a database, and the size can change while it is empty.
            let written = writeAll()
            guard written == SQLITE_OK else { return written }
            guard count.nonzeroBitCount == 1, (512...65536).contains(count), offset % Int64(count) == 0 else {
                return methods.xWrite(file, bytes, Int32(count), offset)
            }
            start(pageSize: count)
        }
        let place: Int
        if let known = filling!.places[offset] { place = known } else {
            if filling!.places.count == pages {
                let started = writeFilling()
                guard started == SQLITE_OK else { return started }
            }
            place = filling!.places.count
            filling!.places[offset] = place
            end = max(end, offset + Int64(count))
        }
        (filling!.bytes + place * count).copyMemory(from: bytes, byteCount: count)
        if offset >= aheadFrom, offset < aheadFrom + Int64(aheadCount) {
            (ahead + Int(offset - aheadFrom)).copyMemory(from: bytes, byteCount: count)
        }
        return SQLITE_OK
    }

    func read(into target: UnsafeMutableRawPointer, count: Int, at offset: Int64) -> Int32 {
        guard pageSize > 0 else { return methods.xRead(file, target, Int32(count), offset) }
        let within = Int(offset % Int64(pageSize)), page = offset - Int64(within)
        guard within + count <= pageSize else {
            let written = writeAll()
            return written == SQLITE_OK ? methods.xRead(file, target, Int32(count), offset) : written
        }
        if let held = held(page) {
            target.copyMemory(from: held + within, byteCount: count)
            return SQLITE_OK
        }
        if !isAhead(page) {
            // The rows are read again in order to get their notes. Every read waits for the write that is
            // going on, so one at a time they would take longer than anything else.
            let isNext = count == pageSize && page > lastRead && page <= lastRead + Int64(Self.pieceBytes)
            if count == pageSize { lastRead = page }
            guard isNext else { return methods.xRead(file, target, Int32(count), offset) }
            let read = readAhead(from: page)
            guard read == SQLITE_OK else { return read }
            guard isAhead(page) else { return methods.xRead(file, target, Int32(count), offset) }
        }
        lastRead = page
        target.copyMemory(from: ahead + Int(offset - aheadFrom), byteCount: count)
        return SQLITE_OK
    }

    func size(_ size: UnsafeMutablePointer<Int64>) -> Int32 {
        let status = methods.xFileSize(file, size)
        if status == SQLITE_OK { size.pointee = max(size.pointee, end) }
        return status
    }

    /// Returns once the real file has everything.
    func writeAll() -> Int32 {
        aheadCount = 0
        var status = finishLeaving()
        guard status == SQLITE_OK, let group = filling, !group.places.isEmpty else { return status }
        status = write(group)
        if status == SQLITE_OK {
            filling!.clear()
            end = 0
        } else {
            turn.withLock { self.status = status }
        }
        return status
    }

    /// Nothing uses the real file after this.
    func close() -> Int32 {
        let status = writeAll()
        turn.withLock {
            isClosed = true
            turn.broadcast()
        }
        return status
    }

    // MARK: Pages

    private func start(pageSize: Int) {
        let isFirst = self.pageSize == 0
        self.pageSize = pageSize
        filling?.bytes.deallocate()
        leaving?.bytes.deallocate()
        filling = Group(bytes: .allocate(byteCount: pages * pageSize, alignment: 16))
        leaving = Group(bytes: .allocate(byteCount: pages * pageSize, alignment: 16))
        guard isFirst else { return }
        let thread = Thread { [self] in writeGroups() }
        thread.name = "Library handoff"
        thread.qualityOfService = .userInitiated
        thread.start()
    }

    private func held(_ page: Int64) -> UnsafeMutableRawPointer? {
        if let place = filling!.places[page] { return filling!.bytes + place * pageSize }
        return leaving!.places[page].map { leaving!.bytes + $0 * pageSize }
    }

    private func isAhead(_ page: Int64) -> Bool { page >= aheadFrom && page + Int64(pageSize) <= aheadFrom + Int64(aheadCount) }

    private func readAhead(from page: Int64) -> Int32 {
        aheadCount = 0
        var size: Int64 = 0
        var status = methods.xFileSize(file, &size)
        guard status == SQLITE_OK, page + Int64(Self.pieceBytes) <= size else { return status }
        status = methods.xRead(file, ahead, Int32(Self.pieceBytes), page)
        guard status == SQLITE_OK else { return status }
        (aheadFrom, aheadCount) = (page, Self.pieceBytes)
        for start in stride(from: 0, to: Self.pieceBytes, by: pageSize) {
            if let held = held(page + Int64(start)) { (ahead + start).copyMemory(from: held, byteCount: pageSize) }
        }
        return SQLITE_OK
    }

    // MARK: Writing

    private func finishLeaving() -> Int32 {
        guard pageSize > 0 else { return SQLITE_OK }
        let status = turn.withLock {
            while isWriting { turn.wait() }
            return self.status
        }
        // After a failure its pages may be nowhere else.
        if status == SQLITE_OK { leaving!.clear() }
        return status
    }

    private func writeFilling() -> Int32 {
        let status = finishLeaving()
        guard status == SQLITE_OK else { return status }
        swap(&filling, &leaving)
        turn.withLock {
            isWriting = true
            turn.broadcast()
        }
        return SQLITE_OK
    }

    private func writeGroups() {
        var unsynced = 0
        while true {
            let goesOn = turn.withLock {
                while !isWriting, !isClosed { turn.wait() }
                return isWriting
            }
            guard goesOn else { return }
            var status = write(leaving!)
            unsynced += pages * pageSize
            if status == SQLITE_OK, unsynced >= Self.syncedBytes {
                // Otherwise the commit waits for most of the file. This promises nothing: the last sync does.
                status = methods.xSync(file, SQLITE_SYNC_NORMAL)
                unsynced = 0
            }
            turn.withLock {
                if status != SQLITE_OK { self.status = status }
                isWriting = false
                turn.broadcast()
            }
        }
    }

    private func write(_ group: Group) -> Int32 {
        let order = group.places.sorted { $0.key < $1.key }
        let piece = UnsafeMutableRawPointer.allocate(byteCount: Self.pieceBytes, alignment: 16)
        defer { piece.deallocate() }
        var next = 0
        while next < order.count {
            let start = order[next].key
            var count = 0
            while next < order.count, count < Self.pieceBytes, order[next].key == start + Int64(count) {
                (piece + count).copyMemory(from: group.bytes + order[next].value * pageSize, byteCount: pageSize)
                count += pageSize
                next += 1
            }
            let status = methods.xWrite(file, piece, Int32(count), start)
            guard status == SQLITE_OK else { return status }
        }
        return SQLITE_OK
    }
}
