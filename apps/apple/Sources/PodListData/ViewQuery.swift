import Foundation
import PodListDomain

public struct CompiledQuery: Sendable {
    public let sql: String
    public let params: [SQLValue]
}

public enum ViewQuery {
    public enum Mode: Sendable { case episodes, count, page(offset: Int, limit: Int) }

    package static let eligible = "(s.unsubscribed_at IS NULL OR COALESCE(st.starred, 0) = 1 OR \(inEntry))"
    static let foldedNotes = """
        CASE WHEN typeof(n.description_folded) = 'blob' THEN podlist_unpack_folded_notes(n.description_folded)
             WHEN n.search_pending = 1 AND n.description_folded = '' THEN podlist_fold(n.description)
             ELSE n.description_folded END
        """
    private static let inEntry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)"
    public static func compile(_ view: View, now: Int64, useSearchIndex: Bool = true) -> CompiledQuery {
        compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now, useSearchIndex: useSearchIndex)
    }
    public static func compile(filter: ViewFilter, sort: ViewSort, limit: Int64?, now: Int64, useSearchIndex: Bool = true,
                               mode: Mode = .episodes) -> CompiledQuery {
        var conditions = [eligible]
        var params: [SQLValue] = []
        switch filter.published {
        case let .lastDays(days): conditions.append("e.published >= ?"); params.append(.real(Double(now) - Double(days) * 86_400_000))
        case let .between(from, to):
            if let from { conditions.append("e.published >= ?"); params.append(.integer(from)) }
            if let to { conditions.append("e.published <= ?"); params.append(.integer(to)) }
        case nil: break
        }
        if let podcasts = filter.podcasts {
            let mode = podcasts.mode == .include ? "IN" : "NOT IN"
            conditions.append("e.subscription_id \(mode) (\(podcasts.subscriptionIds.map { _ in "?" }.joined(separator: ", ")))")
            params += podcasts.subscriptionIds.map(SQLValue.text)
        }
        if let text = filter.text {
            // SQLite compares bytes. Preserve distinctions Swift String equality may fold.
            var seen = Set<Data>()
            let words = Mentions.words(text).filter { seen.insert(Data($0.utf8)).inserted }
            if useSearchIndex {
                // A few necessary trigrams narrow the candidate set even for a long query.
                var indexed: [String] = []
                for word in words.lazy.filter({ $0.unicodeScalars.count >= 3 }).prefix(8) {
                    let trigram = String(word.unicodeScalars.prefix(3)).replacingOccurrences(of: "\"", with: "\"\"")
                    indexed.append("""
                    candidate.id IN (
                        SELECT n.episode_id FROM episode_search
                        JOIN episode_notes n ON n.search_id = episode_search.rowid WHERE episode_search MATCH ?
                        UNION ALL
                        SELECT ep.id FROM subscription_search
                        JOIN subscription sp ON sp.rowid = subscription_search.rowid
                        JOIN episode ep ON ep.subscription_id = sp.id WHERE subscription_search MATCH ?
                    )
                    """)
                    params += Array(repeating: .text("\"\(trigram)\""), count: 2)
                }
                if !indexed.isEmpty {
                    // Pending rows may have missing or stale tokens. The exact
                    // predicate below checks them using the current folded text.
                    conditions.append("""
                    e.id IN (
                        SELECT episode_id FROM episode_notes WHERE search_pending = 1
                        UNION ALL
                        SELECT candidate.id FROM episode candidate WHERE \(indexed.joined(separator: "\nAND "))
                    )
                    """)
                }
            }
            if !words.isEmpty {
                // Keep the exact test flat. There must be no word missing from all three fields.
                let values = words.map { _ in "(?)" }.joined(separator: ",")
                conditions.append("""
                NOT EXISTS (
                    SELECT 1 FROM (VALUES \(values)) AS terms
                    WHERE NOT (e.title_folded LIKE terms.column1 ESCAPE '\\' OR s.title_folded LIKE terms.column1 ESCAPE '\\'
                        OR EXISTS (SELECT 1 FROM episode_notes n WHERE n.episode_id = e.id
                                   AND (\(foldedNotes)) LIKE terms.column1 ESCAPE '\\'))
                )
                """)
                params += words.map { word in
                    let escaped = word.replacingOccurrences(of: "\\", with: "\\\\")
                        .replacingOccurrences(of: "%", with: "\\%").replacingOccurrences(of: "_", with: "\\_")
                    return .text("%\(escaped)%")
                }
            }
        }
        switch filter.played {
        case .unplayed: conditions.append("st.played_at IS NULL")
        case .played: conditions.append("st.played_at IS NOT NULL")
        case .inProgress: conditions.append("st.played_at IS NULL AND EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id AND x.position > 0)")
        case nil: break
        }
        if let starred = filter.starred {
            conditions.append(starred ? "st.starred = 1" : "COALESCE(st.starred, 0) = 0")
        }
        if filter.notInAnyPlaylist == true { conditions.append("NOT \(inEntry)") }
        if let duration = filter.minDuration { conditions.append("e.duration >= ?"); params.append(.real(duration)) }
        if let duration = filter.maxDuration { conditions.append("e.duration <= ?"); params.append(.real(duration)) }
        let order: String = switch sort {
        case .publishedAsc: "e.published ASC, e.id"
        case .publishedDesc: "e.published DESC, e.id"
        case .durationAsc: "e.duration ASC NULLS LAST, e.id"
        case .durationDesc: "e.duration DESC NULLS LAST, e.id"
        }
        let columns: String = switch mode {
        case .count: "1"
        case .page: """
            e.id, e.title, s.title,
            (SELECT max(x.position) FROM entry_index x WHERE x.episode_id = e.id),
            COALESCE(st.starred, 0), st.played_at IS NOT NULL
            """
        case .episodes: """
            e.id, e.subscription_id, e.title, e.published, e.duration, e.artwork_url,
            s.title AS podcast, s.artwork_url AS podcast_artwork_url, s.website_url AS podcast_website_url, s.feed_url,
            st.played_at, COALESCE(st.starred, 0) AS starred
            """
        }
        var sql = """
        SELECT \(columns)
        FROM episode e JOIN subscription s ON s.id = e.subscription_id
        LEFT JOIN episode_state st ON st.episode_id = e.id
        WHERE \(conditions.joined(separator: "\nAND "))
        """
        switch mode {
        case .count:
            if let limit { sql += "\nLIMIT ?"; params.append(.integer(limit)) }
            sql = "SELECT count(*) AS count FROM (\(sql))"
        case .episodes:
            sql += "\nORDER BY \(order)"
            if let limit { sql += "\nLIMIT ?"; params.append(.integer(limit)) }
        case let .page(offset, pageSize):
            sql += "\nORDER BY \(order) LIMIT ? OFFSET ?"
            let length = limit.flatMap { $0 >= 0 ? min(Int64(pageSize), max(0, $0 - Int64(offset))) : nil } ?? Int64(pageSize)
            params += [.integer(length), .integer(Int64(offset))]
        }
        return CompiledQuery(sql: sql, params: params)
    }
}
