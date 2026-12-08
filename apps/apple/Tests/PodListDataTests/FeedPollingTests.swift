import Foundation
import Synchronization
import Testing
import ProtocolTestSupport
import PodListDomain
@testable import PodListData

private let pollXML = "<rss><channel><title>Podcast</title><item><guid>one</guid><title>Episode</title><enclosure url='https://example.com/audio.mp3'/></item></channel></rss>"
private final class PollClock: Sendable {
    let value = Mutex<Int64>(1_000)
    func now() -> Int64 { value.withLock { $0 } }
    func advance(_ milliseconds: Int64) { value.withLock { $0 += milliseconds } }
}
private actor ConditionalPublisher: PublisherReader {
    struct Request: Equatable { let feed: String; let etag: String?; let modified: String? }
    var requests: [Request] = []
    var responses: [PublisherResponse] = []
    var failHosts: Set<String> = []
    func configure(_ responses: [PublisherResponse] = [], failHosts: Set<String> = []) { self.responses = responses; self.failHosts = failHosts }
    func read(_ url: URL) async throws -> Data { Data(pollXML.utf8) }
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse {
        requests.append(Request(feed: url.absoluteString, etag: etag, modified: lastModified))
        if failHosts.contains(url.host ?? "") { throw URLError(.cannotConnectToHost) }
        return responses.isEmpty ? PublisherResponse(data: Data(pollXML.utf8)) : responses.removeFirst()
    }
}

private let interval = FeedPolling.minimumInterval

@Test func conditional304PreservesEpisodesAndValidatorsAndClearsFailures() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let sub = try await library.subscribe("https://feed.example/rss")
    await http.configure([PublisherResponse(data: Data(pollXML.utf8), etag: "\"version-1\"", lastModified: "Mon, 09 Nov 2026 10:00:00 GMT")])
    clock.advance(interval)
    try await library.refresh()
    let before = try await db.readCatalogueFixture().episodes
    try await db.failFeedPoll(sub.id, at: clock.now(), error: "temporary")
    await http.configure([PublisherResponse(data: Data("not XML".utf8), status: 304)])
    clock.advance(interval)
    try await library.refresh()
    #expect(try await db.readCatalogueFixture().episodes == before)
    let state = try await db.feedPollState(sub.id)
    #expect(state.etag == "\"version-1\"" && state.lastModified == "Mon, 09 Nov 2026 10:00:00 GMT")
    #expect(state.failures == 0 && state.lastError == nil && state.checkedAt == clock.now())
    #expect(await http.requests.last?.etag == state.etag)
    #expect(await http.requests.last?.modified == state.lastModified)
    // A replacement 200 with no validators clears old values, rather than reusing stale validators.
    await http.configure([PublisherResponse(data: Data(pollXML.utf8))])
    clock.advance(interval)
    try await library.refresh()
    #expect(try await db.feedPollState(sub.id).etag == nil)
    #expect(try await db.feedPollState(sub.id).lastModified == nil)
}

@Test func pollingBackoffAndConditionalHeadersSurviveDatabaseAndClientRestart() async throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let path = directory.appendingPathComponent("standalone.sqlite").path
    let clock = PollClock(), http = ConditionalPublisher()
    let id: String
    do {
        let db = try LocalDatabase(path: path, standalone: true); try await db.ensureState()
        let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
        id = try await library.subscribe("https://bad.example/rss").id
        await http.configure([PublisherResponse(data: Data(pollXML.utf8), etag: "v1", lastModified: "date")])
        clock.advance(interval)
        try await library.refresh()
        clock.advance(interval)
        await http.configure(failHosts: ["bad.example"])
        await #expect(throws: (any Error).self) { try await library.refresh() }
        #expect(try await db.feedPollState(id).failures == 1)
    }
    let db = try LocalDatabase(path: path, standalone: true)
    let restarted = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let attempts = await http.requests.count
    clock.advance(interval - 1)
    try await restarted.refresh()
    #expect(await http.requests.count == attempts)
    clock.advance(1)
    await #expect(throws: (any Error).self) { try await restarted.refresh() }
    #expect(try await db.feedPollState(id).failures == 2)
    #expect(try await db.feedPollState(id).backoff == interval * 2)
    #expect(await http.requests.last?.etag == "v1")
    #expect(await http.requests.last?.modified == "date")
    // Backoff applies to Refresh All too: there is no manual bypass.
    clock.advance(interval)
    let waiting = try await restarted.refreshAllFeeds()
    #expect(waiting.checked == 0 && waiting.skipped.map(\.subscriptionId) == [id])
    #expect(await http.requests.count == attempts + 1)
    clock.advance(interval)
    await http.configure([PublisherResponse(status: 304)])
    try await restarted.refresh()
    #expect(await http.requests.count == attempts + 2)
    #expect(try await db.feedPollState(id).failures == 0)
    #expect(try await db.readCatalogueFixture().episodes.count == 1)
    let successAttempts = await http.requests.count
    try await restarted.refresh()
    #expect(await http.requests.count == successAttempts)
    #expect(FeedPollState(etag: nil, lastModified: nil, checkedAt: nil, failures: 100, lastError: nil).backoff == 86_400_000)
}

