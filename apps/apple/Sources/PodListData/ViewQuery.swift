import Foundation
import PodListDomain

public struct CompiledQuery: Sendable {
    public let sql: String
    public let params: [SQLValue]
}

public enum ViewQuery {
    public enum Mode: Sendable { case episodes, ids, count, page(offset: Int, limit: Int) }

    package static let eligible = "(s.unsubscribed_at IS NULL OR COALESCE(st.starred, 0) = 1 OR \(inEntry))"
    static let foldedNotes = """
        CASE WHEN typeof(n.description_folded) = 'blob' THEN podlist_unpack_folded_notes(n.description_folded)
             WHEN n.search_pending = 1 AND n.description_folded = '' THEN podlist_fold(n.description)
             ELSE n.description_folded END
        """
    private static let inEntry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id)"
    static let progressIDs = "SELECT episode_id FROM entry_index INDEXED BY entry_in_progress WHERE position > 0"

    public static func compile(_ view: View, now: Int64, useSearchIndex: Bool = true, mode: Mode = .episodes) -> CompiledQuery {
        compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now, useSearchIndex: useSearchIndex, mode: mode)
    }
    public static func compile(filter: ViewFilter, sort: ViewSort, limit: Int64?, now: Int64, useSearchIndex: Bool = true,
                               mode: Mode = .episodes) -> CompiledQuery {
        compile(filter: filter, sort: sort, limit: limit, now: now, useSearchIndex: useSearchIndex, mode: mode, edits: nil)
    }

    static func compile(filter: ViewFilter, sort: ViewSort, limit: Int64?, now: Int64, useSearchIndex: Bool = true,
                        mode: Mode, edits: String?, includingEarliestPublished: Bool = false, sparseProgress: Bool = true) -> CompiledQuery {
        let played = edits == nil ? "st.played_at IS NOT NULL" : "COALESCE(local.played, st.played_at IS NOT NULL)"
        let starred = edits == nil ? "COALESCE(st.starred, 0)" : "COALESCE(local.starred, st.starred, 0)"
        let entryCondition = edits == nil ? "" : """
            AND (COALESCE(local.played, 0) = 0 OR NOT EXISTS (
                SELECT 1 FROM playlist p WHERE p.id = x.playlist_id AND json_extract(p.doc, '$.clearOnPlayed') = 1))
            """
        let inEntry = "EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id \(entryCondition))"
        var conditions = ["(s.unsubscribed_at IS NULL OR \(starred) = 1 OR \(inEntry))"]
        var params: [SQLValue] = edits.map { [.text($0)] } ?? []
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
            let search = searchPredicate(text, useSearchIndex: useSearchIndex)
            conditions.append(search.sql)
            params += search.params
        }
        switch filter.played {
        case .unplayed: conditions.append("NOT (\(played))")
        case .played: conditions.append(played)
        case .inProgress:
            // Pending edits can clear Entries but cannot add progress. IN gives SQLite
            // a small set of Episode IDs to visit once even across overlapping Playlists.
            if edits != nil && sparseProgress {
                conditions.append("e.id IN (\(progressIDs))")
            }
            conditions.append("NOT (\(played)) AND EXISTS (SELECT 1 FROM entry_index x WHERE x.episode_id = e.id AND x.position > 0 \(entryCondition))")
        case nil: break
        }
        if let required = filter.starred {
            conditions.append(edits == nil && required ? "st.starred = 1" : "\(starred) = \(required ? 1 : 0)")
        }
        if filter.notInAnyPlaylist == true { conditions.append("NOT \(inEntry)") }
        if let duration = filter.minDuration { conditions.append("e.duration >= ?"); params.append(.real(duration)) }
        if let duration = filter.maxDuration { conditions.append("e.duration <= ?"); params.append(.real(duration)) }
        let order = ordering(sort)
        let source: String
        if edits != nil {
            // Start with stored stars and local additions. UNION avoids repeating an
            // already starred Episode. The overlaid predicate still removes unstars.
            let episodes = filter.starred == true ? """
                (SELECT episode_id FROM episode_state INDEXED BY episode_starred WHERE starred = 1
                 UNION SELECT id FROM local WHERE starred = 1) candidates
                CROSS JOIN episode e ON e.id = candidates.episode_id
                """ : "episode e"
            source = """
                \(episodes) JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id
                LEFT JOIN local ON local.id = e.id
                """
        } else if filter.starred == true {
            source = "episode_state st INDEXED BY episode_starred CROSS JOIN episode e ON e.id = st.episode_id JOIN subscription s ON s.id = e.subscription_id"
        } else if filter.played == .played {
            source = "episode_state st INDEXED BY episode_played CROSS JOIN episode e ON e.id = st.episode_id JOIN subscription s ON s.id = e.subscription_id"
        } else if filter.played == .inProgress {
            source = """
                (SELECT DISTINCT episode_id FROM entry_index INDEXED BY entry_in_progress WHERE position > 0) progress
                CROSS JOIN episode e ON e.id = progress.episode_id JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id
                """
        } else if case .ids = mode, filter.podcasts == nil {
            // Broad ordered lists start at the Episode or its Search candidates.
            // A small Subscription estimate must not introduce an outer scan.
            source = "episode e CROSS JOIN subscription s ON s.id = e.subscription_id LEFT JOIN episode_state st ON st.episode_id = e.id"
        } else {
            source = "episode e JOIN subscription s ON s.id = e.subscription_id LEFT JOIN episode_state st ON st.episode_id = e.id"
        }
        let columns: String = switch mode {
        case .count: includingEarliestPublished ? "e.published" : "1"
        case .ids: "e.rowid AS row_id"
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
        FROM \(source)
        WHERE \(conditions.joined(separator: "\nAND "))
        """
        switch mode {
        case .count:
            if let limit {
                // The oldest row among the newest limited results is the
                // first expiry that can reduce a clamped relative-date count.
                if includingEarliestPublished, limit > 0 { sql += "\nORDER BY e.published DESC" }
                sql += "\nLIMIT ?"; params.append(.integer(limit))
            }
            let expiry = includingEarliestPublished ? ", min(published)" : ""
            sql = "SELECT count(*) AS count\(expiry) FROM (\(sql))"
        case .episodes, .ids:
            sql += "\nORDER BY \(order)"
            if let limit { sql += "\nLIMIT ?"; params.append(.integer(limit)) }
        case let .page(offset, pageSize):
            sql += "\nORDER BY \(order) LIMIT ? OFFSET ?"
            let length = limit.flatMap { $0 >= 0 ? min(Int64(pageSize), max(0, $0 - Int64(offset))) : nil } ?? Int64(pageSize)
            params += [.integer(length), .integer(Int64(offset))]
        }
        if edits != nil {
            sql = """
                WITH local AS MATERIALIZED (
                    SELECT key AS id, json_extract(value, '$.played') AS played,
                           json_extract(value, '$.starred') AS starred FROM json_each(?)
                )
                \(sql)
                """
        }
        return CompiledQuery(sql: sql, params: params)
    }

    static func ordering(_ sort: ViewSort) -> String {
        switch sort {
        case .publishedAsc: "e.published ASC, e.id"
        case .publishedDesc: "e.published DESC, e.id"
        case .durationAsc: "e.duration ASC NULLS LAST, e.id"
        case .durationDesc: "e.duration DESC NULLS LAST, e.id"
        }
    }

    /// Every Episode that waits for the index. A Library that Rust has keeps them in a table of their own.
    static let pendingSearch = "SELECT ep.rowid FROM episode_notes n CROSS JOIN episode ep ON ep.id = n.episode_id WHERE n.search_pending = 1"

    /// Episodes that the index has for a trigram. The index of a Library that Rust has knows them by row.
    static let notesMatches = """
        SELECT ep.rowid AS row_id FROM episode_search CROSS JOIN episode_notes n ON n.search_id = episode_search.rowid
        CROSS JOIN episode ep ON ep.id = n.episode_id WHERE episode_search MATCH ?
        """

    /// Whether the notes of `e` have a word. Rust keeps them in the Episode's own row.
    static let notesHaveTerm = """
        EXISTS (SELECT 1 FROM episode_notes n WHERE n.episode_id = e.id AND (\(foldedNotes)) LIKE terms.column1 ESCAPE '\\')
        """

    static func searchPredicate(_ text: String, useSearchIndex: Bool = true, placeholders: Bool = false) -> CompiledQuery {
        var conditions: [String] = []
        var params: [SQLValue] = []
        let words = searchWords(text)
        if useSearchIndex {
            // A few necessary trigrams narrow the candidate set even for a long query.
            let trigrams = searchTrigrams(words)
            let indexed = trigrams.map { _ in
                """
                SELECT row_id FROM (
                    \(notesMatches)
                    UNION ALL
                    SELECT ep.rowid FROM subscription_search
                    CROSS JOIN subscription sp ON sp.rowid = subscription_search.rowid
                    CROSS JOIN episode ep ON ep.subscription_id = sp.id WHERE subscription_search MATCH ?
                )
                """
            }
            params += trigrams.flatMap { [$0, $0] }
            if !indexed.isEmpty {
                // Pending rows may have missing or stale tokens. The exact
                // predicate below checks them using the current folded text.
                // Keep the intermediate candidate B-trees on integer rowids.
                conditions.append("""
                (\(placeholders ? "e.rowid IS NULL OR " : "")e.rowid IN (
                    \(pendingSearch)
                    UNION ALL
                    SELECT row_id FROM (\(indexed.joined(separator: "\nINTERSECT ")))
                ))
                """)
            }
        }
        if !words.isEmpty {
            // Keep the exact test flat. There must be no word missing from all three fields.
            let fallbackTitle = placeholders ? "'episode details pending sync'" : "''"
            let fallbackPodcast = placeholders ? "'podcast details pending sync'" : "''"
            let values = words.map { _ in "(?)" }.joined(separator: ",")
            conditions.append("""
            NOT EXISTS (
                SELECT 1 FROM (VALUES \(values)) AS terms
                WHERE NOT (COALESCE(e.title_folded, \(fallbackTitle)) LIKE terms.column1 ESCAPE '\\' OR COALESCE(s.title_folded, \(fallbackPodcast)) LIKE terms.column1 ESCAPE '\\'
                    OR \(notesHaveTerm))
            )
            """)
            params += words.map { word in
                let escaped = word.replacingOccurrences(of: "\\", with: "\\\\")
                    .replacingOccurrences(of: "%", with: "\\%").replacingOccurrences(of: "_", with: "\\_")
                return .text("%\(escaped)%")
            }
        }
        return CompiledQuery(sql: conditions.isEmpty ? "1" : conditions.joined(separator: "\nAND "), params: params)
    }

    /// Playlist entry search and Podcast page search historically match whole
    /// Swift grapheme clusters in their folded fields.
    static func destinationSearch(_ text: String, includePodcast: Bool) -> CompiledQuery {
        let words = Mentions.words(text)
        guard !words.isEmpty else { return .init(sql: "1", params: []) }
        let fields = ["podlist_contains(COALESCE(e.title_folded, 'episode details pending sync'), terms.column1)",
                      "EXISTS (SELECT 1 FROM episode_notes n WHERE n.episode_id = e.id AND podlist_contains((\(foldedNotes)), terms.column1))"]
        let podcast = includePodcast ? ["podlist_contains(COALESCE(s.title_folded, 'podcast details pending sync'), terms.column1)"] : []
        let bindings = words.map { _ in "(?)" }.joined(separator: ",")
        return .init(sql: """
            NOT EXISTS (
                SELECT 1 FROM (VALUES \(bindings)) terms WHERE NOT (\((fields + podcast).joined(separator: " OR ")))
            )
            """, params: words.map(SQLValue.text))
    }

    private static func searchWords(_ text: String) -> [String] {
        // SQLite compares bytes. Preserve distinctions Swift String equality may fold.
        var seen = Set<Data>()
        return Mentions.words(text).filter { seen.insert(Data($0.utf8)).inserted }
    }

    private static func searchTrigrams(_ words: [String]) -> [SQLValue] {
        words.lazy.filter { $0.unicodeScalars.count >= 3 }.prefix(8).map { word in
            let trigram = String(word.unicodeScalars.prefix(3)).replacingOccurrences(of: "\"", with: "\"\"")
            return .text("\"\(trigram)\"")
        }
    }

    /// For dense queries, verify only the first screen of exact matches in a
    /// bounded prefix of publication order. A sparse query uses the full FTS
    /// candidate set to find matches earlier in the catalogue.
    static func searchScreen(_ text: String, size: Int) -> CompiledQuery {
        let exact = searchPredicate(text, useSearchIndex: false)
        let trigrams = searchTrigrams(searchWords(text))
        let checks = trigrams.map { _ in
            """
            (EXISTS (SELECT 1 FROM episode_search WHERE episode_search.rowid = m.search_id AND episode_search MATCH ?)
             OR EXISTS (SELECT 1 FROM subscription_search WHERE subscription_search.rowid = m.podcast_rowid
                        AND subscription_search MATCH ?))
            """
        }
        let candidates = checks.isEmpty ? "1" : "m.search_pending = 1 OR (\(checks.joined(separator: " AND ")))"
        return .init(sql: """
            WITH recent AS MATERIALIZED (
                SELECT rowid FROM episode ORDER BY published DESC, id LIMIT ?
            ), matched AS MATERIALIZED (
                SELECT e.rowid, e.id, e.published, s.rowid AS podcast_rowid, n.search_id, n.search_pending
                FROM recent r JOIN episode e ON e.rowid = r.rowid JOIN subscription s ON s.id = e.subscription_id
                LEFT JOIN episode_state st ON st.episode_id = e.id LEFT JOIN episode_notes n ON n.episode_id = e.id
                WHERE \(eligible) AND (\(exact.sql)) ORDER BY e.published DESC, e.id LIMIT ?
            )
            SELECT m.rowid FROM matched m WHERE \(candidates) ORDER BY m.published DESC, m.id
            """, params: [.integer(Int64(max(128, size * 3)))] + exact.params + [.integer(Int64(size))] +
                trigrams.flatMap { [$0, $0] })
    }

    /// This ordering happens again after the search, so LIMIT belongs only to the base View.
    static func searchWithin(_ view: View, text: String, now: Int64, useSearchIndex: Bool = true, edits: String? = nil,
                             sparseProgress: Bool = true) -> CompiledQuery {
        let base = compile(filter: view.filter, sort: view.sort, limit: view.limit, now: now,
                           useSearchIndex: useSearchIndex, mode: .ids, edits: edits, sparseProgress: sparseProgress)
        let search = searchPredicate(text, useSearchIndex: useSearchIndex)
        let materialized = view.limit.map { $0 >= 0 } == true ? "MATERIALIZED " : ""
        return CompiledQuery(sql: """
            WITH limited AS \(materialized)(\(base.sql))
            SELECT e.rowid AS row_id FROM limited
            JOIN episode e ON e.rowid = limited.row_id JOIN subscription s ON s.id = e.subscription_id
            WHERE \(search.sql) ORDER BY \(ordering(view.sort))
            """, params: base.params + search.params)
    }

    static func playlistIDs(_ id: String, search text: String?, useSearchIndex: Bool = true,
                            includeEpisodeID: Bool = false, graphemeMatch: Bool = false) -> CompiledQuery {
        let identity = includeEpisodeID ? ", x.episode_id" : ""
        guard let text, !Mentions.words(text).isEmpty else {
            return CompiledQuery(sql: "SELECT x.rowid AS row_id\(identity) FROM entry_index x WHERE x.playlist_id = ? ORDER BY x.ordinal",
                                 params: [.text(id)])
        }
        let search = graphemeMatch ? destinationSearch(text, includePodcast: true)
            : searchPredicate(text, useSearchIndex: useSearchIndex, placeholders: true)
        return CompiledQuery(sql: """
            SELECT x.rowid AS row_id\(identity) FROM entry_index x
            LEFT JOIN episode e ON e.id = x.episode_id LEFT JOIN subscription s ON s.id = e.subscription_id
            WHERE x.playlist_id = ? AND (\(search.sql)) ORDER BY x.ordinal
            """, params: [.text(id)] + search.params)
    }
}
