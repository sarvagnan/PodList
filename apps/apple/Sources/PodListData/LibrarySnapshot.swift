import Foundation
import PodListDomain

/// State and Subscription metadata published to the UI. Episode rows have their own change feed.
public struct LibrarySnapshot: Equatable, Sendable {
    public package(set) var isReady: Bool
    public package(set) var state: State
    public let subscriptions: [Subscription]
    public let podcastLinks: [String: String]

    public init(state: State, subscriptions: [Subscription], podcastLinks: [String: String] = [:], isReady: Bool = true) {
        self.isReady = isReady
        self.state = state
        self.subscriptions = subscriptions
        self.podcastLinks = podcastLinks
    }
}

extension LocalDatabase {
    public nonisolated func readLibraryMetadata() async throws -> LibrarySnapshot {
        try await episodeStore.readMetadata { try $0.libraryMetadata(standalone: self.standalone) }
    }

    public func readSubscription(id: String) throws -> Subscription? {
        try storage.readSubscriptions(where: "id = ?", params: [.text(id)]).first
    }

    public func readSubscription(feedURL: String) throws -> Subscription? {
        try storage.readSubscriptions(where: "feed_url = ?", params: [.text(feedURL)]).first
    }

    public func readSubscriptions(activeOnly: Bool = false) throws -> [Subscription] {
        try storage.readSubscriptions(where: activeOnly ? "unsubscribed_at IS NULL" : "1")
    }
}

extension SQLite {
    func libraryMetadata(standalone: Bool) throws -> LibrarySnapshot {
        var state = try StateIndex.rowsToState(stateRows(includingEntryIndex: false, includingEpisodeFacts: false))
        state.episodeStates = try episodeFacts()
        let subscriptions = try readSubscriptions(where: "1")
        let links = try read("SELECT id, website_url FROM subscription WHERE website_url IS NOT NULL") {
            ($0.text(0)!, $0.text(1)!)
        }
        return LibrarySnapshot(state: state, subscriptions: subscriptions,
            podcastLinks: Dictionary(uniqueKeysWithValues: links), isReady: try libraryIsReady(standalone: standalone))
    }

    func libraryIsReady(standalone: Bool) throws -> Bool {
        try standalone || read("""
            SELECT 1 FROM sync_meta
            WHERE key = 'initialCatalogueComplete' AND value = 'true'
              AND EXISTS (SELECT 1 FROM sync_meta WHERE key = 'userCursor')
            """) { _ in true }.first == true
    }

    func episodeFacts() throws -> [String: EpisodeState] {
        var facts: [String: EpisodeState] = [:]
        let count = try read("SELECT count(*) FROM episode_state", map: { $0.int(0) }).first ?? nil
        if let count, count > 0 {
            facts.reserveCapacity(Int(count))
        }
        try scan("SELECT episode_id, played_at, played_source, starred FROM episode_state", []) { row in
            let id = row.text(0)!
            let playedAt = row.int(1)
            let played = try row.withTextBytes(2) { try ProtocolJSON.decodePlayed(from: $0, playedAt: playedAt) }
            facts[id] = EpisodeState(episodeId: id, played: played, starred: row.int(3) == 1)
        }
        return facts
    }

    func readSubscriptions(where predicate: String, params: [SQLValue] = []) throws -> [Subscription] {
        var subscriptions = try read("""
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
        for operation in try read("""
            SELECT operation FROM outbox WHERE operation ->> '$.change._tag' = 'SetSubscriptionOverrides' ORDER BY seq
            """, map: {
            try ProtocolJSON.decode(Operation.self, from: $0.text(0)!)
        }) {
            if case let .setSubscriptionOverrides(id, settings, threshold) = operation.change, let index = indices[id] {
                subscriptions[index].playbackSettings = settings
                subscriptions[index].playedThreshold = threshold
            }
        }
        return subscriptions
    }
}

extension LocalDatabase {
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

    func episodeRecords(where predicate: String, params: [SQLValue] = [], includeNotes: Bool = true)
        throws -> [(episode: Episode, website: String?, chaptersURL: String?)] {
        try storage.episodeRecords(where: predicate, params: params, includeNotes: includeNotes)
    }
}

extension SQLite {
    func episodeRecords(where predicate: String, params: [SQLValue] = [], includeNotes: Bool = true)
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
