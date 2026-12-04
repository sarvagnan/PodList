import Foundation
import PodListDomain

/// Owned by a window or table coordinator for synchronous presentation.
package struct EpisodeSummaryCache {
    package enum Pin: Hashable { case visible, selected, playing, playlist }

    private var summaries: [String: EpisodeSummary] = [:]
    private var pinned: [Pin: Set<String>] = [:]
    private var revision: Int64 = 0

    package init() {}

    package subscript(_ id: String) -> EpisodeSummary? { summaries[id] }

    package mutating func pin(_ ids: Set<String>, for reason: Pin) {
        let previous = pinned.updateValue(ids, forKey: reason) ?? []
        for id in previous.subtracting(ids) where !pinned.values.contains(where: { $0.contains(id) }) {
            summaries[id] = nil
        }
    }

    package mutating func fill(_ result: EpisodeQueryResult<[EpisodeSummary]>, generation: UInt64) {
        guard result.isCurrent(generation: generation, since: revision) else { return }
        revision = result.revision
        for summary in result.value where pinned.values.contains(where: { $0.contains(summary.id) }) {
            summaries[summary.id] = summary
        }
    }

    package mutating func invalidate(ids: Set<String>? = nil, through revision: Int64) {
        guard revision >= self.revision else { return }
        self.revision = revision
        if let ids {
            for id in ids { summaries[id] = nil }
        } else {
            summaries.removeAll()
        }
    }
}

extension EpisodeStore {
    package func chapters(for id: String, generation: UInt64) async throws -> EpisodeQueryResult<[Chapter]> {
        try await tagged(generation) { db in
            try db.read("SELECT chapters FROM episode WHERE id = ?", [.text(id)]) {
                let json = $0.text(0)!
                return json == "[]" ? [] : try ProtocolJSON.decode([Chapter].self, from: json)
            }.first ?? []
        }
    }

    package func publisherSource(for id: String) async throws -> (feedURL: String, websiteURL: String?)? {
        try await read { db in
            try db.read("""
                SELECT s.feed_url, e.website_url FROM episode e JOIN subscription s ON s.id = e.subscription_id WHERE e.id = ?
                """, [.text(id)]) { (feedURL: $0.text(0)!, websiteURL: $0.text(1)) }.first
        }
    }

    package func snapshotAndSubscribe(_ list: EpisodeListQuery, firstScreenSize: Int, generation: UInt64) async throws
        -> (snapshot: EpisodeQueryResult<[EpisodeSummary]>, subscription: LibraryChangeSubscription) {
        let subscription = await database.subscribeToLibraryChanges()
        let snapshot = try await firstScreen(list, size: firstScreenSize, generation: generation)
        return (snapshot, subscription)
    }
}

package struct EpisodePresentationUpdate: Sendable {
    package struct Link: Sendable {
        package let id: String
        package let url: String?
    }

    package let chapters: [Chapter]
    package let episodeLinks: [Link]
    package let podcastLink: Link?
}

extension EpisodeStore {
    package func presentationUpdate(for id: String, publisherLinks: Bool) async throws -> EpisodePresentationUpdate? {
        try await read { db in
            guard let episode = try db.read("""
                SELECT subscription_id, chapters, website_url FROM episode WHERE id = ?
                """, [.text(id)], map: { row in (row.text(0)!, row.text(1)!, row.text(2)) }).first else { return nil }
            let chapters = try ProtocolJSON.decode([Chapter].self, from: episode.1)
            let episodeLinks: [EpisodePresentationUpdate.Link]
            let podcastLink: EpisodePresentationUpdate.Link?
            if publisherLinks {
                episodeLinks = try db.read("SELECT id, website_url FROM episode WHERE subscription_id = ?", [.text(episode.0)]) {
                    .init(id: $0.text(0)!, url: $0.text(1))
                }
                podcastLink = try db.read("SELECT id, website_url FROM subscription WHERE id = ?", [.text(episode.0)]) {
                    EpisodePresentationUpdate.Link(id: $0.text(0)!, url: $0.text(1))
                }.first
            } else {
                episodeLinks = [.init(id: id, url: episode.2)]
                podcastLink = nil
            }
            return EpisodePresentationUpdate(chapters: chapters, episodeLinks: episodeLinks, podcastLink: podcastLink)
        }
    }

    package func podcastEpisodes(subscriptionID: String, generation: UInt64) async throws -> EpisodeQueryResult<[Episode]> {
        try await tagged(generation) { db in
            try db.episodeRecords(where: "e.subscription_id = ?", params: [.text(subscriptionID)]).map(\.episode)
        }
    }
}
