import Foundation
import Synchronization
import PodListCore
import PodListDomain

package enum EpisodeListQuery: Equatable, Sendable {
    case view(View, now: Int64, search: String? = nil, displaySort: ViewSort? = nil)
    case search(String)
    case playlist(String, search: String? = nil)
    case history(String, trashed: Bool = false)
    case archivedPlaylist(String, search: String?)
    case podcast(String, search: String = "")

    package var usesEntryIdentity: Bool {
        switch self {
        case .playlist, .archivedPlaylist, .history: true
        default: false
        }
    }

    package var requiresPublishedRevision: Bool {
        if case .podcast = self { return true }
        return usesEntryIdentity
    }

    package var isHistory: Bool {
        if case .history = self { return true }
        return false
    }

    var ids: CompiledQuery { ids(edits: nil) }

    func ids(edits: String?, includeEpisodeID: Bool = false, sparseProgress: Bool = true) -> CompiledQuery {
        let identity = includeEpisodeID ? ", \(episodeID)" : ""
        switch self {
        case let .view(view, now, search, displaySort):
            // A local header click must never change which Episodes the saved
            // limit admits. Only bounded Views need a second ordering pass.
            if let displaySort, displaySort != view.sort, let limit = view.limit, limit >= 0 {
                let base = Self.view(view, now: now, search: search).ids(edits: edits, sparseProgress: sparseProgress)
                return CompiledQuery(sql: """
                    WITH members AS MATERIALIZED (\(base.sql))
                    SELECT e.rowid AS row_id FROM members JOIN episode e ON e.rowid = members.row_id
                    ORDER BY \(ViewQuery.ordering(displaySort))
                    """, params: base.params)
            }
            var view = view
            if let displaySort { view.sort = displaySort }
            if let search, !Mentions.words(search).isEmpty {
                return ViewQuery.searchWithin(view, text: search, now: now, edits: edits, sparseProgress: sparseProgress)
            }
            return ViewQuery.compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now,
                                     mode: .ids, edits: edits, sparseProgress: sparseProgress)
        case let .search(text):
            return ViewQuery.compile(filter: .init(text: text), sort: .publishedDesc, limit: nil,
                                     now: 0, mode: .ids, edits: edits)
        case let .playlist(id, search):
            return ViewQuery.playlistIDs(id, search: search, includeEpisodeID: includeEpisodeID, graphemeMatch: true)
        case .history:
            return .init(sql: "SELECT \(rowID) AS row_id\(identity) FROM \(playlistRecords) ORDER BY h.key DESC", params: sourceParams)
        case let .archivedPlaylist(_, search):
            let predicate = ViewQuery.destinationSearch(search ?? "", includePodcast: true)
            return .init(sql: "SELECT h.key AS row_id\(identity) FROM \(source) WHERE (\(predicate.sql)) ORDER BY h.key",
                         params: sourceParams + predicate.params)
        case let .podcast(id, search):
            let predicate = ViewQuery.destinationSearch(search, includePodcast: false)
            return .init(sql: """
                SELECT e.rowid AS row_id FROM episode e WHERE e.subscription_id = ? AND (\(predicate.sql))
                ORDER BY e.published DESC, e.id
                """, params: [.text(id)] + predicate.params)
        }
    }

    fileprivate var playlistDocument: String {
        switch self {
        case .archivedPlaylist, .history(_, trashed: true):
            "SELECT t.value -> '$.playlist' FROM setting, json_each(setting.value) t WHERE setting.key = 'trash' AND t.value ->> '$.playlist.id' = ?"
        default:
            "SELECT doc FROM playlist WHERE id = ?"
        }
    }

    private var playlistRecords: String {
        "json_each((\(playlistDocument)), '$.\(isHistory ? "history" : "entries")') h"
    }

    fileprivate var sourceParams: [SQLValue] {
        switch self {
        case let .history(id, _), let .archivedPlaylist(id, _): [.text(id)]
        default: []
        }
    }

    var source: String {
        switch self {
        case .view, .search, .podcast:
            "episode e JOIN subscription s ON s.id = e.subscription_id"
        case .history, .archivedPlaylist:
            "\(playlistRecords) LEFT JOIN episode e ON e.id = \(episodeID) LEFT JOIN subscription s ON s.id = e.subscription_id"
        case .playlist:
            """
            entry_index x LEFT JOIN episode e ON e.id = x.episode_id
            LEFT JOIN subscription s ON s.id = e.subscription_id
            """
        }
    }

    var rowID: String {
        switch self { case .view, .search, .podcast: "e.rowid"; case .playlist: "x.rowid"; case .history, .archivedPlaylist: "h.key" }
    }

    var episodeID: String {
        switch self { case .view, .search, .podcast: "e.id"; case .playlist: "x.episode_id"; case .history, .archivedPlaylist: "(h.value ->> '$.episodeId')" }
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
    package let subscriptionID: String?
    package let title: String
    package let podcast: String
    package let published: Int64?
    package let duration: Double?
    package let artworkURL: String?
    package let shareURL: String?
    /// Chapters stored with the Episode, or a chapters URL that may resolve to them later.
    package let hasChapters: Bool
    /// Chapters already stored with the Episode, so its detail is sure to include them.
    package let hasStoredChapters: Bool
    package let played: Bool
    package let starred: Bool
    package let inProgress: Bool

    package let entryOrdinal: Int?
    package let entryPosition: Double?
    package let isCursor: Bool
    package let finishedAt: Int64?

    package var isPlaceholder: Bool { published == nil }

    static func columns(episodeID: String = "e.id") -> String { """
        e.title, s.title, e.published, e.duration, COALESCE(NULLIF(e.artwork_url, ''), s.artwork_url),
        e.website_url, e.audio_url, e.chapters <> '[]' OR e.chapters_url IS NOT NULL,
        EXISTS (SELECT 1 FROM episode_state st WHERE st.episode_id = \(episodeID) AND st.played_at IS NOT NULL),
        EXISTS (SELECT 1 FROM episode_state st WHERE st.episode_id = \(episodeID) AND st.starred = 1),
        EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id AND x.position > 0),
        e.chapters <> '[]',
        e.subscription_id
        """ }

    init(_ row: SQLiteColumns, entry: Bool = false, history: Bool = false) {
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
        hasStoredChapters = row.int(13) == 1
        subscriptionID = row.text(14)
        // Entry and History columns follow the base columns.
        inProgress = (entry ? (row.double(16) ?? 0) > 0 : row.int(12) == 1)
        entryOrdinal = entry ? row.int(15).map(Int.init) : nil
        entryPosition = entry ? row.double(16) : nil
        isCursor = entry && row.int(17) == 1
        finishedAt = history ? row.int(15) : nil
    }
}

