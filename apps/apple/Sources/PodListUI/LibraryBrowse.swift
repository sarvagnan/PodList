import Foundation
import Observation
import PodListData
import PodListDomain

/// A Library destination in the browse lists of the iPhone and iPad sidebar, tvOS and CarPlay.
public struct BrowseItem: Identifiable, Hashable, Sendable {
    public let destination: Destination
    public let title: String
    /// The active Playlist, which playback follows.
    public let active: Bool
    public var id: Destination { destination }
}

public struct BrowseSection: Identifiable, Equatable, Sendable {
    public enum Kind: String, Sendable, CaseIterable {
        case views = "Views", playlists = "Playlists", subscriptions = "Subscriptions"
    }
    public let kind: Kind
    public let items: [BrowseItem]
    public var id: Kind { kind }
    public var title: String { kind.rawValue }
}

/// An Episode row in those lists, formatted once when its list loads.
public struct BrowseEpisode: Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    /// Podcast, publication date and length.
    public let detail: String
    public let artworkURL: URL?
    public let played: Bool
    /// The Playlist this row is an Entry of. Playing it plays that Entry; otherwise it plays now.
    public let playlistID: String?
}

/// An Episode's details for the details screen. Chapters are not read here: they are read only
/// when a streamed Episode plays, or from the file after a download.
public struct BrowseEpisodeDetails: Equatable, Sendable {
    public let id: String
    public let title: String
    public let podcast: String
    public let detail: String
    public let notes: String
    public let artworkURL: URL?
}

public enum LibraryBrowse {
    /// The sections in the order given: Views and Playlists in the Library's order, Subscriptions by title.
    /// Built once per Library change, never in a view's body.
    public static func sections(_ kinds: [BrowseSection.Kind], state: State, subscriptions: [Subscription]) -> [BrowseSection] {
        kinds.map { kind in
            let items: [BrowseItem] = switch kind {
            case .views:
                state.views.map { BrowseItem(destination: .view($0.id), title: $0.name, active: false) }
            case .playlists:
                state.playlists.map {
                    BrowseItem(destination: .playlist($0.id), title: $0.name, active: $0.id == state.activePlaylistId)
                }
            case .subscriptions:
                subscriptions.filter { $0.unsubscribedAt == nil }
                    .sorted { $0.title.localizedStandardCompare($1.title) == .orderedAscending }
                    .map { BrowseItem(destination: .subscription($0.id), title: $0.title, active: false) }
            }
            return BrowseSection(kind: kind, items: items)
        }
    }

    /// The Episode list a destination shows, or nil for one with none: All Views, Subscriptions, Search,
    /// Trash, or a View or Playlist that no longer exists.
    static func query(_ destination: Destination, state: State, now: Int64) -> EpisodeListQuery? {
        switch destination {
        case let .view(id): state.views.first { $0.id == id }.map { .view($0, now: now) }
        case let .playlist(id): state.playlists.contains { $0.id == id } ? .playlist(id) : nil
        case let .subscription(id): .podcast(id)
        case .views, .subscriptions, .search, .trash: nil
        }
    }

    static func episodes(_ summaries: [EpisodeSummary], playlistID: String?) -> [BrowseEpisode] {
        summaries.map { summary in
            BrowseEpisode(id: summary.id, title: summary.title,
                          detail: detail(podcast: summary.podcast, published: summary.published, duration: summary.duration),
                          artworkURL: summary.artworkURL.flatMap(URL.init(string:)), played: summary.played,
                          playlistID: playlistID)
        }
    }

    static func details(_ value: EpisodeDetail, podcast: String?, artwork: String?) -> BrowseEpisodeDetails {
        let episode = value.episode
        return BrowseEpisodeDetails(id: episode.id, title: episode.title, podcast: podcast ?? "",
            detail: detail(podcast: nil, published: episode.published, duration: episode.duration),
            notes: Presentation.plainShowNotes(episode.description),
            artworkURL: (episode.artwork?.url ?? artwork).flatMap(URL.init(string:)))
    }

    static func detail(podcast: String?, published: Int64?, duration: Double?) -> String {
        var parts: [String] = []
        if let podcast, !podcast.isEmpty { parts.append(podcast) }
        if let published, published > 0 {
            parts.append(Date(timeIntervalSince1970: Double(published) / 1000).formatted(date: .abbreviated, time: .omitted))
        }
        if let duration, duration.isFinite, duration > 0 { parts.append(Presentation.time(duration)) }
        return parts.joined(separator: " · ")
    }
}

/// The first page of a destination's Episodes. Reads go to the catalogue reader, never the writer,
/// and rows are formatted off the main actor.
@MainActor @Observable
public final class BrowseEpisodeList {
    /// Enough for a compact list; the rest of a long View is for the Mac's table.
    public static let pageSize = 200
    public private(set) var episodes: [BrowseEpisode] = []
    public private(set) var loading = false
    public private(set) var failed = false
    @ObservationIgnored private var generation: UInt64 = 0

    public init() {}

    public func load(_ destination: Destination, app: ApplicationModel) async {
        guard let library = app.library, let store = app.database?.episodeStore else {
            generation &+= 1; episodes = []; loading = false; return
        }
        await load(destination, state: library.state, now: library.now, store: store)
    }

    func load(_ destination: Destination, state: State, now: Int64, store: EpisodeStore) async {
        generation &+= 1
        let current = generation
        guard let query = LibraryBrowse.query(destination, state: state, now: now) else {
            episodes = []; loading = false; failed = false; return
        }
        let playlistID: String? = if case let .playlist(id) = destination { id } else { nil }
        loading = true
        do {
            let rows = try await Self.read(query, playlistID: playlistID, store: store, generation: current)
            guard current == generation else { return }
            // A Library change that leaves the rows as they were redraws nothing.
            if episodes != rows { episodes = rows }
            failed = false
        } catch {
            guard current == generation else { return }
            failed = !(error is CancellationError)
        }
        loading = false
    }

    @concurrent nonisolated private static func read(_ query: EpisodeListQuery, playlistID: String?, store: EpisodeStore,
                                                     generation: UInt64) async throws -> [BrowseEpisode] {
        let rows = try await store.rows(query, range: 0..<pageSize, generation: generation)
        return LibraryBrowse.episodes(rows.value, playlistID: playlistID)
    }

    /// The details screen's content, read when it opens.
    public static func details(_ id: String, app: ApplicationModel) async -> BrowseEpisodeDetails? {
        guard let store = app.database?.episodeStore else { return nil }
        let subscriptions = app.library?.subscriptions ?? []
        return await details(id, store: store, subscriptions: subscriptions)
    }

    @concurrent nonisolated static func details(_ id: String, store: EpisodeStore, subscriptions: [Subscription]) async
        -> BrowseEpisodeDetails? {
        guard let value = try? await store.detail(id).value else { return nil }
        let subscription = subscriptions.first { $0.id == value.episode.subscriptionId }
        return LibraryBrowse.details(value, podcast: subscription?.title, artwork: subscription?.artwork?.url)
    }
}

extension ApplicationModel {
    /// A Playlist Entry plays in its Playlist; any other Episode plays now in the active Playlist.
    public func play(_ episode: BrowseEpisode) {
        if let playlistID = episode.playlistID { playback?.playEntry(playlist: playlistID, episode: episode.id) }
        else { playback?.playNow(episode.id) }
    }

    /// Browse sections for the compact clients, built from the current Library.
    public func browseSections(_ kinds: [BrowseSection.Kind]) -> [BrowseSection] {
        guard let library else { return [] }
        return LibraryBrowse.sections(kinds, state: library.state, subscriptions: library.subscriptions)
    }
}
