import AppIntents
import CoreSpotlight
import Foundation
import OSLog
import PodListData
import PodListUI

extension EpisodeEntity: IndexedEntity {}
extension PlaylistEntity: IndexedEntity {}

/// Serializes Core Spotlight batches and drains pending SQLite writes off the main actor.
actor SpotlightIndex {
    private struct Request {
        let database: LocalDatabase?
        let ready: Bool
    }

    private let enabled = ActionDonations.spotlightIsEnabled(bundleIdentifier: Bundle.main.bundleIdentifier)
    private let domain = "app.podlist.library"
    private let logger = Logger(subsystem: "app.podlist", category: "Spotlight")
    private var pending: Request?
    private var worker: Task<Void, Never>?
    private var lastRequest = 0
    private var activeDatabase: LocalDatabase?

    func update(_ database: LocalDatabase?, ready: Bool, request: Int) {
        guard enabled, request > lastRequest else { return }
        lastRequest = request
        pending = Request(database: database, ready: ready)
        guard worker == nil else { return }
        worker = Task { await run() }
    }

    private func run() async {
        // The default index does not support client-state batching.
        let index = CSSearchableIndex(name: domain)
        while let request = pending {
            pending = nil
            do {
                if let database = request.database, request.ready {
                    activeDatabase = database
                    try await apply(database, to: index)
                } else if request.database == nil || (activeDatabase != nil && activeDatabase !== request.database) {
                    let expected = try await index.fetchLastClientState()
                    index.beginBatch()
                    // Invalidate the old Library's checkpoint even when reconnecting to the same origin.
                    try await index.endIndexBatch(expectedClientState: expected, newClientState: Data(UUID().uuidString.utf8))
                    try await index.deleteSearchableItems(withDomainIdentifiers: [domain])
                    activeDatabase = nil
                }
            } catch {
                let failure = error as NSError
                logger.error("Library index update failed (\(failure.domain, privacy: .public) \(failure.code))")
            }
        }
        worker = nil
    }

    private func apply(_ database: LocalDatabase, to index: CSSearchableIndex) async throws {
        let interval = PerformanceSignposts.begin("SpotlightApply")
        defer { PerformanceSignposts.end("SpotlightApply", interval) }
        var expected = try await index.fetchLastClientState()
        let checkpoint = try await database.spotlightCheckpoint()
        var rebuilding = checkpoint == nil || expected != checkpoint.map { Data($0.utf8) }
        if rebuilding {
            try await database.prepareSpotlightRebuild()
            try await index.deleteSearchableItems(withDomainIdentifiers: [domain])
            expected = try await index.fetchLastClientState()
        }

        while pending == nil {
            let changes = try await database.spotlightChanges()
            guard !changes.isEmpty || rebuilding else { return }
            let (items, removed) = PerformanceSignposts.measure("SpotlightBuildItems") {
                var items: [CSSearchableItem] = [], removed: [String] = []
                for change in changes {
                    let link = change.link
                    if let record = change.record { items.append(item(record, link: link)) }
                    else { removed.append(link.url.absoluteString) }
                }
                return (items, removed)
            }
            let next = UUID().uuidString
            let data = Data(next.utf8)
            let write = PerformanceSignposts.begin("SpotlightIndexCall")
            defer { PerformanceSignposts.end("SpotlightIndexCall", write) }
            index.beginBatch()
            do {
                if !removed.isEmpty { try await index.deleteSearchableItems(withIdentifiers: removed) }
                if !items.isEmpty { try await index.indexSearchableItems(items) }
            } catch {
                // Close the batch before retrying. Keep the SQLite queue for replay.
                try? await index.endIndexBatch(expectedClientState: expected, newClientState: data)
                throw error
            }
            try await index.endIndexBatch(expectedClientState: expected, newClientState: data)
            try await database.commitSpotlightCheckpoint(next, through: changes.last?.sequence)
            expected = data
            rebuilding = false
        }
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
