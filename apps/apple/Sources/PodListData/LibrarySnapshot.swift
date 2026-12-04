import Foundation
import PodListDomain

/// A consistent read of State and Library, including retained metadata for Orphaned Entries.
public struct LibrarySnapshot: Equatable, Sendable {
    public let isReady: Bool
    public let state: State
    public let subscriptions: [Subscription]
    public let episodes: [Episode]
    public let episodeLinks: [String: String]
    public let podcastLinks: [String: String]
    package struct CatalogueVersion: Sendable {
        let database: UUID
        let revision: Int64
    }
    package var catalogueVersion: CatalogueVersion?

    public static func == (lhs: Self, rhs: Self) -> Bool {
        lhs.isReady == rhs.isReady && lhs.state == rhs.state && lhs.subscriptions == rhs.subscriptions &&
        lhs.episodes == rhs.episodes && lhs.episodeLinks == rhs.episodeLinks && lhs.podcastLinks == rhs.podcastLinks
    }

    public init(state: State, subscriptions: [Subscription], episodes: [Episode], episodeLinks: [String: String] = [:], podcastLinks: [String: String] = [:], isReady: Bool = true) {
        self.isReady = isReady
        self.state = state; self.subscriptions = subscriptions; self.episodes = episodes; self.episodeLinks = episodeLinks; self.podcastLinks = podcastLinks
    }
}

extension LocalDatabase {
    /// Reuse the previous catalogue when the journal can account for every changed row.
    public func readLibrary(reusing previous: LibrarySnapshot? = nil) throws -> LibrarySnapshot {
        let interval = PerformanceSignposts.begin("DatabaseReadLibrary")
        defer { PerformanceSignposts.end("DatabaseReadLibrary", interval) }
        return try storage.transaction(readOnly: true) {
            let catalogue: (episodes: [Episode], links: [String: String])
            if let previous, let updated = try updateCatalogue(previous) {
                catalogue = updated
            } else {
                let records = try episodeRecords()
                catalogue = (records.map(\.episode), records.reduce(into: [String: String]()) {
                    $0[$1.episode.id] = $1.website
                })
            }
            let podcastLinks = try storage.read("SELECT id, website_url FROM subscription WHERE website_url IS NOT NULL") {
                ($0.text(0)!, $0.text(1)!)
            }
            var snapshot = LibrarySnapshot(state: try loadState(), subscriptions: try readSubscriptions(),
                episodes: catalogue.episodes, episodeLinks: catalogue.links, podcastLinks: Dictionary(uniqueKeysWithValues: podcastLinks),
                isReady: try isLibraryReady())
            if try storage.hasCurrentLibraryJournal() {
                snapshot.catalogueVersion = .init(database: snapshotIdentity, revision: libraryRevision())
            }
            return snapshot
        }
    }

    private func updateCatalogue(_ previous: LibrarySnapshot) throws -> (episodes: [Episode], links: [String: String])? {
        guard let version = previous.catalogueVersion, version.database == snapshotIdentity,
              try storage.hasCurrentLibraryJournal(), let journal = storage.libraryJournal,
              case let .changes(_, changes) = journal.changes(since: version.revision) else { return nil }
        var inserted = Set<Int64>()
        var updated = Set<Int64>()
        for change in changes {
            // Deletions do not carry the prior string identity. Refresh the catalogue in that case.
            guard !change.catalogueNeedsReload, change.deletedEpisodes.isEmpty else { return nil }
            inserted.formUnion(change.insertedEpisodes)
            updated.formUnion(change.updatedEpisodes)
        }
        let touched = Array(inserted.union(updated))
        guard !touched.isEmpty else { return (previous.episodes, previous.episodeLinks) }
        var records: [(episode: Episode, website: String?, chaptersURL: String?)] = []
        for start in stride(from: 0, to: touched.count, by: 500) {
            let batch = touched[start..<min(start + 500, touched.count)]
            let placeholders = batch.map { _ in "?" }.joined(separator: ",")
            records += try episodeRecords(where: "e.rowid IN (\(placeholders))", params: batch.map(SQLValue.integer))
        }
        guard records.count == touched.count,
              records.allSatisfy({ $0.episode.id.utf8.allSatisfy { $0 < 128 } }) else { return nil }
        func earlier(_ left: Episode, _ right: Episode) -> Bool {
            if left.published != right.published { return left.published > right.published }
            return left.id.utf8.lexicographicallyPrecedes(right.id.utf8)
        }
        let refreshed = records.map(\.episode).sorted(by: earlier)
        let identities = Set(refreshed.map(\.id))
        var links = previous.episodeLinks
        for record in records { links[record.episode.id] = record.website }
        var episodes: [Episode] = []
        episodes.reserveCapacity(previous.episodes.count + inserted.count)
        var next = 0
        var replaced = 0
        for old in previous.episodes {
            if identities.contains(old.id) {
                replaced += 1
                continue
            }
            while next < refreshed.count, earlier(refreshed[next], old) {
                episodes.append(refreshed[next])
                next += 1
            }
            episodes.append(old)
        }
        // A raw SQL update can rename a string identity while retaining its rowid.
        guard replaced == updated.subtracting(inserted).count else { return nil }
        episodes.append(contentsOf: refreshed[next...])
        return (episodes, links)
    }

    private func isLibraryReady() throws -> Bool {
        try initialCatalogueComplete() && (standalone || getMeta("userCursor") != nil)
    }

