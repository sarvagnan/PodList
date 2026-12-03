import OSLog
import Synchronization

/// Keep checkpoint I/O off the catalogue and playback writer. A passive
/// checkpoint copies committed WAL pages without waiting for readers or writers.
final class WALCheckpoint: Sendable {
    private struct Work {
        var task: Task<Void, Never>?
        var requested = false
    }

    private let work = Mutex(Work())
    private let path: String
    private let logger = Logger(subsystem: "app.podlist", category: "SQLite")

    init(path: String) { self.path = path }

    func schedule() {
        work.withLock { state in
            state.requested = true
            if state.task == nil {
                state.task = Task.detached(priority: .utility) { await self.drain() }
            }
        }
    }

    func finishCurrentWork() async {
        while let task = work.withLock({ $0.task }) { await task.value }
    }

    // This connection is used only by the current worker.
    private func drain() async {
        var storage: SQLite?
        while takeRequest() {
            do {
                if storage == nil {
                    let opened = try SQLite(path: path, create: false)
                    try opened.execute("PRAGMA synchronous = NORMAL")
                    storage = opened
                }
                try storage?.execute("PRAGMA wal_checkpoint(PASSIVE)")
            } catch {
                logger.error("Passive SQLite checkpoint failed: \(String(describing: error), privacy: .private)")
            }
            await Task.yield()
        }
    }

    private func takeRequest() -> Bool {
        work.withLock { state in
            guard state.requested else {
                state.task = nil
                return false
            }
            state.requested = false
            return true
        }
    }
}
