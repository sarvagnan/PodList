import Foundation
import Synchronization
import PodListDomain

package enum EpisodeListQuery: Equatable, Sendable {
    case view(View, now: Int64, search: String? = nil)
    case playlist(String, search: String? = nil)

    var ids: CompiledQuery { ids(edits: nil) }

    func ids(edits: String?) -> CompiledQuery {
        switch self {
        case let .view(view, now, search):
            if let search, !Mentions.words(search).isEmpty {
                return ViewQuery.searchWithin(view, text: search, now: now, edits: edits)
            }
            return ViewQuery.compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now, mode: .ids, edits: edits)
        case let .playlist(id, search):
            return ViewQuery.playlistIDs(id, search: search)
        }
    }

    var source: String {
        switch self {
        case .view:
            "episode e JOIN subscription s ON s.id = e.subscription_id"
        case .playlist:
            """
            entry_index x LEFT JOIN episode e ON e.id = x.episode_id
            LEFT JOIN subscription s ON s.id = e.subscription_id
            """
        }
    }

    var rowID: String {
        switch self { case .view: "e.rowid"; case .playlist: "x.rowid" }
    }

    var episodeID: String {
        switch self { case .view: "e.id"; case .playlist: "x.episode_id" }
    }
}

package struct EpisodeQueryResult<Value: Sendable>: Sendable {
    package let revision: Int64
    package let generation: UInt64
    package let value: Value
    package let episodeListRevision: Int64

    package init(revision: Int64, generation: UInt64, value: Value, episodeListRevision: Int64? = nil) {
        self.revision = revision
        self.generation = generation
        self.value = value
        self.episodeListRevision = episodeListRevision ?? revision
    }

    package func isCurrent(generation: UInt64, since revision: Int64) -> Bool {
        self.generation == generation && self.revision >= revision
    }
}

package struct EpisodeSummary: Equatable, Sendable {
    package let rowID: Int64
    package let id: String
    package let title: String
    package let podcast: String
    package let published: Int64?
    package let duration: Double?
    package let artworkURL: String?
    package let shareURL: String?
    package let hasChapters: Bool
    package let played: Bool
    package let starred: Bool
    package let inProgress: Bool

    package var isPlaceholder: Bool { published == nil }

    static let columns = """
        e.title, s.title, e.published, e.duration, COALESCE(NULLIF(e.artwork_url, ''), s.artwork_url),
        e.website_url, e.audio_url, e.chapters <> '[]' OR e.chapters_url IS NOT NULL,
        EXISTS (SELECT 1 FROM episode_state st WHERE st.episode_id = e.id AND st.played_at IS NOT NULL),
        EXISTS (SELECT 1 FROM episode_state st WHERE st.episode_id = e.id AND st.starred = 1),
        EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id AND x.position > 0)
        """

    init(_ row: SQLiteColumns) {
        rowID = row.int(0)!
        id = row.text(1)!
        title = row.text(2) ?? "Episode details pending sync"
        podcast = row.text(3) ?? "Podcast details pending sync"
        published = row.int(4)
        duration = row.double(5)
        artworkURL = row.text(6)
        shareURL = WebLinks.episode(page: row.text(7), enclosure: row.text(8))?.absoluteString
        hasChapters = row.int(9) == 1
        played = row.int(10) == 1
        starred = row.int(11) == 1
        inProgress = row.int(12) == 1
    }
}

package struct EpisodeDetail: Sendable {
    package let episode: Episode
    package let websiteURL: String?
    package let chaptersURL: String?
}

package struct EpisodeAnchor: Sendable, Equatable {
    package let id: String
    package let position: Int
}

package struct EpisodeSelectionSummary: Equatable, Sendable {
    package let count: Int
    package let duration: Double
    package let knownLengths: Int
    package let available: Int
    package let starred: Int
    package let played: Int
}

/// Facts from an explicit local intent, held until its write receipt is observed.
package struct EpisodeListFactEdit: Encodable, Sendable {
    package var played: Bool?
    package var starred: Bool?
    package init(played: Bool? = nil, starred: Bool? = nil) {
        self.played = played
        self.starred = starred
    }
}

