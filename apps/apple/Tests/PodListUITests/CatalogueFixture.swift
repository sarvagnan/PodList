import Foundation
import PodListDomain
import ProtocolTestSupport
import Synchronization
@testable import PodListData
@testable import PodListUI

/// Small explicit fixtures for synchronous presentation tests and store differential oracles.
struct CatalogueFixture: Equatable, Sendable {
    let metadata: LibrarySnapshot
    let episodes: [Episode]
    let episodeLinks: [String: String]
    var subscriptions: [Subscription] { metadata.subscriptions }
    var state: State { metadata.state }

    init(state: State, subscriptions: [Subscription], episodes: [Episode], episodeLinks: [String: String] = [:],
         podcastLinks: [String: String] = [:], isReady: Bool = true) {
        metadata = LibrarySnapshot(state: state, subscriptions: subscriptions, podcastLinks: podcastLinks, isReady: isReady)
        self.episodes = episodes
        self.episodeLinks = episodeLinks
    }
}

extension LocalDatabase {
    func readCatalogueFixture() async throws -> CatalogueFixture {
        let metadata = try await readLibraryMetadata()
        let records = try episodeRecords(where: "1")
        return CatalogueFixture(state: metadata.state, subscriptions: metadata.subscriptions, episodes: records.map(\.episode),
            episodeLinks: Dictionary(uniqueKeysWithValues: records.compactMap { record in
                record.website.map { (record.episode.id, $0) }
            }), podcastLinks: metadata.podcastLinks, isReady: metadata.isReady)
    }
}

private struct FixtureBinding: Sendable {
    weak var library: LibraryModel?
    let catalogue: CatalogueFixture
}
private let fixtures = Mutex<[ObjectIdentifier: FixtureBinding]>([:])

extension LibraryModel {
    convenience init(fixture: CatalogueFixture, deviceID: String, now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) {
        self.init(snapshot: fixture.metadata, deviceID: deviceID, now: now)
        bindFixture(fixture)
    }

    func bindFixture(_ fixture: CatalogueFixture) {
        fixtures.withLock {
            $0 = $0.filter { $0.value.library != nil }
            $0[ObjectIdentifier(self)] = FixtureBinding(library: self, catalogue: fixture)
        }
    }

    private var fixture: CatalogueFixture? {
        fixtures.withLock { values in
            guard let value = values[ObjectIdentifier(self)], value.library === self else { return nil }
            return value.catalogue
        }
    }
    var fixtureEpisodes: [Episode] { fixture?.episodes ?? [] }

    func episode(_ id: String) -> Episode? { fixtureEpisodes.first { $0.id == id } }
    func chapterRows(for id: String) -> [ChapterRow] { ChapterRow.rows(episode(id)?.chapters ?? []) }
    func episodeShareURL(_ id: String) -> URL? { row(id).shareURL }

    func row(_ id: String, entry: Entry? = nil, cursor: String? = nil, ordinal: Int? = nil, playlistID: String? = nil) -> EpisodeRow {
        let detail = episode(id).map { EpisodeDetail(episode: $0, websiteURL: fixture?.episodeLinks[id], chaptersURL: nil) }
        return row(id, detail: detail, entry: entry, cursor: cursor, ordinal: ordinal, playlistID: playlistID)
    }

    func containsInLibrary(_ id: String) -> Bool { libraryEpisodes.contains { $0.id == id } }

    func viewEpisodes(_ view: PodListDomain.View) -> [Episode] {
        ViewRules.evaluate(view, subscriptions: snapshot.subscriptions, episodes: fixtureEpisodes, state: state, now: now)
    }

    func viewDraftCount(_ view: PodListDomain.View) -> Int { viewEpisodes(view).count }

    var libraryEpisodes: [Episode] {
        viewEpisodes(.init(id: "library", name: "Library", filter: .init(), sort: .publishedDesc, limit: nil))
    }

    func rows(for destination: Destination?, search: String = "") -> [EpisodeRow] {
        guard let destination, let rows = makeRows(for: destination) else { return [] }
        return matchingSearch(rows, search: search, literalSubstring: destination == .search)
    }

    /// The Settings sheet can preview a Playlist from Trash using the same Entry projection.
    func rows(forTrashedPlaylist playlist: Playlist, search: String) -> [EpisodeRow] {
        matchingSearch(makePlaylistRows(playlist, isTrashed: true), search: search)
    }

