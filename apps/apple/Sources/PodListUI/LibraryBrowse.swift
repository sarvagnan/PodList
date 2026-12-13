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
    public let starred: Bool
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
                          starred: summary.starred, playlistID: playlistID)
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
            parts.append(Presentation.shortDate(published))
        }
        if let duration, duration.isFinite, duration > 0 { parts.append(Presentation.time(duration)) }
        return parts.joined(separator: " · ")
    }

    /// The rebuilt item for a selected destination, or nil once it is gone. Selection follows the
    /// destination, so a rename or a Playlist becoming active keeps it.
    public static func item(_ destination: Destination?, in sections: [BrowseSection]) -> BrowseItem? {
        guard let destination else { return nil }
        for section in sections {
            if let item = section.items.first(where: { $0.destination == destination }) { return item }
        }
        return nil
    }

    /// The sections with at most `limit` items in all, in order, leaving out sections with none left.
    /// CarPlay's item limit covers the whole list, not each section.
    public static func capped(_ sections: [BrowseSection], total limit: Int) -> [BrowseSection] {
        var remaining = max(0, limit)
        return sections.compactMap { section in
            let items = Array(section.items.prefix(remaining))
            remaining -= items.count
            return items.isEmpty ? nil : BrowseSection(kind: section.kind, items: items)
        }
    }

    /// Whether a published change-feed batch changes an open list's rows, decided as the Mac's
    /// Episode table does: Episode rows and their facts, and for Playlist Entries their order too.
    static func reloads(_ batch: LibraryChangeBatch, entries: Bool) -> Bool {
        switch batch {
        case .reset: true
        case let .changes(_, changes):
            changes.contains { change in
                change.catalogueComplete || change.affectsEpisodeRows ||
                    entries && !change.stateParts.isDisjoint(with: ["entry_index", "playlist", "setting"])
            }
        }
    }
}

/// The first page of a destination's Episodes. Reads go to the catalogue reader, never the writer,
/// and rows are formatted off the main actor.
@MainActor @Observable
public final class BrowseEpisodeList {
    /// Enough for a compact list; the rest of a long View is for the Mac's table.
    public static let pageSize = 200
    /// The destination the rows belong to. Rows never outlive a switch to another destination.
    public private(set) var destination: Destination?
    public private(set) var episodes: [BrowseEpisode] = []
    public private(set) var loading = false
    public private(set) var failed = false
    @ObservationIgnored private var generation: UInt64 = 0

    public init() {}

    /// Loads once, as CarPlay's Episode list does.
    public func load(_ destination: Destination, app: ApplicationModel) async {
        guard let library = app.library, let store = app.database?.episodeStore else { clear(); return }
        await load(destination, state: library.state, now: library.now, store: store)
    }

    /// Loads, then reloads whenever the Library change feed changes these rows (new Episodes from
    /// a sync or feed refresh, Played and Starred marks, Entry order) until the calling task is cancelled.
    public func follow(_ destination: Destination, app: ApplicationModel) async {
        guard let library = app.library, let database = app.database else { clear(); return }
        await follow(destination, state: library.state, now: library.now, database: database)
    }

    func follow(_ destination: Destination, state: State, now: Int64, database: LocalDatabase) async {
        let store = database.episodeStore
        guard let revision = await load(destination, state: state, now: now, store: store) else { return }
        let entries = LibraryBrowse.query(destination, state: state, now: now)?.usesEntryIdentity == true
        await Self.watch(database, from: revision, entries: entries) { [weak self] in
            await self?.load(destination, state: state, now: now, store: store)
        }
    }

    private func clear() {
        generation &+= 1
        destination = nil; episodes = []; loading = false; failed = false
    }

    /// The revision the rows were read at (-1 after a failed read), or nil when the destination has no
    /// Episode list or a later load took over.
    @discardableResult
    func load(_ destination: Destination, state: State, now: Int64, store: EpisodeStore) async -> Int64? {
        generation &+= 1
        let current = generation
        if self.destination != destination {
            self.destination = destination; episodes = []; failed = false
        }
        guard let query = LibraryBrowse.query(destination, state: state, now: now) else {
            loading = false; return nil
        }
        let playlistID: String? = if case let .playlist(id) = destination { id } else { nil }
        loading = true
        defer { if current == generation { loading = false } }
        do {
            let read = try await Self.read(query, playlistID: playlistID, store: store, generation: current)
            guard current == generation else { return nil }
            // A change that leaves the rows as they were redraws nothing.
            if episodes != read.rows { episodes = read.rows }
            failed = false
            return read.revision
        } catch {
            guard current == generation else { return nil }
            failed = !(error is CancellationError)
            return -1
        }
    }

    @concurrent nonisolated private static func read(_ query: EpisodeListQuery, playlistID: String?, store: EpisodeStore,
                                                     generation: UInt64) async throws -> (rows: [BrowseEpisode], revision: Int64) {
        let result = try await store.rows(query, range: 0..<pageSize, generation: generation)
        return (LibraryBrowse.episodes(result.value, playlistID: playlistID), result.revision)
    }

    /// The Mac's change-feed loop: catch up on what was committed since the read, then reload on
    /// each published batch that changes the rows. The feed coalesces wake-ups; nothing here waits
    /// on the main actor.
    @concurrent nonisolated private static func watch(_ database: LocalDatabase, from revision: Int64, entries: Bool,
                                                      reload: @escaping @MainActor @Sendable () async -> Int64?) async {
        let subscription = await database.subscribeToLibraryChanges()
        var cursor = max(revision, min(subscription.revision, database.episodeStore.publishedRevision))
        if revision < cursor, !Task.isCancelled { _ = await reload() }
        for await _ in subscription.updates {
            guard !Task.isCancelled else { return }
            let batch = await database.libraryChanges(since: cursor, publishedOnly: true)
            switch batch {
            case let .reset(to: through), let .changes(through, _): cursor = through
            }
            if LibraryBrowse.reloads(batch, entries: entries), !Task.isCancelled { _ = await reload() }
        }
    }

    /// The details screen's content, read when it opens.
    public static func details(_ id: String, app: ApplicationModel) async -> BrowseEpisodeDetails? {
        guard let store = app.database?.episodeStore, let library = app.library else { return nil }
        return await details(id, store: store, library: library)
    }

    /// The podcast comes from every Subscription the Library holds, unsubscribed ones included, so a
    /// Starred Episode or an Entry from an unsubscribed podcast keeps its title and artwork.
    @concurrent nonisolated static func details(_ id: String, store: EpisodeStore, library: LibraryModel) async
        -> BrowseEpisodeDetails? {
        guard let value = try? await store.detail(id).value else { return nil }
        let subscription = library.subscription(value.episode.subscriptionId)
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
