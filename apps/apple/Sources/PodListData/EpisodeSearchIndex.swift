extension LocalDatabase {
    /// Pending rows stay visible to exact text queries throughout the rebuild.
    /// The caller yields between batches so catalogue and playback writes can run.
    @discardableResult
    package func indexPendingEpisodes(limit: Int64 = 32) throws -> Int {
        let interval = PerformanceSignposts.begin("EpisodeSearchIndexBatch")
        defer { PerformanceSignposts.end("EpisodeSearchIndexBatch", interval) }
        try Task.checkCancellation()
        return try storage.transaction {
            let ids = try storage.read("""
                SELECT search_id FROM episode_notes WHERE search_pending = 1 ORDER BY search_id LIMIT ?
                """, [.integer(min(32, max(1, limit)))]) { $0.int(0)! }
            guard !ids.isEmpty else { return 0 }
            let placeholders = ids.map { _ in "?" }.joined(separator: ",")
            let params = ids.map(SQLValue.integer)
            try storage.execute("""
                UPDATE episode_notes
                SET description_folded = CASE WHEN description_folded = '' THEN podlist_store_folded_notes(description) ELSE description_folded END,
                    search_pending = 0
                WHERE search_id IN (\(placeholders))
                """, params)
            try storage.execute("""
                INSERT OR REPLACE INTO episode_search (rowid, title_folded, description_folded)
                SELECT n.search_id, e.title_folded, \(ViewQuery.foldedNotes) FROM episode_notes n
                JOIN episode e ON e.id = n.episode_id
                WHERE n.search_id IN (\(placeholders)) ORDER BY n.search_id
                """, params)
            return ids.count
        }
    }
}
