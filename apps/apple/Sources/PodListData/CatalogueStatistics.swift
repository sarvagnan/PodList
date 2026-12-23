import Foundation
import PodListDomain
import Synchronization

/// SQLite caches planner statistics for the lifetime of a connection.
final class CatalogueStatisticsRevision: Sendable {
    private let revision = Atomic(0)

    var value: Int { revision.load(ordering: .acquiring) }
    func advance() { revision.wrappingAdd(1, ordering: .releasing) }
}

extension LocalDatabase {
    package func retryCatalogueStatisticsWhenIdle(_ isIdle: @escaping @Sendable () async -> Bool) async throws {
        _ = try await refreshCatalogueStatistics(reset: getMeta("catalogueReset"), whileIdle: isIdle)
    }

    /// Analyze one relevant index per writer turn. SQLite can still count all
    /// index pages with analysis_limit set, so each statement has its own deadline.
    func refreshCatalogueStatistics(reset: String?, now: Int64 = Int64(Date().timeIntervalSince1970),
                                    budgetMilliseconds: Int? = nil,
                                    whileIdle isIdle: (@Sendable () async -> Bool)? = nil) async throws -> Duration {
        // Rust analyzes its own file.
        guard shared == nil, !refreshingCatalogueStatistics, try getMeta("catalogueReset") == reset else { return .zero }
        let pending = try getMeta("catalogueStatisticsPending").map { try ProtocolJSON.decode(Set<String>.self, from: $0) } ?? []
        let success = try getMeta("lastCatalogueOptimize").flatMap(Int64.init)
        let lastDaily = try getMeta("lastCatalogueOptimizeDailyAttempt").flatMap(Int64.init) ?? success
        let dailyDue = isIdle == nil && lastDaily.map { now - $0 >= 86_400 } != false
        let attemptKey = isIdle == nil ? "lastCatalogueOptimizeAttempt" : "lastCatalogueOptimizeIdleAttempt"
        let lastAttempt = try getMeta(attemptKey).flatMap(Int64.init)
        let retryDue = !pending.isEmpty && lastAttempt.map { now - $0 >= 300 } != false
        guard dailyDue || retryDue else { return .zero }

        let indexes = try storage.read("""
            SELECT name FROM sqlite_schema WHERE type = 'index'
                AND tbl_name IN ('subscription', 'episode', 'episode_notes', 'episode_state', 'entry_index')
            ORDER BY CASE name WHEN 'sqlite_autoindex_subscription_1' THEN 0 WHEN 'episode_published' THEN 1 ELSE 2 END, name
            """) { $0.text(0)! }
        let selected = dailyDue ? indexes : indexes.filter(pending.contains)
        let budget = budgetMilliseconds ?? (isIdle != nil ? 500 : dailyDue ? 20 : 35)
        refreshingCatalogueStatistics = true
        var collected = false
        defer {
            refreshingCatalogueStatistics = false
            if collected { catalogueStatistics.advance() }
        }

        var retry = Set(selected)
        var attempted = false
        var writerTime = Duration.zero
        for index in selected {
            await Task.yield()
            if let isIdle, !(await isIdle()) || activeCataloguePasses > 0 || hasRecentPlaybackReport { break }
            if Task.isCancelled { break }
            // A reset can interleave between writer turns.
            guard try getMeta("catalogueReset") == reset else { return writerTime }
            if !attempted {
                try storage.transaction {
                    try setMeta(attemptKey, String(now))
                    if dailyDue {
                        try setMeta("lastCatalogueOptimizeDailyAttempt", String(now))
                        try setMeta("catalogueStatisticsPending", ProtocolJSON.encode(selected))
                    }
                }
                attempted = true
            }
            let start = ContinuousClock.now
            do {
                let identifier = index.replacingOccurrences(of: "\"", with: "\"\"")
                try storage.execute("ANALYZE \"\(identifier)\"", within: budget)
                collected = true
                retry.remove(index)
            } catch { /* The index stays queued. */ }
            writerTime += start.duration(to: .now)
        }
        guard attempted || selected.isEmpty, try getMeta("catalogueReset") == reset else { return writerTime }
        if retry.isEmpty {
            try storage.transaction {
                try storage.execute("DELETE FROM sync_meta WHERE key = 'catalogueStatisticsPending'")
                try setMeta("lastCatalogueOptimize", String(now))
            }
        } else {
            try setMeta("catalogueStatisticsPending", ProtocolJSON.encode(selected.filter(retry.contains)))
        }
        return writerTime
    }
}
