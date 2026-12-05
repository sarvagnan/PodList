import PodListDomain

package struct RestoredPlaylistEntries: Equatable, Sendable {
    package let playlistID: String
    package let episodeIDs: [String]

    package static func between(_ before: State, and after: State) -> [Self] {
        let previous = Dictionary(uniqueKeysWithValues: before.playlists.map { ($0.id, Set($0.entries.map(\.episodeId))) })
        return after.playlists.compactMap { playlist in
            let prior = previous[playlist.id] ?? []
            let ids = playlist.entries.map(\.episodeId).filter { !prior.contains($0) }
            return ids.isEmpty ? nil : Self(playlistID: playlist.id, episodeIDs: ids)
        }
    }
}