    private func matchingSearch(_ rows: [EpisodeRow], search: String, literalSubstring: Bool = false) -> [EpisodeRow] {
        guard !search.isEmpty, !rows.isEmpty else { return rows }
        let words = Mentions.words(search)
        guard !words.isEmpty else { return rows }
        return rows.filter { row in
            let fields = [row.title, row.podcast, row.episode?.description ?? ""].map(Mentions.fold)
            if literalSubstring {
                return words.allSatisfy { word in fields.contains { $0.range(of: word, options: .literal) != nil } }
            }
            return words.allSatisfy { word in fields.contains { $0.contains(word) } }
        }
    }
    private func makeRows(for destination: Destination) -> [EpisodeRow]? {
        switch destination {
        case let .view(id):
            return savedView(id).map { viewEpisodes($0).map { row($0.id) } }
        case let .playlist(id):
            return playlist(id).map { makePlaylistRows($0, isTrashed: false) }
        case let .subscription(id):
            guard subscription(id) != nil else { return nil }
            return libraryEpisodes.filter { $0.subscriptionId == id }.map { row($0.id) }
        case .search: return libraryEpisodes.map { row($0.id) }
        default: return nil
        }
    }

    private func makePlaylistRows(_ playlist: Playlist, isTrashed: Bool) -> [EpisodeRow] {
        playlist.entries.enumerated().map {
            row($0.element.episodeId, entry: $0.element, cursor: playlist.cursor, ordinal: $0.offset + 1,
                playlistID: isTrashed ? nil : playlist.id)
        }
    }

    public var sidebar: [SidebarSection] {
        let snapshot = snapshot
        let now = now
        let views = Dictionary(snapshot.state.views.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let playlists = Dictionary(snapshot.state.playlists.map { ($0.id, $0.entries.count) }, uniquingKeysWith: { first, _ in first })
        return sidebarOutline.map { section in
            SidebarSection(name: section.name, items: section.items.map { item in
                let count: Int
                switch item.destination {
                case let .view(id):
                    count = views[id].map {
                        ViewRules.count($0, subscriptions: snapshot.subscriptions, episodes: fixtureEpisodes,
                                        state: snapshot.state, now: now)
                    } ?? 0
                case let .playlist(id):
                    count = playlists[id] ?? 0
                default:
                    return item
                }
                return SidebarItem(destination: item.destination, name: item.name, count: count,
                                   active: item.active, clearOnPlayed: item.clearOnPlayed)
            })
        }
    }
    public var player: PlayerPresentation? {
        guard let lookup = playlistEntries(state.activePlaylistId),
              let cursor = lookup.playlist.cursor, let index = lookup.index(of: cursor) else { return nil }
        let playlist = lookup.playlist
        let entry = playlist.entries[index]
        let row = row(entry.episodeId, entry: entry, cursor: playlist.cursor, ordinal: nil, playlistID: playlist.id)
        let subscription = row.episode.flatMap { subscription($0.subscriptionId) }
        let speed = subscription?.playbackSettings.speed ?? state.playbackSettings.speed
        return PlayerPresentation(row: row, artworkURL: subscription?.artwork.flatMap { URL(string: $0.url) },
            playlistID: playlist.id, playlistName: playlist.name, entriesAfter: playlist.entries.count - index - 1, speed: speed)
    }
}

extension PodListUI.EpisodeSelectionSummary {
    init(ids: [String], library: LibraryModel) {
        self.init(ids: ids, rows: Dictionary(uniqueKeysWithValues: Set(ids).map { ($0, library.row($0)) }))
    }
}

/// The displayed order and its lookup index are shared by selection, drag and keyboard navigation.
final class EpisodeListProjection: Sendable {
    static let empty = EpisodeListProjection([])
    let rows: [EpisodeRow]
    let ids: [String]
    let idSet: Set<String>
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]
    let index: [String: Int]

    init(_ rows: [EpisodeRow]) {
        self.rows = rows
        ids = rows.map(\.id)
        idSet = Set(ids)
        keyboardRows = rows.map { TypeSelectionRow(id: $0.id, title: $0.title) }
        physicalIDs = ids.map(Optional.some)
        index = Dictionary(ids.enumerated().map { ($0.element, $0.offset) }, uniquingKeysWith: { first, _ in first })
    }