    /// Local operations can change State and subscription playback overrides.
    /// Keep the Episode catalogue and publisher links from the last full read.
    public func readLocalState(in library: LibrarySnapshot, includeSubscriptions: Bool = false) throws -> LibrarySnapshot {
        let subscriptions: [Subscription]
        if includeSubscriptions {
            let stored = Dictionary(uniqueKeysWithValues: try readSubscriptions().map { ($0.id, $0) })
            subscriptions = library.subscriptions.map { original in
                guard let latest = stored[original.id] else { return original }
                var subscription = original
                subscription.playedThreshold = latest.playedThreshold
                subscription.playbackSettings = latest.playbackSettings
                return subscription
            }
        } else {
            subscriptions = library.subscriptions
        }
        var snapshot = LibrarySnapshot(state: try loadState(), subscriptions: subscriptions,
            episodes: library.episodes, episodeLinks: library.episodeLinks, podcastLinks: library.podcastLinks, isReady: try isLibraryReady())
        snapshot.catalogueVersion = library.catalogueVersion
        return snapshot
    }

    public func readSubscription(id: String) throws -> Subscription? {
        try readSubscriptions(where: "id = ?", params: [.text(id)]).first
    }

    public func readSubscription(feedURL: String) throws -> Subscription? {
        try readSubscriptions(where: "feed_url = ?", params: [.text(feedURL)]).first
    }

    public func readSubscriptions(activeOnly: Bool = false) throws -> [Subscription] {
        try readSubscriptions(where: activeOnly ? "unsubscribed_at IS NULL" : "1")
    }

    private func readSubscriptions(where predicate: String, params: [SQLValue] = []) throws -> [Subscription] {
        var subscriptions = try storage.read("""
            SELECT id, feed_url, title, author, description, artwork_url, subscribed_at,
                unsubscribed_at, played_threshold, playback_settings
            FROM subscription WHERE \(predicate) ORDER BY title, id
            """, params) { row in
                Subscription(id: row.text(0)!, feedUrl: row.text(1)!, title: row.text(2)!,
                    author: row.text(3), description: row.text(4), artwork: row.text(5).map(Artwork.init),
                    subscribedAt: row.int(6)!, unsubscribedAt: row.int(7), playedThreshold: row.double(8),
                    playbackSettings: try ProtocolJSON.decode(PlaybackSettingsOverride.self, from: row.text(9)!))
            }
        guard !subscriptions.isEmpty else { return [] }
        // Overrides are metadata intentions. Replay pending replacement documents in outbox order.
        let indices = Dictionary(uniqueKeysWithValues: subscriptions.enumerated().map { ($0.element.id, $0.offset) })
        for operation in try outbox() {
            if case let .setSubscriptionOverrides(id, settings, threshold) = operation.change, let index = indices[id] {
                subscriptions[index].playbackSettings = settings
                subscriptions[index].playedThreshold = threshold
            }
        }
        return subscriptions
    }

    public func readEpisode(id: String) throws -> Episode? {
        try episodeRecords(where: "e.id = ?", params: [.text(id)]).first?.episode
    }

    public func episodeID(subscriptionID: String, guid: String) throws -> String? {
        try storage.read("SELECT id FROM episode WHERE subscription_id = ? AND guid = ?",
                         [.text(subscriptionID), .text(guid)]) { $0.text(0)! }.first
    }

    public func hasEpisode(id: String) throws -> Bool {
        try !storage.read("SELECT 1 FROM episode WHERE id = ?", [.text(id)]) { _ in true }.isEmpty
    }

    package func episodeAudioURL(_ id: String) throws -> String? {
        try storage.read("SELECT audio_url FROM episode WHERE id = ?", [.text(id)]) { $0.text(0)! }.first
    }

    func knownSubscriptionIDs(_ ids: Set<String>) throws -> Set<String> {
        let ids = Array(ids)
        var known = Set<String>()
        for start in stride(from: 0, to: ids.count, by: 500) {
            let batch = ids[start..<min(start + 500, ids.count)]
            let placeholders = batch.map { _ in "?" }.joined(separator: ",")
            let matches = try storage.read("SELECT id FROM subscription WHERE id IN (\(placeholders))", batch.map(SQLValue.text)) {
                $0.text(0)!
            }
            known.formUnion(matches)
        }
        return known
    }

    public func episodeIDs(subscriptionID: String) throws -> [String] {
        try storage.read("SELECT id FROM episode WHERE subscription_id = ? ORDER BY published DESC, id",
                         [.text(subscriptionID)]) { $0.text(0)! }
    }

    func episodeRecords(where predicate: String = "1", params: [SQLValue] = [], includeNotes: Bool = true)
        throws -> [(episode: Episode, website: String?, chaptersURL: String?)] {
        try storage.episodeRecords(where: predicate, params: params, includeNotes: includeNotes)
    }
}

extension SQLite {
    func episodeRecords(where predicate: String = "1", params: [SQLValue] = [], includeNotes: Bool = true)
        throws -> [(episode: Episode, website: String?, chaptersURL: String?)] {
        try read("""
            SELECT e.id, e.subscription_id, e.guid, e.title, \(includeNotes ? "n.description" : "NULL"),
                e.published, e.duration, e.audio_url, e.artwork_url, e.chapters, e.audio_updated_at, e.website_url, e.chapters_url
            FROM episode e \(includeNotes ? "LEFT JOIN episode_notes n ON n.episode_id = e.id" : "")
            WHERE \(predicate) ORDER BY e.published DESC, e.id
            """, params) { row in
                let chapters = row.text(9)!
                let episode = Episode(id: row.text(0)!, subscriptionId: row.text(1)!, guid: row.text(2)!,
                    title: row.text(3)!, description: row.text(4) ?? "", published: row.int(5)!,
                    duration: row.double(6), audioUrl: row.text(7)!, artwork: row.text(8).map(Artwork.init),
                    chapters: chapters == "[]" ? [] : try ProtocolJSON.decode([Chapter].self, from: chapters),
                    audioUpdatedAt: row.int(10))
                return (episode, row.text(11), row.text(12))
            }
    }
}
