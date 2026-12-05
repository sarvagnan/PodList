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

    init?(_ changes: [Change], capturingInverse: Bool) {
        for change in changes {
            switch change {
            case let .setStar(id, _):
                guard Self.canMatchByBytes(id) else { return nil }
                episodes.insert(id)
            case let .markUnplayed(id):
                guard Self.canMatchByBytes(id) else { return nil }
                episodes.insert(id)
                if capturingInverse { memberships.insert(id) }
            case let .markPlayed(id, _):
                guard Self.canMatchByBytes(id) else { return nil }
                episodes.insert(id)
                memberships.insert(id)
            case let .addEntry(id, _, _), let .moveEntry(id, _, _), let .removeEntry(id, _),
                 let .setCursor(id, _), let .setActivePlaylist(id):
                guard Self.canMatchByBytes(id) else { return nil }
                playlists.insert(id)
            case let .reportPosition(id, _, _, _, listening):
                guard Self.canMatchByBytes(id) else { return nil }
                playlists.insert(id)
                readsListeningLog = readsListeningLog || listening?.isEmpty == false
            case let .recordListening(amounts):
                readsListeningLog = readsListeningLog || !amounts.isEmpty
            default:
                return nil
            }
        }
    }

    /// State uses Swift's canonical equality, while SQLite keys use UTF-8
    /// bytes. Printable ASCII is safe except for the canonical aliases
    /// of semicolon (U+037E), grave accent (U+1FEF) and K (U+212A).
    static func canMatchByBytes(_ id: String) -> Bool {
        id.utf8.allSatisfy { (0x20...0x7E).contains($0) && $0 != 0x3B && $0 != 0x60 && $0 != 0x4B }
    }
}

extension SQLite {
    func scopedStateRows(_ scope: StateWriteScope, includeEntries: Bool = true) throws -> StateRows {
        var result: StateRows = [:]
        let settings = ["activePlaylistId", "playbackSettings", "trash", "trashDays"] +
            (scope.readsListeningLog ? ["listeningLog"] : [])
        result["setting"] = try stateRows("setting", key: "key", matching: settings)
        if !scope.episodes.isEmpty {
            result["episode_state"] = try stateRows("episode_state", key: "episode_id", matching: Array(scope.episodes))
        }
        var playlists = Array(scope.playlists)
        if !scope.memberships.isEmpty {
            let related = try read("""
                SELECT DISTINCT i.playlist_id FROM json_each(?) requested
                JOIN entry_index i ON i.episode_id = requested.value
                """, [.text(try ProtocolJSON.encode(scope.memberships))]) { $0.text(0)! }
            playlists.append(contentsOf: related)
        }
        if !playlists.isEmpty {
            result["playlist"] = try stateRows("playlist", key: "id", matching: playlists)
            if includeEntries {
                result["entry_index"] = try stateRows("entry_index", key: "playlist_id", matching: playlists)
            }
        }
        return result
    }

    func stateRows(_ table: String, key: String, matching ids: [String]) throws -> [Row] {
        try query("SELECT * FROM \(table) WHERE \(key) IN (SELECT value FROM json_each(?))",
                  [.text(try ProtocolJSON.encode(ids))])
    }
}

extension LocalDatabase {
    func writeScopedState(_ state: State, from before: StateRows) throws {
        var after = try StateIndex.stateToRows(state)
        // Slicing the Playlist array changes its Swift indices. Keep the
        // persisted ordinals, which are global across all live Playlists.
        let ordinals = Dictionary(uniqueKeysWithValues: (before["playlist"] ?? []).map {
            (Data($0["id"]!.string!.utf8), $0["ordinal"]!)
        })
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
