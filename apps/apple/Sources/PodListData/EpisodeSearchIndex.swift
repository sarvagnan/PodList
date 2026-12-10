import Foundation
import PodListDomain

extension LocalDatabase {
    /// Pending rows stay visible to exact text queries throughout the rebuild.
    /// The caller yields between batches so catalogue and playback writes can run.
    @discardableResult
    package func indexPendingEpisodes(limit: Int64 = 32, maxBytes: Int = 2 * 1024 * 1024) throws -> Int {
        let interval = PerformanceSignposts.begin("EpisodeSearchIndexBatch")
        defer { PerformanceSignposts.end("EpisodeSearchIndexBatch", interval) }
        try Task.checkCancellation()
        let pendingIDs = try storage.read("""
            SELECT search_id
            FROM episode_notes
            WHERE search_pending = 1
            ORDER BY search_id
            LIMIT ?
            """, [.integer(min(256, max(1, limit)))]) { $0.int(0)! }
        guard !pendingIDs.isEmpty else { return 0 }
        let byteLimit = max(1, maxBytes)
        var wasCancelled = false
        let indexed: Int = try storage.transaction {
            var count = 0
            var processedBytes = 0
            for searchID in pendingIDs {
                if Task.isCancelled {
                    wasCancelled = true
                    break
                }
                guard let row = try storage.read("""
                    SELECT e.title_folded, n.description, n.description_folded
                    FROM episode_notes n
                    JOIN episode e ON e.id = n.episode_id
                    WHERE n.search_id = ? AND n.search_pending = 1
                    """, [.integer(searchID)], map: { row in
                        (titleFolded: row.text(0)!, description: row.text(1)!, existingFolded: row.value(2))
                    }).first else {
                    continue
                }
                let foldedPlain: String
                switch row.existingFolded {
                case .text(""):
                    foldedPlain = Mentions.fold(row.description)
                    let stored = SQLite.packFoldedNotes(description: row.description, folded: foldedPlain)
                    try storage.execute(
                        "UPDATE episode_notes SET description_folded = ?, search_pending = 0 WHERE search_id = ?",
                        [stored, .integer(searchID)]
                    )
                case let .text(existing):
                    foldedPlain = existing
                    try storage.execute(
                        "UPDATE episode_notes SET search_pending = 0 WHERE search_id = ?",
                        [.integer(searchID)]
                    )
                case let .blob(packed):
                    foldedPlain = try SQLite.unpackFoldedNotes(packed)
                    try storage.execute(
                        "UPDATE episode_notes SET search_pending = 0 WHERE search_id = ?",
                        [.integer(searchID)]
                    )
                default:
                    foldedPlain = Mentions.fold(row.description)
                    let stored = SQLite.packFoldedNotes(description: row.description, folded: foldedPlain)
                    try storage.execute(
                        "UPDATE episode_notes SET description_folded = ?, search_pending = 0 WHERE search_id = ?",
                        [stored, .integer(searchID)]
                    )
                }
                try storage.execute(
                    "INSERT OR REPLACE INTO episode_search (rowid, title_folded, description_folded) VALUES (?, ?, ?)",
                    [.integer(searchID), .text(row.titleFolded), .text(foldedPlain)]
                )
                count += 1
                processedBytes += row.titleFolded.utf8.count + row.description.utf8.count
                if processedBytes >= byteLimit {
                    break
                }
            }
            return count
        }
        if wasCancelled { throw CancellationError() }
        return indexed
    }
}
