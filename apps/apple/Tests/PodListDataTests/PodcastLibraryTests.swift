import Foundation
import Testing
import ProtocolTestSupport
import PodListDomain
@testable import PodListData

private struct FeedHTTP: PublisherReader {
    func read(_ url: URL) async throws -> Data {
        Data("<rss><channel><title>A &amp; B</title><item><guid>one</guid><title>Episode</title><enclosure url='https://example.com/audio.mp3'/></item><item><guid>two</guid><title>Another</title><enclosure url='https://example.com/2.mp3'/></item></channel></rss>".utf8)
    }
}
@Test func podcastCanBeReadAndOneEpisodeBroughtBeforeSubscribing() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let library = PodcastLibrary(database: db, publisher: FeedHTTP())
    let feed = "https://example.com/rss"
    #expect(try await library.readPodcast(feed).episodes.count == 2)
    #expect(try await db.readCatalogueFixture().episodes.isEmpty)
    #expect(try await library.search(feed).first?.title == "A & B")
    let id = try await library.bringEpisode(feed, guid: "one")
    #expect(try await db.readCatalogueFixture().episodes.count == 1)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt != nil)
    try await db.record(.addEntry(playlistId: defaultPlaylistId, episodeId: id, placement: .last), at: 1)
    let sub = try await library.subscribe(feed)
    #expect(sub.unsubscribedAt == nil)
    #expect(try await db.readCatalogueFixture().episodes.count == 2)
    #expect(try await library.bringEpisode(feed, guid: "one") == id)
    try await library.refresh()
    #expect(try await db.readCatalogueFixture().episodes.count == 2)
    try await library.unsubscribe(sub.id)
    _ = try await library.subscribe(feed)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.id == sub.id)
    #expect(try await db.outbox().isEmpty)
}
@Test func opmlExportEscapesAndOmitsRemovedSubscriptions() throws {
    let sub = Subscription(id: "s", feedUrl: "https://example.com/feed?a=1&b=2", title: "A < B & ‘C’ \"D\"", author: nil, description: nil, artwork: nil, subscribedAt: 0, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    var removed = sub; removed.id = "r"; removed.feedUrl = "https://removed"; removed.unsubscribedAt = 2
    #expect(try OPML.parse(OPML.generate([sub, removed])) == [sub.feedUrl])
}

@Test(arguments: try Fixtures.document("opml.json")["cases"].array)
func opmlImportVector(_ vector: JSON) throws {
    // Byte cases are files saved in another encoding; they go through the file import decode.
    func read() throws -> String {
        guard let bytes = vector.object["bytes"] else { return vector["xml"].string }
        let text = try OPML.decode(try #require(Data(base64Encoded: bytes.string)))
        if let expected = vector.object["text"] { #expect(text == expected.string) }
        return text
    }
    if let reason = vector.object["rejection"] {
        do {
            _ = try OPML.parse(read())
            Issue.record("Accepted malformed OPML: \(vector["name"].string)")
        } catch let failure as OPMLFailure {
            #expect(failure.message == reason.string)
        }
    } else {
        #expect(try OPML.parse(read()) == vector["feedUrls"].array.map(\.string))
    }
}

private actor LibraryHTTPFixture: SyncTransport {
    var paths: [String] = []
    var refreshFailureStatus: Int?
    var notModified = false
    var notDue = false
    func failRefresh(with status: Int?) { refreshFailureStatus = status }
    func useNotModified() { notModified = true }
    /// Protocol v8 responses: feeds that weren't due are reported, not checked.
    func useNotDue() { notDue = true }
    let sub = Subscription(id: "server-s", feedUrl: "https://example.com/rss", title: "Podcast", author: nil, description: nil, artwork: nil, subscribedAt: 1, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    var episode: Episode { Episode(id: "server-e", subscriptionId: sub.id, guid: "one", title: "Episode", description: "", published: 0, duration: nil, audioUrl: "https://example.com/audio.mp3", artwork: nil, chapters: [], audioUpdatedAt: nil) }
    func request(method: String, path: String, body: String?) async throws -> String {
        paths.append(method + " " + path)
        if path.hasPrefix("/api/directory/search") { return #"[{"title":"Podcast","author":null,"feedUrl":"https://example.com/rss","artworkUrl":null,"source":"feed"}]"# }
        switch path {
        case "/api/library/refresh":
            #expect(body == nil)
            return notDue ? #"{"checked":1,"updated":1,"notModified":0,"failed":0,"skipped":[{"subscriptionId":"a","checkedAt":5},{"subscriptionId":"b","checkedAt":6}]}"#
                : #"{"checked":4,"updated":2,"notModified":1,"failed":1}"#
        case "/api/subscriptions/server%2Fs%3F/refresh":
            #expect(body == nil)
            if let refreshFailureStatus { throw HttpFailure(status: refreshFailureStatus) }
            if notDue { return #"{"_tag":"NotDue","checkedAt":1234}"# }
            return notModified ? #"{"_tag":"NotModified"}"# : #"{"_tag":"Updated","added":2,"changed":3}"#
        case "/api/podcasts/read":
            return try ProtocolJSON.encode(FeedParser.parse("<rss><channel><title>Podcast</title><item><guid>one</guid><title>Episode</title><enclosure url='https://example.com/audio.mp3'/></item></channel></rss>"))
        case "/api/subscriptions": return try ProtocolJSON.encode(sub)
        case "/api/subscriptions/server%2Ds":
            var removed = sub; removed.unsubscribedAt = 2; return try ProtocolJSON.encode(removed)
        case "/api/podcasts/episodes": return #"{"subscriptionId":"server-s","episodeId":"server-e"}"#
        case "/api/devices": return body!
        case let p where p.hasPrefix("/api/sync/pull"):
            return try ProtocolJSON.encode(PullPage(cursor: 1, snapshot: .initial(), operations: []))
        case let p where p.hasPrefix("/api/library/changes"):
            return try ProtocolJSON.encode(LibraryPage(cursor: 1, subscriptions: [sub], episodes: [episode], more: false))
        default: throw SyncResponseFailure("Unexpected request: " + path)
        }
    }
}

@Test func serverFeedRefreshPostsWithoutPayloadAndDecodesResults() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let http = LibraryHTTPFixture()
    let source = PodcastLibrary(database: db, transport: http)
    let summary = try await source.refreshAllFeeds()
    #expect(summary == RefreshSummary(checked: 4, updated: 2, notModified: 1, failed: 1))
    #expect(try await source.refreshSubscription("server/s?").updated == 1)
    await http.useNotModified()
    #expect(try await source.refreshSubscription("server/s?").notModified == 1)
    await http.useNotDue()
    #expect(try await source.refreshSubscription("server/s?")
            == RefreshSummary(checked: 0, updated: 0, notModified: 0, failed: 0, skipped: [SkippedFeed(subscriptionId: "server/s?", checkedAt: 1234)]))
    #expect(try await source.refreshAllFeeds() == RefreshSummary(checked: 1, updated: 1, notModified: 0, failed: 0,
        skipped: [SkippedFeed(subscriptionId: "a", checkedAt: 5), SkippedFeed(subscriptionId: "b", checkedAt: 6)]))
    #expect(await http.paths == [
        "POST /api/library/refresh",
        "POST /api/subscriptions/server%2Fs%3F/refresh",
        "POST /api/subscriptions/server%2Fs%3F/refresh",
        "POST /api/subscriptions/server%2Fs%3F/refresh",
        "POST /api/library/refresh"
    ])
}

