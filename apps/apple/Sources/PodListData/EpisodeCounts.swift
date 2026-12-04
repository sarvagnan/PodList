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
        case let .view(view, _, search) where search.map(Mentions.words)?.isEmpty != false:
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

    package var usesClock: Bool {
        if case let .view(_, filter, _) = self, case .lastDays = filter.published { return true }
        return false
    }

    func sql(now: Int64) -> CompiledQuery {
        switch self {
        case let .view(_, filter, limit):
            ViewQuery.compile(filter: filter, sort: .publishedDesc, limit: limit, now: now, mode: .count)
        case let .playlist(id):
            .init(sql: "SELECT count(*) FROM entry_index WHERE playlist_id = ?", params: [.text(id)])
        }
    }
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
    var starred: Set<String> = []
    var entries: Set<String> = []
    var progress: Set<String> = []
    var playlists: Set<String> = []

    var isEmpty: Bool {
        catalogue.isEmpty && played.isEmpty && starred.isEmpty && entries.isEmpty && progress.isEmpty && playlists.isEmpty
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
        for change in changes where change.affectsEpisodeCounts {
            unknownCatalogue = unknownCatalogue || change.catalogueNeedsReload || !change.deletedEpisodes.isEmpty
            unknownFacts = unknownFacts || !change.downloadStateResolved && change.stateParts.contains("episode_state")
            unknownEntries = unknownEntries || !change.downloadStateResolved && change.stateParts.contains("entry_index")
            inserts.formUnion(change.insertedEpisodes)
            let scope = change.countChanges
            for (id, fields) in scope.catalogue { podcasts[id, default: []].formUnion(fields) }
            for id in scope.played { facts[id, default: []].insert(.played) }
            for id in scope.starred { facts[id, default: []].insert(.starred) }
            for id in scope.entries { facts[id, default: []].insert(.entries) }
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
            let scope = try db.read("""
                SELECT ids.key, e.subscription_id, s.unsubscribed_at IS NOT NULL
                FROM json_each(?) ids JOIN episode e ON e.id = ids.key
                JOIN subscription s ON s.id = e.subscription_id
                """, [.text(try ProtocolJSON.encode(facts.mapValues(\.rawValue)))]) {
                    ($0.text(0)!, $0.text(1)!, $0.int(2) == 1)
                }
            for (episode, podcast, unsubscribed) in scope {
                let fields = facts[episode]!
                podcasts[podcast, default: []].formUnion(fields)
                // A starred Episode or an Entry can keep an unsubscribed Episode eligible.
                if unsubscribed, !fields.isDisjoint(with: [.starred, .entries]) {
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
        let count: Int
        let now: Int64
        let expiresAt: Double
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
        if let entry = entries[request.id], entry.request == request,
           !request.usesClock || now >= entry.now && Double(now) <= entry.expiresAt {
            return entry.count
        }
        let query = request.sql(now: now)
        let count = try db.read(query.sql, query.params) { Int($0.int(0)!) }.first!
        #if DEBUG
        queries += 1
        #endif
        let expiresAt: Double
        if case let .view(_, filter, _) = request, case let .lastDays(days) = filter.published {
            // An index seek finds the first possible expiry without evaluating
            // the View a second time. Other predicates may give it a later expiry.
            let interval = Double(days) * 86_400_000
            let since = Double(now) - interval
            let next = try db.read("""
                SELECT published FROM episode WHERE published >= ? ORDER BY published LIMIT 1
                """, [.real(since)]) { Double($0.int(0)!) }.first
            expiresAt = next.map { $0 + interval } ?? .infinity
        } else {
            expiresAt = .infinity
        }
        if entries.count >= 256, entries[request.id] == nil, let evicted = entries.keys.first {
            entries.removeValue(forKey: evicted)
        }
        entries[request.id] = .init(request: request, count: count, now: now, expiresAt: expiresAt)
        return count
    }
}

extension EpisodeStore {
    package func counts(_ requests: [EpisodeCountRequest], now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<[EpisodeCountID: Int]> {
        try await tagged(generation, count: true) { db in
            try db.advanceEpisodeCounts(history: database.publishedRevision)
            var result: [EpisodeCountID: Int] = [:]
            for request in requests {
                result[request.id] = try db.episodeCounts.count(request, now: now, in: db)
            }
            return result
        }
    }

    package func draftCount(filter: ViewFilter, limit: Int64?, now: Int64, generation: UInt64)
        async throws -> EpisodeQueryResult<Int> {
        let query = ViewQuery.compile(filter: filter, sort: .publishedDesc, limit: limit, now: now, mode: .count)
        return try await tagged(generation, count: true) { db in
            try db.read(query.sql, query.params) { Int($0.int(0)!) }.first!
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
