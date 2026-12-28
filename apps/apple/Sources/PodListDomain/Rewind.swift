import Foundation
import PodListCore

public enum Rewind {
    public static func apply(_ state: State, playlistId: String, to: Int64, at: Int64) -> State {
        guard let index = state.playlists.firstIndex(where: { $0.id == playlistId }),
              let point = TimelineRules.pointAt(state.playlists[index], to: to) else { return state }
        let playlist = state.playlists[index]
        let finished = Array(playlist.history.filter { $0.finishedAt > to }.reversed())
        var next = state
        for history in finished {
            if let fact = next.episodeStates[history.episodeId], let played = fact.played,
               played.source == .playback(playlistId: playlistId), played.at > to {
                next.setEpisodeFacts(history.episodeId, played: nil, starred: fact.starred)
            }
        }
        var entries = playlist.entries
        func restore(_ episodeId: String, followedBy: String?) {
            guard !entries.contains(where: { $0.episodeId == episodeId }) else { return }
            let anchor = entries.firstIndex { $0.episodeId == followedBy } ?? entries.firstIndex { $0.episodeId == playlist.cursor } ?? entries.count
            entries.insert(Entry(episodeId: episodeId, position: 0, positionAt: at), at: anchor)
        }
        for history in finished.reversed() { restore(history.episodeId, followedBy: history.followedBy ?? nil) }
        restore(point.episodeId, followedBy: nil)
        let movedSince = Set(playlist.timeline.filter { $0.at > to }.map(\.episodeId))
        next.playlists[index].entries = entries.map { entry in
            var result = entry
            if entry.episodeId == point.episodeId { result.position = point.position; result.positionAt = at }
            else if movedSince.contains(entry.episodeId) {
                result.position = playlist.timeline.last { $0.episodeId == entry.episodeId && $0.at <= to }?.position ?? 0
                result.positionAt = at
            }
            return result
        }
        next.playlists[index].cursor = point.episodeId
        next.playlists[index].history.removeAll { $0.finishedAt > to }
        return next
    }
}

/// Keep only what Rewind can change. The shared planner uses today's other queues and stars,
/// recreating each original finish with its own timestamp and successor.
public struct RewindUndo: Equatable, Sendable {
    private let was: Playlist
    private let rewound: Playlist
    private let to: Int64
    private let finished: Set<String>
    private let marks: [String: Played]
    private let expected: [String: Played]

    init?(before: State, playlistId: String, to: Int64, at: Int64) {
        guard let index = before.playlists.firstIndex(where: { $0.id == playlistId }),
              TimelineRules.pointAt(before.playlists[index], to: to) != nil else { return nil }
        let after = Rewind.apply(before, playlistId: playlistId, to: to, at: at)
        self.to = to
        was = before.playlists[index]
        rewound = after.playlists[index]
        let ids = Set(was.history.lazy.filter { $0.finishedAt > to }.map(\.episodeId))
        finished = ids
        marks = before.episodeStates.filter { ids.contains($0.key) }.compactMapValues(\.played)
        expected = after.episodeStates.filter { ids.contains($0.key) }.compactMapValues(\.played)
    }

    package var redo: Change { .rewind(playlistId: was.id, to: to) }

    package func edits(in current: State, at: Int64) throws -> [(change: Change, at: Int64)] {
        struct Changed: Error {}
        guard let index = current.playlists.firstIndex(where: { $0.id == was.id }) else { throw Changed() }
        let now = current.playlists[index]
        guard now.history == rewound.history,
              now.entries.map(\.episodeId) == rewound.entries.map(\.episodeId),
              finished.allSatisfy({ current.episodeStates[$0]?.played == expected[$0] }) else { throw Changed() }
        var source = State.initial()
        source.playlists = current.playlists
        source.episodeStates = current.episodeStates.filter { finished.contains($0.key) }
        var target = source
        target.playlists[index] = was
        let positions = Dictionary(uniqueKeysWithValues: rewound.entries.map { ($0.episodeId, $0.position) })
        let entries = Dictionary(uniqueKeysWithValues: now.entries.map { ($0.episodeId, $0) })
        for (i, entry) in was.entries.enumerated() where positions[entry.episodeId] == entry.position {
            if let latest = entries[entry.episodeId] { target.playlists[index].entries[i] = latest }
        }
        for id in finished {
            target.setEpisodeFacts(id, played: marks[id], starred: source.episodeStates[id]?.starred == true)
        }
        let encoder = JSONEncoder()
        func json(_ state: State) throws -> String { String(decoding: try encoder.encode(state), as: UTF8.self) }
        guard let plan = try coreUndoRewind(beforeJson: json(target), afterJson: json(source), playlistId: was.id, at: at)
        else { throw Changed() }
        let decoder = JSONDecoder()
        return try plan.map { (try decoder.decode(Change.self, from: Data($0.changeJson.utf8)), $0.at ?? at) }
    }
}
