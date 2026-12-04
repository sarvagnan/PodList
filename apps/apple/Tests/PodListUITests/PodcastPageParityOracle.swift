import Foundation
import PodListDomain
@testable import PodListUI

/// Keep the publisher/catalogue merge separate from the current search.
@MainActor
final class PodcastPageModel {
    private var snapshot: PodcastPageSnapshot?

    func page(library: LibraryModel, feedURL: String, publisher: PodcastPublisherFeed?) -> PodcastPageSnapshot {
        if let snapshot, snapshot.libraryIdentity == library.snapshotIdentity,
           snapshot.feedURL == feedURL, snapshot.publisher === publisher {
            return snapshot
        }
        let next = PodcastPageSnapshot(library: library, feedURL: feedURL, publisher: publisher)
        snapshot = next
        return next
    }
}

@MainActor
final class PodcastPageSnapshot {
    let libraryIdentity: LibraryProjectionIdentity
    let feedURL: String
    let publisher: PodcastPublisherFeed?
    let subscription: Subscription?
    let title: String
    let artworkURL: URL?
    let author: String
    let description: String
    private let episodes: [PodcastPageEpisode]
    private lazy var searchFields = episodes.map { (Mentions.fold($0.title), Mentions.fold($0.description)) }
    private var visible: (search: String, rows: PodcastPageRows)?

    init(library: LibraryModel, feedURL: String, publisher: PodcastPublisherFeed?) {
        libraryIdentity = library.snapshotIdentity
        self.feedURL = feedURL
        self.publisher = publisher
        let subscription = library.subscriptionForFeed(feedURL)
        self.subscription = subscription
        let catalogue = subscription?.unsubscribedAt == nil ? subscription : nil
        let feed = publisher?.value
        title = catalogue?.title ?? feed?.title ?? subscription?.title ?? "Podcast"
        artworkURL = (catalogue?.artwork?.url ?? feed?.artworkUrl ?? subscription?.artwork?.url).flatMap(URL.init(string:))
        author = catalogue?.author ?? feed?.author ?? subscription?.author ?? ""
        description = Presentation.plainShowNotes(catalogue?.description ?? feed?.description ?? subscription?.description ?? "")

        let local = library.snapshot.episodes.lazy.filter { $0.subscriptionId == subscription?.id }.map {
            return PodcastPageEpisode(guid: $0.guid, title: $0.title, description: $0.description, published: $0.published,
                duration: $0.duration, localID: $0.id, badge: library.episodeBadge($0.id))
        }
        let localEpisodes = Array(local)
        let localByGUID = Dictionary(localEpisodes.map { ($0.guid, $0) }, uniquingKeysWith: { first, _ in first })
        let remote = (feed?.episodes ?? []).map {
            let match = localByGUID[$0.guid]
            return PodcastPageEpisode(guid: $0.guid, title: $0.title, description: $0.description, published: $0.published,
                duration: $0.duration, localID: match?.localID, badge: match?.badge ?? EpisodeBadge())
        }
        let preferred = catalogue != nil ? localEpisodes : remote
        let fallback = catalogue != nil ? remote : localEpisodes
        let guids = Set(preferred.map(\.guid))
        episodes = preferred + fallback.filter { !guids.contains($0.guid) }
    }

    func rows(search: String) -> PodcastPageRows {
        if let visible, visible.search == search { return visible.rows }
        let words = Mentions.words(search)
        let matching: [PodcastPageEpisode]
        if words.isEmpty {
            matching = episodes
        } else {
            let fields = searchFields
            matching = episodes.enumerated().compactMap { index, episode in
                let (title, description) = fields[index]
                return words.allSatisfy { title.contains($0) || description.contains($0) } ? episode : nil
            }
        }
        let rows = PodcastPageRows(matching, title: title, artworkURL: artworkURL)
        visible = (search, rows)
        return rows
    }
}
