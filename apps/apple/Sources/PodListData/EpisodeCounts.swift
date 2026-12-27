import Foundation
import PodListDomain

package enum EpisodeCountID: Hashable, Sendable {
    case view(String), playlist(String)
}

package enum EpisodeCountRequest: Equatable, Sendable {
    case view(String, filter: ViewFilter, limit: Int64?)
    case playlist(String)

    package init(_ view: View) { self = .view(view.id, filter: view.filter, limit: view.limit) }

    init?(_ list: EpisodeListQuery) {
        switch list {
        case let .view(view, _, search, _) where search.map(Mentions.words)?.isEmpty != false:
            self.init(view)
        case let .playlist(id, search) where search.map(Mentions.words)?.isEmpty != false:
            self = .playlist(id)
        default:
            return nil
        }
    }

    package var id: EpisodeCountID {
        switch self {
        case let .view(id, _, _): .view(id)
        case let .playlist(id): .playlist(id)
        }
    }

    private var lookback: Double? {
        if case let .view(_, filter, _) = self, case let .lastDays(days) = filter.published {
            return Double(days) * 86_400_000
        }
        return nil
    }

    fileprivate var isRelativeDate: Bool { lookback != nil }

    func read(in db: SQLite, now: Int64) throws -> EpisodeCountValue {
        let lookback = lookback
        let query: CompiledQuery
        switch self {
        case let .view(_, filter, limit):
            query = ViewQuery.compile(filter: filter, sort: .publishedDesc, limit: limit, now: now,
                                      mode: .count, edits: nil, includingEarliestPublished: lookback != nil)
        case let .playlist(id):
            query = .init(sql: "SELECT count(*) FROM entry_index WHERE playlist_id = ?", params: [.text(id)])
        }
        return try db.read(query.sql, query.params) { row in
            // Last Days includes the endpoint. Recount one millisecond after it.
            let refreshAt = lookback.flatMap { interval in
                row.double(1).flatMap { Int64(exactly: $0 + interval + 1) }
            }
            return EpisodeCountValue(count: Int(row.int(0)!), refreshAt: refreshAt.flatMap { $0 > now ? $0 : nil })
        }.first!
    }
}

package struct EpisodeCountValue: Sendable {
    package let count: Int
    package let refreshAt: Int64?
}

package struct EpisodeCountBatch: Sendable {
    package let counts: [EpisodeCountID: Int]
    package let refreshAt: Int64?
}

struct EpisodeCountFields: OptionSet, Sendable, Equatable {
    let rawValue: Int
    static let membership = Self(rawValue: 1 << 0)
    static let text = Self(rawValue: 1 << 1)
    static let date = Self(rawValue: 1 << 2)
    static let duration = Self(rawValue: 1 << 3)
    static let played = Self(rawValue: 1 << 4)
    static let starred = Self(rawValue: 1 << 5)
    static let entries = Self(rawValue: 1 << 6)
    static let progress = Self(rawValue: 1 << 7)
}

struct EpisodeCountChanges: Sendable, Equatable {
    var catalogue: [String: EpisodeCountFields] = [:]
    var played: Set<String> = []
    var starredBefore: [String: Bool] = [:]
    var entryDeltas: [String: Int] = [:]
    var progress: Set<String> = []
    var playlists: Set<String> = []

    var isEmpty: Bool {
        catalogue.isEmpty && played.isEmpty && starredBefore.isEmpty && entryDeltas.isEmpty && progress.isEmpty && playlists.isEmpty
    }
}

private struct EpisodeCountImpact {
    var podcasts: [String: EpisodeCountFields] = [:]
    var playlists: Set<String> = []
    var unknownCatalogue = false
    var unknownFacts = false
    var unknownEntries = false