package struct EpisodeRowIdentity: Sendable {
    package let rowID: Int64
    package let id: String
    package init(rowID: Int64, id: String) { self.rowID = rowID; self.id = id }
}

/// Disk-backed reads go directly to the reader actor. SQLite's private in-memory databases
/// use the writer for reads because a second connection would see a different database.
package struct EpisodeStore: Sendable {
    let database: LocalDatabase
    let reader: CatalogueReader?

    package var publishedRevision: Int64 { database.publishedRevision.value }
    #if os(macOS)
    package var pasteboardLookup: EpisodePasteboardLookup? { database.pasteboardLookup }
    #endif

    func read<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) async throws -> T {
        if let reader { return try await reader.read(operation) }
        return try await database.readEpisodes(operation)
    }

    func tagged<T: Sendable>(_ generation: UInt64, _ operation: @Sendable (SQLite) throws -> T)
        async throws -> EpisodeQueryResult<T> {
        try await read { db in
            let stamp = try db.read("SELECT revision, episode_lists FROM library_revision WHERE singleton = 1") {
                ($0.int(0)!, $0.int(1)!)
            }.first!
            return try EpisodeQueryResult(revision: stamp.0, generation: generation, value: operation(db),
                                          episodeListRevision: stamp.1)
        }
    }

    /// Publish this result before requesting the full order in a cancellable task.
    package func firstScreen(_ list: EpisodeListQuery, size: Int, generation: UInt64) async throws
        -> EpisodeQueryResult<[EpisodeSummary]> {
        try await tagged(generation) { db in
            let ids = try db.episodeRowIDs(list, range: 0..<min(500, max(0, size)))
            return try db.episodeSummaries(list, rowIDs: ids)
        }
    }

    package func order(_ list: EpisodeListQuery, generation: UInt64, edits: [String: EpisodeListFactEdit] = [:])
        async throws -> EpisodeQueryResult<[Int64]> {
        try await tagged(generation) {
            try $0.episodeRowIDs(list, edits: edits.isEmpty ? nil : ProtocolJSON.encode(edits))
        }
    }

    package func identities(rowIDs: [Int64], generation: UInt64) async throws -> EpisodeQueryResult<[EpisodeRowIdentity]> {
        try await identities(column: "rowid", values: rowIDs, generation: generation)
    }

    package func identities(ids: Set<String>, generation: UInt64) async throws -> EpisodeQueryResult<[EpisodeRowIdentity]> {
        try await identities(column: "id", values: Array(ids), generation: generation)
    }

    private func identities<T: Encodable & Sendable>(column: String, values: [T], generation: UInt64)
        async throws -> EpisodeQueryResult<[EpisodeRowIdentity]> {
        try await tagged(generation) { db in
            try db.read("""
                SELECT e.rowid, e.id FROM json_each(?) requested JOIN episode e ON e.\(column) = requested.value
                """, [.text(try ProtocolJSON.encode(values))]) { .init(rowID: $0.int(0)!, id: $0.text(1)!) }
        }
    }

    package func selectionFacts(ids: [String], generation: UInt64) async throws -> EpisodeQueryResult<EpisodeSelectionSummary> {
        try await tagged(generation) { db in
            try db.read("""
                SELECT \(Self.selectionColumns)
                FROM json_each(?) requested JOIN episode e ON e.id = requested.value
                LEFT JOIN episode_state st ON st.episode_id = e.id
                """, [.text(try ProtocolJSON.encode(ids))], map: Self.selectionSummary).first!
        }
    }

    fileprivate static let selectionColumns = """
        count(*), COALESCE(sum(e.duration) FILTER (WHERE e.duration >= 0 AND e.duration <= 1.7976931348623157e308), 0),
        count(*) FILTER (WHERE e.duration >= 0 AND e.duration <= 1.7976931348623157e308),
        count(e.id), count(*) FILTER (WHERE st.starred = 1), count(st.played_at)
        """

    fileprivate static func selectionSummary(_ row: SQLiteColumns) -> EpisodeSelectionSummary {
        .init(count: Int(row.int(0)!), duration: row.double(1)!, knownLengths: Int(row.int(2)!),
              available: Int(row.int(3)!), starred: Int(row.int(4)!), played: Int(row.int(5)!))
    }

    package func rows(_ list: EpisodeListQuery, range: Range<Int>, generation: UInt64) async throws
        -> EpisodeQueryResult<[EpisodeSummary]> {
        let start = max(0, range.lowerBound)
        let length = min(500, max(0, range.upperBound - start))
        return try await tagged(generation) { db in
            try db.episodeSummaries(list, rowIDs: db.episodeRowIDs(list, range: start..<(start + length)))
        }
    }

    package func summaries(_ list: EpisodeListQuery, rowIDs: [Int64], generation: UInt64) async throws
        -> EpisodeQueryResult<[EpisodeSummary]> {
        try await tagged(generation) { try $0.episodeSummaries(list, rowIDs: rowIDs) }
    }

    package func summaries(ids: [String], generation: UInt64) async throws -> EpisodeQueryResult<[EpisodeSummary]> {
        try await tagged(generation) { db in
            var result: [EpisodeSummary] = []
            for start in stride(from: 0, to: ids.count, by: 200) {
                let batch = ids[start..<min(start + 200, ids.count)]
                result += try db.read("""
                    WITH requested(id) AS (VALUES \(batch.map { _ in "(?)" }.joined(separator: ",")))
                    SELECT e.rowid, e.id, \(EpisodeSummary.columns)
                    FROM requested r JOIN episode e ON e.id = r.id JOIN subscription s ON s.id = e.subscription_id
                    """, batch.map(SQLValue.text), map: EpisodeSummary.init)
            }
            return result
        }
    }

    package func position(of id: String, in list: EpisodeListQuery, generation: UInt64) async throws
        -> EpisodeQueryResult<Int?> {
        try await tagged(generation) { db in
            let numbered = list.numbered
            return try db.read("""
                \(numbered.sql)
                SELECT n.position FROM numbered n JOIN (\(list.source)) ON \(list.rowID) = n.row_id
                WHERE \(list.episodeID) = ? LIMIT 1
                """, numbered.params + [.text(id)]) { Int($0.int(0)!) }.first
        }
    }

    package func restorationAnchor(id: String, fallback: Int, in list: EpisodeListQuery, generation: UInt64)
        async throws -> EpisodeQueryResult<EpisodeAnchor?> {
        try await tagged(generation) { db in
            let numbered = list.numbered
            return try db.read("""
                \(numbered.sql)
                SELECT \(list.episodeID), n.position FROM numbered n JOIN (\(list.source)) ON \(list.rowID) = n.row_id
                ORDER BY \(list.episodeID) <> ?,
                    n.position > ?, CASE WHEN n.position <= ? THEN n.position END DESC, n.position LIMIT 1
                """, numbered.params + [.text(id), .integer(Int64(max(0, fallback))), .integer(Int64(max(0, fallback)))]) {
                    EpisodeAnchor(id: $0.text(0)!, position: Int($0.int(1)!))
                }.first
        }
    }

    package func detail(_ id: String, generation: UInt64 = 0) async throws -> EpisodeQueryResult<EpisodeDetail?> {
        try await tagged(generation) { db in
            try db.episodeRecords(where: "e.id = ?", params: [.text(id)]).first.map {
                EpisodeDetail(episode: $0.episode, websiteURL: $0.website,
                              chaptersURL: $0.chaptersURL)
            }
        }
    }

    package func count(_ list: EpisodeListQuery, generation: UInt64) async throws -> EpisodeQueryResult<Int> {
        try await tagged(generation) { try $0.episodeCount(list) }
    }

    package func selectAll(_ list: EpisodeListQuery, generation: UInt64) async throws -> EpisodeQueryResult<[String]> {
        try await tagged(generation) { db in
            let numbered = list.numbered
            return try db.read("""
                \(numbered.sql)
                SELECT \(list.episodeID) FROM numbered n
                JOIN (\(list.source)) ON \(list.rowID) = n.row_id ORDER BY n.position
                """, numbered.params) { $0.text(0)! }
        }
    }

    /// Nil selects the entire list. Explicit selections are bounded batches of ID lookups.
    package func selectionSummary(_ ids: Set<String>?, in list: EpisodeListQuery, generation: UInt64) async throws
        -> EpisodeQueryResult<EpisodeSelectionSummary> {
        try await tagged(generation) { db in
            try db.selectionSummary(list, query: list.ids, selected: ids)
        }
    }

    package func nextTitle(prefix: String, after position: Int?, in list: EpisodeListQuery, generation: UInt64,
                           edits: [String: EpisodeListFactEdit] = [:]) async throws
        -> EpisodeQueryResult<Int?> {
        try await tagged(generation) { db in
            let folded = Mentions.fold(prefix)
            guard !folded.isEmpty else { return nil }
            let numbered = list.numbered(list.ids(edits: edits.isEmpty ? nil : try ProtocolJSON.encode(edits)))
            return try db.read("""
                \(numbered.sql)
                SELECT n.position FROM numbered n JOIN (\(list.source)) ON \(list.rowID) = n.row_id
                WHERE instr(COALESCE(e.title_folded, 'episode details pending sync'), ?) = 1
                ORDER BY n.position <= ?, n.position LIMIT 1
                """, numbered.params + [.text(folded), .integer(Int64(position ?? -1))]) { Int($0.int(0)!) }.first
        }
    }
    /// Search the published order so a newer commit cannot turn an ordinal
    /// into the identity of a different Episode before the table catches up.
    package func nextTitle(prefix: String, fallback: String, after position: Int?, rowIDs: [Int64], generation: UInt64)
        async throws -> EpisodeQueryResult<(position: Int, usedFallback: Bool)?> {
        try await tagged(generation) { db in
            let ordered = try ProtocolJSON.encode(rowIDs)
            func match(_ prefix: String, after position: Int?) throws -> Int? {
                let folded = Mentions.fold(prefix)
                guard !folded.isEmpty else { return nil }
                let after: Int
                if let position, rowIDs.indices.contains(position),
                   try db.read("SELECT instr(title_folded, ?) FROM episode WHERE rowid = ?",
                               [.text(folded), .integer(rowIDs[position])], map: { $0.int(0) }).first == 1 {
                    after = position
                } else {
                    after = -1
                }
                return try db.read("""
                    SELECT requested.key FROM json_each(?) AS requested
                    JOIN episode e ON e.rowid = requested.value
                    WHERE instr(e.title_folded, ?) = 1
                    ORDER BY requested.key <= ?, requested.key LIMIT 1
                    """, [.text(ordered), .text(folded), .integer(Int64(after))]) { Int($0.int(0)!) }.first
            }
            if let index = try match(prefix, after: position) { return (index, false) }
            if prefix != fallback, let index = try match(fallback, after: nil) { return (index, true) }
            return nil
        }
    }

}

