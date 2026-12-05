import Foundation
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
                      legacySince: [String: Int64], now: Int64) async throws
        -> (batches: [DownloadPlanningRows], orphans: Set<String>) {
        let standalone = database.standalone
        return try await read { db in
            let rules = try db.read("""
                SELECT subscription_id, mode, keep_at_most, since FROM download_rule
                WHERE device_id = ? ORDER BY ordinal
                """, [.text(deviceID)]) {
                    DownloadRule(subscriptionId: $0.text(0)!, deviceId: deviceID,
                                 mode: DownloadMode(rawValue: $0.text(1)!)!, keepAtMost: $0.int(2), since: $0.int(3))
                }
            let bySubscription = Dictionary(uniqueKeysWithValues: rules.map { ($0.subscriptionId, $0) })
            var storedBySubscription: [String: [String]] = [:]
            var unknown = Set(storedIDs)
            let catalogueComplete = try standalone || db.read("""
                SELECT value FROM sync_meta WHERE key = 'initialCatalogueComplete'
                """, map: { $0.text(0) }).first == "true"
            let discardUnknown = catalogueComplete && subscriptions == nil
            for start in stride(from: 0, to: storedIDs.count, by: 200) {
                let batch = storedIDs[start..<min(start + 200, storedIDs.count)]
                let found = try db.read("""
                    SELECT subscription_id, id FROM episode WHERE id IN (\(batch.map { _ in "?" }.joined(separator: ",")))
                    """, batch.map(SQLValue.text)) { ($0.text(0)!, $0.text(1)!) }
                for (subscription, id) in found {
                    storedBySubscription[subscription, default: []].append(id)
                    unknown.remove(id)
                }
                if discardUnknown {
                    let protected = try db.read("""
                        SELECT episode_id FROM episode_state WHERE starred = 1
                            AND episode_id IN (\(batch.map { _ in "?" }.joined(separator: ",")))
                        """, batch.map(SQLValue.text)) { $0.text(0)! }
                    unknown.subtract(protected)
                }
            }
            // A local State operation may preserve the Star under another
            // canonically equivalent spelling. Check only unresolved alias-prone
            // IDs, using the Star index instead of scanning all Episode facts.
            if discardUnknown {
                var aliases = unknown.filter { !StateWriteScope.canMatchByBytes($0) }
                if !aliases.isEmpty {
                    try db.scan("SELECT episode_id FROM episode_state WHERE starred = 1", []) { row in
                        let id = row.text(0)!
                        if aliases.remove(id) != nil { unknown.remove(id) }
                    }
                }
            }
            let activeRules = rules.filter { $0.mode != .never }.map(\.subscriptionId)
            let scope = subscriptions ?? Set(activeRules).union(storedBySubscription.keys)
            let entryScopes = Set(activeRules).intersection(scope)
            let entries = try db.downloadEntries(in: entryScopes)
            let batches = try scope.sorted().map { subscription in
                try db.downloadRows(subscription: subscription, rule: bySubscription[subscription],
                                    storedIDs: storedBySubscription[subscription] ?? [],
                                    entries: entries[subscription] ?? [], since: legacySince[subscription] ?? now)
            }
            return (batches, discardUnknown ? unknown : [])
        }
    }
}

private extension SQLite {
    func downloadEntries(in subscriptions: Set<String>) throws -> [String: [(DownloadEpisode, String)]] {
        guard !subscriptions.isEmpty else { return [:] }
        let entries = try read("""
            SELECT e.subscription_id, e.id, e.published, st.starred, e.audio_url
            FROM (SELECT DISTINCT episode_id FROM entry_index) x
            CROSS JOIN episode e ON e.id = x.episode_id
            LEFT JOIN episode_state st ON st.episode_id = e.id
            WHERE st.played_at IS NULL AND e.subscription_id IN (SELECT value FROM json_each(?))
            """, [.text(try ProtocolJSON.encode(Array(subscriptions)))]) {
                (DownloadEpisode(id: $0.text(1)!, subscriptionId: $0.text(0)!, published: $0.int(2)!,
                                 entry: true, played: false, starred: $0.int(3) == 1), $0.text(4)!)
            }
        return Dictionary(grouping: entries) { $0.0.subscriptionId }
    }

    func downloadRows(subscription: String, rule: DownloadRule?, storedIDs: [String],
                      entries: [(DownloadEpisode, String)], since: Int64) throws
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
        var rows = Dictionary(uniqueKeysWithValues: entries.map { ($0.0.id, $0) })
        if let rule, rule.mode != .never {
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


extension LocalDatabase {
    package nonisolated func downloadScope(since revision: Int64?) async throws -> (revision: Int64, subscriptions: Set<String>?) {
        try await episodeStore.readMetadata { db in
            let latest = try db.libraryRevision()
            guard let revision,
                  case let .changes(_, changes) = self.publishedRevision.changes(since: revision, through: latest),
                  !changes.contains(where: \.requiresFullDownloadScope) else {
                return (latest, nil)
            }
            var subscriptions = Set<String>()
            var subscriptionRows = Set<Int64>()
            var episodeRows = Set<Int64>()
            var episodeIDs = Set<String>()
            for change in changes {
                subscriptions.formUnion(change.downloadSubscriptionIDs)
                subscriptionRows.formUnion(change.subscriptions)
                episodeRows.formUnion(change.insertedEpisodes)
                episodeRows.formUnion(change.updatedEpisodes)
                episodeIDs.formUnion(change.downloadEpisodeIDs)
            }
            func resolve(_ sql: String, values: [SQLValue]) throws -> Int {
                var count = 0
                for start in stride(from: 0, to: values.count, by: 200) {
                    let batch = values[start..<min(start + 200, values.count)]
                    let placeholders = batch.map { _ in "?" }.joined(separator: ",")
                    let matches = try db.read(sql + "(\(placeholders))", Array(batch)) { $0.text(0)! }
                    subscriptions.formUnion(matches)
                    count += matches.count
                }
                return count
            }
            _ = try resolve("SELECT id FROM subscription WHERE rowid IN ", values: subscriptionRows.map(SQLValue.integer))
            _ = try resolve("SELECT subscription_id FROM episode WHERE rowid IN ", values: episodeRows.map(SQLValue.integer))
            let resolved = try resolve("SELECT subscription_id FROM episode WHERE id IN ", values: episodeIDs.map(SQLValue.text))
            // A Star can protect a stored Episode whose catalogue row is gone.
            // Reconcile orphans when no Subscription can be resolved for an edit.
            return (latest, resolved == episodeIDs.count ? subscriptions : nil)
        }
    }
}
