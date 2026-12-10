import Foundation
import PodListDomain

extension LocalDatabase {
    /// Pending rows stay visible to exact text queries throughout the rebuild.
    /// The caller yields between batches so catalogue and playback writes can run.
    @discardableResult
    package func indexPendingEpisodes(limit: Int64 = 32) throws -> Int {
        let interval = PerformanceSignposts.begin("EpisodeSearchIndexBatch")
        defer { PerformanceSignposts.end("EpisodeSearchIndexBatch", interval) }
        try Task.checkCancellation()
        struct PendingRow {
            let searchID: Int64
            let titleFolded: String
            let description: String
            let existingFolded: SQLValue
        }
        return try storage.transaction {
            let rows = try storage.read("""
                SELECT n.search_id, e.title_folded, n.description, n.description_folded
                FROM episode_notes n
                JOIN episode e ON e.id = n.episode_id
                WHERE n.search_pending = 1
                ORDER BY n.search_id
                LIMIT ?
                """, [.integer(min(512, max(1, limit)))]) { row in
                    PendingRow(
                        searchID: row.int(0)!,
                        titleFolded: row.text(1)!,
                        description: row.text(2)!,
                        existingFolded: row.value(3)
                    )
                }
            guard !rows.isEmpty else { return 0 }
            for row in rows {
                let foldedPlain: String
                switch row.existingFolded {
                case .text(""):
                    foldedPlain = Mentions.fold(row.description)
                    let stored = SQLite.packFoldedNotes(description: row.description, folded: foldedPlain)
                    try storage.execute(
                        "UPDATE episode_notes SET description_folded = ?, search_pending = 0 WHERE search_id = ?",
                        [stored, .integer(row.searchID)]
                    )
                case let .text(existing):
                    foldedPlain = existing
                    try storage.execute(
                        "UPDATE episode_notes SET search_pending = 0 WHERE search_id = ?",
                        [.integer(row.searchID)]
                    )
                case let .blob(packed):
                    foldedPlain = try SQLite.unpackFoldedNotes(packed)
                    try storage.execute(
                        "UPDATE episode_notes SET search_pending = 0 WHERE search_id = ?",
                        [.integer(row.searchID)]
                    )
                default:
                    foldedPlain = Mentions.fold(row.description)
                    let stored = SQLite.packFoldedNotes(description: row.description, folded: foldedPlain)
                    try storage.execute(
                        "UPDATE episode_notes SET description_folded = ?, search_pending = 0 WHERE search_id = ?",
                        [stored, .integer(row.searchID)]
                    )
                }
                try storage.execute(
                    "INSERT OR REPLACE INTO episode_search (rowid, title_folded, description_folded) VALUES (?, ?, ?)",
                    [.integer(row.searchID), .text(row.titleFolded), .text(foldedPlain)]
                )
            }
            return rows.count
        }
    }
}
