import PodListDomain

package struct PlaybackRead: Sendable {
    package struct Metadata: Sendable {
        package let episode: Episode?
        package let subscription: Subscription?
        package let played: Played?
    }

    package let playlistID: String
    package let cursor: String?
    package let firstEntryID: String?
    package let entry: Entry?
    package let settings: PlaybackSettings
    package let audioSettings: AudioSettings
    package let target: Metadata?
    package let current: Metadata?
}

/// One Episode as it would play from a Playlist, whatever the Cursor says.
package struct EntryRead: Sendable {
    package let playlistID: String
    /// Nil if it isn't in that Playlist.
    package let entry: Entry?
    package let settings: PlaybackSettings
    package let audioSettings: AudioSettings
    package let metadata: PlaybackRead.Metadata
}

extension LocalDatabase {
    /// `playlistID` is the Active one if nil, or if that Playlist isn't here.
    package nonisolated func readEntry(_ episodeID: String, in playlistID: String?) async throws -> EntryRead {
        try await episodeStore.readMetadata { try $0.readEntry(episodeID, in: playlistID) }
    }

    package nonisolated func readPlayback(currentID: String? = nil) async throws -> PlaybackRead {
        try await episodeStore.readMetadata { try $0.readPlayback(currentID: currentID) }
    }
}

extension SQLite {
    private func playbackSettings() throws -> (active: String, settings: PlaybackSettings, audio: AudioSettings) {
        let settings = try read("""
            SELECT key, value FROM setting WHERE key IN ('activePlaylistId', 'playbackSettings', 'audioSettings')
            """) { ($0.text(0)!, $0.text(1)!) }
        let values = Dictionary(uniqueKeysWithValues: settings)
        guard let active = values["activePlaylistId"], let playback = values["playbackSettings"] else {
            throw DatabaseFailure(description: "State has not been initialized")
        }
        let id = try ProtocolJSON.decode(String.self, from: active)
        let preferences = try ProtocolJSON.decode(PlaybackSettings.self, from: playback)
        let effects = try values["audioSettings"].map { try ProtocolJSON.decode(AudioSettings.self, from: $0) } ?? AudioSettings()
        return (id, preferences, effects)
    }

    fileprivate func readEntry(_ episodeID: String, in playlistID: String?) throws -> EntryRead {
        let (active, settings, audio) = try playbackSettings()
        let known = try playlistID.map { try !read("SELECT id FROM playlist WHERE id = ?", [.text($0)]) { $0.text(0) }.isEmpty } == true
        let id = known ? playlistID! : active
        let entry = try read("""
            SELECT e.position, json_extract(p.doc, '$.entries[' || e.ordinal || '].positionAt')
            FROM entry_index e JOIN playlist p ON p.id = e.playlist_id WHERE e.playlist_id = ? AND e.episode_id = ?
            """, [.text(id), .text(episodeID)]) { Entry(episodeId: episodeID, position: $0.double(0)!, positionAt: $0.int(1)!) }.first
        return EntryRead(playlistID: id, entry: entry, settings: settings, audioSettings: audio, metadata: try playbackMetadata(episodeID))
    }

    /// One SQLite read transaction keeps the active Cursor, metadata and settings consistent.
    fileprivate func readPlayback(currentID: String?) throws -> PlaybackRead {
        let (id, preferences, effects) = try playbackSettings()
        let cursor = try read("""
            SELECT json_extract(p.doc, '$.cursor'),
                (SELECT episode_id FROM entry_index WHERE playlist_id = p.id ORDER BY ordinal LIMIT 1),
                e.episode_id, e.position, json_extract(p.doc, '$.entries[' || e.ordinal || '].positionAt')
            FROM playlist p LEFT JOIN entry_index e
            ON e.playlist_id = p.id AND e.episode_id = json_extract(p.doc, '$.cursor')
            WHERE p.id = ?
            """, [.text(id)]) { row in
                let entry = row.text(2).map { Entry(episodeId: $0, position: row.double(3)!, positionAt: row.int(4)!) }
                return (id: row.text(0), first: row.text(1), entry: entry)
            }.first
        let entry = cursor?.entry
        let target = try entry.map { try playbackMetadata($0.episodeId) }
        let current = try currentID == entry?.episodeId ? target : currentID.map(playbackMetadata)
        return PlaybackRead(playlistID: id, cursor: cursor?.id, firstEntryID: cursor?.first,
                            entry: entry, settings: preferences, audioSettings: effects, target: target, current: current)
    }

    private func playbackMetadata(_ id: String) throws -> PlaybackRead.Metadata {
        let episode = try episodeRecords(where: "e.id = ?", params: [.text(id)], includeNotes: false).first?.episode
        let subscription = try episode.flatMap { try readSubscriptions(where: "id = ?", params: [.text($0.subscriptionId)]).first }
        let played = try read("SELECT played_source FROM episode_state WHERE episode_id = ?", [.text(id)]) {
            try $0.text(0).map { try ProtocolJSON.decode(Played.self, from: $0) }
        }.first ?? nil
        return PlaybackRead.Metadata(episode: episode, subscription: subscription, played: played)
    }
}