#if os(macOS)
/// AppKit can ask for a promised drag representation synchronously. This
/// connection is opened with the database, used only for indexed point reads
/// for pasteboard requests, and returns immediately if SQLite reports contention.
package final class EpisodePasteboardLookup: Sendable {
    private let storage: Mutex<SQLite>

    init(path: String) throws {
        storage = Mutex(try SQLite(path: path, readOnly: true, busyTimeout: 0))
    }

    package struct Metadata: Sendable {
        package let id: String
        package let title: String
        package let url: URL?
    }

    package func metadata(rowID: Int64) -> Metadata? {
        storage.withLock { db in
            try? db.read("SELECT id, title, website_url, audio_url FROM episode WHERE rowid = ?", [.integer(rowID)]) {
                Metadata(id: $0.text(0)!, title: $0.text(1)!, url: WebLinks.episode(page: $0.text(2), enclosure: $0.text(3)))
            }.first
        }
    }
}
#endif

extension EpisodeListQuery {
    fileprivate var numbered: CompiledQuery { numbered(ids) }

    fileprivate func numbered(_ ids: CompiledQuery) -> CompiledQuery {
        return CompiledQuery(sql: """
            WITH numbered AS (SELECT row_id, row_number() OVER () - 1 AS position FROM (\(ids.sql)))
            """, params: ids.params)
    }
}

