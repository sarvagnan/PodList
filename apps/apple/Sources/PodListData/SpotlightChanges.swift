import PodListDomain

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
    package func spotlightCheckpoint() throws -> String? { try getMeta("spotlightCheckpoint") }

    /// Seed a bounded reader after the system index is replaced. Repeated seeding is safe.
    package func prepareSpotlightRebuild() throws {
        try storage.transaction {
            try storage.execute("DELETE FROM sync_meta WHERE key = 'spotlightCheckpoint'")
            try storage.execute("""
                INSERT OR IGNORE INTO spotlight_pending(kind, id)
                SELECT 'episode', e.id FROM episode e JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id WHERE \(ViewQuery.eligible)
                """)
            try storage.execute("""
                INSERT OR IGNORE INTO spotlight_pending(kind, id) SELECT 'podcast', feed_url
                FROM subscription WHERE unsubscribed_at IS NULL
                """)
            try storage.execute("INSERT OR IGNORE INTO spotlight_pending(kind, id) SELECT 'playlist', id FROM playlist")
        }
    }

    package func spotlightChanges(limit: Int64 = 200) throws -> [SpotlightChange] {
        try storage.transaction(readOnly: true) {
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
