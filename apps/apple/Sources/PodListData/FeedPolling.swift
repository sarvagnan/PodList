import Foundation
import PodListCore
import PodListDomain

/// Whether a feed may be checked now (packages/domain/protocol/feed-polling.json). Every check obeys
/// it: scheduled checks, Refresh All, pull to refresh and refreshing one podcast. Only a feed never
/// checked (a new Subscription's first fetch) is due regardless. Failure backoff applies on top of
/// the Library's synced interval, which is never shorter than 30 minutes.
public enum FeedPolling {
    public static let minimumInterval: Int64 = FeedRefreshInterval.minimumMinutes * 60_000
    private static let day: Int64 = 86_400_000

    public static func interval(minutes: Int64) -> Int64 { max(minutes * 60_000, minimumInterval) }
    /// 30 minutes, one hour, two hours … at most a day.
    public static func backoff(failures: Int64) -> Int64 {
        failures <= 0 ? 0 : min(minimumInterval * (1 << min(failures - 1, 6)), day)
    }
    public static func nextCheckAt(checkedAt: Int64?, failures: Int64, intervalMinutes: Int64) -> Int64? {
        checkedAt.map { $0 + max(interval(minutes: intervalMinutes), backoff(failures: failures)) }
    }
    public static func isDue(checkedAt: Int64?, failures: Int64, now: Int64, intervalMinutes: Int64) -> Bool {
        struct RustDecision: Decodable { let due: Bool }
        if let raw = try? coreFeedPollDecisionJson(
            checkedAt: checkedAt,
            failures: failures,
            now: now,
            intervalMillis: interval(minutes: intervalMinutes)
        ), let decoded = try? JSONDecoder().decode(RustDecision.self, from: Data(raw.utf8)) {
            return decoded.due
        }
        guard let next = nextCheckAt(checkedAt: checkedAt, failures: failures, intervalMinutes: intervalMinutes) else { return true }
        return now >= next
    }
}

public struct FeedPollState: Sendable, Equatable {
    public let etag: String?
    public let lastModified: String?
    public let checkedAt: Int64?
    public let failures: Int64
    public let lastError: String?
    public var backoff: Int64 { FeedPolling.backoff(failures: failures) }
    public func nextCheckAt(intervalMinutes: Int64) -> Int64? {
        FeedPolling.nextCheckAt(checkedAt: checkedAt, failures: failures, intervalMinutes: intervalMinutes)
    }
    public func isDue(now: Int64, intervalMinutes: Int64) -> Bool {
        FeedPolling.isDue(checkedAt: checkedAt, failures: failures, now: now, intervalMinutes: intervalMinutes)
    }
}

extension LocalDatabase {
    public func feedPollState(_ id: String) throws -> FeedPollState {
        let row = try query("SELECT * FROM feed_state WHERE subscription_id = ?", [.text(id)]).first
        return FeedPollState(etag: row?["etag"]?.string, lastModified: row?["last_modified"]?.string,
            checkedAt: row?["checked_at"]?.int, failures: row?["failures"]?.int ?? 0, lastError: row?["last_error"]?.string)
    }
    /// The Library's synced feed check interval in minutes, read without loading the whole State.
    public func feedRefreshMinutes() throws -> Int64 {
        guard let value = try query("SELECT value FROM setting WHERE key = 'feedRefreshMinutes'").first?["value"]?.string else {
            return FeedRefreshInterval.defaultMinutes
        }
        return try ProtocolJSON.decode(Int64.self, from: value)
    }
    func subscribePolledFeed(_ feed: String, parsed: ParsedFeed, response: PublisherResponse, at: Int64) throws -> Subscription {
        try storage.transaction {
            let sub = try storePodcast(feed, parsed: parsed, subscribe: true, guid: nil)
            try commitFeedPoll(sub, parsed: nil, etag: response.etag, lastModified: response.lastModified, at: at)
            return sub
        }
    }
    func commitFeedPoll(_ subscription: PodListDomain.Subscription, parsed: ParsedFeed?, etag: String?, lastModified: String?, at: Int64) throws {
        try storage.transaction {
            // storePodcast re-reads Subscription metadata in this turn, preserving concurrent Unsubscribe.
            if let parsed { _ = try storePodcast(subscription.feedUrl, parsed: parsed, subscribe: false, guid: nil) }
            try execute("INSERT INTO feed_state (subscription_id, etag, last_modified, checked_at, failures, last_error) VALUES (?, ?, ?, ?, 0, NULL) ON CONFLICT (subscription_id) DO UPDATE SET etag = excluded.etag, last_modified = excluded.last_modified, checked_at = excluded.checked_at, failures = 0, last_error = NULL",
                [.text(subscription.id), .optional(etag), .optional(lastModified), .integer(at)])
        }
    }
    func failFeedPoll(_ id: String, at: Int64, error: String) throws {
        try execute("INSERT INTO feed_state (subscription_id, checked_at, failures, last_error) VALUES (?, ?, 1, ?) ON CONFLICT (subscription_id) DO UPDATE SET checked_at = excluded.checked_at, failures = feed_state.failures + 1, last_error = excluded.last_error", [.text(id), .integer(at), .text(error)])
    }
}
