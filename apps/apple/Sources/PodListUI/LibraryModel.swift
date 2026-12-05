import Foundation
import Observation
import PodListData
import PodListDomain
import Synchronization

public enum Destination: Hashable, Sendable, Codable {
    case view(String), playlist(String), views, subscriptions, subscription(String), search, trash
}

public struct SidebarItem: Identifiable, Equatable, Sendable {
    public let destination: Destination
    public let name: String
    public let count: Int
    public var active = false
    public var clearOnPlayed: Bool? = nil
    public var id: Destination { destination }
}

public struct SidebarSection: Identifiable, Equatable, Sendable {
    public let name: String
    public let items: [SidebarItem]
    public var id: String { name }
}

enum EpisodePlaybackMark: String, Sendable {
    case played = "Played"
    case inProgress = "In progress"

    var symbol: String {
        switch self {
        case .played: "checkmark.circle.fill"
        case .inProgress: "circle.lefthalf.filled"
        }
    }
}

public struct EpisodeRow: Identifiable, Sendable {
    public let id: String
    public let episode: Episode?
    public let title: String
    public let podcast: String
    public let artworkURL: URL?
    public let published: Int64
    public let length: Double
    let badge: EpisodeBadge
    public var stateText: String { badge.text }
    var playbackMark: EpisodePlaybackMark? { badge.mark }
    let positionSource: LibraryValue<EpisodePositionDisplay>?
    let initialPosition: Double?
    public var position: Double? {
        if let positionSource { return positionSource.value.seconds }
        return initialPosition
    }
    var positionText: String { positionSource?.value.text ?? Presentation.time(initialPosition ?? 0) }
    public let isCursor: Bool
    public let ordinal: Int?
    public var durationText: String { episode?.duration.map(Presentation.time) ?? "—" }
    public var publishedDate: Date { Date(timeIntervalSince1970: Double(published) / 1000) }
}

struct ChapterRow: Equatable, Identifiable, Sendable {
    struct ID: Hashable, Sendable {
        let start: Double
        let occurrence: Int
    }

    let id: ID
    let index: Int
    let chapter: Chapter
    let title: String

