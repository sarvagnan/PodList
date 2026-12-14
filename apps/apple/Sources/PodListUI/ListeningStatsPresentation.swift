import Foundation
import PodListDomain

final class ListeningStatsProjection: Sendable {
    let stats: ListeningStats
    let hasDailyData: Bool
    let usesSeconds: Bool
    let chartMaximum: Double
    let refreshAt: Date

    init(log: ListeningLog, played: [Played], at date: Date, timeZone: TimeZone) {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let nextDay = calendar.dateInterval(of: .day, for: date)?.end ?? date.addingTimeInterval(86_400)
        let futureFinish = played.lazy.compactMap { fact -> Date? in
            guard case .playback = fact.source else { return nil }
            let finish = Date(timeIntervalSince1970: Double(fact.at) / 1000)
            return finish > date ? finish : nil
        }.min()
        refreshAt = min(nextDay, futureFinish ?? nextDay)
        stats = ListeningStats(log: log, played: played, now: date, timeZone: timeZone)
        let seconds = stats.days.map(\.seconds)
        let maximum = seconds.max() ?? 0
        hasDailyData = maximum > 0
        usesSeconds = ListeningStatsPresentation.usesSeconds(seconds)
        chartMaximum = max(1, maximum / (usesSeconds ? 1 : 60))
    }
}

/// Keep short listening sessions visible in the totals and on the chart alike.
enum ListeningStatsPresentation {
    static func time(_ seconds: Double) -> String {
        guard seconds > 0 else { return CountText.format(0, .second) }
        if seconds < 60 { return CountText.seconds(max(0.1, (seconds * 10).rounded() / 10)) }
        return Presentation.time(seconds.rounded())
    }
    static func usesSeconds(_ dailySeconds: [Double]) -> Bool {
        (dailySeconds.max() ?? 0) < 60
    }
}


struct ListeningStatsScreenContent: Sendable {
    struct Line: Identifiable, Sendable {
        let id: String
        let label: String
        let value: String
    }

    let isEmpty: Bool
    let totals: [Line]
    let streak: String
    let days: [Line]
    let podcasts: [Line]
    let bars: [Bar]
    let hasDailyData: Bool
    let chartMaximum: Double
    let refreshAt: Date
    let axisLabel: String
    let valueLabel: String
    let chartAccessibility: String

    struct Bar: Identifiable, Sendable {
        let date: Date
        let amount: Double
        var id: Date { date }
    }

    init(log: ListeningLog, played: [Played], podcastTitles: [String: String], at date: Date = .now) {
        let projection = ListeningStatsProjection(log: log, played: played, at: date, timeZone: .current)
        let stats = projection.stats
        isEmpty = stats.isEmpty
        totals = stats.totals.map {
            Line(id: $0.name, label: $0.name,
                 value: "\(ListeningStatsPresentation.time($0.seconds)) listened · \(CountText.format($0.finished, .episode)) finished")
        }
        streak = CountText.format(stats.streak, .day)
        days = stats.days.reversed().map {
            Line(id: String($0.date.timeIntervalSinceReferenceDate), label: $0.date.formatted(date: .abbreviated, time: .omitted),
                 value: ListeningStatsPresentation.time($0.seconds))
        }
        podcasts = stats.podcasts.map {
            Line(id: $0.id, label: podcastTitles[$0.id] ?? "Removed Subscription",
                 value: ListeningStatsPresentation.time($0.seconds))
        }
        let divisor = projection.usesSeconds ? 1.0 : 60.0
        bars = stats.days.map { Bar(date: $0.date, amount: $0.seconds / divisor) }
        hasDailyData = projection.hasDailyData
        chartMaximum = projection.chartMaximum
        refreshAt = projection.refreshAt
        axisLabel = projection.usesSeconds ? "Seconds" : "Minutes"
        valueLabel = projection.usesSeconds ? "Seconds listened" : "Minutes listened"
        chartAccessibility = "Daily listening in \(projection.usesSeconds ? "seconds" : "minutes") for the last 30 days. Use Show Daily Table for exact values."
    }
}

#if os(macOS) || os(iOS)
import PodListData

@MainActor
func observeListeningStats(in database: LocalDatabase, publish: @MainActor (ListeningStatsScreenContent) -> Void) async {
    let store = database.episodeStore
    await observeLibraryResults(in: database, affects: { $0.affectsListeningStats }) { minimum, _ in
        guard let result = try? await store.listeningStatsSnapshot(), result.revision >= minimum else { return nil }
        let data = result.value
        let built = await prepareListeningStats(log: data.log, played: data.played, podcastTitles: data.podcastTitles)
        guard !Task.isCancelled else { return nil }
        publish(built)
        return (result.revision, Int64(ceil(built.refreshAt.timeIntervalSince1970 * 1000)))
    }
}

@concurrent private func prepareListeningStats(log: ListeningLog, played: [Played], podcastTitles: [String: String])
    async -> ListeningStatsScreenContent {
    ListeningStatsScreenContent(log: log, played: played, podcastTitles: podcastTitles)
}
#endif
