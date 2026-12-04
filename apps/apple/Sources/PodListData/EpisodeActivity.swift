import Foundation
import PodListDomain

extension EpisodeStore {
    /// The Playlist document owns event grouping and Rewind semantics. Resolve
    /// the visible titles against the same read transaction.
    package func timeline(playlistID: String, trashed: Bool, now: Int64)
        async throws -> EpisodeQueryResult<EpisodeTimeline> {
        try await tagged(0) { db in
            guard let playlist = try db.activityPlaylist(playlistID, trashed: trashed) else {
                return .init(events: [], titles: [:], firstPoint: nil, nextExpiry: nil)
            }
            let events = TimelinePresentation.events(playlist, now: now)
            let cutoff = now - TimelineRules.retentionMillis
            let stamps = [
                playlist.timeline.lazy.map(\.at).filter { $0 >= cutoff }.min(),
                playlist.history.lazy.map(\.finishedAt).filter { $0 >= cutoff }.min(),
                playlist.edits?.lazy.map(\.at).filter { $0 >= cutoff }.min()
            ].compactMap { $0 }
            let expiry = stamps.min().flatMap { stamp -> Int64? in
                let (value, overflow) = stamp.addingReportingOverflow(TimelineRules.retentionMillis + 1)
                return overflow ? nil : value
            }
            return .init(events: events, titles: try db.activityTitles(Set(events.map(\.episodeID))),
                         firstPoint: playlist.timeline.lazy.map(\.at).min(), nextExpiry: expiry)
        }
    }
}

package struct EpisodeTimeline: Sendable {
    package let events: [TimelineEvent]
    package let titles: [String: String]
    package let firstPoint: Int64?
    package let nextExpiry: Int64?
}

extension SQLite {
    func activityPlaylist(_ id: String, trashed: Bool) throws -> Playlist? {
        let sql = trashed
            ? "SELECT t.value -> '$.playlist' FROM setting, json_each(setting.value) t WHERE setting.key = 'trash' AND t.value ->> '$.playlist.id' = ?"
            : "SELECT doc FROM playlist WHERE id = ?"
        guard let doc = try read(sql, [.text(id)], map: { $0.text(0)! }).first else { return nil }
        return try ProtocolJSON.decode(Playlist.self, from: doc)
    }

    func activityTitles(_ ids: Set<String>) throws -> [String: String] {
        let rows = try read("""
            SELECT e.id, e.title FROM json_each(?) r JOIN episode e ON e.id = r.value
            """, [.text(try ProtocolJSON.encode(Array(ids)))]) { ($0.text(0)!, $0.text(1)!) }
        return Dictionary(uniqueKeysWithValues: rows)
    }
}