@Test func failedFeedKeepsCachedEpisodesAndDoesNotBlockOtherFeeds() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let bad = try await library.subscribe("https://bad.example/rss")
    let good = try await library.subscribe("https://good.example/rss")
    let before = try await db.readCatalogueFixture().episodes
    clock.advance(interval)
    await http.configure(failHosts: ["bad.example"])
    await #expect(throws: (any Error).self) { try await library.refresh() }
    #expect(try await db.readCatalogueFixture().episodes == before)
    #expect(try await db.feedPollState(bad.id).failures == 1)
    #expect(try await db.feedPollState(good.id).failures == 0)
    #expect(try await db.feedPollState(good.id).checkedAt == clock.now())
    #expect(await http.requests.count == 4)
}

@Test func refreshAllChecksOnlyDueFeedsAndReportsTheOthers() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let early = try await library.subscribe("https://early.example/rss")
    clock.advance(20 * 60_000)
    let late = try await library.subscribe("https://late.example/rss")
    // A new Subscription's first fetch is the only check that ignores the interval.
    let none = try await library.refreshAllFeeds()
    #expect(none.checked == 0 && none.skipped.count == 2)
    #expect(await http.requests.count == 2)
    clock.advance(10 * 60_000)
    let summary = try await library.refreshAllFeeds { _, _ in }
    #expect(summary.checked == 1 && summary.notModified + summary.updated == 1)
    #expect(summary.skipped == [SkippedFeed(subscriptionId: late.id, checkedAt: 20 * 60_000 + 1_000)])
    #expect(await http.requests.last?.feed == early.feedUrl)
    // The synced interval applies to every check; a longer one holds back both feeds.
    try await db.record(.setFeedRefreshInterval(minutes: 120), at: clock.now())
    clock.advance(interval)
    #expect(try await library.refreshAllFeeds().skipped.count == 2)
}

@Test func standaloneSingleFeedRefreshObeysTheIntervalAndLeavesOtherFeedsAlone() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    await http.configure([PublisherResponse(data: Data(pollXML.utf8), etag: "v1")])
    let target = try await library.subscribe("https://target.example/rss")
    let other = try await library.subscribe("https://other.example/rss")
    let otherState = try await db.feedPollState(other.id)
    let notDue = try await library.refreshSubscription(target.id)
    #expect(notDue.checked == 0 && notDue.skipped == [SkippedFeed(subscriptionId: target.id, checkedAt: clock.now())])
    #expect(await http.requests.count == 2)
    clock.advance(interval)
    await http.configure(failHosts: ["target.example"])
    await #expect(throws: FeedRefreshFailure.publisherFailed) { try await library.refreshSubscription(target.id) }
    #expect(try await db.feedPollState(target.id).failures == 1)
    // One failure backs off 30 minutes, no longer than the interval.
    clock.advance(interval)
    let updated = pollXML.replacingOccurrences(of: "<guid>one</guid>", with: "<guid>two</guid>")
    await http.configure([PublisherResponse(data: Data(updated.utf8), etag: "v2")])
    #expect(try await library.refreshSubscription(target.id).updated == 1)
    #expect(await http.requests.suffix(2).allSatisfy { $0.feed == target.feedUrl && $0.etag == "v1" })
    #expect(await http.requests.count == 4)
    #expect(try await db.feedPollState(target.id).failures == 0)
    #expect(try await db.feedPollState(target.id).etag == "v2")
    #expect(try await db.feedPollState(other.id) == otherState)
    let snapshot = try await db.readCatalogueFixture()
    #expect(snapshot.episodes.contains { $0.subscriptionId == target.id && $0.guid == "two" })
    #expect(snapshot.episodes.filter { $0.subscriptionId == other.id }.map(\.guid) == ["one"])
    try await library.unsubscribe(target.id)
    await #expect(throws: FeedRefreshFailure.subscriptionNotFound) { try await library.refreshSubscription(target.id) }
    #expect(await http.requests.count == 4)
}

