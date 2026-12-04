#if os(macOS)
import Observation
import PodListData
import PodListDomain
import SwiftUI

struct EpisodeCountClock: Sendable {
    let now: @Sendable () -> Int64
    let sleepUntil: @Sendable (Int64) async throws -> Void

    static let system = Self(now: wallTime, sleepUntil: { deadline in
        while true {
            let remaining = Double(deadline) - Double(wallTime())
            guard remaining > 0 else { return }
            try await Task.sleep(for: .milliseconds(Int64(min(remaining, 86_400_000))))
        }
    })

    private static func wallTime() -> Int64 { Int64(Date().timeIntervalSince1970 * 1000) }
}

/// The first read is independent of the writer. Catch up after subscribing so
/// a commit between that read and subscription cannot leave the counts stale.
@MainActor
func observeEpisodeCounts(in database: LocalDatabase, clock: EpisodeCountClock = .system,
                          refresh: @MainActor (Int64, Int64?) async -> (revision: Int64, refreshAt: Int64?)?) async {
    let first = await refresh(0, nil)
    guard !Task.isCancelled else { return }
    let opening = first?.revision ?? 0
    var cursor = opening
    var pending = first == nil
    let (wakes, wake) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let feed = Task {
        let subscription = await database.subscribeToLibraryChanges()
        @MainActor func drainChanges() async {
            let batch = await database.libraryChanges(since: cursor, publishedOnly: true)
            guard !Task.isCancelled else { return }
            switch batch {
            case let .reset(to: revision):
                cursor = revision
                pending = true
            case let .changes(through, changes):
                cursor = through
                pending = pending || changes.contains(where: \.affectsEpisodeCounts)
            }
            wake.yield()
        }
        await drainChanges()
        for await _ in subscription.updates { await drainChanges() }
    }
    func schedule(_ refreshAt: Int64?) -> Task<Void, Never>? {
        guard let refreshAt else { return nil }
        return Task {
            do {
                try await clock.sleepUntil(refreshAt)
                if !Task.isCancelled { wake.yield() }
            } catch { }
        }
    }
    var refreshAt = first?.refreshAt
    var timer = schedule(refreshAt)
    defer { feed.cancel(); timer?.cancel(); wake.finish() }
    for await _ in wakes {
        guard !Task.isCancelled else { return }
        guard pending || refreshAt.map({ clock.now() >= $0 }) == true else { continue }
        pending = false
        if let result = await refresh(cursor, opening) {
            refreshAt = result.refreshAt
            timer?.cancel()
            timer = schedule(refreshAt)
        } else {
            // The read may have seen an unpublished page. Retry on its
            // publication even when that page itself has no count changes.
            pending = true
        }
    }
}

@MainActor
func observeDraftEpisodeCount(in database: LocalDatabase, filter: ViewFilter, limit: Int64?,
                              clock: EpisodeCountClock, publish: @MainActor (Int) async -> Void) async {
    let store = database.episodeStore
    await observeEpisodeCounts(in: database, clock: clock) { minimum, opening in
        guard !Task.isCancelled,
              let result = try? await store.draftCount(filter: filter, limit: limit, now: clock.now(), generation: 0),
              !Task.isCancelled, result.revision >= minimum, store.countResultIsPublished(result, opening: opening) else { return nil }
        await publish(result.value.count)
        return (result.revision, result.value.refreshAt)
    }
}

extension Destination {
    var episodeCountID: EpisodeCountID? {
        switch self {
        case let .view(id): .view(id)
        case let .playlist(id): .playlist(id)
        default: nil
        }
    }
}

@MainActor @Observable
final class SidebarCounts {
    struct Section: Identifiable, Equatable {
        let name: String
        let rows: [Row]
        var id: String { name }
    }

    struct Count: Equatable, Sendable {
        let number: Int
        let episodeText: String?

        init(id: EpisodeCountID, number: Int) {
            self.number = number
            if case .view = id { episodeText = CountText.format(number, .episode) }
            else { episodeText = nil }
        }
    }

    struct Row: Identifiable, Equatable {
        let item: SidebarItem
        let count: LibraryValue<Count?>?
        let symbol: String
        let includesCount: Bool
        let accessibilitySuffix: String

        init(item: SidebarItem, count: LibraryValue<Count?>?) {
            self.item = item
            self.count = count
            symbol = switch item.destination {
            case .view, .views: "line.3.horizontal.decrease"
            case .playlist: "music.note.list"
            case .subscriptions, .subscription: "rectangle.stack"
            case .search: "magnifyingglass"
            case .trash: "trash"
            }
            includesCount = item.destination != .search
            let active = item.active ? ", Active Playlist" : ""
            let clearOnPlayed = item.clearOnPlayed.map { $0 ? ", Clear on Played on" : ", Clear on Played off" } ?? ""
            accessibilitySuffix = active + clearOnPlayed
        }
        var id: Destination { item.destination }

