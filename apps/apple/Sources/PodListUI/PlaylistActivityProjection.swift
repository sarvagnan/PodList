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
    init(_ snapshot: EpisodeTimeline) {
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
}

struct RewindDisplay: Sendable {
    let effects: RewindPreview
    let date: String
    let cursor: String
    let unplayed: String
    let restored: String

    @concurrent static func prepare(_ result: EpisodeRewind?, target: Int64) async -> Self? {
        guard let result else { return nil }
        func title(_ id: String) -> String { result.titles[id] ?? "Episode details pending sync" }
        func titles(_ ids: [String]) -> String { ids.isEmpty ? "None" : ids.map(title).joined(separator: "\n") }
        let preview = result.preview
        let cursor = preview.cursor.map(title) ?? "No Current Entry"
        return .init(effects: preview, date: Presentation.timelineDate(target), cursor: "\(cursor) · \(Presentation.time(preview.position))",
                     unplayed: titles(preview.unplayed), restored: titles(preview.restored))
    }
}
