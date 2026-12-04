import Foundation
import PodListDomain

/// Owned by a window or table coordinator for synchronous presentation.
package struct EpisodeSummaryCache {
    package enum Pin: Hashable { case visible, selected, playing, playlist, reading(Int) }

    private var summaries: [String: (value: EpisodeSummary, revision: Int64)] = [:]
    private var invalidated: [String: Int64] = [:]
    private var pinned: [Pin: Set<String>] = [:]
    private var resetRevision: Int64 = 0

    package init() {}

    package subscript(_ id: String) -> EpisodeSummary? { summaries[id]?.value }

    package mutating func pin(_ ids: Set<String>, for reason: Pin) {
        let previous = (ids.isEmpty ? pinned.removeValue(forKey: reason) : pinned.updateValue(ids, forKey: reason)) ?? []
        for id in previous.subtracting(ids) where !pinned.values.contains(where: { $0.contains(id) }) {
            summaries[id] = nil
            invalidated[id] = nil
        }
    }

    package mutating func fill(_ result: EpisodeQueryResult<[EpisodeSummary]>, generation: UInt64) {
        guard result.isCurrent(generation: generation, since: resetRevision) else { return }
        for summary in result.value where isPinned(summary.id) {
            let id = summary.id
            guard result.revision >= max(invalidated[id] ?? 0, summaries[id]?.revision ?? 0) else { continue }
            summaries[id] = (summary, result.revision)
        }
    }

    package mutating func invalidate(ids: Set<String>? = nil, through revision: Int64) {
        guard revision >= resetRevision else { return }
        if let ids {
            for id in ids where isPinned(id) {
                invalidated[id] = max(invalidated[id] ?? 0, revision)
                if let cached = summaries[id], cached.revision < revision { summaries[id] = nil }
            }
        } else {
            resetRevision = revision
            summaries = summaries.filter { $0.value.revision >= revision }
            invalidated = invalidated.filter { $0.value > revision }
        }
    }

    private func isPinned(_ id: String) -> Bool {
        pinned.values.contains { $0.contains(id) }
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
