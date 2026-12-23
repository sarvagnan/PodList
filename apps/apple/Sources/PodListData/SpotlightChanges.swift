import PodListDomain
import Foundation

package struct SpotlightChange: Sendable {
    package enum Kind: String, Sendable { case episode, podcast, playlist }
    package struct Record: Sendable {
        package let title: String
        package let podcast: String?
        package let published: Int64?
        package let author: String?
        package let entityID: String
    }

    package let sequence: Int64
    package let kind: Kind
    package let id: String
    package let record: Record?
}

extension LocalDatabase {
    package func spotlightChanges(limit: Int64 = 200) async throws -> [SpotlightChange] {
        if shared != nil { try SharedLibraryTables.queueSpotlight(storage) }
        return try await episodeStore.spotlightChanges(limit: limit)
    }

    package func spotlightCheckpoint() throws -> String? { try getMeta("spotlightCheckpoint") }

    package func requestSpotlightRepair() throws { try setMeta("spotlightRepair", "true") }

    package func spotlightRepairRequested() throws -> Bool { try getMeta("spotlightRepair") == "true" }

    /// Reset the cursor and checkpoint before clearing the system index. We can
    /// resume seeding once an empty Core Spotlight batch establishes a new checkpoint.
    package func prepareSpotlightRebuild() throws {
        try storage.transaction {
            try storage.execute("""
                DELETE FROM sync_meta WHERE key IN ('spotlightCheckpoint', 'spotlightRebuildAfter', 'spotlightRepair')
                """)
            try setMeta("spotlightRebuildKind", SpotlightChange.Kind.episode.rawValue)
        }
    }

    /// Walk physical rows so the transaction stays bounded even when few are eligible.
    /// One actor call owns each transaction. Playback can write between calls.
    @discardableResult
    package func seedSpotlightRebuildChunk(limit: Int64 = 200) throws -> Bool {
        try storage.transaction {
            guard let raw = try getMeta("spotlightRebuildKind"), let kind = SpotlightChange.Kind(rawValue: raw) else {
                return false
            }
            storage.suppressSpotlightWakeup = true
            defer { storage.suppressSpotlightWakeup = false }
            let after = try getMeta("spotlightRebuildAfter").flatMap(Int64.init)
            let table: String
            let source: String
            let eligible: String
            let next: SpotlightChange.Kind?
            switch kind {
            case .episode:
                table = "episode"
                source = """
                    SELECT 'episode', e.id FROM episode e JOIN subscription s ON s.id = e.subscription_id
                    LEFT JOIN episode_state st ON st.episode_id = e.id
                    """
                eligible = ViewQuery.eligible
                next = .podcast
            case .podcast:
                table = "subscription"
                source = "SELECT 'podcast', e.feed_url FROM subscription e"
                eligible = "e.unsubscribed_at IS NULL"
                next = .playlist
            case .playlist:
                table = "playlist"
                source = "SELECT 'playlist', e.id FROM playlist e"
                eligible = "1"
                next = nil
            }
            let predicate = after == nil ? "1" : "e.rowid > ?"
            let args = after.map { [SQLValue.integer($0)] } ?? []
            let size = min(200, max(1, limit))
            let rows = try storage.read("""
                SELECT e.rowid FROM \(table) e WHERE \(predicate) ORDER BY e.rowid LIMIT ?
                """, args + [.integer(size)]) { $0.int(0)! }
            if let last = rows.last {
                try storage.execute("""
                    INSERT OR IGNORE INTO spotlight_pending(kind, id)
                    \(source) WHERE (\(predicate)) AND e.rowid <= ? AND \(eligible)
                    """, args + [.integer(last)])
                if rows.count == Int(size) {
                    try setMeta("spotlightRebuildAfter", String(last))
                    return true
                }
            }

            try storage.execute("DELETE FROM sync_meta WHERE key IN ('spotlightRebuildKind', 'spotlightRebuildAfter')")
            if let next { try setMeta("spotlightRebuildKind", next.rawValue) }
            return next != nil
        }
    }

    package func requeueSpotlightItems(_ items: [(SpotlightChange.Kind, String)]) throws {
        try storage.transaction {
            for (kind, id) in items {
                try storage.execute("""
                    INSERT INTO spotlight_pending(kind, id) VALUES (?, ?)
                    ON CONFLICT(kind, id) DO UPDATE SET seq = excluded.seq
                    """, [.text(kind.rawValue), .text(id)])
            }
        }
    }

    package func commitSpotlightCheckpoint(_ checkpoint: String, through sequence: Int64?) throws {
        try storage.transaction {
            try setMeta("spotlightCheckpoint", checkpoint)
            if let sequence {
                // A write arriving during Core Spotlight indexing replaces the pending row
                // with a new sequence so that this acknowledgement cannot remove it.
                try storage.execute("DELETE FROM spotlight_pending WHERE seq <= ?", [.integer(sequence)])
            }
        }
    }
}

extension EpisodeStore {
    package func spotlightChanges(limit: Int64 = 200) async throws -> [SpotlightChange] {
        try await read { storage in
            let changes = try storage.read("SELECT seq, kind, id FROM spotlight_pending ORDER BY seq LIMIT ?", [.integer(limit)]) {
                ($0.int(0)!, SpotlightChange.Kind(rawValue: $0.text(1)!)!, $0.text(2)!)
            }
            return try changes.map { seq, kind, id in
                let record: SpotlightChange.Record?
                switch kind {
                case .episode:
                    record = try storage.read("""
                        SELECT e.title, s.title, e.published FROM episode e JOIN subscription s ON s.id = e.subscription_id
                        LEFT JOIN episode_state st ON st.episode_id = e.id WHERE e.id = ? AND \(ViewQuery.eligible)
                        """, [.text(id)]) {
                            .init(title: $0.text(0)!, podcast: $0.text(1), published: $0.int(2), author: nil, entityID: id)
                        }.first
                case .podcast:
                    record = try storage.read("""
                        SELECT s.id, s.title, s.author, (SELECT published FROM episode WHERE subscription_id = s.id
                            ORDER BY published DESC, id LIMIT 1)
                        FROM subscription s WHERE feed_url = ? AND unsubscribed_at IS NULL
                        """, [.text(id)]) {
                            .init(title: $0.text(1)!, podcast: $0.text(1), published: $0.int(3), author: $0.text(2), entityID: $0.text(0)!)
                        }.first
                case .playlist:
                    record = try storage.read("SELECT json_extract(doc, '$.name') FROM playlist WHERE id = ?", [.text(id)]) {
                        .init(title: $0.text(0)!, podcast: nil, published: nil, author: nil, entityID: id)
                    }.first
                }
                return SpotlightChange(sequence: seq, kind: kind, id: id, record: record)
            }
        }
    }

}