    init(_ changes: [LibraryChanges], in db: SQLite) throws {
        var inserts = Set<Int64>()
        var facts: [String: EpisodeCountFields] = [:]
        var starredBefore: [String: Bool] = [:]
        var entryDeltas: [String: Int] = [:]
        for change in changes where change.affectsEpisodeCounts {
            unknownCatalogue = unknownCatalogue || change.catalogueNeedsReload || !change.deletedEpisodes.isEmpty
            unknownFacts = unknownFacts || !change.downloadStateResolved && change.stateParts.contains("episode_state")
            unknownEntries = unknownEntries || !change.downloadStateResolved && change.stateParts.contains("entry_index")
            inserts.formUnion(change.insertedEpisodes)
            let scope = change.countChanges
            for (id, fields) in scope.catalogue { podcasts[id, default: []].formUnion(fields) }
            for id in scope.played { facts[id, default: []].insert(.played) }
            for (id, before) in scope.starredBefore {
                facts[id, default: []].insert(.starred)
                if starredBefore[id] == nil { starredBefore[id] = before }
            }
            for (id, delta) in scope.entryDeltas {
                facts[id, default: []].insert(.entries)
                entryDeltas[id, default: 0] += delta
            }
            for id in scope.progress { facts[id, default: []].insert(.progress) }
            playlists.formUnion(scope.playlists)
        }
        if !inserts.isEmpty, !unknownCatalogue {
            let changed = try db.read("""
                SELECT DISTINCT e.subscription_id FROM json_each(?) ids
                JOIN episode e ON e.rowid = ids.value
                """, [.text(try ProtocolJSON.encode(Array(inserts)))]) { $0.text(0)! }
            for id in changed { podcasts[id, default: []].insert(.membership) }
        }
        if !facts.isEmpty, !unknownCatalogue {
            let eligibilityFields: EpisodeCountFields = [.starred, .entries]
            let eligibility = "s.unsubscribed_at IS NOT NULL AND (ids.value & \(eligibilityFields.rawValue)) <> 0"
            let scope = try db.read("""
                SELECT ids.key, e.subscription_id,
                    CASE WHEN \(eligibility) THEN
                        (SELECT count(*) FROM entry_index x WHERE x.episode_id = e.id) END,
                    CASE WHEN \(eligibility) THEN EXISTS (
                        SELECT 1 FROM episode_state st WHERE st.episode_id = e.id AND st.starred = 1
                    ) END
                FROM json_each(?) ids JOIN episode e ON e.id = ids.key
                JOIN subscription s ON s.id = e.subscription_id
                """, [.text(try ProtocolJSON.encode(facts.mapValues(\.rawValue)))]) {
                    ($0.text(0)!, $0.text(1)!, $0.int(2), $0.int(3) == 1)
                }
            for (episode, podcast, entries, starred) in scope {
                podcasts[podcast, default: []].formUnion(facts[episode]!)
                guard let entries else { continue }
                // Reconstruct eligibility at the start of the batch from the
                // first star value and the net change in playlist memberships.
                let wasKept = (starredBefore[episode] ?? starred) || entries - Int64(entryDeltas[episode] ?? 0) > 0
                if wasKept != (starred || entries > 0) {
                    podcasts[podcast, default: []].insert(.membership)
                }
            }
        }
    }

    func affects(_ request: EpisodeCountRequest) -> Bool {
        switch request {
        case let .playlist(id):
            return unknownEntries || playlists.contains(id)
        case let .view(_, filter, limit):
            guard limit != 0 else { return false }
            if unknownCatalogue || unknownFacts || unknownEntries { return true }
            var dependencies: EpisodeCountFields = [.membership]
            if filter.text != nil { dependencies.insert(.text) }
            if filter.published != nil { dependencies.insert(.date) }
            if filter.minDuration != nil || filter.maxDuration != nil { dependencies.insert(.duration) }
            if filter.played != nil { dependencies.insert(.played) }
            if filter.starred != nil { dependencies.insert(.starred) }
            if filter.notInAnyPlaylist == true { dependencies.insert(.entries) }
            if filter.played == .inProgress { dependencies.insert(.progress) }
            return podcasts.contains { id, fields in
                if let filter = filter.podcasts, filter.subscriptionIds.contains(id) != (filter.mode == .include) { return false }
                return !dependencies.isDisjoint(with: fields)
            }
        }
    }
}

