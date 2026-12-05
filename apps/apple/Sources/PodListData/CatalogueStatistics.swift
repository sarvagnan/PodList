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
    /// Analyze one relevant index per writer turn. SQLite can still count all
    /// index pages with analysis_limit set, so each statement has its own deadline.
    func refreshCatalogueStatistics(reset: String?, now: Int64 = Int64(Date().timeIntervalSince1970),
                                    budgetMilliseconds: Int? = nil) async throws -> Duration {
        guard !refreshingCatalogueStatistics, try getMeta("catalogueReset") == reset else { return .zero }
        if let previous = try getMeta("lastCatalogueOptimize").flatMap(Int64.init), now - previous < 86_400 { return .zero }
        let savedPending = try getMeta("catalogueStatisticsPending")
        if savedPending != nil, let attempt = try getMeta("lastCatalogueOptimizeAttempt").flatMap(Int64.init),
           now - attempt < 300 { return .zero }

        let indexes = try storage.read("""
            SELECT name FROM sqlite_schema WHERE type = 'index'
                AND tbl_name IN ('subscription', 'episode', 'episode_notes', 'episode_state', 'entry_index')
            ORDER BY CASE name WHEN 'sqlite_autoindex_subscription_1' THEN 0 WHEN 'episode_published' THEN 1 ELSE 2 END, name
            """) { $0.text(0)! }
        let pending = try savedPending.map { try ProtocolJSON.decode([String].self, from: $0) }
        let selected = pending.map { pending in indexes.filter(Set(pending).contains) } ?? indexes
        let budget = budgetMilliseconds ?? (pending == nil ? 20 : 35)
        try setMeta("lastCatalogueOptimizeAttempt", String(now))
        refreshingCatalogueStatistics = true
        var collected = false
        defer {
            refreshingCatalogueStatistics = false
            if collected { catalogueStatistics.advance() }
        }

        var retry: [String] = []
        var writerTime = Duration.zero
        for index in selected {
            await Task.yield()
            // A reset can interleave between statements. Its successor owns statistics work.
            try Task.checkCancellation()
            guard try getMeta("catalogueReset") == reset else { return writerTime }
            let start = ContinuousClock.now
            do {
                let identifier = index.replacingOccurrences(of: "\"", with: "\"\"")
                try storage.execute("ANALYZE \"\(identifier)\"", within: budget)
                collected = true
            } catch {
                retry.append(index)
            }
            writerTime += start.duration(to: .now)
        }
        if retry.isEmpty {
            try storage.transaction {
                try storage.execute("DELETE FROM sync_meta WHERE key = 'catalogueStatisticsPending'")
                try setMeta("lastCatalogueOptimize", String(now))
            }
        } else {
            try setMeta("catalogueStatisticsPending", ProtocolJSON.encode(retry))
        }
        return writerTime
    }
}
