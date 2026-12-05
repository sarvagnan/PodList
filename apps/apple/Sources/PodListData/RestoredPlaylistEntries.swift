import Foundation
import PodListDomain

package struct RestoredPlaylistEntries: Equatable, Sendable {
    package let playlistID: String
    package let episodeIDs: [String]

    package static func between(_ before: State, and after: State) -> [Self] {
        // SQLite can preserve two Playlist IDs with different bytes but the
        // same Swift String value. Compare each persisted Playlist separately.
        let previous = Dictionary(before.playlists.map {
            (Data($0.id.utf8), Set($0.entries.map(\.episodeId)))
        }, uniquingKeysWith: { $0.union($1) })
        return after.playlists.compactMap { playlist in
            let prior = previous[Data(playlist.id.utf8)] ?? []
            let ids = playlist.entries.map(\.episodeId).filter { !prior.contains($0) }
            return ids.isEmpty ? nil : Self(playlistID: playlist.id, episodeIDs: ids)
        }
    }
}
