import Foundation
import PodListDomain
import struct PodListDomain.Operation

/// The rows needed to replay a batch of local Episode and Entry Operations.
struct StateWriteScope {
    var episodes: Set<String> = []
    var memberships: Set<String> = []
    var playlists: Set<String> = []
    var readsListeningLog = false

    init() {}

    private static func isASCII(_ value: String) -> Bool {
        value.utf8.allSatisfy { $0 < 0x80 }
    }

    init?(_ changes: [Change], capturingInverse: Bool) {
        for change in changes {
            switch change {
            case let .setStar(id, _):
                guard Self.isASCII(id) else { return nil }
                episodes.insert(id)
            case let .markUnplayed(id):
                guard Self.isASCII(id) else { return nil }
                episodes.insert(id)
                if capturingInverse { memberships.insert(id) }
            case let .finishEntry(id, _), let .markPlayed(id, _):
                guard Self.isASCII(id) else { return nil }
                episodes.insert(id)
                memberships.insert(id)
            case let .addEntry(id, episodeId, _), let .moveEntry(id, episodeId, _), let .removeEntry(id, episodeId):
                guard Self.isASCII(id), Self.isASCII(episodeId) else { return nil }
                playlists.insert(id)
            case let .setCursor(id, episodeId):
                guard Self.isASCII(id), episodeId.map(Self.isASCII) ?? true else { return nil }
                playlists.insert(id)
            case let .setActivePlaylist(id):
                guard Self.isASCII(id) else { return nil }
                playlists.insert(id)
            case let .reportPosition(id, episodeId, _, _, listening):
                guard Self.isASCII(id), Self.isASCII(episodeId) else { return nil }
                playlists.insert(id)
                readsListeningLog = readsListeningLog || listening?.isEmpty == false
            case let .recordListening(amounts):
                readsListeningLog = readsListeningLog || !amounts.isEmpty
            default:
                return nil
            }
        }
    }
}

extension SQLite {
    func scopedStateRows(_ scope: StateWriteScope, includeEntries: Bool = true) throws -> StateRows {
        var result: StateRows = [:]
        let settings = ["activePlaylistId", "playbackSettings", "trash", "trashDays", "feedRefreshMinutes", "playChoices"] +
            (scope.readsListeningLog ? ["listeningLog"] : [])
        result["setting"] = try stateRows("setting", key: "key", matching: settings)
        if !scope.episodes.isEmpty {
            result["episode_state"] = try stateRows("episode_state", key: "episode_id", matching: Array(scope.episodes))
        }
        var playlists = scope.playlists
        if !scope.memberships.isEmpty {
            let related = try read("""
                SELECT DISTINCT i.playlist_id FROM json_each(?) requested
                JOIN entry_index i ON i.episode_id = requested.value
                """, [.text(try ProtocolJSON.encodeCompact(scope.memberships))]) { $0.text(0)! }
            playlists.formUnion(related)
        }
        if !playlists.isEmpty {
            let ids = Array(playlists)
            result["playlist"] = try stateRows("playlist", key: "id", matching: ids)
            if includeEntries {
                result["entry_index"] = try stateRows("entry_index", key: "playlist_id", matching: ids)
            }
        }
        return result
    }

    func stateRows(_ table: String, key: String, matching ids: [String]) throws -> [Row] {
        try query("SELECT * FROM \(table) WHERE \(key) IN (SELECT value FROM json_each(?))",
                  [.text(try ProtocolJSON.encodeCompact(ids))])
    }
}

extension LocalDatabase {
    func writeScopedState(_ state: State, from before: StateRows) throws {
        var after = try StateIndex.stateToRows(state)
        // Slicing the Playlist array changes its Swift indices. Keep the
        // persisted ordinals, which are global across all live Playlists.
        let ordinals = Dictionary((before["playlist"] ?? []).map {
            (Data($0["id"]!.string!.utf8), $0["ordinal"]!)
        }, uniquingKeysWith: { first, _ in first })
        after["playlist"] = after["playlist"]?.map { row in
            var row = row
            row["ordinal"] = ordinals[Data(row["id"]!.string!.utf8)]
            return row
        }
        try writeStateRows(after, from: before, scoped: true)
    }

    func applyScopedReversibleEdit(_ changes: [Change], scope: StateWriteScope, at: Int64,
                                   collectRestoredEntries: Bool) throws -> (inverse: [Change], restored: [RestoredPlaylistEntries]) {
        #if PODLIST_STATE_BENCH
        let start = ContinuousClock.now
        defer { StateBenchmarkTrace.current?.add("recordAll", since: start) }
        #endif
        let before = try storage.scopedStateRows(scope)
        let original = try StateIndex.rowsToState(before)
        var state = original
        var groups: [[Change]] = []
        let changes = changes.map { change in
            if case let .reportPosition(id, episode, position, _, listening) = change {
                return Change.reportPosition(playlistId: id, episodeId: episode, position: position,
                                             listenedAt: at, listening: listening)
            }
            return change
        }
        _ = try appendOperations(changes, at: at, ids: changes.map { _ in UUID().uuidString }) { operation in
            #if PODLIST_STATE_BENCH
            try StateBenchmarkTrace.current?.checkBudget()
            #endif
            groups.append(EditUndo.inverse(state, change: operation.change, at: at))
            state = StateRules.apply(state, change: operation.change, at: at)
        }
        try writeScopedState(state, from: before)
        let restored = collectRestoredEntries ? RestoredPlaylistEntries.between(original, and: state) : []
        return (groups.reversed().flatMap { $0 }, restored)
    }
}
