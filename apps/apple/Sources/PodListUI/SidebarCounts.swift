#if os(macOS)
import Observation
import PodListData
import PodListDomain
import SwiftUI

/// The first read is independent of the writer. Catch up after subscribing so
/// a commit between that read and subscription cannot leave the counts stale.
@MainActor
func observeEpisodeCounts(in database: LocalDatabase, refresh: @MainActor (Int64, Int64?) async -> Int64?) async {
    let first = await refresh(0, nil)
    guard !Task.isCancelled else { return }
    let subscription = await database.subscribeToLibraryChanges()
    let store = database.episodeStore
    // A subscription can be created while a newly committed page still awaits
    // publication. Leave that page in the feed unless the first read saw it.
    var cursor = max(first ?? 0, min(subscription.revision, store.publishedRevision))
    if first.map({ $0 < cursor }) ?? true { _ = await refresh(cursor, first ?? 0) }
    for await _ in subscription.updates {
        guard !Task.isCancelled else { return }
        switch await database.libraryChanges(since: cursor, publishedOnly: true) {
        case let .reset(to: revision):
            cursor = revision
            _ = await refresh(cursor, first ?? 0)
        case let .changes(through, changes):
            cursor = through
            if changes.contains(where: \.affectsEpisodeCounts) { _ = await refresh(cursor, first ?? 0) }
        }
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
        let now: Int64
        let legacySnapshot: LibraryProjectionIdentity?
        let legacyProgress: Int?

        init(library: LibraryModel, database: LocalDatabase?) {
            self.database = database
            outline = library.sidebarOutline
            requests = library.sidebarCountRequests
            now = library.sidebarCountNow
            legacySnapshot = database == nil ? library.snapshotIdentity : nil
            legacyProgress = database == nil ? library.legacySidebarProgress : nil
        }

        static func == (lhs: Self, rhs: Self) -> Bool {
            lhs.database === rhs.database && lhs.outline == rhs.outline && lhs.requests == rhs.requests &&
            lhs.now == rhs.now && lhs.legacySnapshot == rhs.legacySnapshot && lhs.legacyProgress == rhs.legacyProgress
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

    func run(_ input: Input, library: LibraryModel) async {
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
            await observeEpisodeCounts(in: database) { minimum, opening in
                guard !Task.isCancelled, self.generation == generation else { return nil }
                do {
                    let result = try await store.counts(input.requests, now: input.now, generation: generation)
                    guard !Task.isCancelled, self.generation == generation,
                          result.isCurrent(generation: generation, since: minimum),
                          store.countResultIsPublished(result, opening: opening) else { return nil }
                    await self.apply(result.value, generation: generation)
                    return result.revision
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
