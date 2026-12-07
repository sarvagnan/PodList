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
    let shareURL: URL?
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
    /// Whether the Episode has metadata to show, either its full detail or a stored summary.
    let available: Bool
    /// Whether the Episode has stored chapters, known from the summary before its detail arrives.
    /// A chapters URL alone doesn't count: it may resolve to nothing.
    let hasChapters: Bool
    public var durationText: String { length.isFinite ? Presentation.time(length) : "—" }
    public var publishedDate: Date { Date(timeIntervalSince1970: Double(published) / 1000) }
}

struct EpisodeCommandMetadata: Equatable, Sendable {
    let id: String
    let shareURL: URL?
    var chapters: [ChapterRow] = []

    init(id: String, shareURL: URL?, chapters: [ChapterRow] = []) {
        self.id = id
        self.shareURL = shareURL
        self.chapters = chapters
    }

    init(id: String, detail: EpisodeDetail?) {
        self.init(id: id, shareURL: ShareLinks.episode(page: detail?.websiteURL, enclosure: detail?.episode.audioUrl),
                  chapters: ChapterRow.rows(detail?.episode.chapters ?? []))
    }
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

/// Missing publisher lengths must not make an incomplete sum look like a total.
struct EpisodeSelectionSummary {
    let ids: [String]
    let knownLength: Double
    let unknownLengths: Int
    let allAvailable: Bool