    func selectedRows(_ selection: Set<String>) -> [EpisodeRow] {
        guard !selection.isEmpty else { return [] }
        // A typical selection only needs a few lookups. Keep the linear pass for
        // Select All and for any catalogue containing duplicate row IDs.
        if selection.count > 32 || index.count != rows.count {
            return rows.filter { selection.contains($0.id) }
        }
        return selection.compactMap { index[$0] }.sorted().map { rows[$0] }
    }
}

public struct PlayerPresentation: Sendable {
    public let row: EpisodeRow
    public let artworkURL: URL?
    public let playlistID: String
    public let playlistName: String
    public let entriesAfter: Int
    public let speed: Double
    /// Full-width centred headings, in visual and VoiceOver order; the view truncates only when needed.
    public var headingLines: [String] { [row.title, row.podcast] }
    public var elapsed: String { Presentation.time(row.position ?? 0) }
    public var remaining: String {
        row.episode?.duration.map { "−" + Presentation.time(max(0, $0 - (row.position ?? 0))) } ?? "—"
    }
    public var fraction: Double {
        guard let duration = row.episode?.duration, duration > 0 else { return 0 }
        return min(1, max(0, (row.position ?? 0) / duration))
    }
    public var queueText: String { "\(playlistName) · \(entriesAfter) \(entriesAfter == 1 ? "Entry" : "Entries") after current" }
}

#if os(macOS)
extension EpisodeListProjection: ProjectedEpisodeRows {
    var rowIndices: [String: Int] { index }
    func episode(at index: Int) -> any NativeEpisodeRow { rows[index] }
    func podcastName(at index: Int) -> String { rows[index].podcast }
}

#endif

@MainActor private final class FixtureWindowList {
    weak var window: WindowModel?
    let identity: LibraryProjectionIdentity
    let destination: Destination?
    let search: String
    let progress: Set<String>?
    let projection: EpisodeListProjection

    init(window: WindowModel, library: LibraryModel, progress: Set<String>?, projection: EpisodeListProjection) {
        self.window = window
        identity = library.snapshotIdentity
        destination = window.destination
        search = window.search
        self.progress = progress
        self.projection = projection
    }
}
@MainActor private var windowLists: [ObjectIdentifier: FixtureWindowList] = [:]

@MainActor extension WindowModel {
    func rows(in library: LibraryModel) -> [EpisodeRow] { episodeList(in: library).rows }

    func episodeList(in library: LibraryModel) -> EpisodeListProjection {
        let progress = if case let .view(id) = destination, library.savedView(id)?.filter.played == .inProgress {
            Set(library.state.playlists.flatMap(\.entries).filter { $0.position > 0 }.map(\.episodeId))
        } else {
            nil as Set<String>?
        }
        let key = ObjectIdentifier(self)
        if let cached = windowLists[key], cached.window === self, cached.identity == library.snapshotIdentity,
           cached.destination == destination, cached.search == search, cached.progress == progress {
            return cached.projection
        }
        let projection = EpisodeListProjection(library.rows(for: destination, search: search))
        windowLists = windowLists.filter { $0.value.window != nil }
        windowLists[key] = .init(window: self, library: library, progress: progress, projection: projection)
        return projection
    }

    func reconcile(in library: LibraryModel) {
        if case let .view(id) = destination, library.savedView(id) == nil { navigate(to: .views) }
        if case let .playlist(id) = destination, library.playlist(id) == nil { navigate(to: .subscriptions) }
        if case let .subscription(id) = destination, !library.subscriptions.contains(where: { $0.id == id }) { navigate(to: .subscriptions) }
        selection.formIntersection(Set(destination == .views ? library.savedViews(search: search).map(\.id) : rows(in: library).map(\.id)))
    }
}


#if os(macOS)
extension EpisodeTransfer {
    @MainActor static func local(_ id: String, sourcePlaylistID: String? = nil, library: LibraryModel) -> Self {
        let row = library.row(id)
        return Self(episodes: [DraggedEpisode(episodeID: id, title: row.title)],
                    sourcePlaylistID: sourcePlaylistID, title: row.title, shareURL: row.shareURL)
    }
}
#endif