    static func rows(_ chapters: [Chapter]) -> [Self] {
        var occurrences: [Double: Int] = [:]
        return chapters.enumerated().map { index, chapter in
            let occurrence = occurrences[chapter.start, default: 0]
            occurrences[chapter.start] = occurrence + 1
            return Self(id: ID(start: chapter.start, occurrence: occurrence), index: index, chapter: chapter,
                        title: chapter.title.isEmpty ? "Chapter \(index + 1)" : chapter.title)
        }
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

/// Missing publisher lengths must not make an incomplete sum look like a total.
struct EpisodeSelectionSummary {
    let ids: [String]
    let knownLength: Double
    let unknownLengths: Int
    let allAvailable: Bool

    init(ids: [String], library: LibraryModel) {
        var seen = Set<String>()
        self.ids = ids.filter { seen.insert($0).inserted }
        var length = 0.0
        var known = 0
        var available = 0
        for id in self.ids {
            guard let episode = library.episode(id) else { continue }
            available += 1
            if let duration = episode.duration, duration.isFinite, duration >= 0 {
                length += duration
                known += 1
            }
        }
        knownLength = length
        unknownLengths = self.ids.count - known
        allAvailable = available == self.ids.count
    }
    init(ids: [String], facts: PodListData.EpisodeSelectionSummary?) {
        self.ids = ids
        knownLength = facts?.duration ?? 0
        unknownLengths = ids.count - (facts?.knownLengths ?? 0)
        allAvailable = facts?.available == ids.count
    }

    var title: String { "\(CountText.format(ids.count, .episode)) selected" }
    var lengthText: String {
        if unknownLengths == ids.count { return "Unavailable" }
        let time = Presentation.time(knownLength)
        return unknownLengths == 0 ? time : "\(time) known · \(unknownLengths) unavailable"
    }
}

final class PlaylistEntryLookup: Sendable {
    let playlist: Playlist
    private let indices: [String: Int]

    init(_ playlist: Playlist) {
        self.playlist = playlist
        indices = Dictionary(playlist.entries.enumerated().map { ($0.element.episodeId, $0.offset) },
                             uniquingKeysWith: { first, _ in first })
    }

    func index(of id: String) -> Int? { indices[id] }

    func canMove(_ ids: Set<String>, down: Bool) -> Bool {
        guard !ids.isEmpty else { return false }
        let entries = playlist.entries
        if ids.count > 32 || indices.count != entries.count {
            return EpisodeActions.canMove(ids, in: playlist, down: down)
        }
        return ids.contains { id in
            guard let index = indices[id] else { return false }
            let adjacent = down ? index + 1 : index - 1
            return entries.indices.contains(adjacent) && !ids.contains(entries[adjacent].episodeId)
        }
    }
}

public struct SubscriptionGroup: Identifiable, Sendable {
    public let mode: DownloadMode
    public let subscriptions: [Subscription]
    public var id: String { mode.rawValue }
    public var name: String {
        switch mode {
        case .never: "Stream"
        case .onEntry: "When Episodes become an Entry"
        case .allNew: "As Episodes are published"
        }
    }
}

final class SubscriptionListProjection: Sendable {
    let groups: [SubscriptionGroup]
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]
    let ids: Set<String>

    init(_ groups: [SubscriptionGroup]) {
        self.groups = groups
        keyboardRows = groups.flatMap { $0.subscriptions.map { TypeSelectionRow(id: $0.id, title: $0.title) } }
        physicalIDs = groups.flatMap { [nil] + $0.subscriptions.map { Optional($0.id) } }
        ids = Set(keyboardRows.map(\.id))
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

public enum Presentation {
    static func timelineDate(_ milliseconds: Int64) -> String {
        Date(timeIntervalSince1970: Double(milliseconds) / 1000).formatted(date: .abbreviated, time: .shortened)
    }

    /// Keep tooltip copy brief; full publisher text remains in the visible/accessible content.
    static func tooltip(_ text: String) -> String {
        text.count <= 75 ? text : String(text.prefix(74)) + "…"
    }

    public static func initials(_ title: String) -> String {
        title.split(whereSeparator: { $0.isWhitespace }).prefix(2).compactMap(\.first).map(String.init).joined().uppercased()
    }

    public static func time(_ seconds: Double) -> String {
        guard seconds.isFinite else { return "—" }
        let total = Int(min(Double(Int.max / 2), max(0, seconds)))
        if total >= 3600 { return String(format: "%d:%02d:%02d", total / 3600, total / 60 % 60, total % 60) }
        return String(format: "%d:%02d", total / 60, total % 60)
    }

    /// Publisher markup is displayed as text, never as an embedded web document.
    public static func plainShowNotes(_ input: String) -> String {
        if let text = showNotesWithoutMarkup(input) { return text }
        return stripShowNotesMarkup(input)
    }

    static func showNotesWithoutMarkup(_ input: String) -> String? {
        guard !input.utf8.contains(where: { $0 == UInt8(ascii: "<") || $0 == UInt8(ascii: "&") }) else { return nil }
        return input.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    static func stripShowNotesMarkup(_ input: String, trimming: Bool = true) -> String {
        let stripped = input
            .replacingOccurrences(of: "(?is)<(script|style)[^>]*>.*?</\\1\\s*>", with: "", options: .regularExpression)
            .replacingOccurrences(of: "(?i)<(?:br\\s*/?|/p|/div|/h[1-6]|/li)\\s*>", with: "\n", options: .regularExpression)
            .replacingOccurrences(of: "<[^>]+>", with: "", options: .regularExpression)
        var result = ""
        var index = stripped.startIndex
        let entities = ["amp": "&", "lt": "<", "gt": ">", "quot": "\"", "apos": "'", "nbsp": " "]
        while index < stripped.endIndex {
            if stripped[index] == "&", let end = stripped[index...].prefix(16).firstIndex(of: ";") {
                let key = String(stripped[stripped.index(after: index)..<end])
                let number: UInt32? = key.hasPrefix("#x") ? UInt32(key.dropFirst(2), radix: 16) : key.hasPrefix("#") ? UInt32(key.dropFirst()) : nil
                if let value = entities[key] ?? number.flatMap(Unicode.Scalar.init).map(String.init) {
                    result += value; index = stripped.index(after: end); continue
                }
            }
            result.append(stripped[index]); index = stripped.index(after: index)
        }
        return trimming ? result.trimmingCharacters(in: .whitespacesAndNewlines) : result
    }
}

/// Mutations are on the main actor. Immutable references and locked reads also
/// allow projection consumers to share values without main-actor isolation.
final class LibraryValue<Value: Equatable & Sendable>: Observable, Sendable {
    private let storage: Mutex<Value>
    private let observation = ObservationRegistrar()

    init(_ value: Value) { storage = Mutex(value) }

    var value: Value {
        observation.access(self, keyPath: \.value)
        return unobserved
    }
    var unobserved: Value { storage.withLock { $0 } }

    @MainActor func set(_ value: Value) {
        guard value != unobserved else { return }
        observation.withMutation(of: self, keyPath: \.value) {
            storage.withLock { $0 = value }
        }
    }
}

struct EpisodePositionDisplay: Equatable, Sendable {
    let seconds: Double?
    let text: String

    init(_ seconds: Double?) {
        self.seconds = seconds
        text = seconds.map(Presentation.time) ?? "—"
    }
}

final class EpisodePosition: Sendable {
    let memberships: LibraryValue<[String: Double]>
    let maximum: LibraryValue<EpisodePositionDisplay>
    let inProgress: LibraryValue<Set<String>>
    private let entries: Mutex<[String: LibraryValue<EpisodePositionDisplay>]>

    init(_ positions: [String: Double]) {
        memberships = LibraryValue(positions)
        maximum = LibraryValue(EpisodePositionDisplay(positions.values.max()))
        inProgress = LibraryValue(Self.progress(positions))
        entries = Mutex(positions.mapValues { LibraryValue(EpisodePositionDisplay($0)) })
    }

    func display(in playlistID: String?) -> LibraryValue<EpisodePositionDisplay>? {
        guard let playlistID else { return maximum }
        return entries.withLock { $0[playlistID] }
    }

    @MainActor func set(_ positions: [String: Double]) {
        let previous = memberships.unobserved
        guard previous != positions else { return }
        memberships.set(positions)
        let max = positions.values.max()
        if max != maximum.unobserved.seconds { maximum.set(EpisodePositionDisplay(max)) }
        inProgress.set(Self.progress(positions))
        for (id, seconds) in previous where positions[id] != seconds {
            let cell = entries.withLock { $0[id] }
            cell?.set(EpisodePositionDisplay(positions[id]))
        }
        entries.withLock { entries in
            for id in previous.keys where positions[id] == nil { entries.removeValue(forKey: id) }
            for (id, seconds) in positions where previous[id] == nil { entries[id] = LibraryValue(EpisodePositionDisplay(seconds)) }
        }
    }

    private static func progress(_ positions: [String: Double]) -> Set<String> {
        Set(positions.compactMap { $0.value > 0 ? $0.key : nil })
    }
}

struct EpisodeBadge: Sendable {
    var played = false
    var starred = false
    var position: EpisodePosition?
    var playlistID: String?
    var fixedProgress = false

    var mark: EpisodePlaybackMark? {
        if played { return .played }
        guard let position else { return fixedProgress ? .inProgress : nil }
        let progress = position.inProgress.value
        let playing = playlistID.map(progress.contains) ?? !progress.isEmpty
        return playing ? .inProgress : nil
    }

    var text: String {
        switch (mark, starred) {
        case (.played, true): "Played · Starred"
        case (.inProgress, true): "In progress · Starred"
        case (nil, true): "Unplayed · Starred"
        case (let mark, false): mark?.rawValue ?? "Unplayed"
        }
    }
}

final class LibraryProjectionIdentity: Equatable, Sendable {
    static func == (lhs: LibraryProjectionIdentity, rhs: LibraryProjectionIdentity) -> Bool { lhs === rhs }
}

/// Catalogue and projections are shared between windows; browsing stays window-local.
public final class LibraryModel: Sendable {
    private final class SnapshotCache: Sendable, Equatable {
        static func == (lhs: SnapshotCache, rhs: SnapshotCache) -> Bool { lhs === rhs }
        let identity = LibraryProjectionIdentity()
        let now: Int64
        let nextViewExpiry: Double?
        let inProgressViewIDs: Set<String>
        let subscriptionsByID: [String: Subscription]
        let subscriptionsByFeed: [String: Subscription]
        let subscribedFeeds: Set<String>
        let viewsByID: [String: PodListDomain.View]
        let viewDescriptions: [String: ViewDescription.Input]
        let playlistIndices: [String: Int]
        let downloadRulesBySubscriptionID: [String: DownloadRule]
        let subscriptions: [Subscription]
        let trash: [TrashedPlaylist]
        let sidebarOutline: [SidebarSection]
        let sidebarCountRequests: [EpisodeCountRequest]
        let views = Mutex<[String: [Episode]]>([:])
        let libraryEpisodes = Mutex<[Episode]?>(nil)
        let unfilteredRows = Mutex<[Destination: [EpisodeRow]]>([:])
        let subscriptionLists = Mutex<(locale: Locale, all: SubscriptionListProjection, filtered: (String, SubscriptionListProjection)?)?>(nil)
        let history = Mutex<[PlaylistActivityKey: PlaylistHistoryProjection]>([:])
        let timeline = Mutex<[PlaylistActivityKey: PlaylistTimelineProjection]>([:])
        let rewind = Mutex<(playlistID: String, target: Int64, preview: RewindPreview?)?>(nil)
        let entries = Mutex<[String: PlaylistEntryLookup]>([:])

        init(_ snapshot: LibrarySnapshot, deviceID: String, now: Int64) {
            self.now = now
            subscriptionsByID = Dictionary(uniqueKeysWithValues: snapshot.subscriptions.map { ($0.id, $0) })
            subscriptionsByFeed = Dictionary(snapshot.subscriptions.map { ($0.feedUrl, $0) }, uniquingKeysWith: { first, _ in first })
            let views = Dictionary(snapshot.state.views.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
            viewsByID = views
            let subscriptionsByID = self.subscriptionsByID
            viewDescriptions = views.mapValues { view in
                ViewDescription.Input(view: view, subscriptionTitle: { subscriptionsByID[$0]?.title })
            }
            inProgressViewIDs = Set(snapshot.state.views.lazy.filter { $0.filter.played == .inProgress }.map(\.id))
            playlistIndices = Dictionary(snapshot.state.playlists.enumerated().map { ($0.element.id, $0.offset) }, uniquingKeysWith: { first, _ in first })
            downloadRulesBySubscriptionID = Dictionary(snapshot.state.downloadRules.lazy.filter { $0.deviceId == deviceID }
                .map { ($0.subscriptionId, $0) }, uniquingKeysWith: { first, _ in first })
            subscriptions = snapshot.subscriptions.filter { $0.unsubscribedAt == nil }
            subscribedFeeds = Set(subscriptions.map(\.feedUrl))
            trash = PlaylistRules.availableTrash(snapshot.state, at: now)
            let state = snapshot.state
            sidebarOutline = [
                SidebarSection(name: "Views", items: [
                    SidebarItem(destination: .views, name: "All Views", count: state.views.count)
                ] + state.views.map { SidebarItem(destination: .view($0.id), name: $0.name, count: 0) }),
                SidebarSection(name: "Playlists", items: state.playlists.map {
                    SidebarItem(destination: .playlist($0.id), name: $0.name, count: 0,
                                active: $0.id == state.activePlaylistId, clearOnPlayed: $0.clearOnPlayed)
                } + [SidebarItem(destination: .trash, name: "Trash", count: trash.count)]),
                SidebarSection(name: "Library", items: [
                    SidebarItem(destination: .subscriptions, name: "Subscriptions", count: subscriptions.count),
                    SidebarItem(destination: .search, name: "Search", count: 0)
                ])
            ]
            let requests = state.views.map(EpisodeCountRequest.init) + state.playlists.map { .playlist($0.id) }
            sidebarCountRequests = requests
            let days = Set(snapshot.state.views.compactMap { view -> Int64? in
                if case let .lastDays(days) = view.filter.published { return days }
                return nil
            })
            nextViewExpiry = days.compactMap { days in
                snapshot.episodes.lazy.map { Double($0.published) + Double(days) * 86_400_000 }
                    .filter { $0 >= Double(now) }.min()
            }.min()
        }
    }

    private struct PlaylistActivityKey: Hashable {
        let id: String
        let isTrashed: Bool
    }

    public let deviceID: String
    private let episodesByID: [String: Episode]
    private let current: Mutex<LibrarySnapshot>
    private let projection: LibraryValue<SnapshotCache>
    private var cache: SnapshotCache { projection.value }
    private let positions: Mutex<[String: EpisodePosition]>
    private let timelineVersions = Mutex<[String: LibraryValue<Int>]>([:])
    private let statsVersion = LibraryValue(0)
    private let progressVersion = LibraryValue(0)
    private let searchFields = Mutex<[String: [String]]>([:])
    private let chapters = Mutex<[String: [ChapterRow]]>([:])

    public init(snapshot: LibrarySnapshot, deviceID: String, now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) {
        self.deviceID = deviceID
        episodesByID = Dictionary(uniqueKeysWithValues: snapshot.episodes.map { ($0.id, $0) })
        current = Mutex(snapshot)
        projection = LibraryValue(SnapshotCache(snapshot, deviceID: deviceID, now: now))
        positions = Mutex(Self.entryPositions(snapshot.state).mapValues(EpisodePosition.init))
    }

    var snapshotIdentity: LibraryProjectionIdentity { cache.identity }
    public var now: Int64 { cache.now }
    var nextViewExpiry: Double? { cache.nextViewExpiry }
    public var subscriptions: [Subscription] { cache.subscriptions }
    public var trash: [TrashedPlaylist] { cache.trash }
    /// Aggregate reads observe changes to the Library's structure. Position,
    /// Timeline and Stats readers observe their projections separately.
    public var snapshot: LibrarySnapshot {
        _ = cache
        return current.withLock { $0 }
    }
    public var state: State { snapshot.state }

    func reusingCatalogue(for snapshot: LibrarySnapshot) -> LibrarySnapshot? {
        let before = current.withLock { $0 }
        guard before.isReady == snapshot.isReady, before.subscriptions == snapshot.subscriptions,
              before.episodes == snapshot.episodes, before.episodeLinks == snapshot.episodeLinks,
              before.podcastLinks == snapshot.podcastLinks else { return nil }
        // Retain the published storage so the duplicate catalogue can be freed off the main actor.
        var reused = LibrarySnapshot(state: snapshot.state, subscriptions: before.subscriptions, episodes: before.episodes,
            episodeLinks: before.episodeLinks, podcastLinks: before.podcastLinks, isReady: before.isReady)
        reused.catalogueVersion = snapshot.catalogueVersion
        return reused
    }

    /// Apply a local State read to the existing catalogue. Return whether any
    /// browsing, menu or download inputs need to be reconsidered.
    @MainActor @discardableResult
    func applyLocalState(_ snapshot: LibrarySnapshot, at now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> Bool {
        let before = current.withLock { $0 }
        let previous = projection.unobserved
        let viewExpired = previous.nextViewExpiry.map { Double(now) > $0 } ?? false
        if !viewExpired, before.isReady == snapshot.isReady, before.state == snapshot.state,
           before.subscriptions == snapshot.subscriptions {
            current.withLock { $0.catalogueVersion = snapshot.catalogueVersion }
            return false
        }

        let playback = before.isReady == snapshot.isReady && before.subscriptions == snapshot.subscriptions && !viewExpired
            ? PositionChanges(from: before.state, to: snapshot.state) : nil
        current.withLock { $0 = snapshot }
        if let playback {
            var changedViewMembership = false
            for (episodeID, writes) in playback.positions {
                guard let position = positions.withLock({ $0[episodeID] }) else { continue }
                let wasInProgress = !position.inProgress.unobserved.isEmpty
                position.set(position.memberships.unobserved.merging(writes) { _, next in next })
                if snapshot.state.episodeStates[episodeID]?.played == nil,
                   wasInProgress != !position.inProgress.unobserved.isEmpty {
                    changedViewMembership = true
                }
            }
            if changedViewMembership { invalidateProgressViews(cache: previous) }
            for playlistID in playback.timelines {
                _ = previous.timeline.withLock { $0.removeValue(forKey: PlaylistActivityKey(id: playlistID, isTrashed: false)) }
                previous.rewind.withLock { if $0?.playlistID == playlistID { $0 = nil } }
                let version = timelineVersion(playlistID)
                version.set(version.unobserved &+ 1)
            }
            if before.state.listeningLog != snapshot.state.listeningLog {
                statsVersion.set(statsVersion.unobserved &+ 1)
            }
            return false
        }

        let updated = Self.entryPositions(snapshot.state)
        let oldPositions = positions.withLock { $0 }
        for (episodeID, position) in oldPositions {
            position.set(updated[episodeID] ?? [:])
        }
        positions.withLock { positions in
            positions = [:]
            for (episodeID, values) in updated { positions[episodeID] = oldPositions[episodeID] ?? EpisodePosition(values) }
        }
        projection.set(SnapshotCache(snapshot, deviceID: deviceID, now: now))
        return true
    }

    private struct PositionChanges {
        var positions: [String: [String: Double]] = [:]
        var timelines: [String] = []

        init?(from before: State, to after: State) {
            var comparable = after
            comparable.playlists = before.playlists
            comparable.listeningLog = before.listeningLog
            guard before == comparable, before.playlists.count == after.playlists.count else { return nil }

            for (old, new) in zip(before.playlists, after.playlists) where old != new {
                var comparable = new
                comparable.entries = old.entries
                comparable.timeline = old.timeline
                guard old == comparable, old.entries.count == new.entries.count else { return nil }
                for (was, entry) in zip(old.entries, new.entries) where was != entry {
                    guard was.episodeId == entry.episodeId else { return nil }
                    if was.position != entry.position {
                        positions[entry.episodeId, default: [:]][new.id] = entry.position
                    }
                }
                if old.timeline != new.timeline { timelines.append(new.id) }
            }
        }
    }

    private static func entryPositions(_ state: State) -> [String: [String: Double]] {
        var positions: [String: [String: Double]] = [:]
        for playlist in state.playlists {
            for entry in playlist.entries {
                positions[entry.episodeId, default: [:]][playlist.id] = entry.position
            }
        }
        return positions
    }

    private func timelineVersion(_ id: String) -> LibraryValue<Int> {
        timelineVersions.withLock { versions in
            if let version = versions[id] { return version }
            let version = LibraryValue(0)
            versions[id] = version
            return version
        }
    }

    @MainActor private func invalidateProgressViews(cache: SnapshotCache) {
        if !cache.inProgressViewIDs.isEmpty {
            cache.views.withLock { cached in
                for id in cache.inProgressViewIDs { cached.removeValue(forKey: id) }
            }
            cache.unfilteredRows.withLock { cached in
                for id in cache.inProgressViewIDs { cached.removeValue(forKey: .view(id)) }
            }
        }
        progressVersion.set(progressVersion.unobserved &+ 1)
    }

    func progressRevision(for destination: Destination?) -> Int? {
        if case let .view(id) = destination, cache.inProgressViewIDs.contains(id) { return progressVersion.value }
        return nil
    }
    func subscription(_ id: String) -> Subscription? { cache.subscriptionsByID[id] }
    func subscriptionForFeed(_ feedURL: String) -> Subscription? { cache.subscriptionsByFeed[feedURL] }
    func isSubscribed(to feedURL: String) -> Bool { cache.subscribedFeeds.contains(feedURL) }
    func episode(_ id: String) -> Episode? { episodesByID[id] }
    func chapterRows(for episodeID: String) -> [ChapterRow] {
        guard let episode = episode(episodeID), !episode.chapters.isEmpty else { return [] }
        return chapters.withLock { cached in
            if let rows = cached[episodeID] { return rows }
            let rows = ChapterRow.rows(episode.chapters)
            cached[episodeID] = rows
            return rows
        }
    }
    func savedView(_ id: String) -> PodListDomain.View? { cache.viewsByID[id] }
    func viewDescription(_ id: String) -> ViewDescription.Input? { cache.viewDescriptions[id] }
    func playlist(_ id: String) -> Playlist? {
        let playlists = state.playlists
        if let index = cache.playlistIndices[id], playlists.indices.contains(index), playlists[index].id == id {
            return playlists[index]
        }
        return playlists.first { $0.id == id }
    }
    func playlistEntries(_ id: String) -> PlaylistEntryLookup? {
        guard let playlist = playlist(id) else { return nil }
        return cache.entries.withLock { cached in
            if let entries = cached[id] { return entries }
            let entries = PlaylistEntryLookup(playlist)
            cached[id] = entries
            return entries
        }
    }
    func downloadRule(_ subscriptionID: String) -> DownloadRule? { cache.downloadRulesBySubscriptionID[subscriptionID] }
    func trash(search: String) -> [TrashedPlaylist] {
        search.isEmpty ? trash : trash.filter { $0.playlist.name.localizedStandardContains(search) }
    }
    func playlistHistory(_ id: String, isTrashed: Bool) -> PlaylistHistoryProjection {
        let key = PlaylistActivityKey(id: id, isTrashed: isTrashed)
        return cache.history.withLock { cached in
            if let history = cached[key] { return history }
            let playlist = isTrashed ? trash.first { $0.playlist.id == id }?.playlist : playlist(id)
            let history = PlaylistHistoryProjection(playlist?.history ?? [], library: self)
            cached[key] = history
            return history
        }
    }
    func playlistTimeline(_ id: String, isTrashed: Bool, at time: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> PlaylistTimelineProjection {
        let key = PlaylistActivityKey(id: id, isTrashed: isTrashed)
        if !isTrashed { _ = timelineVersion(id).value }
        return cache.timeline.withLock { cached in
            if let timeline = cached[key], timeline.isCurrent(at: time) { return timeline }
            let playlist = isTrashed ? trash.first { $0.playlist.id == id }?.playlist : playlist(id)
            let timeline = PlaylistTimelineProjection(playlist, library: self, at: time)
            cached[key] = timeline
            return timeline
        }
    }
    func rewindPreview(playlistID: String, target: Int64) -> RewindPreview? {
        _ = timelineVersion(playlistID).value
        return cache.rewind.withLock { cached in
            if let cached, cached.playlistID == playlistID, cached.target == target { return cached.preview }
            // The simulation's timestamp is stored in the simulated Entries only.
            let preview = TimelinePresentation.preview(state, playlistID: playlistID, to: target, at: now)
            cached = (playlistID, target, preview)
            return preview
        }
    }
    var listeningStatsRevision: Int { statsVersion.value }

    var sidebarOutline: [SidebarSection] { cache.sidebarOutline }
    var sidebarCountRequests: [EpisodeCountRequest] { cache.sidebarCountRequests }
    var legacySidebarProgress: Int? { cache.inProgressViewIDs.isEmpty ? nil : progressVersion.value }

    public var sidebar: [SidebarSection] {
        _ = legacySidebarProgress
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
                        ViewRules.count($0, subscriptions: snapshot.subscriptions, episodes: snapshot.episodes,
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
    public func title(_ destination: Destination?) -> String {
        switch destination {
        case let .view(id): savedView(id)?.name ?? "View unavailable"
        case let .playlist(id): playlist(id)?.name ?? "Playlist unavailable"
        case let .subscription(id): subscription(id)?.title ?? "Subscription unavailable"
        case .views: "Views"
        case .subscriptions: "Subscriptions"
        case .search: "Search"
        case .trash: "Trash"
        case nil: "PodList"
        }
    }
    func savedViews(search: String) -> [PodListDomain.View] {
        let query = search.trimmingCharacters(in: .whitespacesAndNewlines)
        return query.isEmpty ? state.views : state.views.filter { $0.name.localizedStandardContains(query) }
    }

    public func viewEpisodes(_ view: PodListDomain.View) -> [Episode] {
        if view.filter.played == .inProgress { _ = progressVersion.value }
        // An editor draft can share the saved View's ID while its rules change.
        guard savedView(view.id) == view else { return evaluate(view) }
        return cache.views.withLock { cached in
            if let episodes = cached[view.id] { return episodes }
            let episodes = evaluate(view)
            cached[view.id] = episodes
            return episodes
        }
    }
    func viewDraftCount(_ draft: PodListDomain.View) -> Int {
        let snapshot = snapshot
        return ViewRules.count(draft, subscriptions: snapshot.subscriptions, episodes: snapshot.episodes, state: snapshot.state, now: now)
    }

    func legacyDraftProgress(_ filter: ViewFilter) -> Int? {
        filter.played == .inProgress ? progressVersion.value : nil
    }
    private func evaluate(_ view: PodListDomain.View) -> [Episode] {
        ViewRules.evaluate(view, subscriptions: snapshot.subscriptions, episodes: snapshot.episodes, state: state, now: now)
    }
    func containsInLibrary(_ id: String) -> Bool {
        guard let episode = episodesByID[id], let subscription = subscription(episode.subscriptionId) else { return false }
        return subscription.unsubscribedAt == nil
            || state.episodeStates[id]?.starred == true
            || positions.withLock { $0[id]?.memberships.unobserved.isEmpty == false }
    }

    public var libraryEpisodes: [Episode] {
        cache.libraryEpisodes.withLock { cached in
            if let cached { return cached }
            let episodes = evaluate(.init(id: "library", name: "Library", filter: .init(), sort: .publishedDesc, limit: nil))
            cached = episodes
            return episodes
        }
    }
    public func rows(for destination: Destination?, search: String = "") -> [EpisodeRow] {
        guard let destination else { return [] }
        _ = progressRevision(for: destination)
        let rows = cache.unfilteredRows.withLock { cached in
            if let rows = cached[destination] { return rows }
            guard let rows = makeRows(for: destination) else { return [] }
            cached[destination] = rows
            return rows
        }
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
        return searchFields.withLock { cached in
            rows.filter { row in
                let fields: [String]
                if let folded = cached[row.id] {
                    fields = folded
                } else {
                    fields = [row.title, row.podcast, row.episode?.description ?? ""].map(Mentions.fold)
                    cached[row.id] = fields
                }
                if literalSubstring {
                    // Global Search follows the same folded substring rule as a saved View.
                    return words.allSatisfy { word in fields.contains { $0.range(of: word, options: .literal) != nil } }
                }
                return words.allSatisfy { word in fields.contains { $0.contains(word) } }
            }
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
                livePlaylistID: isTrashed ? nil : playlist.id)
        }
    }

    public enum EmptyEpisodes: Equatable, Sendable { case loading, noSubscriptions, noMatches }
    public func emptyEpisodes(syncing: Bool) -> EmptyEpisodes {
        if syncing { return .loading }
        return subscriptions.isEmpty ? .noSubscriptions : .noMatches
    }
    public func subscriptionGroups(search: String = "") -> [SubscriptionGroup] {
        subscriptionList(search: search).groups
    }
    func subscriptionList(search: String) -> SubscriptionListProjection {
        let locale = Locale.current
        return cache.subscriptionLists.withLock { cached in
            var lists: (locale: Locale, all: SubscriptionListProjection, filtered: (String, SubscriptionListProjection)?)
            if let cached, cached.locale == locale {
                lists = cached
            } else {
                let grouped = Dictionary(grouping: subscriptions) { downloadRule($0.id)?.mode ?? .never }
                let groups = DownloadMode.allCases.compactMap { mode in
                    grouped[mode].map { subscriptions in
                        SubscriptionGroup(mode: mode, subscriptions: subscriptions.sorted {
                            $0.title.localizedStandardCompare($1.title) == .orderedAscending
                        })
                    }
                }
                lists = (locale, SubscriptionListProjection(groups), nil)
                cached = lists
            }
            if search.isEmpty { return lists.all }
            if let (query, projection) = lists.filtered, query == search { return projection }
            let words = Mentions.words(search)
            if words.isEmpty { return lists.all }
            let groups = lists.all.groups.compactMap { group -> SubscriptionGroup? in
                let matching = group.subscriptions.filter { subscription in
                    let title = Mentions.fold(subscription.title)
                    return words.allSatisfy { title.contains($0) }
                }
                return matching.isEmpty ? nil : SubscriptionGroup(mode: group.mode, subscriptions: matching)
            }
            let filtered = SubscriptionListProjection(groups)
            lists.filtered = (search, filtered)
            cached = lists
            return filtered
        }
    }
    public func row(_ id: String, entry: Entry? = nil, cursor: String? = nil, ordinal: Int? = nil) -> EpisodeRow {
        row(id, entry: entry, cursor: cursor, ordinal: ordinal, livePlaylistID: nil)
    }

    func row(_ id: String, detail: EpisodeDetail?) -> EpisodeRow {
        row(id, entry: nil, cursor: nil, ordinal: nil, livePlaylistID: nil, detail: detail)
    }

    private func row(_ id: String, entry: Entry?, cursor: String?, ordinal: Int?, livePlaylistID: String?,
                     detail: EpisodeDetail? = nil) -> EpisodeRow {
        let episode = detail?.episode ?? episodesByID[id]
        let subscription = episode.flatMap { subscription($0.subscriptionId) }
        let source = entry == nil || livePlaylistID != nil ? positions.withLock { $0[id] } : nil
        let position = entry?.position
        return EpisodeRow(id: id, episode: episode, title: episode?.title ?? "Episode details pending sync", podcast: subscription?.title ?? "Podcast details pending sync",
            artworkURL: (episode?.artwork ?? subscription?.artwork).flatMap { URL(string: $0.url) },
            published: episode?.published ?? 0, length: episode?.duration ?? .infinity,
            badge: episodeBadge(id, source: source, playlistID: livePlaylistID, fixedProgress: (position ?? 0) > 0),
            positionSource: source?.display(in: livePlaylistID),
            initialPosition: position, isCursor: cursor == id, ordinal: ordinal)
    }
    func episodeBadge(_ id: String) -> EpisodeBadge {
        episodeBadge(id, source: positions.withLock { $0[id] }, playlistID: nil, fixedProgress: false)
    }
    private func episodeBadge(_ id: String, source: EpisodePosition?, playlistID: String?, fixedProgress: Bool) -> EpisodeBadge {
        let fact = state.episodeStates[id]
        return EpisodeBadge(played: fact?.played != nil, starred: fact?.starred == true,
                            position: source, playlistID: playlistID, fixedProgress: fixedProgress)
    }
    func episodeTitle(_ id: String) -> String {
        episodesByID[id]?.title ?? "Episode details pending sync"
    }
    public func episodeShareURL(_ id: String) -> URL? {
        ShareLinks.episode(page: snapshot.episodeLinks[id], enclosure: episodesByID[id]?.audioUrl)
    }
    public var player: PlayerPresentation? {
        guard let lookup = playlistEntries(state.activePlaylistId),
              let cursor = lookup.playlist.cursor, let index = lookup.index(of: cursor) else { return nil }
        let playlist = lookup.playlist
        let entry = playlist.entries[index]
        let row = row(entry.episodeId, entry: entry, cursor: playlist.cursor, ordinal: nil, livePlaylistID: playlist.id)
        let subscription = row.episode.flatMap { subscription($0.subscriptionId) }
        let speed = subscription?.playbackSettings.speed ?? state.playbackSettings.speed
        return PlayerPresentation(row: row, artworkURL: subscription?.artwork.flatMap { URL(string: $0.url) },
            playlistID: playlist.id, playlistName: playlist.name, entriesAfter: playlist.entries.count - index - 1, speed: speed)
    }
    public func memberships(_ id: String) -> [(id: String, name: String, position: Double)] {
        let positions = positions.withLock { $0[id] }?.memberships.value ?? [:]
        if cache.playlistIndices.count != state.playlists.count {
            return state.playlists.compactMap { playlist in
                playlist.entries.first { $0.episodeId == id }.map { (playlist.id, playlist.name, $0.position) }
            }
        }
        return state.playlists.compactMap { playlist in
            positions[playlist.id].map { (playlist.id, playlist.name, $0) }
        }
    }
}

@MainActor @Observable
public final class WindowModel {
    #if os(macOS)
    let nowPlaying = NowPlayingPresentation()
    #endif

    enum ListID: Hashable {
        case destination(Destination?)
        case playlist(String, PlaylistTab)
        case podcast(String)
    }
    private struct ListPosition {
        var selection = Set<String>()
        var timelineSelection: String?
        var scrollAnchor: RowAnchor?
    }
    private var listPositions: [ListID: ListPosition] = [:]
    private var playlistTabs: [String: PlaylistTab] = [:]
    private struct EpisodeListKey: Equatable {
        let destination: Destination?
        let trashedPlaylistID: String?
        let search: String
        let progress: Int?
    }
    @ObservationIgnored private var episodeListCache: (identity: LibraryProjectionIdentity, key: EpisodeListKey, list: EpisodeListProjection)?

    public var destination: Destination? = .subscriptions
    public var search = "" {
        didSet { if search != oldValue { searchRevision &+= 1 } }
    }
    @ObservationIgnored private var searchRevision: UInt64 = 0
    struct RestorationOrigin: Equatable {
        let list: ListID
        let searchRevision: UInt64
    }
    var restorationOrigin: RestorationOrigin { RestorationOrigin(list: listID, searchRevision: searchRevision) }
    private var pendingRestoredEntries: [RestoredEntries] = []
    private var pendingAddedEntries: [RestoredEntries] = []
    private var pendingCreatedViewID: String?
    public var selection = Set<String>()
    var podcastFeed: String?
    var playlistTab = PlaylistTab.entries
    var subscriptionSelection = Set<String>()
    var timelineSelection: String?
    var scrollAnchor: RowAnchor?

    func reconcileTimeline(ids: [String]) {
        if let selected = timelineSelection, !ids.contains(selected) { timelineSelection = nil }
        scrollAnchor = scrollAnchor?.reconciled(with: ids)
    }
    var collapsedSidebarSections = Set<SidebarSection.ID>()
    var listID: ListID {
        if let podcastFeed { return .podcast(podcastFeed) }
        if case let .playlist(id) = destination { return .playlist(id, playlistTab) }
        return .destination(destination)
    }
    /// Measured widths, saved for the next launch. Never drives layout during a session.
    var paneWidths = PaneWidths()
    /// The widths the columns open at: set once on restore. Feeding live measurements back
    /// into the columns' ideal width shrank the sidebar below its minimum.
    var initialPaneWidths = PaneWidths()
    var hasRestoredPaneWidths = false
    var pendingDropSelections: [String: [String]] = [:]
    var podcastOrigin: PodcastOrigin?

    func didDrop(_ ids: [String], into playlistID: String, in library: LibraryModel, scroll: Bool = true) {
        guard !ids.isEmpty else { return }
        guard listID == .playlist(playlistID, .entries) else {
            pendingDropSelections[playlistID] = ids
            return
        }
        let visible = search.isEmpty ? ids : ids.filter(Set(library.rows(for: destination, search: search).map(\.id)).contains)
        if visible.count < ids.count {
            let previous = pendingAddedEntries.first { $0.playlistID == playlistID }?.episodeIDs ?? []
            let previousIDs = Set(previous)
            pendingAddedEntries.removeAll { $0.playlistID == playlistID }
            pendingAddedEntries.append(RestoredEntries(playlistID: playlistID, episodeIDs: previous + ids.filter { !previousIDs.contains($0) }))
        }
        selectEntries(visible, scroll: scroll)
    }
    private func revealDrop(in playlistID: String) {
        guard let ids = pendingDropSelections.removeValue(forKey: playlistID) else { return }
        selectEntries(ids)
    }
    private func selectEntries(_ ids: [String], scroll: Bool = true) {
        guard let first = ids.first else { return }
        selection = Set(ids)
        if scroll { scrollAnchor = RowAnchor(id: first, index: 0) }
    }

    /// A window-local completion. A later search or navigation takes precedence.
    @discardableResult
    func revealRestoredEntries(_ restored: [RestoredEntries], in library: LibraryModel, from origin: RestorationOrigin) -> Bool {
        guard let target = entryRevealTarget(restored, in: library) else { return false }
        let targetList = ListID.playlist(target.playlistID, .entries)
        let staysOnList = listID == targetList
        guard origin == restorationOrigin,
              !staysOnList || search.isEmpty || Set(library.rows(for: destination, search: search).map(\.id)).isSuperset(of: target.episodeIDs)
        else {
            pendingRestoredEntries = restored
            return false
        }
        if !staysOnList { openPlaylistEntries(target.playlistID) }
        selectRestoredEntries(target)
        return true
    }

    func canShowRestoredEntries(in library: LibraryModel) -> Bool {
        entryRevealTarget(pendingRestoredEntries, in: library) != nil
    }

    func showRestoredEntries(in library: LibraryModel) {
        guard let target = entryRevealTarget(pendingRestoredEntries, in: library) else { return }
        openPlaylistEntries(target.playlistID)
        selectRestoredEntries(target)
    }

    func canShowAddedEntries(in library: LibraryModel) -> Bool {
        entryRevealTarget(pendingAddedEntries, in: library) != nil
    }

    func showAddedEntries(in library: LibraryModel) {
        guard let target = entryRevealTarget(pendingAddedEntries, in: library) else { return }
        pendingAddedEntries.removeAll { $0.playlistID == target.playlistID }
        openPlaylistEntries(target.playlistID)
        selectEntries(target.episodeIDs)
    }

    func finishSearchViewCreation(_ id: String, from origin: RestorationOrigin, draftUnchanged: Bool) -> Bool {
        guard draftUnchanged, restorationOrigin == origin else {
            pendingCreatedViewID = id
            return false
        }
        pendingCreatedViewID = nil
        navigate(to: .view(id))
        return true
    }

    func createdView(in library: LibraryModel) -> PodListDomain.View? {
        library.state.views.first { $0.id == pendingCreatedViewID }
    }

    func openCreatedView(in library: LibraryModel) {
        guard let view = createdView(in: library) else { return }
        pendingCreatedViewID = nil
        navigate(to: .view(view.id))
    }

    private func openPlaylistEntries(_ id: String) {
        navigate(to: .playlist(id))
        showPlaylistTab(.entries)
    }

    private func entryRevealTarget(_ results: [RestoredEntries], in library: LibraryModel) -> RestoredEntries? {
        let available = results.compactMap { result -> RestoredEntries? in
            guard let entries = library.playlistEntries(result.playlistID) else { return nil }
            let remaining = result.episodeIDs.filter { entries.index(of: $0) != nil }
            return remaining.isEmpty ? nil : RestoredEntries(playlistID: result.playlistID, episodeIDs: remaining)
        }
        return available.first { destination == .playlist($0.playlistID) } ?? available.first
    }

    private func selectRestoredEntries(_ target: RestoredEntries) {
        pendingRestoredEntries = []
        selectEntries(target.episodeIDs)
    }

    public init() {}
    /// Podcast pages belong to Subscriptions even though they have no sidebar row.
    public var sidebarSelection: Destination? {
        if case .subscription = destination { return .subscriptions }
        return destination
    }
    private func rememberList() {
        if case let .playlist(id, tab) = listID { playlistTabs[id] = tab }
        listPositions[listID] = ListPosition(selection: selection, timelineSelection: timelineSelection, scrollAnchor: scrollAnchor)
    }
    private func restoreList() {
        let position = listPositions[listID] ?? ListPosition()
        selection = position.selection
        timelineSelection = position.timelineSelection; scrollAnchor = position.scrollAnchor
    }
    func clearListMemory() {
        episodeListCache = nil
        listPositions.removeAll()
        playlistTabs.removeAll()
        pendingRestoredEntries = []
        pendingDropSelections.removeAll()
        pendingAddedEntries = []
        pendingCreatedViewID = nil
    }
    func showPlaylistTab(_ tab: PlaylistTab) {
        guard podcastFeed == nil, case let .playlist(id) = destination, playlistTab != tab else { return }
        rememberList()
        playlistTab = tab
        search = ""
        restoreList()
        if tab == .entries { revealDrop(in: id) }
    }
    var isPodcastPage: Bool {
        if podcastFeed != nil { return true }
        if case .subscription = destination { return true }
        return false
    }
    private func rememberPodcastOrigin() {
        if !isPodcastPage {
            podcastOrigin = PodcastOrigin(destination: destination, search: search, selection: selection,
                timelineSelection: timelineSelection, scrollAnchor: scrollAnchor, playlistTab: playlistTab)
        }
    }
    /// Feed discovery overlays the current destination; its browsing state is keyed by feed.
    func beginPodcastPage(_ feed: String) {
        guard podcastFeed != feed else { return }
        rememberPodcastOrigin()
        rememberList()
        podcastFeed = feed
        search = ""
        restoreList()
    }
    func backFromPodcast() {
        guard let origin = podcastOrigin else { navigate(to: .subscriptions); return }
        rememberList()
        podcastOrigin = nil; podcastFeed = nil
        destination = origin.destination; search = origin.search; selection = origin.selection
        playlistTab = origin.playlistTab ?? .entries
        timelineSelection = origin.timelineSelection; scrollAnchor = origin.scrollAnchor
    }
    func openLibrarySearch() {
        if listID != .destination(.search) { navigate(to: .search) }
    }

    public func navigate(to destination: Destination?) {
        if destination == .views { collapsedSidebarSections.remove("Views") }
        guard self.destination != destination || podcastFeed != nil else {
            search = ""
            return
        }
        if case .subscription = destination {
            rememberPodcastOrigin()
        } else { podcastOrigin = nil }
        rememberList()
        self.destination = destination; podcastFeed = nil; search = ""
        if case let .playlist(id) = destination { playlistTab = playlistTabs[id] ?? .entries }
        else { playlistTab = .entries }
        restoreList()
        if case let .playlist(id, .entries) = listID {
            revealDrop(in: id)
        }
    }
    public func rows(in library: LibraryModel) -> [EpisodeRow] {
        episodeList(in: library).rows
    }

    func displayedSearch(in library: LibraryModel) -> EpisodeListProjection? {
        guard destination == .search, let cached = episodeListCache, cached.identity == library.snapshotIdentity,
              cached.key.destination == .search, cached.key.search == search else { return nil }
        return cached.list
    }

    func episodeList(in library: LibraryModel, trashedPlaylist: Playlist? = nil) -> EpisodeListProjection {
        let key = EpisodeListKey(destination: destination, trashedPlaylistID: trashedPlaylist?.id, search: search,
                                 progress: library.progressRevision(for: destination))
        let identity = library.snapshotIdentity
        if let cached = episodeListCache, cached.identity == identity, cached.key == key {
            return cached.list
        }
        let interval = PerformanceSignposts.begin("WindowListProjectionBuild")
        defer { PerformanceSignposts.end("WindowListProjectionBuild", interval) }
        let rows = trashedPlaylist.map { library.rows(forTrashedPlaylist: $0, search: key.search) }
            ?? library.rows(for: key.destination, search: key.search)
        let list = EpisodeListProjection(rows)
        episodeListCache = (identity, key, list)
        return list
    }
    public func reconcile(in library: LibraryModel) {
        if case let .view(id) = destination, !library.state.views.contains(where: { $0.id == id }) { navigate(to: .views) }
        if case let .playlist(id) = destination, !library.state.playlists.contains(where: { $0.id == id }) { navigate(to: .subscriptions) }
        if case let .subscription(id) = destination, !library.subscriptions.contains(where: { $0.id == id }) { navigate(to: .subscriptions) }
        selection.formIntersection(Set(destination == .views ? library.savedViews(search: search).map(\.id) : rows(in: library).map(\.id)))
    }
}