/// Confined to the count reader. Reuse counts across snapshots only when the
/// revisioned feed covers the entire interval and the request is unaffected.
struct EpisodeCountCache {
    private struct Entry {
        let request: EpisodeCountRequest
        let now: Int64
        let value: EpisodeCountValue
    }

    private var entries: [EpisodeCountID: Entry] = [:]
    private var revision: Int64?
    #if DEBUG
    private(set) var queries = 0
    #endif

    mutating func advance(to next: Int64, history: PublishedLibraryRevision, in db: SQLite) throws {
        guard let revision, revision != next else { revision = next; return }
        switch history.changes(since: revision, through: next) {
        case .reset:
            entries.removeAll(keepingCapacity: true)
        case let .changes(_, changes):
            let impact = try EpisodeCountImpact(changes, in: db)
            entries = entries.filter { !impact.affects($0.value.request) }
        }
        self.revision = next
    }

    mutating func count(_ request: EpisodeCountRequest, now: Int64, in db: SQLite) throws -> Int {
        try timedCount(request, now: now, in: db).count
    }

    mutating func timedCount(_ request: EpisodeCountRequest, now: Int64, in db: SQLite) throws -> EpisodeCountValue {
        if let entry = entries[request.id], entry.request == request,
           !request.isRelativeDate || now >= entry.now && (entry.value.refreshAt.map { now < $0 } ?? true) {
            return entry.value
        }
        let value = try request.read(in: db, now: now)
        #if DEBUG
        queries += 1
        #endif
        if entries.count >= 256, entries[request.id] == nil, let evicted = entries.keys.first {
            entries.removeValue(forKey: evicted)
        }
        entries[request.id] = .init(request: request, now: now, value: value)
        return value
    }
}

extension EpisodeStore {
    package func counts(_ requests: [EpisodeCountRequest], now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<[EpisodeCountID: Int]> {
        let result = try await timedCounts(requests, now: now, generation: generation)
        return .init(revision: result.revision, generation: generation, value: result.value.counts,
                     episodeListRevision: result.episodeListRevision)
    }

    package func timedCounts(_ requests: [EpisodeCountRequest], now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<EpisodeCountBatch> {
        let interval = PerformanceSignposts.begin("EpisodeCounts")
        defer { PerformanceSignposts.end("EpisodeCounts", interval) }
        return try await tagged(generation, count: true) { db in
            try db.advanceEpisodeCounts(history: database.publishedRevision)
            var counts: [EpisodeCountID: Int] = [:]
            var refreshAt: Int64?
            for request in requests {
                let value = try db.episodeCounts.timedCount(request, now: now, in: db)
                counts[request.id] = value.count
                if let next = value.refreshAt { refreshAt = min(refreshAt ?? next, next) }
            }
            return EpisodeCountBatch(counts: counts, refreshAt: refreshAt)
        }
    }

    /// The oldest matching Episode gives a safe deadline even for a limited
    /// View whose sort differs from publication order, or for Search within it.
    package func relativeViewExpiry(_ filter: ViewFilter, now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<Int64?> {
        try await tagged(generation, count: true) { db in
            guard case let .lastDays(days) = filter.published else { return nil }
            let oldest = ViewQuery.compile(filter: filter, sort: .publishedAsc, limit: 1, now: now, mode: .ids)
            let published = try db.read("""
                SELECT published FROM episode WHERE rowid = (\(oldest.sql))
                """, oldest.params) { $0.int(0)! }.first
            return published.flatMap { Int64(exactly: Double($0) + Double(days) * 86_400_000 + 1) }
        }
    }

    package func draftCount(filter: ViewFilter, limit: Int64?, now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<EpisodeCountValue> {
        return try await tagged(generation, count: true) { db in
            try EpisodeCountRequest.view("", filter: filter, limit: limit).read(in: db, now: now)
        }
    }

    #if DEBUG
    func countQueryExecutions() async throws -> Int {
        try await tagged(0, count: true) { $0.episodeCounts.queries }.value
    }
    #endif
}

extension SQLite {
    func advanceEpisodeCounts(history: PublishedLibraryRevision) throws {
        let revision = try libraryRevision()
        try episodeCounts.advance(to: revision, history: history, in: self)
    }
}
