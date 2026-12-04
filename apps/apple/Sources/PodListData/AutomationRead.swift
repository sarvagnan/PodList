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
    package func activePlaylistID() throws -> String {
        guard let id = try storage.read("SELECT json_extract(value, '$') FROM setting WHERE key = 'activePlaylistId'",
                                        map: { $0.text(0)! }).first else {
            throw DatabaseFailure(description: "State has not been initialized")
        }
        return id
    }

}

extension EpisodeStore {
    package func automationViewList(offset: Int, limit: Int, now: Int64) async throws
        -> (views: [View], counts: [Int], total: Int) {
        try await read { db in
            let views = try db.read("SELECT doc FROM view ORDER BY ordinal, rowid LIMIT ? OFFSET ?",
                                    [.integer(Int64(limit)), .integer(Int64(offset))]) {
                try ProtocolJSON.decode(View.self, from: $0.text(0)!)
            }
            try db.advanceEpisodeCounts(history: database.publishedRevision)
            let counts = try views.map { try db.episodeCounts.count(.init($0), now: now, in: db) }
            let total = try db.read("SELECT count(*) FROM view") { Int($0.int(0)!) }.first!
            return (views, counts, total)
        }
    }

    package func automationPlaylistList(offset: Int, limit: Int) async throws -> (playlists: [AutomationPlaylist], total: Int) {
        try await read { db in
            let playlists = try db.read("""
                SELECT p.id, json_extract(p.doc, '$.name'), json_array_length(p.doc, '$.entries'), p.id = json_extract(s.value, '$')
                FROM playlist p JOIN setting s ON s.key = 'activePlaylistId'
                ORDER BY p.ordinal, p.rowid LIMIT ? OFFSET ?
                """, [.integer(Int64(limit)), .integer(Int64(offset))]) {
                    AutomationPlaylist(id: $0.text(0)!, name: $0.text(1)!, count: $0.int(2)!, active: $0.int(3) == 1)
                }
            let total = try db.read("SELECT count(*) FROM playlist") { Int($0.int(0)!) }.first!
            return (playlists, total)
        }
    }

    package func automationPlaylistName(_ id: String) async throws -> String? {
        try await read {
            try $0.read("SELECT json_extract(doc, '$.name') FROM playlist WHERE id = ?", [.text(id)]) { $0.text(0)! }.first
        }
    }

    package func automationPlaylistContains(_ id: String, episodeID: String) async throws -> Bool {
        try await read {
            try !$0.read("SELECT 1 FROM entry_index WHERE playlist_id = ? AND episode_id = ?",
                         [.text(id), .text(episodeID)]) { _ in true }.isEmpty
        }
    }

    package func automationEpisodes(_ ids: [String]) async throws -> [AutomationEpisode] {
        try await read { try $0.automationEpisodes(ids) }
    }

    package func automationPage(filter: ViewFilter, sort: ViewSort, viewLimit: Int64?, now: Int64, offset: Int, limit: Int)
        async throws -> AutomationPage {
        try await read { db in
            let view = View(id: "", name: "", filter: filter, sort: sort, limit: viewLimit)
            return try db.automationPage(view: view, now: now, offset: offset, limit: limit, history: database.publishedRevision)
        }
    }

    package func automationPage(viewID: String, now: Int64, offset: Int, limit: Int) async throws -> AutomationPage? {
        try await read { db in
            guard let view = try db.read("SELECT doc FROM view WHERE id = ?", [.text(viewID)], map: {
                try ProtocolJSON.decode(View.self, from: $0.text(0)!)
            }).first else { return nil }
            return try db.automationPage(view: view, now: now, offset: offset, limit: limit, history: database.publishedRevision)
        }
    }

    package func automationPage(playlistID: String, offset: Int, limit: Int) async throws -> AutomationPage {
        try await read { db in
            let rows = try db.read("""
                SELECT x.episode_id, e.title, s.title, x.position, st.starred, st.played_at IS NOT NULL
                FROM entry_index x LEFT JOIN episode e ON e.id = x.episode_id LEFT JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = x.episode_id
                WHERE x.playlist_id = ? ORDER BY x.ordinal LIMIT ? OFFSET ?
                """, [.text(playlistID), .integer(Int64(limit)), .integer(Int64(offset))], map: AutomationEpisode.init)
            try db.advanceEpisodeCounts(history: database.publishedRevision)
            return try AutomationPage(episodes: rows, total: db.episodeCounts.count(.playlist(playlistID), now: 0, in: db))
        }
    }
}

private extension SQLite {
    func automationPage(view: View, now: Int64, offset: Int, limit: Int, history: PublishedLibraryRevision) throws -> AutomationPage {
        let page = ViewQuery.compile(view, now: now, mode: .page(offset: offset, limit: limit))
        let rows = try read(page.sql, page.params, map: AutomationEpisode.init)
        try advanceEpisodeCounts(history: history)
        return try AutomationPage(episodes: rows, total: episodeCounts.count(.init(view), now: now, in: self))
    }

    func automationEpisodes(_ ids: [String]) throws -> [AutomationEpisode] {
        var matches: [String: AutomationEpisode] = [:]
        for start in stride(from: 0, to: ids.count, by: 200) {
            let batch = ids[start..<min(start + 200, ids.count)]
            let requested = batch.map { _ in "(?)" }.joined(separator: ", ")
            let rows = try read("""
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

}
