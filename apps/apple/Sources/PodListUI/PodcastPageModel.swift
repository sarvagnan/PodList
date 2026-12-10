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
    var dateText = ""
    var durationText = "—"
}

final class PodcastPublisherFeed: Sendable {
    let value: ParsedFeed
    let episodesByGUID: [String: ParsedEpisode]
    let guids: [String]

    init(_ value: ParsedFeed) {
        self.value = value
        episodesByGUID = Dictionary(value.episodes.map { ($0.guid, $0) }, uniquingKeysWith: { first, _ in first })
        guids = Array(episodesByGUID.keys)
    }
}

struct PodcastPageEpisode: Identifiable, Sendable {
    let guid: String
    let title: String
    let description: String
    let published: Int64
    let duration: Double?
    let localID: String?
    let shareURL: URL?
    let hasChapters: Bool
    let badge: EpisodeBadge
    let dateText: String
    let durationText: String

    init(guid: String, title: String, description: String, published: Int64, duration: Double?, localID: String?, badge: EpisodeBadge,
         shareURL: URL? = nil, hasChapters: Bool = false) {
        self.guid = guid
        self.title = title
        self.description = description
        self.published = published
        self.duration = duration
        self.localID = localID
        self.shareURL = shareURL
        self.hasChapters = hasChapters
        self.badge = badge
        dateText = Presentation.shortDate(published)
        durationText = duration.map(Presentation.time) ?? "—"
    }
    var stateText: String { badge.text }
    var playbackMark: EpisodePlaybackMark? { badge.mark }
    var id: String { localID ?? guid }
}

final class PodcastPageRows: Sendable {
    static let empty = PodcastPageRows([], title: "", artworkURL: nil)
    let episodes: [PodcastPageEpisode]
    let podcastTitle: String
    let ids: [String]
    let idSet: Set<String>
    let previews: [String: PodcastEpisodePreview]
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]
    let indices: [String: Int]

    init(_ episodes: [PodcastPageEpisode], title: String, artworkURL: URL?) {
        self.episodes = episodes
        podcastTitle = title
        ids = episodes.map(\.id)
        idSet = Set(ids)
        keyboardRows = episodes.map { TypeSelectionRow(id: $0.id, title: $0.title) }
        physicalIDs = ids.map(Optional.some)
        indices = Dictionary(ids.enumerated().map { ($0.element, $0.offset) }, uniquingKeysWith: { first, _ in first })
        previews = Dictionary(episodes.lazy.filter { $0.localID == nil }.map {
            ($0.id, PodcastEpisodePreview(title: $0.title, podcast: title, artworkURL: artworkURL,
                published: Date(timeIntervalSince1970: Double($0.published) / 1000), duration: $0.duration, notes: $0.description, dateText: $0.dateText, durationText: $0.durationText))
        }, uniquingKeysWith: { first, _ in first })
    }

    func contextMenuEpisodes(at index: Int, selected: IndexSet) -> [PodcastPageEpisode] {
        guard episodes.indices.contains(index) else { return [] }
        if selected.contains(index) { return selected.compactMap { episodes.indices.contains($0) ? episodes[$0] : nil } }
        return [episodes[index]]
    }

    func selectedEpisodes(_ selection: Set<String>) -> [PodcastPageEpisode] {
        guard !selection.isEmpty else { return [] }
        if selection.count > 32 || indices.count != episodes.count {
            return episodes.filter { selection.contains($0.id) }
        }
        return selection.compactMap { indices[$0] }.sorted().map { episodes[$0] }
    }
}

struct PodcastPageHeader: Equatable, Sendable {
    struct Input: Equatable {
        let subscription: Subscription?
        let publisher: PodcastPublisherFeed?

        static func == (lhs: Self, rhs: Self) -> Bool {
            lhs.subscription == rhs.subscription && lhs.publisher === rhs.publisher
        }
    }

    let title: String
    let artworkURL: URL?
    let author: String
    let description: String

    @concurrent static func prepare(_ input: Input) async -> Self {
        let subscription = input.subscription
        let catalogue = subscription?.unsubscribedAt == nil ? subscription : nil
        let publisher = input.publisher?.value
        return .init(title: catalogue?.title ?? publisher?.title ?? subscription?.title ?? "Podcast",
                     artworkURL: (catalogue?.artwork?.url ?? publisher?.artworkUrl ?? subscription?.artwork?.url).flatMap(URL.init(string:)),
                     author: catalogue?.author ?? publisher?.author ?? subscription?.author ?? "",
                     description: Presentation.plainShowNotes(catalogue?.description ?? publisher?.description ?? subscription?.description ?? ""))
    }
}

