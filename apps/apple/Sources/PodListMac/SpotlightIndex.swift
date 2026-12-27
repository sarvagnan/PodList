import AppIntents
import CoreSpotlight
import Foundation
import OSLog
import PodListData
import PodListUI

extension EpisodeEntity: IndexedEntity {}
extension PlaylistEntity: IndexedEntity {}

private enum SpotlightRepair: Sendable {
    case all, identifiers([String])
}

// The Objective-C delegate permits acknowledging from any queue after persistence.
private struct IndexAcknowledgement: @unchecked Sendable {
    let call: () -> Void
}

private final class LibraryIndexDelegate: NSObject, CSSearchableIndexDelegate, Sendable {
    private let repair: @Sendable (SpotlightRepair) async -> Bool

    init(repair: @escaping @Sendable (SpotlightRepair) async -> Bool) { self.repair = repair }

    func searchableIndex(_ searchableIndex: CSSearchableIndex, reindexAllSearchableItemsWithAcknowledgementHandler handler: @escaping () -> Void) {
        let repair = repair
        let acknowledgement = IndexAcknowledgement(call: handler)
        Task { if await repair(.all) { acknowledgement.call() } }
    }

    func searchableIndex(_ searchableIndex: CSSearchableIndex, reindexSearchableItemsWithIdentifiers identifiers: [String],
                         acknowledgementHandler handler: @escaping () -> Void) {
        let repair = repair
        let acknowledgement = IndexAcknowledgement(call: handler)
        Task { if await repair(.identifiers(identifiers)) { acknowledgement.call() } }
    }
}

