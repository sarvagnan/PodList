import Foundation
import PodListDomain

final class ListeningStatsProjection: Sendable {
    let stats: ListeningStats
    let hasDailyData: Bool
    let usesSeconds: Bool
    let chartMaximum: Double
    private let timeZone: TimeZone
    private let generatedAt: Date
    private let validUntil: Date

    init(log: ListeningLog, played: [Played], at date: Date, timeZone: TimeZone) {
        generatedAt = date
        self.timeZone = timeZone
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = timeZone
        let nextDay = calendar.dateInterval(of: .day, for: date)?.end ?? date
        let futureFinish = played.lazy.compactMap { fact -> Date? in
            guard case .playback = fact.source else { return nil }
            let finish = Date(timeIntervalSince1970: Double(fact.at) / 1000)
            return finish > date ? finish : nil
        }.min()
        validUntil = min(nextDay, futureFinish ?? nextDay)

        stats = ListeningStats(log: log, played: played, now: date, timeZone: timeZone)
        let seconds = stats.days.map(\.seconds)
        let maximum = seconds.max() ?? 0
        hasDailyData = maximum > 0
        usesSeconds = ListeningStatsPresentation.usesSeconds(seconds)
        chartMaximum = max(1, maximum / (usesSeconds ? 1 : 60))
    }

    func isCurrent(at date: Date, timeZone: TimeZone) -> Bool {
        self.timeZone == timeZone && date >= generatedAt && date < validUntil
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
