import Foundation
import PodListDomain
import PodListData

/// A repeated event can share a selection tag without sharing SwiftUI identity.
struct PlaylistEventIdentity: Hashable, Sendable {
    struct Event: Hashable, Sendable {
        let kind: String
        let episodeID: String
        let at: Int64
    }
    let event: Event
    let occurrence: Int
}

struct PlaylistHistoryRow: Identifiable, Sendable {
    let id: PlaylistEventIdentity
    let item: HistoryItem
    let episode: EpisodeRow
}

final class PlaylistHistoryProjection: Sendable {
    let rows: [PlaylistHistoryRow]
    let episodes: EpisodeListProjection
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]

    init(_ history: [HistoryItem], library: LibraryModel) {
        var occurrences: [PlaylistEventIdentity.Event: Int] = [:]
        var episodeRows: [String: EpisodeRow] = [:]
        var uniqueEpisodes: [EpisodeRow] = []
        // Count occurrences from oldest to newest so appending a finish does
        // not change the identity of an earlier row with the same timestamp.
        let oldestFirst = history.map { item in
            let key = PlaylistEventIdentity.Event(kind: "finished", episodeID: item.episodeId, at: item.finishedAt)
            let occurrence = occurrences[key, default: 0]
            occurrences[key] = occurrence + 1
            let episode = episodeRows[item.episodeId] ?? library.row(item.episodeId)
            episodeRows[item.episodeId] = episode
            return PlaylistHistoryRow(id: PlaylistEventIdentity(event: key, occurrence: occurrence), item: item, episode: episode)
        }
        rows = Array(oldestFirst.reversed())
        var seen = Set<String>()
        for row in rows where seen.insert(row.episode.id).inserted { uniqueEpisodes.append(row.episode) }
        episodes = EpisodeListProjection(uniqueEpisodes)
        keyboardRows = rows.map { TypeSelectionRow(id: $0.episode.id, title: $0.episode.title) }
        physicalIDs = keyboardRows.map { Optional($0.id) }
    }
}

struct PlaylistTimelineRow: Identifiable, Sendable {
    let id: PlaylistEventIdentity
    let event: TimelineEvent
    let tag: String
    let title: String
    let canRewind: Bool
    let dateText: String
    let eventText: String
    let rewindText: String
}

final class PlaylistTimelineProjection: Sendable {
    let rows: [PlaylistTimelineRow]
    let ids: [String]
    let keyboardRows: [TypeSelectionRow]
    let physicalIDs: [String?]
    let byTag: [String: PlaylistTimelineRow]
    let index: [String: Int]
    private let generatedAt: Int64
    private let nextExpiry: Int64?

    init(_ playlist: Playlist?, library: LibraryModel, at time: Int64) {
        generatedAt = time
        let cutoff = time - TimelineRules.retentionMillis
        let firstPoint = playlist?.timeline.lazy.map(\.at).min()
        // A grouped listening event can change when any of its source points
        // expires, so derive validity from the source records.
        let stamps = [
            playlist?.timeline.lazy.map(\.at).filter { $0 >= cutoff }.min(),
            playlist?.history.lazy.map(\.finishedAt).filter { $0 >= cutoff }.min(),
            playlist?.edits?.lazy.map(\.at).filter { $0 >= cutoff }.min()
        ].compactMap { $0 }
        nextExpiry = stamps.min().map { stamp in
            let (expiry, overflow) = stamp.addingReportingOverflow(TimelineRules.retentionMillis)
            return overflow ? Int64.max : expiry
        }

        let events = playlist.map { TimelinePresentation.events($0, now: time) } ?? []
        let data = Self.rows(events, firstPoint: firstPoint) { library.episodeTitle($0) }
        (rows, ids, keyboardRows, physicalIDs, byTag) = data
        index = Self.indices(ids)
    }

    init(_ snapshot: EpisodeTimeline, at time: Int64) {
        generatedAt = time
        nextExpiry = snapshot.nextExpiry.map { $0 - 1 }
        (rows, ids, keyboardRows, physicalIDs, byTag) = Self.rows(snapshot.events, firstPoint: snapshot.firstPoint) {
            snapshot.titles[$0] ?? "Episode details pending sync"
        }
        index = Self.indices(ids)
    }

    private static func indices(_ ids: [String]) -> [String: Int] {
        Dictionary(ids.enumerated().map { ($0.element, $0.offset) }, uniquingKeysWith: { first, _ in first })
    }

    private static func rows(_ events: [TimelineEvent], firstPoint: Int64?, title: (String) -> String)
        -> ([PlaylistTimelineRow], [String], [TypeSelectionRow], [String?], [String: PlaylistTimelineRow]) {
        var occurrences: [PlaylistEventIdentity.Event: Int] = [:]
        let rows: [PlaylistTimelineRow] = events.reversed().map { event in
            let key = PlaylistEventIdentity.Event(kind: event.kind, episodeID: event.episodeID, at: event.at)
            let occurrence = occurrences[key, default: 0]
            occurrences[key] = occurrence + 1
            return PlaylistTimelineRow(id: PlaylistEventIdentity(event: key, occurrence: occurrence), event: event, tag: event.id,
                                      title: title(event.episodeID),
                                      canRewind: firstPoint.map { $0 <= event.moment } ?? false,
                                      dateText: Presentation.timelineDate(event.at), eventText: eventLabel(event),
                                      rewindText: "Rewind to \(Presentation.timelineDate(event.moment))…")
        }.reversed()
        let ids = rows.map(\.tag)
        return (rows, ids, rows.map { TypeSelectionRow(id: $0.tag, title: $0.title) },
                ids.map(Optional.some), Dictionary(rows.map { ($0.tag, $0) }, uniquingKeysWith: { first, _ in first }))
    }

    private static func eventLabel(_ event: TimelineEvent) -> String {
        switch event.kind {
        case "listened":
            let from = Presentation.time(event.from), to = Presentation.time(event.to)
            return "Listened at \(from == to ? from : "\(from)–\(to)")\(event.end != event.at ? " · Until \(Presentation.timelineDate(event.end))" : "")"
        case "finished": return "Finished"
        case "added": return "Added to Playlist"
        case "removed": return "Removed from Playlist"
        case "moved": return "Moved in Playlist"
        default: return "Marked Played"
        }
    }

    func isCurrent(at time: Int64) -> Bool {
        time >= generatedAt && (nextExpiry.map { time <= $0 } ?? true)
    }
}
