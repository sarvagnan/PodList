import PodListDomain

struct DownloadPlanningRows: Sendable {
    let subscriptionID: String
    let rule: DownloadRule?
    let episodes: [DownloadEpisode]
    let storedIDs: Set<String>
    let audioURLs: [String: String]
}

extension EpisodeStore {
    func downloadRows(deviceID: String, storedIDs: [String], subscriptions: Set<String>?,
                      legacySince: [String: Int64], now: Int64) async throws -> [DownloadPlanningRows] {
        try await read { db in
            let rules = try db.read("""
                SELECT subscription_id, mode, keep_at_most, since FROM download_rule
                WHERE device_id = ? ORDER BY ordinal
                """, [.text(deviceID)]) {
                    DownloadRule(subscriptionId: $0.text(0)!, deviceId: deviceID,
                                 mode: DownloadMode(rawValue: $0.text(1)!)!, keepAtMost: $0.int(2), since: $0.int(3))
                }
            let bySubscription = Dictionary(uniqueKeysWithValues: rules.map { ($0.subscriptionId, $0) })
            var storedBySubscription: [String: [String]] = [:]
            for start in stride(from: 0, to: storedIDs.count, by: 200) {
                let batch = storedIDs[start..<min(start + 200, storedIDs.count)]
                let found = try db.read("""
                    SELECT subscription_id, id FROM episode WHERE id IN (\(batch.map { _ in "?" }.joined(separator: ",")))
                    """, batch.map(SQLValue.text)) { ($0.text(0)!, $0.text(1)!) }
                for (subscription, id) in found { storedBySubscription[subscription, default: []].append(id) }
            }
            let activeRules = rules.filter { $0.mode != .never }.map(\.subscriptionId)
            let scope = subscriptions ?? Set(activeRules).union(storedBySubscription.keys)
            return try scope.sorted().map { subscription in
                try db.downloadRows(subscription: subscription, rule: bySubscription[subscription],
                                    storedIDs: storedBySubscription[subscription] ?? [],
                                    since: legacySince[subscription] ?? now)
            }
        }
    }
}

private extension SQLite {
    func downloadRows(subscription: String, rule: DownloadRule?, storedIDs: [String], since: Int64) throws
        -> DownloadPlanningRows {
        let entry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)"
        let details = """
            SELECT e.id, e.published, \(entry), st.played_at IS NOT NULL, st.starred, e.audio_url
            FROM episode e LEFT JOIN episode_state st ON st.episode_id = e.id
            """
        let decode: (SQLiteColumns) -> (DownloadEpisode, String) = {
            (DownloadEpisode(id: $0.text(0)!, subscriptionId: subscription, published: $0.int(1)!,
                             entry: $0.int(2) == 1, played: $0.int(3) == 1, starred: $0.int(4) == 1), $0.text(5)!)
        }
        var rows: [String: (DownloadEpisode, String)] = [:]
        if let rule, rule.mode != .never {
            let entries = try read("""
                \(details)
                JOIN (SELECT DISTINCT episode_id FROM entry_index) x ON x.episode_id = e.id
                WHERE e.subscription_id = ? AND st.played_at IS NULL
                """, [.text(subscription)], map: decode)
            for row in entries { rows[row.0.id] = row }
            if rule.mode == .allNew {
                let fresh = try read("""
                    \(details)
                    WHERE e.subscription_id = ? AND e.published >= ? AND st.played_at IS NULL AND NOT \(entry)
                    ORDER BY e.published DESC, e.id LIMIT ?
                    """, [.text(subscription), .integer(rule.since ?? since), .integer(rule.keepAtMost ?? -1)], map: decode)
                for row in fresh { rows[row.0.id] = row }
            }
        }
        // Stored Episodes that fell outside the candidate query still carry a Star.
        for start in stride(from: 0, to: storedIDs.count, by: 200) {
            let batch = storedIDs[start..<min(start + 200, storedIDs.count)]
            let missing = batch.filter { rows[$0] == nil }
            guard !missing.isEmpty else { continue }
            let stored = try read("""
                \(details)
                WHERE e.subscription_id = ? AND e.id IN (\(missing.map { _ in "?" }.joined(separator: ",")))
                """, [.text(subscription)] + missing.map(SQLValue.text), map: decode)
            for row in stored { rows[row.0.id] = row }
        }
        let ordered = rows.values.sorted {
            if $0.0.published != $1.0.published { return $0.0.published > $1.0.published }
            return $0.0.id.utf8.lexicographicallyPrecedes($1.0.id.utf8)
        }
        return DownloadPlanningRows(subscriptionID: subscription, rule: rule, episodes: ordered.map(\.0),
                                    storedIDs: Set(storedIDs), audioURLs: rows.mapValues(\.1))
    }
}
