import PodListDomain

struct StateMetadataKeys: Equatable, Sendable {
    var episodes: Set<String> = []
    var playlists: Set<String> = []
    var settings: Set<String> = []

    mutating func merge(_ other: Self) {
        episodes.formUnion(other.episodes)
        playlists.formUnion(other.playlists)
        settings.formUnion(other.settings)
    }
}

package struct LibraryStatePatch: Sendable {
    package let isReady: Bool
    package let episodes: Set<String>
    package let settings: Set<String>
    /// Only the keyed Episode facts, Playlists and settings are present.
    package let state: State
}

package enum LibraryMetadataUpdate: Sendable {
    case snapshot(LibrarySnapshot)
    case patch(LibraryStatePatch)
}

package struct LibraryMetadataRead: Sendable {
    package let revision: Int64
    package let value: LibraryMetadataUpdate
    package let affectsDownloads: Bool
}

extension LocalDatabase {
    /// Read the journal and its referenced rows through the same SQLite
    /// snapshot. A lost revision, bulk replacement or external write needs
    /// the full snapshot. This read never queues on the disk writer.
    package nonisolated func readLibraryUpdate(since previous: Int64?, incremental: Bool = true) async throws -> LibraryMetadataRead {
        #if PODLIST_STATE_BENCH
        let start = ContinuousClock.now
        defer { StateBenchmarkTrace.current?.add("metadataRead", since: start) }
        #endif
        return try await episodeStore.readMetadata { db in
            let revision = try db.libraryRevision()
            let changes: [LibraryChanges]?
            if let previous, case let .changes(_, available) = self.publishedRevision.changes(since: previous, through: revision) {
                changes = available
            } else {
                changes = nil
            }
            let update: LibraryMetadataUpdate
            if incremental, let changes, changes.allSatisfy({ change in
                   !change.requiresStateSnapshot && change.subscriptions.isEmpty && !change.cataloguePage &&
                   !change.catalogueNeedsReload &&
                   (change.stateMetadataKeys != nil || change.stateParts.isEmpty)
               }) {
                var keys = StateMetadataKeys()
                for change in changes {
                    if let recorded = change.stateMetadataKeys { keys.merge(recorded) }
                }
                var rows: StateRows = [:]
                rows["setting"] = try db.stateRows("setting", key: "key",
                    matching: ["activePlaylistId", "playbackSettings"] + Array(keys.settings))
                if !keys.episodes.isEmpty {
                    rows["episode_state"] = try db.stateRows("episode_state", key: "episode_id", matching: Array(keys.episodes))
                }
                if !keys.playlists.isEmpty {
                    rows["playlist"] = try db.stateRows("playlist", key: "id", matching: Array(keys.playlists))
                }
                update = .patch(.init(isReady: try db.libraryIsReady(standalone: self.standalone),
                                      episodes: keys.episodes, settings: keys.settings, state: try StateIndex.rowsToState(rows)))
            } else {
                update = .snapshot(try db.libraryMetadata(standalone: self.standalone))
            }
            return LibraryMetadataRead(revision: revision, value: update,
                                       affectsDownloads: changes?.contains(where: \.affectsDownloads) ?? true)
        }
    }
}
