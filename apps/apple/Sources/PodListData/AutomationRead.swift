import PodListDomain

public struct AutomationEpisode: Sendable {
    public let id: String
    public let title: String
    public let podcast: String
    public let position: Double?
    public let starred: Bool
    public let played: Bool

    init(_ row: SQLiteColumns) {
        id = row.text(0)!
        title = row.text(1) ?? "Episode details pending sync"
        podcast = row.text(2) ?? "Podcast details pending sync"
        position = row.double(3)
        starred = row.int(4) == 1
        played = row.int(5) == 1
    }
}

package struct AutomationPage: Sendable {
    package let episodes: [AutomationEpisode]
    package let total: Int
}

package struct AutomationPlaylist: Sendable {
    package let id: String
    package let name: String
    package let count: Int64
    package let active: Bool
}

extension LocalDatabase {
    package func automationView(_ id: String) throws -> View? {
        try storage.read("SELECT doc FROM view WHERE id = ?", [.text(id)]) {
            try ProtocolJSON.decode(View.self, from: $0.text(0)!)
        }.first
    }

    package func automationViewList(offset: Int, limit: Int, now: Int64) async throws -> (views: [View], counts: [Int], total: Int) {
        if let reader { return try await reader.views(offset: offset, limit: limit, now: now) }
        return try storage.automationViews(offset: offset, limit: limit, now: now)
    }

    package func automationPlaylistList(offset: Int, limit: Int) throws -> (playlists: [AutomationPlaylist], total: Int) {
        let playlists = try storage.read("""
            SELECT p.id, json_extract(p.doc, '$.name'), json_array_length(p.doc, '$.entries'), p.id = json_extract(s.value, '$')
            FROM playlist p JOIN setting s ON s.key = 'activePlaylistId'
            ORDER BY p.ordinal, p.rowid LIMIT ? OFFSET ?
            """, [.integer(Int64(limit)), .integer(Int64(offset))]) {
                AutomationPlaylist(id: $0.text(0)!, name: $0.text(1)!, count: $0.int(2)!, active: $0.int(3) == 1)
            }
        let total = try storage.read("SELECT count(*) FROM playlist") { Int($0.int(0)!) }.first ?? 0
        return (playlists, total)
    }

    package func automationPlaylistName(_ id: String) throws -> String? {
        try storage.read("SELECT json_extract(doc, '$.name') FROM playlist WHERE id = ?", [.text(id)]) { $0.text(0)! }.first
    }

    package func automationPlaylistContains(_ id: String, episodeID: String) throws -> Bool {
        try !storage.read("SELECT 1 FROM entry_index WHERE playlist_id = ? AND episode_id = ?",
                          [.text(id), .text(episodeID)]) { _ in true }.isEmpty
    }

    package func activePlaylistID() throws -> String {
        guard let id = try storage.read("SELECT json_extract(value, '$') FROM setting WHERE key = 'activePlaylistId'",
                                        map: { $0.text(0)! }).first else {
            throw DatabaseFailure(description: "State has not been initialized")
        }
        return id
    }

    package func automationEpisodes(_ ids: [String]) throws -> [AutomationEpisode] {
        var matches: [String: AutomationEpisode] = [:]
        for start in stride(from: 0, to: ids.count, by: 200) {
            let batch = ids[start..<min(start + 200, ids.count)]
            let requested = batch.map { _ in "(?)" }.joined(separator: ", ")
            let rows = try storage.read("""
                WITH requested(id) AS (VALUES \(requested))
                SELECT r.id, e.title, s.title, (SELECT max(x.position) FROM entry_index x WHERE x.episode_id = r.id),
                    st.starred, st.played_at IS NOT NULL
                FROM requested r LEFT JOIN episode e ON e.id = r.id LEFT JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = r.id
                WHERE e.id IS NOT NULL OR EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = r.id)
                """, batch.map(SQLValue.text), map: AutomationEpisode.init)
            for row in rows { matches[row.id] = row }
        }
        return ids.compactMap { matches[$0] }
    }

    package func automationPage(filter: ViewFilter, sort: ViewSort, viewLimit: Int64?, now: Int64, offset: Int, limit: Int)
        async throws -> AutomationPage {
        let count = ViewQuery.compile(filter: filter, sort: sort, limit: viewLimit, now: now, mode: .count)
        let page = ViewQuery.compile(filter: filter, sort: sort, limit: viewLimit, now: now, mode: .page(offset: offset, limit: limit))
        if let reader { return try await reader.page(count: count, rows: page) }
        return try storage.automationPage(count: count, rows: page)
    }

    package func automationPage(playlistID: String, offset: Int, limit: Int) async throws -> AutomationPage {
        let count = CompiledQuery(sql: "SELECT count(*) FROM entry_index WHERE playlist_id = ?", params: [.text(playlistID)])
        let page = CompiledQuery(sql: """
            SELECT x.episode_id, e.title, s.title, x.position, st.starred, st.played_at IS NOT NULL
            FROM entry_index x LEFT JOIN episode e ON e.id = x.episode_id LEFT JOIN subscription s ON s.id = e.subscription_id
            LEFT JOIN episode_state st ON st.episode_id = x.episode_id
            WHERE x.playlist_id = ? ORDER BY x.ordinal LIMIT ? OFFSET ?
            """, params: [.text(playlistID), .integer(Int64(limit)), .integer(Int64(offset))])
        if let reader { return try await reader.page(count: count, rows: page) }
        return try storage.automationPage(count: count, rows: page)
    }
}

extension CatalogueReader {
    fileprivate func page(count: CompiledQuery, rows: CompiledQuery) throws -> AutomationPage {
        try storage.automationPage(count: count, rows: rows)
    }

    fileprivate func views(offset: Int, limit: Int, now: Int64) throws -> (views: [View], counts: [Int], total: Int) {
        try storage.automationViews(offset: offset, limit: limit, now: now)
    }
}

extension SQLite {
    fileprivate func automationPage(count: CompiledQuery, rows: CompiledQuery) throws -> AutomationPage {
        try transaction(readOnly: true) {
            try cancellable {
                AutomationPage(episodes: try read(rows.sql, rows.params, map: AutomationEpisode.init), total: try resultCount(count))
            }
        }
    }

    fileprivate func automationViews(offset: Int, limit: Int, now: Int64) throws -> (views: [View], counts: [Int], total: Int) {
        try transaction(readOnly: true) {
            try cancellable {
                let views = try read("SELECT doc FROM view ORDER BY ordinal, rowid LIMIT ? OFFSET ?",
                                     [.integer(Int64(limit)), .integer(Int64(offset))]) {
                    try ProtocolJSON.decode(View.self, from: $0.text(0)!)
                }
                let counts = try views.map { view in
                    try resultCount(ViewQuery.compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now, mode: .count))
                }
                let total = try read("SELECT count(*) FROM view") { Int($0.int(0)!) }.first ?? 0
                return (views, counts, total)
            }
        }
    }

    private func resultCount(_ query: CompiledQuery) throws -> Int {
        try read(query.sql, query.params) { Int($0.int(0)!) }.first ?? 0
    }
}
