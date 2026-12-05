import PodListDomain

extension LocalDatabase {
    package nonisolated func listeningStatsData() async throws -> (log: ListeningLog, played: [Played], podcastTitles: [String: String]) {
        try await episodeStore.listeningStatsSnapshot().value
    }
}

extension EpisodeStore {
    package func listeningStatsSnapshot()
        async throws -> EpisodeQueryResult<(log: ListeningLog, played: [Played], podcastTitles: [String: String])> {
        try await tagged(0, count: true) { db in
            let log = try db.read("SELECT value FROM setting WHERE key = 'listeningLog'") {
                try ProtocolJSON.decode(ListeningLog.self, from: $0.text(0)!)
            }.first ?? [:]
            let played = try db.read("""
                SELECT st.played_source FROM episode_state st JOIN episode e ON e.id = st.episode_id
                WHERE st.played_at IS NOT NULL AND json_extract(st.played_source, '$.source._tag') = 'Playback'
                """) { try ProtocolJSON.decode(Played.self, from: $0.text(0)!) }
            let titles = try db.read("SELECT id, title FROM subscription") { ($0.text(0)!, $0.text(1)!) }
            return (log, played, Dictionary(uniqueKeysWithValues: titles))
        }
    }
}