@Test func serverFeedRefreshMapsSubscriptionAndPublisherErrors() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let http = LibraryHTTPFixture()
    let source = PodcastLibrary(database: db, transport: http)
    await http.failRefresh(with: 404)
    await #expect(throws: FeedRefreshFailure.subscriptionNotFound) { try await source.refreshSubscription("server/s?") }
    await http.failRefresh(with: 502)
    await #expect(throws: FeedRefreshFailure.publisherFailed) { try await source.refreshSubscription("server/s?") }
    await http.failRefresh(with: 503)
    await #expect(throws: HttpFailure.self) { try await source.refreshSubscription("server/s?") }
}

@Test(arguments: [
    ("POST", "/api/library/refresh", 600),
    ("POST", "/api/subscriptions/import", 120),
    ("POST", "/api/subscriptions/bring-over", 120),
    ("POST", "/api/subscriptions/server%2Fs%3F/refresh", 30),
    ("GET", "/api/directory/search?q=Market%20Hours", 30),
    ("POST", "/api/subscriptions", 30),
    ("POST", "/api/podcasts/read", 30),
    ("POST", "/api/podcasts/episodes", 30),
    ("GET", "/api/sync/pull?since=0", 10),
    ("POST", "/api/sync/push", 10),
    ("GET", "/api/library/changes?since=0", 10),
    ("POST", "/api/devices", 10),
    ("GET", "/api/health", 2),
    ("GET", "/api/library/refresh", 2),
    ("GET", "/api/directory/search-other?q=podcast", 2)
])
func serverTimeoutsMatchRequestWork(method: String, path: String, seconds: Int) {
    #expect(HttpTransport.timeout(method: method, path: path) == TimeInterval(seconds))
}

