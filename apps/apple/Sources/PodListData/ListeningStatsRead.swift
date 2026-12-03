import PodListDomain

extension LocalDatabase {
    package func listeningStatsData() throws -> (log: ListeningLog, played: [Played], podcastTitles: [String: String]) {
        try storage.transaction(readOnly: true) {
            let log = try storage.read("SELECT value FROM setting WHERE key = 'listeningLog'") {
                try ProtocolJSON.decode(ListeningLog.self, from: $0.text(0)!)
            }.first ?? [:]
            let played = try storage.read("""
                SELECT st.played_source FROM episode_state st JOIN episode e ON e.id = st.episode_id
                WHERE st.played_at IS NOT NULL AND json_extract(st.played_source, '$.source._tag') = 'Playback'
                """) { try ProtocolJSON.decode(Played.self, from: $0.text(0)!) }
            let titles = try storage.read("SELECT id, title FROM subscription") { ($0.text(0)!, $0.text(1)!) }
            return (log, played, Dictionary(uniqueKeysWithValues: titles))
        }
    }
}
