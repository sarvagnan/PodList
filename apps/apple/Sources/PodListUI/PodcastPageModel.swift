import Foundation
import PodListData
import PodListDomain

/// Publisher metadata is available before an Episode is brought into the Library.
struct PodcastEpisodePreview: Equatable {
    let title: String
    let podcast: String
    let artworkURL: URL?
    let published: Date
    let duration: Double?
    let notes: String
}

final class PodcastPublisherFeed {
    let value: ParsedFeed
    let episodesByGUID: [String: ParsedEpisode]

    init(_ value: ParsedFeed) {
        self.value = value
        episodesByGUID = Dictionary(value.episodes.map { ($0.guid, $0) }, uniquingKeysWith: { first, _ in first })
    }
}

struct PodcastPageEpisode: Identifiable {
    let guid: String
    let title: String
    let description: String
    let published: Int64
    let duration: Double?
    let localID: String?
    let badge: EpisodeBadge
    var stateText: String { badge.text }
    var playbackMark: EpisodePlaybackMark? { badge.mark }
    var id: String { localID ?? guid }
    var length: Double { duration ?? .infinity }
}

extension WindowSort {
    var podcastComparator: KeyPathComparator<PodcastPageEpisode> {
        switch column {
        case .title: KeyPathComparator(\.title, order: order)
        case .published: KeyPathComparator(\.published, order: order)
        case .length: KeyPathComparator(\.length, order: order)
        case .state: KeyPathComparator(\.stateText, order: order)
        }
    }
}

final class PodcastPageRows {
    let episodes: [PodcastPageEpisode]
    let ids: [String]
    let idSet: Set<String>
    let previews: [String: PodcastEpisodePreview]
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]
    let physicalIDsWithHeader: [String?]
    private let indices: [String: Int]

    init(_ episodes: [PodcastPageEpisode], title: String, artworkURL: URL?) {
        self.episodes = episodes
        ids = episodes.map(\.id)
        idSet = Set(ids)
        keyboardRows = episodes.map { TypeSelectionRow(id: $0.id, title: $0.title) }
        physicalIDs = ids.map(Optional.some)
        physicalIDsWithHeader = [nil] + physicalIDs
        indices = Dictionary(ids.enumerated().map { ($0.element, $0.offset) }, uniquingKeysWith: { first, _ in first })
        previews = Dictionary(episodes.lazy.filter { $0.localID == nil }.map {
            ($0.id, PodcastEpisodePreview(title: $0.title, podcast: title, artworkURL: artworkURL,
                published: Date(timeIntervalSince1970: Double($0.published) / 1000), duration: $0.duration, notes: $0.description))
        }, uniquingKeysWith: { first, _ in first })
    }

    func selectedEpisodes(_ selection: Set<String>) -> [PodcastPageEpisode] {
        guard !selection.isEmpty else { return [] }
        if selection.count > 32 || indices.count != episodes.count {
            return episodes.filter { selection.contains($0.id) }
        }
        return selection.compactMap { indices[$0] }.sorted().map { episodes[$0] }
    }
}

/// Keep the publisher/catalogue merge separate from the current filter and sort.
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
    let library: LibraryModel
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
    private var visible: (search: String, sort: [WindowSort], progress: Int?, rows: PodcastPageRows)?

    init(library: LibraryModel, feedURL: String, publisher: PodcastPublisherFeed?) {
        self.library = library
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

    func rows(search: String, sort: [WindowSort]) -> PodcastPageRows {
        let progress = library.progressRevision(sortedByState: sort.contains { $0.column == .state })
        if let visible, visible.search == search, visible.sort == sort, visible.progress == progress { return visible.rows }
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
        let ordered = sort.isEmpty ? matching : matching.sorted(using: sort.map(\.podcastComparator))
        let rows = PodcastPageRows(ordered, title: title, artworkURL: artworkURL)
        visible = (search, sort, progress, rows)
        return rows
    }
}
