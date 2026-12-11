import Testing
@testable import PodListUI

private let minute: Int64 = 60_000
private let now: Int64 = 1_000 * 60 * minute

@Test func saysPlainlyWhenAFeedThatWasntDueWasLastChecked() {
    #expect(FeedRefreshMessage.checkedAgo(now - 30_000, now: now) == "Checked just now")
    #expect(FeedRefreshMessage.checkedAgo(now - minute, now: now) == "Checked 1 minute ago")
    #expect(FeedRefreshMessage.checkedAgo(now - 12 * minute - 59_000, now: now) == "Checked 12 minutes ago")
    #expect(FeedRefreshMessage.checkedAgo(now - 90 * minute, now: now) == "Checked 1 hour ago")
    #expect(FeedRefreshMessage.checkedAgo(now - 5 * 60 * minute, now: now) == "Checked 5 hours ago")
    #expect(FeedRefreshMessage.checkedAgo(now - 49 * 60 * minute, now: now) == "Checked 2 days ago")
}

@Test func refreshReportsCheckedFeedsFailuresAndTheFeedsThatWerentDue() {
    func message(_ checked: Int, _ failed: Int, _ notDue: [Int64]) -> String {
        FeedRefreshMessage.finished(checked: checked, failed: failed, notDue: notDue, now: now)
    }
    #expect(message(3, 0, []) == "Feeds refreshed.")
    #expect(message(3, 1, [now]) == "Could not refresh 1 of 3 feeds. Try again.")
    #expect(message(0, 0, [now - 12 * minute]) == "Checked 12 minutes ago.")
    #expect(message(0, 0, [now - 2 * minute, now - 27 * minute - 1]) == "All feeds were checked within the last 28 minutes.")
    #expect(message(2, 0, [now - 10_000]) == "Refreshed 2 feeds. The other 1 was checked within the last minute.")
    #expect(message(1, 0, [now - 3 * 60 * minute, now - minute]) == "Refreshed 1 feed. The other 2 were checked within the last 3 hours.")
}
