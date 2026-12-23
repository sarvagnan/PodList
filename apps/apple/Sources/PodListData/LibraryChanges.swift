import Foundation
import Synchronization

package struct LibraryChanges: Sendable, Equatable {
    package var revision: Int64
    /// The revision this change follows. Rust can make several commits before Swift describes them together.
    var follows: Int64?
    var base: Int64 { follows ?? revision - 1 }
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
    var stateMetadataKeys: StateMetadataKeys?
    var requiresStateSnapshot = false
    var episodeListFactsChanged = false
    var countChanges = EpisodeCountChanges()

    package var affectsEpisodeCounts: Bool {
        catalogueNeedsReload || !insertedEpisodes.isEmpty || !deletedEpisodes.isEmpty ||
            !countChanges.isEmpty || !downloadStateResolved &&
            (stateParts.contains("episode_state") || stateParts.contains("entry_index"))
    }

    package var affectsEpisodeListFacts: Bool {
        downloadScopeReset || episodeListFactsChanged ||
            !downloadStateResolved && (stateParts.contains("episode_state") || stateParts.contains("entry_index"))
    }
    package var affectsEpisodeMetadata: Bool {
        catalogueNeedsReload || !insertedEpisodes.isEmpty || !updatedEpisodes.isEmpty ||
            !deletedEpisodes.isEmpty || !subscriptions.isEmpty
    }

    package var affectsEpisodeRows: Bool { affectsEpisodeMetadata || affectsEpisodeListFacts }
    package var affectsListeningStats: Bool {
        catalogueNeedsReload || !insertedEpisodes.isEmpty || !deletedEpisodes.isEmpty || !subscriptions.isEmpty ||
            !stateParts.isDisjoint(with: ["episode_state", "setting"])
    }

    var requiresFullDownloadScope: Bool {
        catalogueComplete || downloadScopeReset || !deletedEpisodes.isEmpty ||
            !downloadStateResolved && !stateParts.isDisjoint(with: ["entry_index", "episode_state", "download_rule"])
    }

    var affectsDownloads: Bool {
        requiresFullDownloadScope || !downloadEpisodeIDs.isEmpty || !downloadSubscriptionIDs.isEmpty ||
            !subscriptions.isEmpty || !insertedEpisodes.isEmpty || !updatedEpisodes.isEmpty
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

final class PublishedLibraryRevision: Sendable {
    private let revision: Atomic<Int64>
    private let history: Mutex<[LibraryChanges]> = Mutex([])

    init(_ revision: Int64) { self.revision = Atomic(revision) }
    var value: Int64 { revision.load(ordering: .acquiring) }
    func publish(_ through: Int64) { revision.store(through, ordering: .releasing) }

    func record(_ change: LibraryChanges) {
        history.withLock { history in
            if history.last?.revision != change.base { history.removeAll(keepingCapacity: true) }
            history.append(change)
            if history.count > 64 { history.removeFirst() }
        }
    }

    func resetHistory() { history.withLock { $0.removeAll(keepingCapacity: true) } }

    /// Readers ask through their SQLite snapshot, which can include committed
    /// pages that have not yet produced a sidebar wake-up.
    func changes(since previous: Int64, through: Int64) -> LibraryChangeBatch {
        guard previous != through else { return .changes(through: through, []) }
        return history.withLock { history in
            guard previous < through, let first = history.first, let last = history.last,
                  previous >= first.base, through <= last.revision,
                  // A reader can see the middle of commits that were described together.
                  history.contains(where: { $0.revision == through }) else { return .reset(to: through) }
            return .changes(through: through, history.filter { $0.revision > previous && $0.revision <= through })
        }
    }
}

/// Confined to the SQLite writer's actor, including its synchronous update hook.
final class LibraryChangeJournal {
    private(set) var revision: Int64
    private let publishedRevision: PublishedLibraryRevision
    private var listeners: [UUID: AsyncStream<Void>.Continuation] = [:]
    private var syncWakeupPending = false
    private(set) var wakeups = 0
    var hasListeners: Bool { !listeners.isEmpty }

    init(revision: Int64, publishedRevision: PublishedLibraryRevision) {
        self.revision = revision
        self.publishedRevision = publishedRevision
    }

    deinit {
        for listener in listeners.values { listener.finish() }
    }

    func subscribe(id: UUID, continuation: AsyncStream<Void>.Continuation) {
        listeners[id] = continuation
    }

    func remove(_ id: UUID) { listeners[id] = nil }

    func flush() {
        publishedRevision.publish(revision)
        syncWakeupPending = false
        if !listeners.isEmpty { wakeups += 1 }
        for listener in listeners.values { listener.yield(()) }
    }

    func reset(to revision: Int64) {
        self.revision = revision
        publishedRevision.resetHistory()
        flush()
    }

    func publish(_ changes: LibraryChanges) {
        revision = changes.revision
        publishedRevision.record(changes)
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
        let through = publishedOnly ? publishedRevision.value : revision
        // A newly opened list can read a partial catalogue before the next wake-up.
        if previous >= through, previous <= revision { return .changes(through: previous, []) }
        return publishedRevision.changes(since: previous, through: through)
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

    func beginCatalogueChanges() {
        activeCataloguePasses += 1
        storage.checkpoints?.beginCataloguePass()
    }

    func finishCatalogueChanges() {
        activeCataloguePasses -= 1
        storage.libraryJournal?.finishCatalogue()
        storage.checkpoints?.finishCataloguePass()
    }
}