extension PodcastPageRows {
    /// Publisher items can be browsed before they have persistent catalogue IDs.
    @concurrent static func publisherRows(_ publisher: PodcastPublisherFeed?, catalogue: [EpisodeDetail],
                                          subscribed: Bool, search: String, header: PodcastPageHeader, library: LibraryModel)
        async -> Self {
        let local = catalogue.map { detail in
            let episode = detail.episode
            return PodcastPageEpisode(guid: episode.guid, title: episode.title, description: episode.description,
                               published: episode.published, duration: episode.duration, localID: episode.id,
                               badge: library.episodeBadge(episode.id),
                               shareURL: ShareLinks.episode(page: detail.websiteURL, enclosure: episode.audioUrl),
                               hasChapters: !episode.chapters.isEmpty)
        }
        let localByGUID = Dictionary(local.map { ($0.guid, $0) }, uniquingKeysWith: { first, _ in first })
        let remote = (publisher?.value.episodes ?? []).map { episode in
            PodcastPageEpisode(guid: episode.guid, title: episode.title, description: episode.description,
                               published: episode.published, duration: episode.duration,
                               localID: localByGUID[episode.guid]?.localID, badge: localByGUID[episode.guid]?.badge ?? EpisodeBadge(),
                               shareURL: localByGUID[episode.guid]?.shareURL ?? ShareLinks.episode(page: episode.link, enclosure: episode.audioUrl),
                               hasChapters: localByGUID[episode.guid]?.hasChapters ?? false)
        }
        let preferred = subscribed ? local : remote
        let fallback = subscribed ? remote : local
        let guids = Set(preferred.map(\.guid))
        let episodes = preferred + fallback.filter { !guids.contains($0.guid) }
        let words = Mentions.words(search)
        let matching = words.isEmpty ? episodes : episodes.filter { episode in
            let title = Mentions.fold(episode.title)
            var foldedNotes: String?
            return words.allSatisfy { word in
                if title.contains(word) { return true }
                let notes = foldedNotes ?? {
                    let value = Mentions.fold(episode.description)
                    foldedNotes = value
                    return value
                }()
                return notes.contains(word)
            }
        }
        return Self(matching, title: header.title, artworkURL: header.artworkURL)
    }
}

struct PodcastPageSelection: Sendable {
    let episodes: [PodcastPageEpisode]
    let rows: [EpisodeRow]
    let preview: PodcastEpisodePreview?
    let ids: Set<String>
    let episodeIDs: [String]
    let commandIDs: [String]
    var commandMetadata: EpisodeCommandMetadata? = nil
    let inspectorIDs: [String]
    let hasRemote: Bool
    static let empty = Self(episodes: [], rows: [], preview: nil, ids: [],
                            episodeIDs: [], commandIDs: [], inspectorIDs: [], hasRemote: false)

    @concurrent static func prepare(_ list: PodcastPageRows, ids: Set<String>, library: LibraryModel, store: EpisodeStore?) async -> Self {
        let episodes = list.selectedEpisodes(ids)
        let commandIDs = episodes.compactMap(\.localID)
        let rows: [EpisodeRow]
        var commandMetadata: EpisodeCommandMetadata?
        if episodes.count == 1, let episode = episodes.first, let id = episode.localID {
            let detail = try? await store?.detail(id).value
            rows = detail.map { [library.row(id, detail: $0)] } ?? []
            commandMetadata = .init(id: id, shareURL: episode.shareURL ?? rows.first?.shareURL,
                                    chapters: ChapterRow.rows(detail?.episode.chapters ?? []))
        } else {
            rows = []
        }
        let preview = ids.count == 1 ? ids.first.flatMap { list.previews[$0] } : nil
        return .init(episodes: episodes, rows: rows, preview: preview, ids: ids,
                     episodeIDs: episodes.map(\.id), commandIDs: commandIDs, commandMetadata: commandMetadata,
                     inspectorIDs: commandIDs + ids.subtracting(Set(commandIDs)).sorted(),
                     hasRemote: episodes.contains { $0.localID == nil })
    }
}
