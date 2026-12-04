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
    var downloadEpisodeIDs: Set<String> = []
    var downloadSubscriptionIDs: Set<String> = []
    var downloadStateResolved = false
    var episodeListFactsChanged = false

    package var affectsEpisodeListFacts: Bool {
        downloadScopeReset || episodeListFactsChanged ||
            !downloadStateResolved && (stateParts.contains("episode_state") || stateParts.contains("entry_index"))
    }
    var downloadScopeReset = false
    var catalogueNeedsReload = false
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
    private var publishedRevision: Int64
    private var history: [LibraryChanges] = []
    private var listeners: [UUID: AsyncStream<Void>.Continuation] = [:]
    private var syncWakeupPending = false
    private(set) var wakeups = 0
    var hasListeners: Bool { !listeners.isEmpty }

    init(revision: Int64) {
        self.revision = revision
        publishedRevision = revision
    }

    deinit {
        for listener in listeners.values { listener.finish() }
    }

    func subscribe(id: UUID, continuation: AsyncStream<Void>.Continuation) {
        listeners[id] = continuation
    }

    func remove(_ id: UUID) { listeners[id] = nil }

    func flush() {
        publishedRevision = revision
        syncWakeupPending = false
        if !listeners.isEmpty { wakeups += 1 }
        for listener in listeners.values { listener.yield(()) }
    }

    func reset(to revision: Int64) {
        self.revision = revision
        history.removeAll(keepingCapacity: true)
        flush()
    }

    func publish(_ changes: LibraryChanges) {
        if changes.revision != revision + 1 { history.removeAll(keepingCapacity: true) }
        revision = changes.revision
        history.append(changes)
        if history.count > capacity { history.removeFirst() }
        if changes.cataloguePage && !changes.catalogueComplete {
            syncWakeupPending = true
        } else {
            flush()
        }
    }

    func finishCatalogue() {
        if syncWakeupPending { flush() }
    }

    func changes(since previous: Int64, publishedOnly: Bool = false) -> LibraryChangeBatch {
        let through = publishedOnly ? publishedRevision : revision
        // A newly opened list can read a partial catalogue before the next wake-up.
        if previous >= through, previous <= revision { return .changes(through: previous, []) }
        guard previous <= through, previous >= (history.first?.revision ?? revision + 1) - 1 else {
            return .reset(to: through)
        }
        return .changes(through: through, history.filter { $0.revision > previous && $0.revision <= through })
    }
}

extension LocalDatabase {
    package func subscribeToLibraryChanges() -> LibraryChangeSubscription {
        let id = UUID()
        let (updates, continuation) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
        continuation.onTermination = { [weak self] _ in
            Task { await self?.removeLibrarySubscriber(id) }
        }
        refreshExternalLibraryChanges()
        let journal = storage.libraryJournal!
        journal.subscribe(id: id, continuation: continuation)
        watchExternalLibraryChanges()
        return LibraryChangeSubscription(revision: journal.revision, updates: updates)
    }

    /// A table waking from an earlier notification only reads the revisions
    /// that have been published. On-demand consumers can read every commit.
    package func libraryChanges(since revision: Int64, publishedOnly: Bool = false) -> LibraryChangeBatch {
        refreshExternalLibraryChanges()
        return storage.libraryJournal!.changes(since: revision, publishedOnly: publishedOnly)
    }

    package func libraryRevision() -> Int64 { storage.libraryJournal!.revision }

    private func removeLibrarySubscriber(_ id: UUID) {
        guard let journal = storage.libraryJournal else { return }
        journal.remove(id)
        if !journal.hasListeners { stopWatchingExternalLibraryChanges() }
    }

    func changeWakeupCount() -> Int { storage.libraryJournal?.wakeups ?? 0 }

    func finishCatalogueChanges() { storage.libraryJournal?.finishCatalogue() }
}