extension LocalDatabase {
    nonisolated package var episodeStore: EpisodeStore { EpisodeStore(database: self, reader: reader) }

    fileprivate func readEpisodes<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) throws -> T {
        try storage.transaction(readOnly: true) { try storage.cancellable { try operation(storage) } }
    }
}

extension CatalogueReader {
    fileprivate func read<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) throws -> T {
        try storage.transaction(readOnly: true) { try storage.cancellable { try operation(storage) } }
    }
}

extension SQLite {
    fileprivate func episodeRowIDs(_ list: EpisodeListQuery, range: Range<Int>? = nil, edits: String? = nil) throws -> [Int64] {
        let query = list.ids(edits: edits)
        guard let range else { return try read(query.sql, query.params) { $0.int(0)! } }
        return try read("SELECT row_id FROM (\(query.sql)) LIMIT ? OFFSET ?",
                        query.params + [.integer(Int64(range.count)), .integer(Int64(range.lowerBound))]) { $0.int(0)! }
    }

    fileprivate func episodeSummaries(_ list: EpisodeListQuery, rowIDs: [Int64]) throws -> [EpisodeSummary] {
        var rows: [Int64: EpisodeSummary] = [:]
        for start in stride(from: 0, to: rowIDs.count, by: 200) {
            let batch = rowIDs[start..<min(start + 200, rowIDs.count)]
            let placeholders = batch.map { _ in "?" }.joined(separator: ",")
            let scope: String
            let params: [SQLValue]
            if case let .playlist(id, _) = list {
                scope = "x.playlist_id = ? AND "
                params = [.text(id)] + batch.map(SQLValue.integer)
            } else {
                scope = ""
                params = batch.map(SQLValue.integer)
            }
            let found = try read("""
                SELECT \(list.rowID), \(list.episodeID), \(EpisodeSummary.columns)
                FROM \(list.source) WHERE \(scope)\(list.rowID) IN (\(placeholders))
                """, params, map: EpisodeSummary.init)
            for summary in found { rows[summary.rowID] = summary }
        }
        return rowIDs.compactMap { rows[$0] }
    }