    init(ids: [String], rows: [String: EpisodeRow]) {
        var seen = Set<String>()
        self.ids = ids.filter { seen.insert($0).inserted }
        var length = 0.0
        var known = 0
        var available = 0
        for id in self.ids {
            guard let episode = rows[id]?.episode else { continue }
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

/// The row owns its observation. The Library keeps a weak index so it can
/// update only the Episodes whose facts or Playlist membership changed.
final class EpisodeBadgeObservation: Sendable {
    let facts: LibraryValue<EpisodeState?>
    let inProgress: LibraryValue<Set<String>>
    private let id: String
    private let owner: EpisodeBadgeObservations

    fileprivate init(id: String, facts: EpisodeState?, inProgress: Set<String>, owner: EpisodeBadgeObservations) {
        self.id = id
        self.owner = owner
        self.facts = LibraryValue(facts)
        self.inProgress = LibraryValue(inProgress)
    }

    deinit { owner.remove(id, identity: ObjectIdentifier(self)) }
}

private final class EpisodeBadgeObservations: Sendable {
    private final class WeakEntry {
        weak var value: EpisodeBadgeObservation?
        let identity: ObjectIdentifier

        init(_ value: EpisodeBadgeObservation) {
            self.value = value
            identity = ObjectIdentifier(value)
        }
    }

    private let entries = Mutex<[String: WeakEntry]>([:])

    func existing(_ id: String) -> EpisodeBadgeObservation? {
        entries.withLock { $0[id]?.value }
    }

    func observation(for id: String, initial: () -> (EpisodeState?, Set<String>)) -> EpisodeBadgeObservation {
        entries.withLock { entries in
            if let existing = entries[id]?.value { return existing }
            let (facts, progress) = initial()
            let observation = EpisodeBadgeObservation(id: id, facts: facts, inProgress: progress, owner: self)
            entries[id] = WeakEntry(observation)
            return observation
        }
    }

    func live() -> [(String, EpisodeBadgeObservation)] {
        entries.withLock { entries in entries.compactMap { id, entry in entry.value.map { (id, $0) } } }
    }

    func remove(_ id: String, identity: ObjectIdentifier) {
        entries.withLock { entries in
            if entries[id]?.identity == identity { entries[id] = nil }
        }
    }

    #if DEBUG
    var count: Int { entries.withLock { $0.count } }
    #endif
}

struct EpisodeBadge: Sendable {
    private let initialPlayed: Bool
    private let initialStarred: Bool
    private let observation: EpisodeBadgeObservation?
    private let observesProgress: Bool
    let playlistID: String?
    let fixedProgress: Bool

    init(played: Bool = false, starred: Bool = false, observation: EpisodeBadgeObservation? = nil,
         observesProgress: Bool = true, playlistID: String? = nil, fixedProgress: Bool = false) {
        initialPlayed = played
        initialStarred = starred
        self.observation = observation
        self.observesProgress = observesProgress
        self.playlistID = playlistID
        self.fixedProgress = fixedProgress
    }

    var isLive: Bool { observation != nil }
    var played: Bool { observation.map { $0.facts.value?.played != nil } ?? initialPlayed }
    var starred: Bool { observation.map { $0.facts.value?.starred == true } ?? initialStarred }

    var mark: EpisodePlaybackMark? {
        if played { return .played }
        guard observesProgress, let observation else { return fixedProgress ? .inProgress : nil }
        let progress = observation.inProgress.value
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
        let subscriptionLists = Mutex<(locale: Locale, all: SubscriptionListProjection, filtered: (String, SubscriptionListProjection)?)?>(nil)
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
        }
    }

    public let deviceID: String
    private let current: Mutex<LibrarySnapshot>
    private let projection: LibraryValue<SnapshotCache>
    private var cache: SnapshotCache { projection.value }
    private let positions: Mutex<[String: EpisodePosition]>
    private let statsVersion = LibraryValue(0)
    private let badgeObservations = EpisodeBadgeObservations()
    #if DEBUG
    var episodeBadgeObservationCount: Int { badgeObservations.count }
    #endif

    public init(snapshot: LibrarySnapshot, deviceID: String, now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) {
        self.deviceID = deviceID
        current = Mutex(snapshot)
        projection = LibraryValue(SnapshotCache(snapshot, deviceID: deviceID, now: now))
        positions = Mutex(Self.entryPositions(snapshot.state).mapValues(EpisodePosition.init))
    }

    var snapshotIdentity: LibraryProjectionIdentity { cache.identity }
    public var now: Int64 { cache.now }
    public var subscriptions: [Subscription] { cache.subscriptions }
    public var trash: [TrashedPlaylist] { cache.trash }
    /// Aggregate reads observe changes to the Library's structure. Position,
    /// Timeline and Stats readers observe their projections separately.
    public var snapshot: LibrarySnapshot {
        _ = cache
        return current.withLock { $0 }
    }
    public var state: State { snapshot.state }

    /// Apply a local State read to the existing catalogue. Return whether any
    /// browsing or menu inputs need to be reconsidered.
    @MainActor @discardableResult
    func applyLocalState(_ snapshot: LibrarySnapshot, at now: Int64 = Int64(Date().timeIntervalSince1970 * 1000)) -> Bool {
        let before = current.withLock { $0 }
        if before == snapshot { return false }

        let playback = before.isReady == snapshot.isReady && before.subscriptions == snapshot.subscriptions &&
            before.podcastLinks == snapshot.podcastLinks
            ? PositionChanges(from: before.state, to: snapshot.state) : nil
        current.withLock { $0 = snapshot }
        if let playback {
            for (episodeID, writes) in playback.positions {
                guard let position = positions.withLock({ $0[episodeID] }) else { continue }
                position.set(position.memberships.unobserved.merging(writes) { _, next in next })
            }
            publishBadgeObservations(snapshot.state.episodeStates)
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
        publishBadgeObservations(snapshot.state.episodeStates)
        projection.set(SnapshotCache(snapshot, deviceID: deviceID, now: now))
        return true
    }

    @MainActor private func publishBadgeObservations(_ facts: [String: EpisodeState]) {
        for (id, observation) in badgeObservations.live() {
            observation.facts.set(facts[id])
            observation.inProgress.set(positions.withLock { $0[id] }?.inProgress.unobserved ?? [])
        }
    }

    struct PlaylistChange: Sendable {
        let index: Int
        let playlist: Playlist
        let positions: [String: Double?]
        let affectsStructure: Bool
    }

    @concurrent func preparePlaylistChanges(_ playlists: [Playlist]) async -> [PlaylistChange] {
        guard !playlists.isEmpty else { return [] }
        let old = current.withLock { $0.state.playlists }
        return playlists.compactMap { next in
            guard let index = old.firstIndex(where: { $0.id == next.id }), old[index] != next else { return nil }
            let previous = old[index]
            var comparison = next
            comparison.entries = previous.entries
            comparison.timeline = previous.timeline
            let orderChanged = !previous.entries.elementsEqual(next.entries) { $0.episodeId == $1.episodeId }

            var positions: [String: Double?] = [:]
            if orderChanged {
                let incoming = Dictionary(next.entries.map { ($0.episodeId, $0.position) }, uniquingKeysWith: { first, _ in first })
                let outgoing = Dictionary(previous.entries.map { ($0.episodeId, $0.position) }, uniquingKeysWith: { first, _ in first })
                for id in outgoing.keys where incoming[id] == nil { positions[id] = .some(nil) }
                for (id, position) in incoming where outgoing[id] != position { positions[id] = position }
            } else {
                for (before, after) in zip(previous.entries, next.entries) where before.position != after.position {
                    positions[after.episodeId] = after.position
                }
            }
            return PlaylistChange(index: index, playlist: next, positions: positions,
                                  affectsStructure: orderChanged || previous != comparison)
        }
    }

    @MainActor
    func applyLocalChanges(_ patch: LibraryStatePatch, playlists: [PlaylistChange]) -> Bool {
        let structure = current.withLock { snapshot in
            let readinessChanged = snapshot.isReady != patch.isReady
            snapshot.isReady = patch.isReady
            for id in patch.episodes { snapshot.state.episodeStates[id] = patch.state.episodeStates[id] }
            for change in playlists { snapshot.state.playlists[change.index] = change.playlist }
            if patch.settings.contains("listeningLog") { snapshot.state.listeningLog = patch.state.listeningLog }
            if patch.settings.contains("activePlaylistId") { snapshot.state.activePlaylistId = patch.state.activePlaylistId }
            if patch.settings.contains("trash") { snapshot.state.trash = patch.state.trash }
            return readinessChanged || playlists.contains(where: \.affectsStructure) ||
                !patch.settings.isDisjoint(with: ["activePlaylistId", "trash"])
        }
        for change in playlists {
            for (id, seconds) in change.positions {
                let position = positions.withLock { cells in
                    if let cell = cells[id] { return cell }
                    let cell = EpisodePosition([:])
                    cells[id] = cell
                    return cell
                }
                var memberships = position.memberships.unobserved
                memberships[change.playlist.id] = seconds
                position.set(memberships)
                if memberships.isEmpty { positions.withLock { _ = $0.removeValue(forKey: id) } }
                badgeObservations.existing(id)?.inProgress.set(position.inProgress.unobserved)
            }
        }
        for id in patch.episodes {
            badgeObservations.existing(id)?.facts.set(patch.state.episodeStates[id])
        }
        if patch.settings.contains("listeningLog") || !patch.episodes.isEmpty {
            statsVersion.set(statsVersion.unobserved &+ 1)
        }
        if structure {
            let snapshot = current.withLock { $0 }
            projection.set(SnapshotCache(snapshot, deviceID: deviceID, now: Int64(Date().timeIntervalSince1970 * 1000)))
        }
        return structure
    }

    func episodeFact(_ id: String) -> EpisodeState? {
        if let observation = badgeObservations.existing(id) { return observation.facts.value }
        return current.withLock { $0.state.episodeStates[id] }
    }

    private struct PositionChanges {
        var positions: [String: [String: Double]] = [:]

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

    func subscription(_ id: String) -> Subscription? { cache.subscriptionsByID[id] }
    func subscriptionForFeed(_ feedURL: String) -> Subscription? { cache.subscriptionsByFeed[feedURL] }
    func isSubscribed(to feedURL: String) -> Bool { cache.subscribedFeeds.contains(feedURL) }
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
    var listeningStatsRevision: Int { statsVersion.value }

    var sidebarOutline: [SidebarSection] { cache.sidebarOutline }
    var sidebarCountRequests: [EpisodeCountRequest] { cache.sidebarCountRequests }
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
    func row(_ id: String, detail: EpisodeDetail?, entry: Entry?, cursor: String?, ordinal: Int?, playlistID: String?) -> EpisodeRow {
        row(id, entry: entry, cursor: cursor, ordinal: ordinal, livePlaylistID: playlistID, detail: detail)
    }

    func row(_ id: String, detail: EpisodeDetail?, entry summary: EpisodeSummary? = nil, playlistID: String? = nil) -> EpisodeRow {
        let entry = summary?.entryPosition.map { Entry(episodeId: id, position: $0, positionAt: 0) }
        return row(id, entry: entry, cursor: summary?.isCursor == true ? id : nil,
                   ordinal: summary?.entryOrdinal, livePlaylistID: playlistID, detail: detail, summary: summary)
    }

    /// A row from the Episode detail, or from its stored summary until the detail arrives (ADR 0015).
    private func row(_ id: String, entry: Entry?, cursor: String?, ordinal: Int?, livePlaylistID: String?,
                     detail: EpisodeDetail? = nil, summary: EpisodeSummary? = nil) -> EpisodeRow {
        let episode = detail?.episode
        let summary = episode == nil && summary?.isPlaceholder == false ? summary : nil
        let subscription = episode.flatMap { subscription($0.subscriptionId) }
        let observesProgress = entry == nil || livePlaylistID != nil
        let source = observesProgress ? positions.withLock { $0[id] } : nil
        let position = entry?.position
        let shareURL = episode == nil ? summary?.shareURL.flatMap(URL.init(string:))
            : ShareLinks.episode(page: detail?.websiteURL, enclosure: episode?.audioUrl)
        let artwork = episode == nil ? summary?.artworkURL : (episode?.artwork ?? subscription?.artwork)?.url
        return EpisodeRow(id: id, episode: episode, shareURL: shareURL,
            title: episode?.title ?? summary?.title ?? "Episode details pending sync",
            podcast: subscription?.title ?? summary?.podcast ?? "Podcast details pending sync",
            artworkURL: artwork.flatMap(URL.init(string:)),
            published: episode?.published ?? summary?.published ?? 0, length: episode?.duration ?? summary?.duration ?? .infinity,
            badge: episodeBadge(id, observesProgress: observesProgress, playlistID: livePlaylistID, fixedProgress: (position ?? 0) > 0),
            positionSource: source?.display(in: livePlaylistID),
            initialPosition: position, isCursor: cursor == id, ordinal: ordinal,
            available: episode != nil || summary != nil,
            hasChapters: episode.map { !$0.chapters.isEmpty } ?? summary?.hasStoredChapters ?? false)
    }
    func episodeBadge(_ id: String) -> EpisodeBadge {
        episodeBadge(id, observesProgress: true, playlistID: nil, fixedProgress: false)
    }

    private func episodeBadge(_ id: String, observesProgress: Bool, playlistID: String?, fixedProgress: Bool) -> EpisodeBadge {
        let observation = badgeObservations.observation(for: id) {
            let facts = current.withLock { $0.state.episodeStates[id] }
            let progress = positions.withLock { $0[id] }?.inProgress.unobserved ?? []
            return (facts, progress)
        }
        return EpisodeBadge(observation: observation, observesProgress: observesProgress,
                            playlistID: playlistID, fixedProgress: fixedProgress)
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
    #if os(macOS) && DEBUG
    /// The window parts that read the Episode selection, for tests that count their re-runs.
    enum SelectionReader: Hashable { case inspectorPane, inspectorContent, inspectorToggle, inspectorFocus, toolbar, commands }
    @ObservationIgnored var selectionReaderEvaluated: ((SelectionReader, StoreEpisodeRows.Selection?) -> Void)?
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
    public var destination: Destination? = .subscriptions
    public var search = "" {
        didSet { if search != oldValue { searchRevision &+= 1 } }
    }
    @ObservationIgnored var linkRequest: UInt64 = 0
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

    func didDrop(_ ids: [String], into playlistID: String, store: EpisodeStore, scroll: Bool = true) async {
        guard !ids.isEmpty else { return }
        guard listID == .playlist(playlistID, .entries) else {
            pendingDropSelections[playlistID] = ids
            return
        }
        let origin = restorationOrigin
        let visible = await matchingEntries(ids, playlistID: playlistID, store: store)
        guard !Task.isCancelled else { return }
        guard origin == restorationOrigin else {
            pendingDropSelections[playlistID] = ids
            return
        }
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
    func revealRestoredEntries(_ restored: [RestoredEntries], in library: LibraryModel, store: EpisodeStore, from origin: RestorationOrigin) async -> Bool {
        guard let target = entryRevealTarget(restored, in: library) else { return false }
        let targetList = ListID.playlist(target.playlistID, .entries)
        let staysOnList = listID == targetList
        let visible = staysOnList
            ? await matchingEntries(target.episodeIDs, playlistID: target.playlistID, store: store) : target.episodeIDs
        guard !Task.isCancelled else { return false }
        guard origin == restorationOrigin, visible.count == target.episodeIDs.count else {
            pendingRestoredEntries = restored
            return false
        }
        if !staysOnList { openPlaylistEntries(target.playlistID) }
        selectRestoredEntries(target)
        return true
    }

    private func matchingEntries(_ ids: [String], playlistID: String, store: EpisodeStore) async -> [String] {
        guard !search.isEmpty else { return ids }
        let matches = try? await store.matchingPlaylistEntries(ids, playlistID: playlistID, search: search)
        return ids.filter { matches?.contains($0) == true }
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
}