@Test func serverLibraryUsesExistingEndpointsAndBringsMetadataBeforeStateEdits() async throws {
    let db = try LocalDatabase(path: ":memory:"); try await db.ensureState()
    let http = LibraryHTTPFixture(), source = PodcastLibrary(database: db, transport: http, publisher: FeedHTTP())
    #expect(try await source.search("science & stories").count == 1)
    #expect(try await source.readPodcast("https://example.com/rss").episodes.count == 1)
    let sub = try await source.subscribe("https://example.com/rss")
    #expect(sub.id == "server-s")
    let id = try await source.bringEpisode(sub.feedUrl, guid: "one")
    let imported = try await db.readCatalogueFixture()
    #expect(id == "server-e" && imported.episodes.first?.id == id)
    try await source.unsubscribe(sub.id)
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt == 2)
    #expect(try await db.outbox().isEmpty)
    let paths = await http.paths
    #expect(paths.contains("GET /api/directory/search?q=science%20%26%20stories"))
    #expect(paths.contains("POST /api/podcasts/episodes"))
}

private actor PausedPublisher: PublisherReader {
    private var shouldPause = false
    private var suspended: CheckedContinuation<Void, Never>?
    private var waiter: CheckedContinuation<Void, Never>?
    func holdNext() { shouldPause = true }
    func waitForRead() async { if suspended != nil { return }; await withCheckedContinuation { waiter = $0 } }
    func release() { suspended?.resume(); suspended = nil }
    func read(_ url: URL) async throws -> Data {
        if shouldPause {
            shouldPause = false
            await withCheckedContinuation { continuation in suspended = continuation; waiter?.resume(); waiter = nil }
        }
        return try await FeedHTTP().read(url)
    }
}
@Test func standaloneRefreshDoesNotReactivateAnUnsubscribedPodcast() async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true); try await db.ensureState()
    let publisher = PausedPublisher()
    let library = PodcastLibrary(database: db, publisher: publisher)
    let sub = try await library.subscribe("https://example.com/rss")
    await publisher.holdNext()
    // The feed is due again once the interval has passed.
    let later = PodcastLibrary(database: db, publisher: publisher, now: { Int64(Date().timeIntervalSince1970 * 1000) + FeedPolling.minimumInterval })
    let refreshing = Task { try await later.refresh() }
    await publisher.waitForRead()
    try await library.unsubscribe(sub.id)
    await publisher.release(); try await refreshing.value
    #expect(try await db.readLibraryMetadata().subscriptions.first?.unsubscribedAt != nil)
    #expect(try await db.readCatalogueFixture().episodes.count == 2)
}

private actor EmptyFeedLookup: SyncTransport {
    private var failed = true
    private(set) var paths: [String] = []
    func recover() { failed = false }
    func request(method: String, path: String, body: String?) async throws -> String {
        paths.append(path)
        if path.hasPrefix("/api/directory/search") { return "[]" }
        if failed { throw SyncResponseFailure("Could not read the feed. Try again") }
        return try ProtocolJSON.encode(FeedParser.parse("<rss><channel><title>Recovered</title></channel></rss>"))
    }
}

