import Foundation
import PodListCore

public enum PlayedRules {
    public static let defaultPlayedThreshold = 30.0
    public static let historyLimit = 500

    public static func isFinished(position: Double, duration: Double?, threshold: Double?) -> Bool {
        coreIsFinished(position: position, duration: duration, threshold: threshold)
    }

    /// Keep the History display even when all finishes are older than the Timeline.
    static func pruneHistory(_ playlist: inout Playlist) {
        guard playlist.history.count > historyLimit,
              let newest = playlist.timeline.lazy.map(\.at).max() ?? playlist.history.lazy.map(\.finishedAt).max() else { return }
        let cutoff = newest - TimelineRules.retentionMillis
        let older = playlist.history.dropFirst(historyLimit)
        if older.contains(where: { $0.finishedAt < cutoff }) {
            playlist.history = Array(playlist.history.prefix(historyLimit)) + older.filter { $0.finishedAt >= cutoff }
        }
    }

    public static func onPlayed(_ playlist: Playlist, episodeId: String, finishedHere: Bool, at: Int64, legacy: Bool = false) -> Playlist {
        guard let index = playlist.entries.firstIndex(where: { $0.episodeId == episodeId }) else { return playlist }
        var next = playlist
        if finishedHere {
            let following = playlist.entries[safe: index + 1]?.episodeId
            next.history.insert(HistoryItem(episodeId: episodeId, finishedAt: at, followedBy: .some(following)), at: 0)
            if !legacy { next.rewindHistory = true }
            if next.rewindHistory == true {
                pruneHistory(&next)
            } else if next.history.count > historyLimit {
                next.history.removeSubrange(historyLimit...)
            }
            if !playlist.clearOnPlayed {
                next.entries[index].position = 0; next.entries[index].positionAt = at
                if next.cursor == episodeId { next.cursor = following }
            }
        }
        return playlist.clearOnPlayed ? PlaylistRules.removeEntry(next, episodeId: episodeId) : next
    }
}
