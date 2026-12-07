import Foundation
import Synchronization
import SyncBenchmarkSupport

/// File I/O timeline for PODLIST_SYNC_BENCH_VFS_TRACE. SQLite's slow file
/// operations, position samples and catalogue pages share one uptime clock,
/// so scripts/bench-vfs-trace.py can say what each stall waited on.
enum SyncBenchmarkTrace {
    private static let lines = Mutex<[String]?>(nil)

    static func start() throws {
        guard podlistVFSTraceInstall() == 0 else { throw TraceFailure() }
        lines.withLock { $0 = [] }
    }

    static var now: UInt64 { podlistUptimeNanoseconds() }

    static func record(_ line: @autoclosure () -> String) {
        lines.withLock { if $0 != nil { $0!.append(line()) } }
    }

    /// Writes `<path>` (file operations) and `<path>.swift.tsv` (samples and pages).
    static func write(to path: String) throws {
        guard podlistVFSTraceWrite(path) == 0 else { throw TraceFailure() }
        try lines.withLock { ($0 ?? []).joined(separator: "\n") }
            .write(toFile: path + ".swift.tsv", atomically: true, encoding: .utf8)
    }

    private struct TraceFailure: Error {}
}
