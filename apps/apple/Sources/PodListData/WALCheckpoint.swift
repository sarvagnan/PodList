import OSLog
import Synchronization

/// Keep checkpoint I/O off the catalogue and playback writer. A passive
/// checkpoint copies committed WAL pages without waiting for readers or writers.
final class WALCheckpoint: Sendable {
    private static let checkpointFrames: Int32 = 1_000
    // Bulk inserts repeatedly dirty the same index pages. Give those writes
    // more room to coalesce before the checkpointer starts competing for I/O.
    private static let catalogueCheckpointFrames: Int32 = 16_000

    private struct Work {
        var task: Task<Void, Never>?
        var requested = false
        var cataloguePasses = 0
        var frames: Int32 = 0
    }

    private let work = Mutex(Work())
    private let path: String
    private let logger = Logger(subsystem: "app.podlist", category: "SQLite")

    init(path: String) { self.path = path }

    func committed(frames: Int32) {
        work.withLock { state in
            state.frames = frames
            let threshold = state.cataloguePasses > 0 ? Self.catalogueCheckpointFrames : Self.checkpointFrames
            if frames >= threshold { schedule(&state) }
        }
    }

    func beginCataloguePass() { work.withLock { $0.cataloguePasses += 1 } }

    func finishCataloguePass() {
        work.withLock { state in
            state.cataloguePasses -= 1
            if state.cataloguePasses == 0, state.frames >= Self.checkpointFrames { schedule(&state) }
        }
    }

    private func schedule(_ state: inout Work) {
        state.requested = true
        if state.task == nil {
            state.task = Task.detached(priority: .utility) { await self.drain() }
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
