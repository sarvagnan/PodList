import Foundation
import PodListCore

public struct DownloadEpisode: Codable, Sendable {
    public let id: String, subscriptionId: String
    public let published: Int64
    public let entry: Bool, played: Bool, starred: Bool
    public init(id: String, subscriptionId: String, published: Int64, entry: Bool, played: Bool, starred: Bool) {
        self.id = id; self.subscriptionId = subscriptionId; self.published = published
        self.entry = entry; self.played = played; self.starred = starred
    }
}
public struct StoredDownload: Codable, Sendable {
    public let episodeId: String
    public let manual: Bool
    public init(episodeId: String, manual: Bool) { self.episodeId = episodeId; self.manual = manual }
}
public struct DownloadPlan: Equatable, Sendable {
    public let fetch: [String], discard: [String]
    public let legacySince: [String: Int64]
}

private struct RustRuleFacts: Encodable {
    let subscriptionId: String
    let mode: DownloadMode
    let keepAtMost: Int64?
    let since: Int64
}

private struct RustDownloadPlan: Decodable {
    let fetch: [String]
    let discard: [String]
}

public enum DownloadPlanner {
    public static func activeEntries(_ state: State) -> Set<String> {
        Set(state.playlists.flatMap(\.entries).map(\.episodeId))
    }
    public static func plan(deviceId: String, rules: [DownloadRule], episodes: [DownloadEpisode],
                            stored: [StoredDownload], legacySince: [String: Int64], now: Int64) -> DownloadPlan {
        let mine = rules.filter { $0.deviceId == deviceId }
        let legacy = Dictionary(uniqueKeysWithValues: mine.filter { $0.mode == .allNew && $0.since == nil }
            .map { ($0.subscriptionId, legacySince[$0.subscriptionId] ?? now) })
        let ruleFacts = mine.map { rule in
            RustRuleFacts(
                subscriptionId: rule.subscriptionId,
                mode: rule.mode,
                keepAtMost: rule.keepAtMost,
                since: rule.mode == .allNew ? (rule.since ?? legacy[rule.subscriptionId] ?? now) : 0
            )
        }
        let encoder = JSONEncoder()
        if let rulesData = try? encoder.encode(ruleFacts),
           let episodesData = try? encoder.encode(episodes),
           let storedData = try? encoder.encode(stored),
           let rulesJson = String(data: rulesData, encoding: .utf8),
           let episodesJson = String(data: episodesData, encoding: .utf8),
           let storedJson = String(data: storedData, encoding: .utf8),
           let raw = try? corePlanDownloadsJson(rulesJson: rulesJson, episodesJson: episodesJson, storedJson: storedJson),
           let parsed = try? JSONDecoder().decode(RustDownloadPlan.self, from: Data(raw.utf8)) {
            return DownloadPlan(fetch: parsed.fetch, discard: parsed.discard, legacySince: legacy)
        }
        return DownloadPlan(fetch: [], discard: [], legacySince: legacy)
    }
}
public struct DownloadProgress: Equatable, Sendable {
    public let received: Int64, total: Int64
    public init(received: Int64, total: Int64) { self.received = received; self.total = total }
    public var fraction: Double? { total > 0 ? min(1, max(0, Double(received) / Double(total))) : nil }
}