@Test func sharedFeedPollDecisions() throws {
    let document = try Fixtures.document("feed-polling.json")
    #expect(document["choicesMinutes"].array.map(\.int) == FeedRefreshInterval.choices)
    #expect(document["defaultMinutes"].int == FeedRefreshInterval.defaultMinutes)
    #expect(document["minimumMinutes"].int == FeedRefreshInterval.minimumMinutes)
    for decision in document["decisions"].array {
        let checkedAt = decision["checkedAt"] == .null ? nil : decision["checkedAt"].int
        let failures = decision["failures"].int, minutes = decision["intervalMinutes"].int
        let name = decision["name"].string
        #expect(FeedPolling.isDue(checkedAt: checkedAt, failures: failures, now: decision["now"].int, intervalMinutes: minutes) == decision["due"].bool, "\(name)")
        #expect(FeedPolling.nextCheckAt(checkedAt: checkedAt, failures: failures, intervalMinutes: minutes)
                == (decision["nextCheckAt"] == .null ? nil : decision["nextCheckAt"].int), "\(name)")
    }
}

@Test func sharedStandaloneFeedPollSequence() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let clock = PollClock(), http = ConditionalPublisher()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    var id = ""
    var minutes = try Fixtures.document("feed-polling.json")["defaultMinutes"].int
    for step in try Fixtures.document("feed-polling.json")["steps"].array {
        if step["intervalMinutes"].int != minutes {
            minutes = step["intervalMinutes"].int
            try await db.record(.setFeedRefreshInterval(minutes: minutes), at: clock.now())
        }
        clock.advance(step["now"].int - clock.now())
        await http.configure([PublisherResponse(data: Data(pollXML.utf8), status: Int(step["status"].int),
            etag: step["etag"].nullableString, lastModified: step["lastModified"].nullableString)])
        let before = await http.requests.count
        let failing = step["due"].bool && step["status"].int >= 400
        switch step["trigger"].string {
        case "subscribe": id = try await library.subscribe("https://example.test/feed").id
        // Background polling and pull to refresh run the same Standalone check.
        case "scheduled":
            if failing { await #expect(throws: FeedRefreshFailure.feedsFailed(1)) { try await library.refresh() } }
            else { try await library.refresh() }
        case "manual":
            let summary = try await library.refreshAllFeeds()
            #expect(summary.failed == (failing ? 1 : 0))
            #expect(summary.skipped.map(\.subscriptionId) == (step["due"].bool ? [] : [id]))
        default: Issue.record("Unknown trigger \(step["trigger"].string)")
        }
        let requests = await http.requests
        #expect(requests.count - before == (step["due"].bool ? 1 : 0))
        if step["due"].bool {
            #expect(requests.last?.etag == step["headers"].object["if-none-match"]?.string)
            #expect(requests.last?.modified == step["headers"].object["if-modified-since"]?.string)
        }
        let state = try await db.feedPollState(id), expected = step["expected"]
        #expect(state.checkedAt == expected["checkedAt"].int && state.failures == expected["failures"].int)
        #expect(state.etag == expected["etag"].nullableString && state.lastModified == expected["lastModified"].nullableString)
        #expect(state.backoff == expected["backoff"].int && state.nextCheckAt(intervalMinutes: minutes) == expected["nextCheckAt"].int)
    }
}