        static func == (lhs: Self, rhs: Self) -> Bool { lhs.item == rhs.item && lhs.count === rhs.count }
    }

    struct Input: Equatable {
        let database: LocalDatabase?
        let outline: [SidebarSection]
        let requests: [EpisodeCountRequest]
        let legacySnapshot: LibraryProjectionIdentity?
        let legacyProgress: Int?

        init(library: LibraryModel, database: LocalDatabase?) {
            self.database = database
            outline = library.sidebarOutline
            requests = library.sidebarCountRequests
            legacySnapshot = database == nil ? library.snapshotIdentity : nil
            legacyProgress = database == nil ? library.legacySidebarProgress : nil
        }

        static func == (lhs: Self, rhs: Self) -> Bool {
            lhs.database === rhs.database && lhs.outline == rhs.outline && lhs.requests == rhs.requests &&
            lhs.legacySnapshot == rhs.legacySnapshot && lhs.legacyProgress == rhs.legacyProgress
        }
    }

    private(set) var sections: [Section] = []
    @ObservationIgnored private var sources: [EpisodeCountID: LibraryValue<Count?>] = [:]
    @ObservationIgnored private var database: LocalDatabase?
    @ObservationIgnored private var requests: [EpisodeCountID: EpisodeCountRequest] = [:]
    @ObservationIgnored private var generation: UInt64 = 0

    func value(for id: EpisodeCountID) -> LibraryValue<Count?> {
        if let count = sources[id] { return count }
        let count = LibraryValue<Count?>(nil)
        sources[id] = count
        return count
    }

    func run(_ input: Input, library: LibraryModel, clock: EpisodeCountClock = .system) async {
        guard !Task.isCancelled else { return }
        generation &+= 1
        let generation = generation
        let next = Dictionary(input.requests.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        for (id, source) in sources where database !== input.database || requests[id] != next[id] {
            source.set(nil)
        }
        database = input.database
        requests = next
        let outline = input.outline.map { section in
            Section(name: section.name, rows: section.items.map { item in
                Row(item: item, count: item.destination.episodeCountID.map { value(for: $0) })
            })
        }
        if sections != outline { sections = outline }
        sources = sources.filter { next[$0.key] != nil }
        if let database {
            let store = database.episodeStore
            await observeEpisodeCounts(in: database, clock: clock) { minimum, opening in
                guard !Task.isCancelled, self.generation == generation else { return nil }
                do {
                    let result = try await store.timedCounts(input.requests, now: clock.now(), generation: generation)
                    guard !Task.isCancelled, self.generation == generation,
                          result.isCurrent(generation: generation, since: minimum),
                          store.countResultIsPublished(result, opening: opening) else { return nil }
                    await self.apply(result.value.counts, generation: generation)
                    return (result.revision, result.value.refreshAt)
                } catch {
                    return nil
                }
            }
        } else {
            let counts = await Self.legacyCounts(library)
            guard !Task.isCancelled, self.generation == generation else { return }
            await apply(counts, generation: generation)
        }
    }

    private func apply(_ counts: [EpisodeCountID: Int], generation: UInt64) async {
        let changed = counts.filter { sources[$0.key]?.unobserved?.number != $0.value }
        guard !changed.isEmpty else { return }
        let displays = await Self.formatCounts(changed)
        guard !Task.isCancelled, self.generation == generation else { return }
        for (id, display) in displays { sources[id]?.set(display) }
    }

    @concurrent private static func formatCounts(_ counts: [EpisodeCountID: Int]) async -> [EpisodeCountID: Count] {
        Dictionary(uniqueKeysWithValues: counts.map { id, number in (id, Count(id: id, number: number)) })
    }

    @concurrent private static func legacyCounts(_ library: LibraryModel) async -> [EpisodeCountID: Int] {
        var counts: [EpisodeCountID: Int] = [:]
        for section in library.sidebar {
            for item in section.items {
                if let id = item.destination.episodeCountID { counts[id] = item.count }
            }
        }
        return counts
    }
}

extension EpisodeStore {
    func countResultIsPublished<T: Sendable>(_ result: EpisodeQueryResult<T>, opening: Int64?) -> Bool {
        guard let opening else { return true }
        return result.episodeListRevision <= max(opening, publishedRevision)
    }
}

struct SavedViewCountLabel: SwiftUI.View {
    let counts: SidebarCounts
    let id: String
    let selected: Bool
    @State private var source: LibraryValue<SidebarCounts.Count?>?

    var body: some SwiftUI.View {
        Text(source?.value?.episodeText ?? "")
            .foregroundStyle(MacReadableSecondaryStyle(isSelected: selected))
            .task(id: id) { source = counts.value(for: .view(id)) }
    }
}
#endif
