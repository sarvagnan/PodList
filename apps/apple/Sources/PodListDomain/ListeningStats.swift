import Foundation
import PodListCore

private struct RustStatsPayload: Decodable {
    struct Total: Decodable { let seconds: Double; let finished: Int }
    struct Day: Decodable { let day: String; let seconds: Double }
    struct PodcastPair: Decodable {
        let id: String
        let seconds: Double
        init(from decoder: Decoder) throws {
            var container = try decoder.unkeyedContainer()
            id = try container.decode(String.self)
            seconds = try container.decode(Double.self)
        }
    }
    let totals: [Total]
    let days: [Day]
    let streak: Int
    let podcasts: [PodcastPair]
}

public struct ListeningStats: Sendable {
    public struct Total: Sendable { public let name: String; public let seconds: Double; public let finished: Int }
    public struct Day: Identifiable, Sendable { public let date: Date; public let seconds: Double; public var id: Date { date } }
    public let totals: [Total]
    public let days: [Day]
    public let streak: Int
    public let podcasts: [(id: String, seconds: Double)]
    public static func playedForStoredEpisodes(_ facts: [String: EpisodeState], ids: Set<String>) -> [Played] {
        facts.values.filter { ids.contains($0.episodeId) }.compactMap(\.played)
    }
    public var isEmpty: Bool { totals.allSatisfy { $0.seconds == 0 && $0.finished == 0 } }
    public init(log: ListeningLog, played: [Played], now: Date = Date(), timeZone: TimeZone = .current) {
        var calendar = Calendar(identifier: .gregorian); calendar.timeZone = timeZone; calendar.firstWeekday = 2
        let today = calendar.startOfDay(for: now)
        let monday = calendar.date(byAdding: .day, value: -((calendar.component(.weekday, from: today) + 5) % 7), to: today)!
        let month = calendar.date(from: calendar.dateComponents([.year, .month], from: today))!
        let comps = calendar.dateComponents([.year, .month, .day, .hour, .minute, .second], from: now)
        let localNow = String(
            format: "%04d-%02d-%02dT%02d:%02d:%02d",
            comps.year!, comps.month!, comps.day!, comps.hour!, comps.minute!, comps.second!
        )
        let encoder = JSONEncoder()
        if let logData = try? encoder.encode(log),
           let playedData = try? encoder.encode(played),
           let logJson = String(data: logData, encoding: .utf8),
           let playedJson = String(data: playedData, encoding: .utf8),
           let raw = try? coreListeningStatsWithBoundsJson(
               logJson: logJson,
               playedJson: playedJson,
               localNow: localNow,
               nowMs: Int64((now.timeIntervalSince1970 * 1000).rounded(.towardZero)),
               weekStartMs: Int64((monday.timeIntervalSince1970 * 1000).rounded(.towardZero)),
               monthStartMs: Int64((month.timeIntervalSince1970 * 1000).rounded(.towardZero))
           ),
           let parsed = try? JSONDecoder().decode(RustStatsPayload.self, from: Data(raw.utf8)) {
            let names = ["This week", "This month", "All time"]
            totals = zip(names, parsed.totals).map { Total(name: $0.0, seconds: $0.1.seconds, finished: $0.1.finished) }
            days = parsed.days.enumerated().map { idx, entry in
                let offset = parsed.days.count - 1 - idx
                let date = calendar.date(byAdding: .day, value: -offset, to: today)!
                return Day(date: date, seconds: entry.seconds)
            }
            streak = parsed.streak
            podcasts = parsed.podcasts.map { (id: $0.id, seconds: $0.seconds) }
            return
        }
        totals = [Total(name: "This week", seconds: 0, finished: 0), Total(name: "This month", seconds: 0, finished: 0), Total(name: "All time", seconds: 0, finished: 0)]
        days = []
        streak = 0
        podcasts = []
    }
}