@Test func failedConnectedFeedLookupExplainsFailureAndCanRetry() async throws {
    let db = try LocalDatabase(path: ":memory:")
    let transport = EmptyFeedLookup()
    let source = PodcastLibrary(database: db, transport: transport)
    await #expect(throws: SyncResponseFailure.self) { try await source.search("https://example.com/rss") }
    await transport.recover()
    #expect(try await source.search("https://example.com/rss").first?.title == "Recovered")
    #expect(try await source.search("no directory matches").isEmpty)
    #expect(await transport.paths.filter { $0 == "/api/podcasts/read" }.count == 2)
}

private struct RecordedDirectory: PublisherReader {
    let body: Data
    func read(_ url: URL) async throws -> Data {
        #expect(url.host == "itunes.apple.com")
        return body
    }
}

@Test(arguments: try Fixtures.document("directory-search.json")["cases"].array)
func sharedAppleDirectoryResults(_ vector: JSON) async throws {
    let db = try LocalDatabase(path: ":memory:", standalone: true)
    let publisher = try RecordedDirectory(body: JSONEncoder().encode(vector["response"]))
    let library = PodcastLibrary(database: db, publisher: publisher)
    #expect(try await library.search("podcasts") == vector["standalone"].decode([DirectoryPodcast].self))
}

@Test func serverRefreshAllFeedsWithProgressUsesBatchEndpoint() async throws {
    let db = try LocalDatabase(path: ":memory:")
    try await db.ensureState()
    let http = LibraryHTTPFixture()
    let sub1 = Subscription(id: "s1", feedUrl: "https://example.com/1", title: "One", author: nil, description: nil, artwork: nil, subscribedAt: 1, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    let sub2 = Subscription(id: "s2", feedUrl: "https://example.com/2", title: "Two", author: nil, description: nil, artwork: nil, subscribedAt: 1, unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
    try await db.upsertLibrary(subscriptions: [sub1, sub2], episodes: [])
    let source = PodcastLibrary(database: db, transport: http)
    actor ProgressRecorder { var calls: [(Int, Int)] = []; func record(_ a: Int, _ b: Int) { calls.append((a, b)) } }
    let recorder = ProgressRecorder()
    let summary = try await source.refreshAllFeeds { completed, total in await recorder.record(completed, total) }
    #expect(summary == RefreshSummary(checked: 4, updated: 2, notModified: 1, failed: 1))
    #expect(await http.paths == ["POST /api/library/refresh"])
    let recorded = await recorder.calls
    #expect(recorded.count == 1 && recorded[0] == (4, 4))
}

@Test func directorySearchThumbnailRewritesLargeAppleCDNVariantsOnly() {
    let apple600 = DirectoryPodcast(
        title: "Show", author: "Host", feedUrl: "https://example.test/rss",
        artworkUrl: "https://is1-ssl.mzstatic.com/image/thumb/Podcasts126/v4/ab/cd/ef/mza_1.png/600x600bb.jpg"
    )
    #expect(apple600.thumbnailArtworkUrl == "https://is1-ssl.mzstatic.com/image/thumb/Podcasts126/v4/ab/cd/ef/mza_1.png/200x200bb.jpg")
    #expect(apple600.artworkUrl?.hasSuffix("/600x600bb.jpg") == true)

    let apple100 = DirectoryPodcast(
        title: "Small", author: nil, feedUrl: "https://example.test/small",
        artworkUrl: "https://is1-ssl.mzstatic.com/image/thumb/x/100x100bb.jpg"
    )
    #expect(apple100.thumbnailArtworkUrl == apple100.artworkUrl)

    let nonApple = DirectoryPodcast(
        title: "Other", author: nil, feedUrl: "https://example.test/other",
        artworkUrl: "https://cdn.example.com/600x600bb.jpg"
    )
    #expect(nonApple.thumbnailArtworkUrl == "https://cdn.example.com/600x600bb.jpg")
}
