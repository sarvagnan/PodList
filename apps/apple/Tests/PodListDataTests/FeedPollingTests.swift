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

@Test func conditional304PreservesEpisodesAndValidatorsAndClearsFailures() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let sub = try await library.subscribe("https://feed.example/rss")
    await http.configure([PublisherResponse(data: Data(pollXML.utf8), etag: "\"version-1\"", lastModified: "Mon, 09 Nov 2026 10:00:00 GMT")])
    try await library.refresh()
    let before = try await db.readCatalogueFixture().episodes
    try await db.failFeedPoll(sub.id, at: clock.now(), error: "temporary")
    await http.configure([PublisherResponse(data: Data("not XML".utf8), status: 304)])
    clock.advance(100)
    try await library.refresh() // Explicit refresh bypasses the persisted failure deadline.
    #expect(try await db.readCatalogueFixture().episodes == before)
    let state = try await db.feedPollState(sub.id)
    #expect(state.etag == "\"version-1\"" && state.lastModified == "Mon, 09 Nov 2026 10:00:00 GMT")
    #expect(state.failures == 0 && state.lastError == nil && state.checkedAt == clock.now())
    #expect(await http.requests.last?.etag == state.etag)
    #expect(await http.requests.last?.modified == state.lastModified)
    // A replacement 200 with no validators clears old values, rather than reusing stale validators.
    await http.configure([PublisherResponse(data: Data(pollXML.utf8))])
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
        try await library.refresh()
        clock.advance(FeedPollState.interval)
        await http.configure(failHosts: ["bad.example"])
        await #expect(throws: (any Error).self) { try await library.refresh(respectBackoff: true) }
        #expect(try await db.feedPollState(id).failures == 1)
    }
    let db = try LocalDatabase(path: path, standalone: true)
    let restarted = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    let attempts = await http.requests.count
    clock.advance(FeedPollState.interval - 1)
    try await restarted.refresh(respectBackoff: true)
    #expect(await http.requests.count == attempts)
    clock.advance(1)
    await #expect(throws: (any Error).self) { try await restarted.refresh(respectBackoff: true) }
    #expect(try await db.feedPollState(id).failures == 2)
    #expect(try await db.feedPollState(id).backoff == FeedPollState.interval * 2)
    #expect(await http.requests.last?.etag == "v1")
    #expect(await http.requests.last?.modified == "date")
    clock.advance(FeedPollState.interval)
    try await restarted.refresh(respectBackoff: true)
    #expect(await http.requests.count == attempts + 1)
    // Explicit Refresh now bypasses backoff and clears failure state on success.
    await http.configure([PublisherResponse(status: 304)])
    try await restarted.refresh()
    #expect(try await db.feedPollState(id).failures == 0)
    #expect(try await db.readCatalogueFixture().episodes.count == 1)
    let successAttempts = await http.requests.count
    try await restarted.refresh(respectBackoff: true)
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
    await http.configure(failHosts: ["bad.example"])
    await #expect(throws: (any Error).self) { try await library.refresh() }
    #expect(try await db.readCatalogueFixture().episodes == before)
    #expect(try await db.feedPollState(bad.id).failures == 1)
    #expect(try await db.feedPollState(good.id).failures == 0)
    #expect(try await db.feedPollState(good.id).checkedAt == clock.now())
    #expect(await http.requests.count == 4)
}

@Test func standaloneSingleFeedRefreshBypassesBackoffAndLeavesOtherFeedsAlone() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let http = ConditionalPublisher(), clock = PollClock()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    await http.configure([PublisherResponse(data: Data(pollXML.utf8), etag: "v1")])
    let target = try await library.subscribe("https://target.example/rss")
    let other = try await library.subscribe("https://other.example/rss")
    let otherState = try await db.feedPollState(other.id)
    clock.advance(1)
    await http.configure(failHosts: ["target.example"])
    await #expect(throws: FeedRefreshFailure.publisherFailed) { try await library.refreshSubscription(target.id) }
    #expect(try await db.feedPollState(target.id).failures == 1)
    let updated = pollXML.replacingOccurrences(of: "<guid>one</guid>", with: "<guid>two</guid>")
    await http.configure([PublisherResponse(data: Data(updated.utf8), etag: "v2")])
    try await library.refreshSubscription(target.id)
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

@Test func sharedStandaloneFeedPollSequence() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    try await db.ensureState()
    let clock = PollClock(), http = ConditionalPublisher()
    let library = PodcastLibrary(database: db, publisher: http, now: { clock.now() })
    var id = ""
    for (i, step) in try Fixtures.document("feed-polling.json")["standalone"].array.enumerated() {
        clock.advance(step["now"].int - clock.now())
        await http.configure([PublisherResponse(data: Data(pollXML.utf8), status: Int(step["status"].int),
            etag: step["etag"].nullableString, lastModified: step["lastModified"].nullableString)])
        let before = await http.requests.count
        if i == 0 { id = try await library.subscribe("https://example.test/feed").id }
        else if step["due"].bool && step["status"].int >= 400 {
            await #expect(throws: FeedRefreshFailure.feedsFailed(1)) { try await library.refresh(respectBackoff: step["automatic"].bool) }
        } else { try await library.refresh(respectBackoff: step["automatic"].bool) }
        let requests = await http.requests
        #expect(requests.count - before == (step["due"].bool ? 1 : 0))
        if step["due"].bool {
            #expect(requests.last?.etag == step["headers"].object["if-none-match"]?.string)
            #expect(requests.last?.modified == step["headers"].object["if-modified-since"]?.string)
        }
        let state = try await db.feedPollState(id), expected = step["expected"]
        #expect(state.checkedAt == expected["checkedAt"].int && state.failures == expected["failures"].int)
        #expect(state.etag == expected["etag"].nullableString && state.lastModified == expected["lastModified"].nullableString)
        #expect(state.backoff == expected["backoff"].int && state.nextCheckAt == expected["nextCheckAt"].int)
    }
}
