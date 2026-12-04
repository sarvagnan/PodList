import Foundation

package struct LibraryChanges: Sendable, Equatable {
    package var revision: Int64
    package var insertedEpisodes: Set<Int64> = []
    package var updatedEpisodes: Set<Int64> = []
    package var deletedEpisodes: Set<Int64> = []
    package var subscriptions: Set<Int64> = []
    package var stateParts: Set<String> = []
    package var catalogueComplete = false
    package var cataloguePage = false
    package var spotlightChanged = false
}

package enum LibraryChangeBatch: Sendable {
    case changes(through: Int64, [LibraryChanges])
    case reset(to: Int64)
}

package struct LibraryChangeSubscription: Sendable {
    package let revision: Int64
    /// A bounded wake-up stream. Fetch changes since the last applied revision after each wake-up.
    package let updates: AsyncStream<Void>
}

/// Confined to the SQLite writer's actor, including its synchronous update hook.
final class LibraryChangeJournal {
    private let capacity = 64
    private(set) var revision: Int64
    private var history: [LibraryChanges] = []
    private var listeners: [UUID: AsyncStream<Void>.Continuation] = [:]
    private var syncWakeupPending = false

    init(revision: Int64) { self.revision = revision }

    deinit {
        for listener in listeners.values { listener.finish() }
    }

    func subscribe(id: UUID, continuation: AsyncStream<Void>.Continuation) {
        listeners[id] = continuation
    }

    func remove(_ id: UUID) { listeners[id] = nil }

    func flush() {
        syncWakeupPending = false
        for listener in listeners.values { listener.yield(()) }
    }

    /// Return true when the writer should schedule a deferred sync wake-up.
    func publish(_ changes: LibraryChanges) -> Bool {
        if changes.revision != revision + 1 { history.removeAll(keepingCapacity: true) }
        revision = changes.revision
        history.append(changes)
        if history.count > capacity { history.removeFirst() }
        if !changes.cataloguePage || changes.catalogueComplete {
            flush()
            return false
        }
        guard !syncWakeupPending, !listeners.isEmpty else { return false }
        syncWakeupPending = true
        return true
    }

    func changes(since previous: Int64) -> LibraryChangeBatch {
        guard previous <= revision, previous >= (history.first?.revision ?? revision + 1) - 1 else {
            return .reset(to: revision)
        }
        return .changes(through: revision, history.filter { $0.revision > previous })
    }
}

extension LocalDatabase {
    package func subscribeToLibraryChanges() -> LibraryChangeSubscription {
        let id = UUID()
        let (updates, continuation) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
        continuation.onTermination = { [weak self] _ in
            Task { await self?.removeLibrarySubscriber(id) }
        }
        let journal = storage.libraryJournal!
        journal.subscribe(id: id, continuation: continuation)
        return LibraryChangeSubscription(revision: journal.revision, updates: updates)
    }

    package func libraryChanges(since revision: Int64) -> LibraryChangeBatch {
        storage.libraryJournal!.changes(since: revision)
    }

    package func libraryRevision() -> Int64 { storage.libraryJournal!.revision }

    private func removeLibrarySubscriber(_ id: UUID) { storage.libraryJournal?.remove(id) }

    func scheduleLibraryWakeup() {
        guard storage.needsLibraryWakeup else { return }
        storage.needsLibraryWakeup = false
        Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(50))
            await self?.flushLibraryWakeup()
        }
    }

    private func flushLibraryWakeup() { storage.libraryJournal?.flush() }
}