package struct EpisodeDetail: Equatable, Sendable {
    package let episode: Episode
    package let websiteURL: String?
    package let chaptersURL: String?

    package init(episode: Episode, websiteURL: String?, chaptersURL: String?) {
        self.episode = episode
        self.websiteURL = websiteURL
        self.chaptersURL = chaptersURL
    }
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
    let countReader: CatalogueReader?

    package var publishedRevision: Int64 { database.publishedRevision.value }
    #if os(macOS)
    package var pasteboardLookup: EpisodePasteboardLookup? { database.pasteboardLookup }
    #endif

    func read<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) async throws -> T {
        if let reader { return try await reader.read(operation) }
        return try await database.readEpisodes(operation)
    }

    func readMetadata<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) async throws -> T {
        if let reader = database.metadataReader { return try await reader.read(operation) }
        return try await read(operation)
    }

    package func audioURL(_ id: String) async throws -> String? {
        try await read { db in
            try db.read("SELECT audio_url FROM episode WHERE id = ?", [.text(id)]) { $0.text(0)! }.first
        }
    }

    func tagged<T: Sendable>(_ generation: UInt64, count: Bool = false, _ operation: @Sendable (SQLite) throws -> T)
        async throws -> EpisodeQueryResult<T> {
        let query: @Sendable (SQLite) throws -> EpisodeQueryResult<T> = { db in
            let stamp = try db.read("SELECT revision, episode_lists FROM library_revision WHERE singleton = 1") {
                ($0.int(0)!, $0.int(1)!)
            }.first!
            return try EpisodeQueryResult(revision: stamp.0, generation: generation, value: operation(db),
                                          episodeListRevision: stamp.1)
        }
        if count, let countReader { return try await countReader.read(query) }
        return try await read(query)
    }

    /// Apply the saved View (including ordering and limit) before intersecting
    /// with the newly inserted catalogue rows. One alert per published batch.
    package func newestAlert(in view: View, inserted: Set<Int64>, now: Int64) async throws -> EpisodeSummary? {
        guard !inserted.isEmpty else { return nil }
        let candidates = String(decoding: try JSONEncoder().encode(Array(inserted)), as: UTF8.self)
        let list = EpisodeListQuery.view(view, now: now)
        let ids = list.ids
        return try await read { db in
            let matches = try db.read("""
                SELECT e.rowid FROM (\(ids.sql)) v JOIN episode e ON e.rowid = v.row_id
                WHERE v.row_id IN (SELECT value FROM json_each(?))
                ORDER BY e.published DESC, e.rowid DESC LIMIT 1
                """, ids.params + [.text(candidates)]) { $0.int(0)! }
            return try db.episodeSummaries(list, rowIDs: matches).first
        }
    }

    /// Only match an exact publisher or enclosure URL in this Library. Two
    /// matches are enough to establish ambiguity without loading the catalogue.
    package func sharedEpisodeIDs(url: URL) async throws -> [String] {
        try await read { db in
            try db.read("""
                SELECT e.id FROM episode e JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id
                WHERE (e.website_url = ? OR e.audio_url = ?) AND \(ViewQuery.eligible)
                LIMIT 2
                """, [.text(url.absoluteString), .text(url.absoluteString)]) { $0.text(0)! }
        }
    }

    package func containsInLibrary(_ id: String) async throws -> Bool {
        try await read { db in
            try db.read("""
                SELECT 1 FROM episode e JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id
                WHERE e.id = ? AND \(ViewQuery.eligible)
                """, [.text(id)]) { _ in true }.first == true
        }
    }

    package func matchingPlaylistEntries(_ ids: [String], playlistID: String, search: String) async throws -> Set<String> {
        try await read { db in
            let predicate = ViewQuery.destinationSearch(search, includePodcast: true)
            let matches = try db.read("""
                SELECT x.episode_id FROM json_each(?) requested
                JOIN entry_index x ON x.playlist_id = ? AND x.episode_id = requested.value
                LEFT JOIN episode e ON e.id = x.episode_id
                LEFT JOIN subscription s ON s.id = e.subscription_id
                WHERE \(predicate.sql)
                """, [.text(try ProtocolJSON.encode(ids)), .text(playlistID)] + predicate.params) { $0.text(0)! }
            return Set(matches)
        }
    }

    /// Publish this result before requesting the full order in a cancellable task.
    package func firstScreen(_ list: EpisodeListQuery, size: Int, generation: UInt64) async throws
        -> EpisodeQueryResult<[EpisodeSummary]> {
        let name: StaticString
        if case .search = list { name = "SearchFirstScreen" }
        else { name = "EpisodeFirstScreen" }
        let interval = PerformanceSignposts.begin(name)
        defer { PerformanceSignposts.end(name, interval) }
        return try await tagged(generation) { db in
            let size = min(500, max(0, size))
            if case let .search(text) = list, !text.isEmpty, size > 0 {
                let screen = ViewQuery.searchScreen(text, size: size)
                let ids = try db.read(screen.sql, screen.params) { $0.int(0)! }
                if ids.count == size { return try db.episodeSummaries(list, rowIDs: ids) }
            }
            let ids = try db.episodeRowIDs(list, range: 0..<size)
            return try db.episodeSummaries(list, rowIDs: ids)
        }
    }

    package func order(_ list: EpisodeListQuery, generation: UInt64, edits: [String: EpisodeListFactEdit] = [:])
        async throws -> EpisodeQueryResult<[Int64]> {
        let name: StaticString
        if case .search = list { name = "SearchFullOrder" }
        else { name = "EpisodeFullOrder" }
        let interval = PerformanceSignposts.begin(name)
        defer { PerformanceSignposts.end(name, interval) }
        return try await tagged(generation) {
            try $0.episodeRowIDs(list, edits: edits.isEmpty ? nil : ProtocolJSON.encode(edits))
        }
    }

    /// Entry rowids can be reused after a deletion. Read their IDs in the
    /// same snapshot as the order so outstanding commands keep their targets.
    package func entryOrder(_ list: EpisodeListQuery, generation: UInt64)
        async throws -> EpisodeQueryResult<[EpisodeRowIdentity]> {
        try await tagged(generation) { db in
            let query = list.ids(edits: nil, includeEpisodeID: true)
            return try db.read(query.sql, query.params) { .init(rowID: $0.int(0)!, id: $0.text(1)!) }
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
                FROM json_each(?) requested LEFT JOIN episode e ON e.id = requested.value
                LEFT JOIN episode_state st ON st.episode_id = requested.value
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
                    SELECT e.rowid, e.id, \(EpisodeSummary.columns())
                    FROM requested r JOIN episode e ON e.id = r.id JOIN subscription s ON s.id = e.subscription_id
                    """, batch.map(SQLValue.text), map: { EpisodeSummary($0) })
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
                """, numbered.params + list.sourceParams + [.text(id)]) { Int($0.int(0)!) }.first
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
                """, numbered.params + list.sourceParams + [.text(id), .integer(Int64(max(0, fallback))), .integer(Int64(max(0, fallback)))]) {
                    EpisodeAnchor(id: $0.text(0)!, position: Int($0.int(1)!))
                }.first
        }
    }

    package func containsPublisherEpisodes(subscriptionID: String, guids: [String]) async throws -> EpisodeQueryResult<Bool> {
        try await tagged(0) { db in
            try db.read("""
                SELECT NOT EXISTS (
                    SELECT 1 FROM json_each(?) r WHERE NOT EXISTS (
                        SELECT 1 FROM episode e WHERE e.subscription_id = ? AND e.guid = r.value
                    )
                )
                """, [.text(try ProtocolJSON.encode(guids)), .text(subscriptionID)]) { $0.int(0) == 1 }.first!
        }
    }

    package func podcastCatalogue(_ id: String) async throws -> EpisodeQueryResult<[EpisodeDetail]> {
        try await tagged(0) { db in
            try db.episodeRecords(where: "e.subscription_id = ?", params: [.text(id)]).map {
                EpisodeDetail(episode: $0.episode, websiteURL: $0.website, chaptersURL: $0.chaptersURL)
            }
        }
    }

    package func detail(_ id: String, generation: UInt64 = 0) async throws -> EpisodeQueryResult<EpisodeDetail?> {
        try await tagged(generation) { db in
            try db.episodeRecords(where: "e.id = ?", params: [.text(id)]).first.map {
                // Presentation only. A later feed or audio lookup must still win.
                var episode = $0.episode
                if episode.chapters.isEmpty && episode.description.contains(":") {
                    let text = corePlainShowNotes(html: episode.description)
                    episode.chapters = coreNoteTimes(text: text, duration: episode.duration).compactMap { mark in
                        mark.title.map { Chapter(start: Double(mark.seconds), title: $0, artwork: nil, url: nil) }
                    }
                }
                return EpisodeDetail(episode: episode, websiteURL: $0.website, chaptersURL: $0.chaptersURL)
            }
        }
    }

    package func count(_ list: EpisodeListQuery, generation: UInt64) async throws -> EpisodeQueryResult<Int> {
        if let request = EpisodeCountRequest(list) {
            let now: Int64 = if case let .view(_, now, _, _) = list { now } else { 0 }
            let counts = try await self.counts([request], now: now, generation: generation)
            return .init(revision: counts.revision, generation: generation, value: counts.value[request.id]!,
                         episodeListRevision: counts.episodeListRevision)
        }
        return try await tagged(generation, count: true) { db in
            let query = list.ids
            return try db.read("SELECT count(*) FROM (\(query.sql))", query.params) { Int($0.int(0)!) }.first!
        }
    }

    package func selectAll(_ list: EpisodeListQuery, generation: UInt64) async throws -> EpisodeQueryResult<[String]> {
        try await tagged(generation) { db in
            let numbered = list.numbered
            return try db.read("""
                \(numbered.sql)
                SELECT \(list.episodeID) FROM numbered n
                JOIN (\(list.source)) ON \(list.rowID) = n.row_id ORDER BY n.position
                """, numbered.params + list.sourceParams) { $0.text(0)! }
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
            let numbered = try list.numbered(db.orderQuery(list, edits: edits.isEmpty ? nil : ProtocolJSON.encode(edits)))
            return try db.read("""
                \(numbered.sql)
                SELECT n.position FROM numbered n JOIN (\(list.source)) ON \(list.rowID) = n.row_id
                WHERE instr(COALESCE(e.title_folded, 'episode details pending sync'), ?) = 1
                ORDER BY n.position <= ?, n.position LIMIT 1
                """, numbered.params + list.sourceParams + [.text(folded), .integer(Int64(position ?? -1))]) { Int($0.int(0)!) }.first
        }
    }
    /// Search the published order so a newer commit cannot turn an ordinal
    /// into the identity of a different Episode before the table catches up.
    package func nextTitle(prefix: String, fallback: String, after position: Int?, rowIDs: [Int64], list: EpisodeListQuery? = nil, episodeIDs: [String]? = nil, generation: UInt64)
        async throws -> EpisodeQueryResult<(position: Int, usedFallback: Bool)?> {
        try await tagged(generation) { db in
            let ordered: String
            if let episodeIDs {
                let ids: [String?] = episodeIDs.enumerated().map { index, id in rowIDs[index] < 0 ? nil : id }
                ordered = try ProtocolJSON.encode(ids)
            } else { ordered = try ProtocolJSON.encode(rowIDs) }
            let source = list?.source ?? "episode e"
            let params = episodeIDs == nil ? list?.sourceParams ?? [] : []
            let rowID = list?.rowID ?? "e.rowid"
            let title = "COALESCE(e.title_folded, 'episode details pending sync')"
            let titles: String
            if episodeIDs != nil {
                titles = "LEFT JOIN episode e ON e.id = requested.value"
            } else if list?.isHistory == true {
                // Materialize the Playlist once. SQLite can index these keys,
                // unlike a second virtual json_each table in a nested loop.
                titles = "JOIN (SELECT \(rowID) AS key, \(title) AS text FROM \(source) LIMIT -1) e ON e.key = requested.value"
            } else {
                titles = "JOIN (\(source)) ON \(rowID) = requested.value"
            }
            let field = episodeIDs == nil && list?.isHistory == true ? "e.text" : title
            func match(_ prefix: String, after position: Int?) throws -> Int? {
                let folded = Mentions.fold(prefix)
                guard !folded.isEmpty else { return nil }
                let after: Int
                if let position, rowIDs.indices.contains(position),
                   try db.read("""
                       SELECT instr(\(field), ?) FROM json_each(?) AS requested \(titles) WHERE requested.value IS NOT NULL AND requested.key = ?
                       """, [.text(folded), .text(ordered)] + params + [.integer(Int64(position))], map: { $0.int(0) }).first == 1 {
                    after = position
                } else {
                    after = -1
                }
                return try db.read("""
                    SELECT requested.key FROM json_each(?) AS requested \(titles)
                    WHERE requested.value IS NOT NULL AND instr(\(field), ?) = 1
                    ORDER BY requested.key <= ?, requested.key LIMIT 1
                    """, [.text(ordered)] + params + [.text(folded), .integer(Int64(after))]) { Int($0.int(0)!) }.first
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

    func memoryUsage() throws -> SQLite.MemoryUsage {
        try storage.withLock { try $0.memoryUsage() }
    }

    package struct Metadata: Sendable {
        package let id: String
        package let title: String
        package let url: URL?
    }

    package func metadata(rowID: Int64) -> Metadata? {
        metadata(column: "rowid", value: .integer(rowID))
    }

    package func metadata(id: String) -> Metadata? {
        metadata(column: "id", value: .text(id))
    }

    private func metadata(column: String, value: SQLValue) -> Metadata? {
        storage.withLock { db in
            try? db.read("SELECT id, title, website_url, audio_url FROM episode WHERE \(column) = ?", [value]) {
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
    nonisolated package var episodeStore: EpisodeStore { EpisodeStore(database: self, reader: reader, countReader: countReader) }

    fileprivate func readEpisodes<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) throws -> T {
        try storage.transaction(readOnly: true) { try storage.cancellable { try operation(storage) } }
    }
}

extension CatalogueReader {
    fileprivate func read<T: Sendable>(_ operation: @Sendable (SQLite) throws -> T) throws -> T {
        try refreshStatistics()
        return try storage.transaction(readOnly: true) { try storage.cancellable { try operation(storage) } }
    }
}

extension SQLite {
    func orderQuery(_ list: EpisodeListQuery, edits: String?) throws -> CompiledQuery {
        guard edits != nil, case let .view(view, _, _, _) = list, view.filter.played == .inProgress else {
            return list.ids(edits: edits)
        }
        // Bound the work to collect and sort candidates. For a large progress index,
        // the existing ordered scan can stop as soon as it fills a limited View.
        let sparse = try read("\(ViewQuery.progressIDs) LIMIT 1 OFFSET 256") { _ in true }.isEmpty
        return list.ids(edits: edits, sparseProgress: sparse)
    }

    fileprivate func episodeRowIDs(_ list: EpisodeListQuery, range: Range<Int>? = nil, edits: String? = nil) throws -> [Int64] {
        let query = try orderQuery(list, edits: edits)
        guard let range else { return try readRowIDs(query.sql, query.params) }
        return try read("SELECT row_id FROM (\(query.sql)) LIMIT ? OFFSET ?",
                        query.params + [.integer(Int64(range.count)), .integer(Int64(range.lowerBound))]) { $0.int(0)! }
    }

    fileprivate func episodeSummaries(_ list: EpisodeListQuery, rowIDs: [Int64]) throws -> [EpisodeSummary] {
        guard !rowIDs.isEmpty else { return [] }
        let scope: String
        let scopeParams: [SQLValue]
        let columns: String
        let columnParams: [SQLValue]
        let entry: Bool
        let history = list.isHistory
        switch list {
        case let .playlist(id, _):
            scope = "x.playlist_id = ? AND "
            scopeParams = [.text(id)]
            let cursor = try read("SELECT doc ->> '$.cursor' FROM playlist WHERE id = ?", [.text(id)]) { $0.text(0) }.first ?? nil
            columns = ", x.ordinal + 1, x.position, x.episode_id = ?"
            columnParams = [.optional(cursor)]
            entry = true
        case .archivedPlaylist:
            scope = ""
            scopeParams = []
            let cursor = try read("SELECT (\(list.playlistDocument)) ->> '$.cursor'", list.sourceParams) { $0.text(0) }.first ?? nil
            columns = ", h.key + 1, h.value ->> '$.position', \(list.episodeID) = ?"
            columnParams = [.optional(cursor)]
            entry = true
        default:
            scope = ""
            scopeParams = []
            columns = history ? ", h.value ->> '$.finishedAt'" : ""
            columnParams = []
            entry = false
        }
        var rows: [Int64: EpisodeSummary] = [:]
        for start in stride(from: 0, to: rowIDs.count, by: 200) {
            let batch = rowIDs[start..<min(start + 200, rowIDs.count)]
            let placeholders = batch.map { _ in "?" }.joined(separator: ",")
            let found = try read("""
                SELECT \(list.rowID), \(list.episodeID), \(EpisodeSummary.columns(episodeID: list.episodeID))\(columns)
                FROM \(list.source) WHERE \(scope)\(list.rowID) IN (\(placeholders))
                """, columnParams + list.sourceParams + scopeParams + batch.map(SQLValue.integer),
                map: { EpisodeSummary($0, entry: entry, history: history) })
            for summary in found { rows[summary.rowID] = summary }
        }
        return rowIDs.compactMap { rows[$0] }
    }

    fileprivate func selectionSummary(_ list: EpisodeListQuery, query: CompiledQuery, selected: Set<String>?) throws
        -> EpisodeSelectionSummary {
        let intersection = selected == nil ? "" : "WHERE \(list.episodeID) IN (SELECT value FROM json_each(?))"
        let scope = query.params + list.sourceParams
        let params = try selected.map { scope + [.text(try ProtocolJSON.encode(Array($0)))] } ?? scope
        return try read("""
            SELECT \(EpisodeStore.selectionColumns)
            FROM (\(query.sql)) matching JOIN (\(list.source)) ON \(list.rowID) = matching.row_id
            LEFT JOIN episode_state st ON st.episode_id = \(list.episodeID)
            \(intersection)
            """, params, map: EpisodeStore.selectionSummary).first!
    }

}
