import Foundation

/// What a finished feed refresh says. Feeds are checked at most as often as the Library's interval
/// allows, so a manual refresh skips the feeds that aren't due and says when they were last checked.
/// Matches the web app's wording (packages/web/src/lib/feedRefreshMessage.ts).
enum FeedRefreshMessage {
    private static let minute: Int64 = 60_000

    private static func span(_ millis: Int64, _ round: (Double) -> Double) -> String {
        let minutes = round(Double(max(0, millis)) / Double(minute))
        let (count, unit) = minutes < 60 ? (minutes, "minute")
            : minutes < 24 * 60 ? (round(minutes / 60), "hour")
            : (round(minutes / (24 * 60)), "day")
        let whole = Int64(count)
        return "\(whole) \(unit)\(whole == 1 ? "" : "s")"
    }

    /// "Checked 12 minutes ago": when a feed that wasn't due was last checked.
    static func checkedAgo(_ checkedAt: Int64, now: Int64) -> String {
        now - checkedAt < minute ? "Checked just now" : "Checked \(span(now - checkedAt, Foundation.floor)) ago"
    }

    /// `notDue` holds when each skipped feed was last checked.
    static func finished(checked: Int, failed: Int, notDue: [Int64], now: Int64) -> String {
        if failed > 0 { return "Could not refresh \(failed) of \(checked) \(checked == 1 ? "feed" : "feeds"). Try again." }
        guard let earliest = notDue.min() else { return "Feeds refreshed." }
        if checked == 0 && notDue.count == 1 { return "\(checkedAgo(earliest, now: now))." }
        let oldest = now - earliest
        let within = oldest < minute ? "within the last minute" : "within the last \(span(oldest, Foundation.ceil))"
        if checked == 0 { return "All feeds were checked \(within)." }
        return "Refreshed \(checked) \(checked == 1 ? "feed" : "feeds"). The other \(notDue.count) \(notDue.count == 1 ? "was" : "were") checked \(within)."
    }
}

/// The synced "Check Feeds" setting's choices, labelled once rather than in a view's body.
enum FeedCheckChoices {
    /// Also names the saved draft and the Undo step.
    static let setting = "Check Feeds"
    static let title = "Check feeds"
    static let all: [(minutes: Int64, label: String)] = [
        (30, "Every 30 minutes"), (60, "Every hour"), (120, "Every 2 hours"),
        (360, "Every 6 hours"), (720, "Every 12 hours"), (1440, "Daily")
    ]
}