/// Serializes Core Spotlight batches and drains pending SQLite writes off the main actor.
actor SpotlightIndex {
    nonisolated static var enabled: Bool {
        ActionDonations.spotlightIsEnabled(bundleIdentifier: Bundle.main.bundleIdentifier)
    }

    private struct Request {
        let database: LocalDatabase?
        let ready: Bool
    }

    private let journal: SpotlightJournal
    private let domain = "app.podlist.library"
    private let logger = Logger(subsystem: "app.podlist", category: "Spotlight")
    private var changeObserver: Task<Void, Never>?
    private var worker: Task<Void, Never>?
    private var retryTask: Task<Void, Never>?
    private var consecutiveFailures = 0
    private var needsUpdate = false
    private var lastRequest = 0
    private var current = Request(database: nil, ready: false)
    private var activeDatabase: LocalDatabase?
    private var index: CSSearchableIndex?
    // The named index holds its delegate weakly.
    private var delegate: LibraryIndexDelegate?

    init(journal: SpotlightJournal) { self.journal = journal }

    func start() { scheduleUpdate() }

    func update(_ database: LocalDatabase?, ready: Bool, request: Int) {
        guard request > lastRequest else { return }
        lastRequest = request
        guard current.database !== database || current.ready != ready else { return }
        current = Request(database: database, ready: ready)
        retryTask?.cancel()
        retryTask = nil
        consecutiveFailures = 0
        changeObserver?.cancel()
        changeObserver = nil
        if let database, ready {
            changeObserver = Task { [weak self] in
                let subscription = await database.subscribeToLibraryChanges()
                var revision = subscription.revision
                // Drain once after subscribing so a write during connection cannot be missed.
                await self?.scheduleUpdate(for: database)
                for await _ in subscription.updates {
                    guard !Task.isCancelled else { return }
                    switch await database.libraryChanges(since: revision) {
                    case let .reset(to: next):
                        revision = next
                        await self?.scheduleUpdate(for: database)
                    case let .changes(through: next, changes):
                        revision = next
                        if changes.contains(where: \.spotlightChanged) { await self?.scheduleUpdate(for: database) }
                    }
                }
            }
        }
        scheduleUpdate()
    }

    private func scheduleUpdate(for database: LocalDatabase) {
        guard current.database === database, current.ready else { return }
        scheduleUpdate()
    }

    private func scheduleUpdate() {
        needsUpdate = true
        guard worker == nil, retryTask == nil else { return }
        worker = Task { await run() }
    }

    private func run() async {
        // The default index does not support client-state batching.
        if index == nil {
            let named = CSSearchableIndex(name: domain)
            let delegate = LibraryIndexDelegate { [weak self] repair in
                await self?.record(repair) == true
            }
            named.indexDelegate = delegate
            self.delegate = delegate
            index = named
        }
        guard let index else { return }
        var retried = false
        while needsUpdate, retryTask == nil {
            needsUpdate = false
            let request = current
            do {
                if activeDatabase != nil, activeDatabase !== request.database {
                    try journal.enqueue(.deletion)
                    activeDatabase = nil
                }
                try await finishPendingDeletion(in: index)
                guard !needsUpdate else { continue }
                guard let database = request.database, request.ready else {
                    consecutiveFailures = 0
                    continue
                }
                activeDatabase = database
                if let token = try journal.pending(.repair) {
                    try await database.requestSpotlightRepair()
                    try journal.acknowledge(.repair, token: token)
                }
                try await apply(database, to: index)
                retried = false
                consecutiveFailures = 0
            } catch {
                log(error)
                if !retried, let database = request.database,
                   (try? await checkpointChanged(in: index, database: database)) == true {
                    retried = true
                    needsUpdate = true
                } else if request.database === current.database, request.ready == current.ready {
                    scheduleRetry()
                }
            }
        }
        worker = nil
    }

    private func scheduleRetry() {
        guard retryTask == nil else { return }
        let delay = SpotlightRetry.delay(after: consecutiveFailures)
        consecutiveFailures = min(consecutiveFailures + 1, 6)
        retryTask = Task { [weak self] in
            do { try await Task.sleep(for: delay) }
            catch { return }
            await self?.retry()
        }
    }

    private func retry() {
        retryTask = nil
        scheduleUpdate()
    }

    private func checkpointChanged(in index: CSSearchableIndex, database: LocalDatabase) async throws -> Bool {
        let actual = try await index.fetchLastClientState()
        let saved = try await database.spotlightCheckpoint()
        return actual != saved.map { Data($0.utf8) }
    }

    private func record(_ repair: SpotlightRepair) async -> Bool {
        do {
            if let database = current.database {
                switch repair {
                case .all:
                    try await database.requestSpotlightRepair()
                case let .identifiers(identifiers):
                    let keys: [(SpotlightChange.Kind, String)] = identifiers.compactMap {
                        guard let url = URL(string: $0), let link = PodListLink(url: url) else { return nil }
                        switch link {
                        case let .episode(id): return (.episode, id)
                        case let .podcast(feed): return (.podcast, feed)
                        case let .playlist(id): return (.playlist, id)
                        case .view: return nil
                        }
                    }
                    for start in stride(from: 0, to: keys.count, by: 200) {
                        try await database.requeueSpotlightItems(Array(keys[start..<min(start + 200, keys.count)]))
                    }
                }
            } else {
                // The named index may ask before the saved Library has opened.
                try journal.enqueue(.repair)
            }
            scheduleUpdate()
            return true
        } catch {
            log(error)
            // Core Spotlight can redeliver a request we could not persist.
            return false
        }
    }

    private func finishPendingDeletion(in index: CSSearchableIndex) async throws {
        guard let token = try journal.pending(.deletion) else { return }
        // Invalidate the previous Library's checkpoint before deleting its items.
        _ = try await resetCheckpoint(index)
        try await index.deleteSearchableItems(withDomainIdentifiers: [domain])
        try journal.acknowledge(.deletion, token: token)
    }

    /// A pending deletion or a rebuild deliberately discards the entire previous
    /// generation. Requiring its token here can strand recovery on a mismatched
    /// client state forever. Only an empty batch may establish a fresh generation.
    private func resetCheckpoint(_ index: CSSearchableIndex) async throws -> String {
        let next = UUID().uuidString
        index.beginBatch()
        try await index.endBatch(withClientState: Data(next.utf8))
        return next
    }

    private func apply(_ database: LocalDatabase, to index: CSSearchableIndex) async throws {
        let interval = PerformanceSignposts.begin("SpotlightApply")
        defer { PerformanceSignposts.end("SpotlightApply", interval) }
        var expected = try await index.fetchLastClientState()
        let saved = try await database.spotlightCheckpoint()
        let repair = try await database.spotlightRepairRequested()
        if repair || saved == nil || expected != saved.map({ Data($0.utf8) }) {
            try await database.prepareSpotlightRebuild()
            try await index.deleteSearchableItems(withDomainIdentifiers: [domain])
            let next = try await resetCheckpoint(index)
            try await database.commitSpotlightCheckpoint(next, through: nil)
            expected = Data(next.utf8)
        }

        while !needsUpdate {
            let more = try await database.seedSpotlightRebuildChunk()
            let changes = try await database.spotlightChanges()
            if changes.isEmpty {
                if !more { return }
                await Task.yield()
                continue
            }
            let (items, removed) = PerformanceSignposts.measure("SpotlightBuildItems") {
                var items: [CSSearchableItem] = [], removed: [String] = []
                for change in changes {
                    let link = change.link
                    if let record = change.record { items.append(item(record, link: link)) }
                    else { removed.append(link.url.absoluteString) }
                }
                return (items, removed)
            }
            let next: String
            do {
                next = try await checkpoint(index, expected: expected, items: items, removed: removed)
            } catch where (error as? CSIndexError)?.code == .mismatchedClientState {
                // Even if a subsequent fetch returns the saved token, Spotlight
                // rejected this generation. Preserve pending writes and rebuild
                // on the next attempt instead of retrying the same failed batch.
                try await database.requestSpotlightRepair()
                throw error
            }
            try await database.commitSpotlightCheckpoint(next, through: changes.last?.sequence)
            expected = Data(next.utf8)
            await Task.yield()
        }
    }

    private func checkpoint(_ index: CSSearchableIndex, expected: Data?, items: [CSSearchableItem],
                            removed: [String]) async throws -> String {
        let write = PerformanceSignposts.begin("SpotlightIndexCall")
        defer { PerformanceSignposts.end("SpotlightIndexCall", write) }
        let next = UUID().uuidString
        let data = Data(next.utf8)
        index.beginBatch()
        do {
            if !removed.isEmpty { try await index.deleteSearchableItems(withIdentifiers: removed) }
            if !items.isEmpty { try await index.indexSearchableItems(items) }
        } catch {
            try? await index.endIndexBatch(expectedClientState: expected, newClientState: data)
            throw error
        }
        try await index.endIndexBatch(expectedClientState: expected, newClientState: data)
        return next
    }

    private func log(_ error: any Error) {
        let failure = error as NSError
        logger.error("Library index update failed (\(failure.domain, privacy: .public) \(failure.code))")
    }

    private func item(_ record: SpotlightChange.Record, link: PodListLink) -> CSSearchableItem {
        let attributes = CSSearchableItemAttributeSet(contentType: .content)
        switch link {
        case let .episode(id):
            let podcast = record.podcast ?? ""
            attributes.associateAppEntity(EpisodeEntity(id: id, title: record.title, podcast: podcast))
            attributes.keywords = ["PodList", "Episode", "Podcast", podcast]
        case let .playlist(id):
            attributes.associateAppEntity(PlaylistEntity(id: id, name: record.title))
            attributes.keywords = ["PodList", "Playlist", "Episodes"]
        case let .podcast(feed):
            attributes.associateAppEntity(SubscriptionEntity(id: record.entityID, title: record.title, feed: feed))
            attributes.keywords = ["PodList", "Podcast", "Subscription", record.author ?? ""]
        case .view: break
        }
        attributes.title = record.title
        attributes.contentDescription = "PodList \(link.kindName)" + (record.podcast.map { " · \($0)" } ?? "")
        attributes.album = record.podcast
        attributes.contentCreationDate = record.published.map { Date(timeIntervalSince1970: Double($0) / 1000) }
        let item = CSSearchableItem(uniqueIdentifier: link.url.absoluteString, domainIdentifier: domain, attributeSet: attributes)
        item.expirationDate = .distantFuture
        return item
    }
}