    fileprivate func selectionSummary(_ list: EpisodeListQuery, query: CompiledQuery, selected: Set<String>?) throws
        -> EpisodeSelectionSummary {
        let intersection = selected == nil ? "" : "WHERE \(list.episodeID) IN (SELECT value FROM json_each(?))"
        let params = try selected.map { query.params + [.text(try ProtocolJSON.encode(Array($0)))] } ?? query.params
        return try read("""
            SELECT \(EpisodeStore.selectionColumns)
            FROM (\(query.sql)) matching JOIN (\(list.source)) ON \(list.rowID) = matching.row_id
            LEFT JOIN episode_state st ON st.episode_id = \(list.episodeID)
            \(intersection)
            """, params, map: EpisodeStore.selectionSummary).first!
    }

    func episodeCount(_ list: EpisodeListQuery) throws -> Int {
        if case let .view(view, now, text) = list, text == nil || text?.isEmpty == true {
            let stamp = try read("SELECT catalogue, episode_state, entries FROM library_revision") {
                [$0.int(0)!, $0.int(1)!, $0.int(2)!]
            }.first!
            let time: Int64? = if case .lastDays = view.filter.published { now } else { nil }
            if let cached = episodeCounts[view.id], cached.filter == view.filter, cached.limit == view.limit,
               cached.time == time, cached.stamp == stamp {
                return cached.count
            }
            let query = ViewQuery.compile(view, now: now, mode: .count)
            let count = try read(query.sql, query.params) { Int($0.int(0)!) }.first!
            if episodeCounts.count >= 128 { episodeCounts.removeAll(keepingCapacity: true) }
            episodeCounts[view.id] = CachedEpisodeCount(filter: view.filter, limit: view.limit, time: time, stamp: stamp, count: count)
            return count
        }
        if case let .playlist(id, search) = list, search.map(Mentions.words)?.isEmpty != false {
            return try read("SELECT count(*) FROM entry_index WHERE playlist_id = ?", [.text(id)]) { Int($0.int(0)!) }.first!
        }
        let query = list.ids
        return try read("SELECT count(*) FROM (\(query.sql))", query.params) { Int($0.int(0)!) }.first!
    }
}

struct CachedEpisodeCount {
    let filter: ViewFilter
    let limit: Int64?
    let time: Int64?
    let stamp: [Int64]
    let count: Int
}
