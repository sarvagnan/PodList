import Foundation
import PodListCore
import PodListDomain

public struct DirectoryPodcast: Codable, Equatable, Identifiable, Sendable {
    public let title: String
    public let author: String?
    public let feedUrl: String
    public let artworkUrl: String?
    public var id: String { feedUrl }

    /// Smaller thumbnail URL for compact (48 pt) search list rows. Rewrites Apple CDN
    /// `600x600bb` artwork variants to `200x200bb` while preserving `artworkUrl` for protocol parity.
    public var thumbnailArtworkUrl: String? {
        guard let artworkUrl else { return nil }
        return Self.searchThumbnailURL(artworkUrl)
    }

    public static func searchThumbnailURL(_ raw: String) -> String {
        guard let url = URL(string: raw),
              let host = url.host?.lowercased(),
              host.hasSuffix(".mzstatic.com") || host == "mzstatic.com" else {
            return raw
        }
        return raw.replacing(#/\/(\d+)x(\d+)bb\./#) { match in
            let w = Int(match.1) ?? 0
            let h = Int(match.2) ?? 0
            return max(w, h) > 200 ? "/200x200bb." : String(match.0)
        }
    }
}

/// A feed a refresh left alone because the Library's interval (or backoff) hasn't passed.
public struct SkippedFeed: Decodable, Equatable, Sendable {
    public let subscriptionId: String
    /// When the feed was last checked, epoch milliseconds.
    public let checkedAt: Int64
    public init(subscriptionId: String, checkedAt: Int64) { self.subscriptionId = subscriptionId; self.checkedAt = checkedAt }
}

public struct RefreshSummary: Decodable, Equatable, Sendable {
    /// The feeds actually fetched; skipped feeds don't count.
    public let checked: Int
    public let updated: Int
    public let notModified: Int
    public let failed: Int
    /// Feeds that weren't due. Servers older than protocol v8 never report any.
    public let skipped: [SkippedFeed]
    /// Paired requests that returned 404. Keep them in the failure count until
    /// a successful sync confirms which subscriptions were removed by a peer.
    public let missingSubscriptionIDs: [String]
    public init(checked: Int, updated: Int, notModified: Int, failed: Int, skipped: [SkippedFeed] = [], missingSubscriptionIDs: [String] = []) {
        self.checked = checked; self.updated = updated; self.notModified = notModified; self.failed = failed; self.skipped = skipped
        self.missingSubscriptionIDs = missingSubscriptionIDs
    }
    private enum CodingKeys: String, CodingKey { case checked, updated, notModified, failed, skipped }
    public init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        self.init(checked: try c.decode(Int.self, forKey: .checked), updated: try c.decode(Int.self, forKey: .updated),
                  notModified: try c.decode(Int.self, forKey: .notModified), failed: try c.decode(Int.self, forKey: .failed),
                  skipped: try c.decodeIfPresent([SkippedFeed].self, forKey: .skipped) ?? [])
    }
}

public enum FeedRefreshFailure: Error, Equatable, Sendable {
    case subscriptionNotFound, publisherFailed, inProgress, feedsFailed(Int)
}

private enum RefreshResult: String, Decodable {
    case updated = "Updated"
    case notModified = "NotModified"
    /// Protocol v8: the feed wasn't checked because it isn't due.
    case notDue = "NotDue"
}

public struct PublisherResponse: Sendable {
    public let data: Data
    public let status: Int
    public let etag: String?
    public let lastModified: String?
    public init(data: Data = Data(), status: Int = 200, etag: String? = nil, lastModified: String? = nil) {
        self.data = data; self.status = status; self.etag = etag; self.lastModified = lastModified
    }
}

public protocol PublisherReader: Sendable {
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse
    func read(_ url: URL) async throws -> Data
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data
    func readRange(_ url: URL, offset: Int, length: Int) async throws -> Data
}
public extension PublisherReader {
    func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse {
        PublisherResponse(data: try await read(url))
    }
    func readPrefix(_ url: URL, bytes: Int) async throws -> Data { Data(try await read(url).prefix(bytes)) }
    func readRange(_ url: URL, offset: Int, length: Int) async throws -> Data {
        guard offset >= 0, length > 0 else { return Data() }
        let data = try await readPrefix(url, bytes: offset + length)
        guard data.count > offset else { return Data() }
        return Data(data.dropFirst(offset).prefix(length))
    }
}
public struct PublisherHTTP: PublisherReader {
    public init() {}
    static var sharedSession: URLSession { PublisherSession.shared.session }
    static func accepts(_ url: URL) -> Bool {
        ["http", "https"].contains(url.scheme?.lowercased() ?? "") && url.host?.isEmpty == false && url.user == nil && url.password == nil
    }
    public func read(_ url: URL) async throws -> Data { try await fetch(url, limit: FeedParser.sizeLimit, prefix: false).data }
    public func readPrefix(_ url: URL, bytes: Int) async throws -> Data {
        guard bytes > 0 else { return Data() }
        return try await fetch(url, limit: bytes, prefix: true, range: 0...(bytes - 1)).data
    }
    public func readRange(_ url: URL, offset: Int, length: Int) async throws -> Data {
        guard offset >= 0, length > 0 else { return Data() }
        let end = offset + length - 1
        let response = try await fetch(url, limit: length, prefix: true, range: offset...end, fullFallbackLimit: end + 1)
        if response.status == 416 { return Data() }
        if response.status == 200 {
            guard response.data.count > offset else { return Data() }
            return Data(response.data.dropFirst(offset).prefix(length))
        }
        return response.data
    }
    public func readFeed(_ url: URL, etag: String?, lastModified: String?) async throws -> PublisherResponse {
        try await fetch(url, limit: FeedParser.sizeLimit, prefix: false, etag: etag, lastModified: lastModified)
    }
    private func fetch(_ url: URL, limit: Int, prefix: Bool, range: ClosedRange<Int>? = nil,
                       fullFallbackLimit: Int? = nil, etag: String? = nil, lastModified: String? = nil) async throws -> PublisherResponse {
        guard Self.accepts(url) else { throw SyncResponseFailure("Enter an HTTP or HTTPS feed address") }
        var request = URLRequest(url: url); request.timeoutInterval = 30
        if let range { request.setValue("bytes=\(range.lowerBound)-\(range.upperBound)", forHTTPHeaderField: "Range") }
        request.setValue("PodList/1.0", forHTTPHeaderField: "User-Agent")
        request.setValue(etag, forHTTPHeaderField: "If-None-Match")
        request.setValue(lastModified, forHTTPHeaderField: "If-Modified-Since")
        request.cachePolicy = .reloadIgnoringLocalCacheData
        let (data, response) = try await PublisherSession.shared.data(
            for: request, limit: limit, fullFallbackLimit: fullFallbackLimit, prefix: prefix
        )
        guard let http = response as? HTTPURLResponse else { throw SyncResponseFailure("Invalid publisher response") }
        if http.statusCode == 304 || http.statusCode == 416 { return PublisherResponse(status: http.statusCode) }
        guard (200...299).contains(http.statusCode) else { throw SyncResponseFailure("Could not read the feed. Try again") }
        return PublisherResponse(data: data, status: http.statusCode, etag: http.value(forHTTPHeaderField: "ETag"), lastModified: http.value(forHTTPHeaderField: "Last-Modified"))
    }
}

/// One shared URLSession for all publisher HTTP requests (feeds, chapters, artwork), enabling
/// HTTP/2 multiplexing and TLS session reuse while enforcing strict per-request byte limits and
/// clean redirect handling.
private final class PublisherSession: Sendable {
    static let shared = PublisherSession()
    let session: URLSession
    private let delegate: Delegate

    private final class Transfer {
        var limit: Int
        let fullFallbackLimit: Int?
        let prefix: Bool
        var data = Data()
        var response: URLResponse?
        var continuation: CheckedContinuation<(Data, URLResponse), any Error>?
        var outcome: Result<(Data, URLResponse), any Error>?
        init(limit: Int, fullFallbackLimit: Int?, prefix: Bool) {
            self.limit = limit
            self.fullFallbackLimit = fullFallbackLimit
            self.prefix = prefix
        }
    }

    private final class Delegate: NSObject, URLSessionDataDelegate, @unchecked Sendable {
        private let lock = NSLock()
        private var transfers: [Int: Transfer] = [:]

        func register(_ transfer: Transfer, for taskIdentifier: Int) {
            lock.withLock { transfers[taskIdentifier] = transfer }
        }

        func start(_ task: URLSessionDataTask, transfer: Transfer,
                   continuation: CheckedContinuation<(Data, URLResponse), any Error>) {
            let early = lock.withLock { () -> Result<(Data, URLResponse), any Error>? in
                if transfer.outcome == nil { transfer.continuation = continuation }
                return transfer.outcome
            }
            if let early { continuation.resume(with: early) } else { task.resume() }
        }

        private func finish(_ taskIdentifier: Int, _ result: Result<(Data, URLResponse), any Error>) {
            lock.withLock { () -> CheckedContinuation<(Data, URLResponse), any Error>? in
                guard let transfer = transfers.removeValue(forKey: taskIdentifier), transfer.outcome == nil else { return nil }
                transfer.outcome = result
                defer { transfer.continuation = nil }
                return transfer.continuation
            }?.resume(with: result)
        }

        func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
            guard let url = request.url, PublisherHTTP.accepts(url) else {
                completionHandler(nil)
                return
            }
            var cleaned = request
            cleaned.setValue(nil, forHTTPHeaderField: "Authorization")
            cleaned.setValue(nil, forHTTPHeaderField: "Cookie")
            completionHandler(cleaned)
        }

        func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                        completionHandler: @escaping @Sendable (URLSession.ResponseDisposition) -> Void) {
            guard let status = (response as? HTTPURLResponse)?.statusCode, (200...299).contains(status) else {
                finish(dataTask.taskIdentifier, .success((Data(), response)))
                completionHandler(.cancel)
                return
            }
            lock.withLock {
                if let transfer = transfers[dataTask.taskIdentifier] {
                    if status == 200, let fallback = transfer.fullFallbackLimit {
                        transfer.limit = fallback
                    }
                    transfer.response = response
                }
            }
            completionHandler(.allow)
        }

        func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive chunk: Data) {
            let outcome: Result<(Data, URLResponse), any Error>? = lock.withLock {
                guard let transfer = transfers[dataTask.taskIdentifier], transfer.outcome == nil else { return nil }
                let room = transfer.limit - transfer.data.count
                if chunk.count <= room { transfer.data.append(chunk); return nil }
                guard transfer.prefix, let response = transfer.response else {
                    return .failure(SyncResponseFailure("Publisher response is too large"))
                }
                transfer.data.append(chunk.prefix(room))
                return .success((transfer.data, response))
            }
            guard let outcome else { return }
            dataTask.cancel()
            finish(dataTask.taskIdentifier, outcome)
        }

        func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
            let snapshot: (Data, URLResponse?)? = lock.withLock {
                guard let transfer = transfers[task.taskIdentifier] else { return nil }
                return (transfer.data, transfer.response)
            }
            guard let (data, response) = snapshot else { return }
            if let error { finish(task.taskIdentifier, .failure(error)) }
            else if let response { finish(task.taskIdentifier, .success((data, response))) }
            else { finish(task.taskIdentifier, .failure(SyncResponseFailure("Invalid publisher response"))) }
        }
    }

    init() {
        let delegate = Delegate()
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpShouldSetCookies = false
        configuration.urlCredentialStorage = nil
        configuration.httpMaximumConnectionsPerHost = 6
        self.delegate = delegate
        self.session = URLSession(configuration: configuration, delegate: delegate, delegateQueue: nil)
    }

    func data(for request: URLRequest, limit: Int, fullFallbackLimit: Int?, prefix: Bool) async throws -> (Data, URLResponse) {
        let task = session.dataTask(with: request)
        let transfer = Transfer(limit: limit, fullFallbackLimit: fullFallbackLimit, prefix: prefix)
        delegate.register(transfer, for: task.taskIdentifier)
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { continuation in
                delegate.start(task, transfer: transfer, continuation: continuation)
            }
        } onCancel: { task.cancel() }
    }
}

/// Discovery and subscription changes are requests, never queued State intentions.
public actor PodcastLibrary {
    private let db: LocalDatabase
    private let transport: (any SyncTransport)?
    private let publisher: any PublisherReader
    private let now: @Sendable () -> Int64
    private var refreshing = false
    public init(database: LocalDatabase, transport: (any SyncTransport)? = nil, publisher: any PublisherReader = PublisherHTTP(),
                now: @escaping @Sendable () -> Int64 = { Int64(Date().timeIntervalSince1970 * 1000) }) {
        db = database; self.transport = transport; self.publisher = publisher; self.now = now
    }
    private func json(_ values: [String: String]) throws -> String { String(decoding: try JSONEncoder().encode(values), as: UTF8.self) }
    private func escaped(_ text: String) -> String { text.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "" }
    public func search(_ query: String) async throws -> [DirectoryPodcast] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return [] }
        if let transport {
            let results = try ProtocolJSON.decode([DirectoryPodcast].self, from: await transport.request(method: "GET", path: "/api/directory/search?q=" + escaped(text), body: nil))
            if results.isEmpty, text.lowercased().hasPrefix("http://") || text.lowercased().hasPrefix("https://") {
                // Directory lookup can swallow feed failures. The read endpoint preserves them.
                let feed = try await readPodcast(text)
                return [DirectoryPodcast(title: feed.title, author: feed.author, feedUrl: text, artworkUrl: feed.artworkUrl)]
            }
            return results
        }
        if text.lowercased().hasPrefix("http://") || text.lowercased().hasPrefix("https://") {
            let feed = try await readPodcast(text)
            return [DirectoryPodcast(title: feed.title, author: feed.author, feedUrl: text, artworkUrl: feed.artworkUrl)]
        }
        struct Result: Decodable { let collectionName: String?; let artistName: String?; let feedUrl: String?; let artworkUrl600: String?; let artworkUrl100: String? }
        struct Response: Decodable { let results: [Result] }
        let url = URL(string: "https://itunes.apple.com/search?media=podcast&entity=podcast&limit=30&term=" + escaped(text))!
        var seen = Set<String>()
        func nonBlank(_ value: String?) -> String? {
            guard let value, !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return nil }
            return value
        }
        return try JSONDecoder().decode(Response.self, from: await publisher.read(url)).results.compactMap { result in
            guard let feed = result.feedUrl, let address = URL(string: feed), PublisherHTTP.accepts(address),
                  seen.insert(feed).inserted else { return nil }
            return DirectoryPodcast(title: nonBlank(result.collectionName) ?? feed, author: nonBlank(result.artistName),
                                    feedUrl: feed, artworkUrl: nonBlank(result.artworkUrl600) ?? nonBlank(result.artworkUrl100))
        }
    }
    public func readPodcast(_ feed: String) async throws -> ParsedFeed {
        if let transport {
            let parsed = try ProtocolJSON.decode(ParsedFeed.self, from: await transport.request(method: "POST", path: "/api/podcasts/read", body: json(["feedUrl": feed])))
            // Rust gets the links with the catalogue.
            if db.shared == nil { try await db.cachePublisherLinks(feed, parsed: parsed, preserveMissing: true) }
            return parsed
        }
        guard let url = URL(string: feed) else { throw SyncResponseFailure("Invalid feed address") }
        let data = try await publisher.read(url)
        guard let xml = String(data: data, encoding: .utf8) else { throw SyncResponseFailure("Feed is not UTF-8") }
        let parsed = try FeedParser.parse(xml)
        if db.shared == nil { try await db.cachePublisherLinks(feed, parsed: parsed) }
        return parsed
    }
    public func subscribe(_ feed: String) async throws -> Subscription {
        if let transport {
            let sub = try ProtocolJSON.decode(Subscription.self, from: await transport.request(method: "POST", path: "/api/subscriptions", body: json(["feedUrl": feed])))
            try await save(sub, using: transport); return sub
        }
        if db.shared != nil { return try await db.subscribeShared(feed) }
        if var existing = try await db.readSubscription(feedURL: feed) {
            let complete = try await db.getMeta("feedComplete:" + existing.id) == "true"
            if existing.unsubscribedAt == nil || complete {
                existing.unsubscribedAt = nil
                try await db.upsertLibrary(subscriptions: [existing], episodes: [])
                return existing
            }
        }
        guard let url = URL(string: feed) else { throw SyncResponseFailure("Invalid feed address") }
        let response = try await publisher.readFeed(url, etag: nil, lastModified: nil)
        guard (200...299).contains(response.status), let xml = String(data: response.data, encoding: .utf8) else { throw SyncResponseFailure("Could not read the feed. Try again") }
        let parsed = try FeedParser.parse(xml)
        return try await db.subscribePolledFeed(feed, parsed: parsed, response: response, at: now())
    }
    public func unsubscribe(_ id: String) async throws {
        if let transport {
            let sub = try ProtocolJSON.decode(Subscription.self, from: await transport.request(method: "DELETE", path: "/api/subscriptions/" + escaped(id), body: nil))
            try await save(sub, using: transport)
        } else if db.shared != nil {
            try await db.unsubscribeShared(id)
        } else {
            try await db.execute("UPDATE subscription SET unsubscribed_at = COALESCE(unsubscribed_at, ?) WHERE id = ?", [.integer(Int64(Date().timeIntervalSince1970 * 1000)), .text(id)])
        }
    }
    /// The server has accepted this. Rust saves only what a sync brings, so if that fails now, the next one
    /// brings it.
    private func save(_ sub: Subscription, using transport: any SyncTransport) async throws {
        guard db.shared != nil else { return try await db.upsertLibrary(subscriptions: [sub], episodes: []) }
        do { try await SyncClient(db: db, transport: transport).sync() } catch is CancellationError { throw CancellationError() } catch {}
    }
    public func bringEpisode(_ feed: String, guid: String) async throws -> String {
        if let transport {
            struct Brought: Decodable { let episodeId: String }
            let result = try ProtocolJSON.decode(Brought.self, from: await transport.request(method: "POST", path: "/api/podcasts/episodes", body: json(["feedUrl": feed, "guid": guid])))
            try await SyncClient(db: db, transport: transport).sync()
            guard try await db.hasEpisode(id: result.episodeId) else { throw SyncResponseFailure("Episode details are still loading. Try again") }
            return result.episodeId
        }
        if db.shared != nil { return try await db.bringSharedEpisode(feed, guid: guid) }
        let parsed = try await readPodcast(feed)
        guard parsed.episodes.contains(where: { $0.guid == guid }) else { throw SyncResponseFailure("Episode is no longer in the feed") }
        let sub = try await db.storePodcast(feed, parsed: parsed, subscribe: false, guid: guid)
        guard let id = try await db.episodeID(subscriptionID: sub.id, guid: guid) else {
            throw SyncResponseFailure("Episode details are still loading. Try again")
        }
        return id
    }
    /// Standalone polling checks the feeds that are due and reports failures after checking them all.
    public func refresh() async throws {
        let summary = try await pollFeeds()
        if summary.failed > 0 { throw FeedRefreshFailure.feedsFailed(summary.failed) }
    }

    public func refreshAllFeeds(progress: (@Sendable (Int, Int) async -> Void)? = nil) async throws -> RefreshSummary {
        if let transport {
            // One request per feed lets the server enforce its interval and lets Cancel
            // stop the loop before we send a request for the next publisher.
            let subscriptions = try await db.readSubscriptions(activeOnly: true)
            await progress?(0, subscriptions.count)
            var updated = 0, notModified = 0, failed = 0
            var skipped: [SkippedFeed] = []
            var missing: [String] = []
            for (index, subscription) in subscriptions.enumerated() {
                try Task.checkCancellation()
                do {
                    switch try await refreshSubscription(subscription.id, using: transport) {
                    case .updated: updated += 1
                    case .notModified: notModified += 1
                    case let .notDue(checkedAt):
                        skipped.append(SkippedFeed(subscriptionId: subscription.id, checkedAt: checkedAt))
                    }
                } catch FeedRefreshFailure.subscriptionNotFound {
                    missing.append(subscription.id)
                    failed += 1
                } catch FeedRefreshFailure.publisherFailed {
                    failed += 1
                }
                try Task.checkCancellation()
                await progress?(index + 1, subscriptions.count)
            }
            try Task.checkCancellation()
            return RefreshSummary(checked: subscriptions.count - skipped.count, updated: updated, notModified: notModified,
                                  failed: failed, skipped: skipped, missingSubscriptionIDs: missing)
        }
        return try await pollFeeds(progress: progress)
    }

    private enum SubscriptionRefresh { case updated, notModified, notDue(checkedAt: Int64) }

    private func refreshSubscription(_ id: String, using transport: any SyncTransport) async throws -> SubscriptionRefresh {
        struct Response: Decodable {
            let _tag: RefreshResult
            let added: Int?
            let changed: Int?
            let checkedAt: Int64?
        }
        do {
            let result: Response = try ProtocolJSON.decode(from: await transport.request(
                method: "POST", path: "/api/subscriptions/" + escaped(id) + "/refresh", body: nil))
            switch result._tag {
            case .updated:
                if result.added == nil || result.changed == nil { throw SyncResponseFailure() }
                return .updated
            case .notModified: return .notModified
            case .notDue:
                guard let checkedAt = result.checkedAt else { throw SyncResponseFailure() }
                return .notDue(checkedAt: checkedAt)
            }
        } catch let error as HttpFailure {
            switch error.status {
            case 404: throw FeedRefreshFailure.subscriptionNotFound
            case 502: throw FeedRefreshFailure.publisherFailed
            default: throw error
            }
        }
    }

    /// Refreshes one podcast if its feed is due. The summary says whether it was checked or skipped.
    @discardableResult
    public func refreshSubscription(_ id: String) async throws -> RefreshSummary {
        if let transport {
            return switch try await refreshSubscription(id, using: transport) {
            case .updated: RefreshSummary(checked: 1, updated: 1, notModified: 0, failed: 0)
            case .notModified: RefreshSummary(checked: 1, updated: 0, notModified: 1, failed: 0)
            case let .notDue(checkedAt):
                RefreshSummary(checked: 0, updated: 0, notModified: 0, failed: 0,
                               skipped: [SkippedFeed(subscriptionId: id, checkedAt: checkedAt)])
            }
        }
        guard !refreshing else { throw FeedRefreshFailure.inProgress }
        refreshing = true
        defer { refreshing = false }
        guard let sub = try await db.readSubscription(id: id), sub.unsubscribedAt == nil else {
            throw FeedRefreshFailure.subscriptionNotFound
        }
        if db.shared != nil {
            switch try await db.refreshShared(id) {
            case .updated: return RefreshSummary(checked: 1, updated: 1, notModified: 0, failed: 0)
            case .notModified: return RefreshSummary(checked: 1, updated: 0, notModified: 1, failed: 0)
            case let .notDue(checkedAt):
                return RefreshSummary(checked: 0, updated: 0, notModified: 0, failed: 0,
                                      skipped: [SkippedFeed(subscriptionId: id, checkedAt: checkedAt)])
            case .notSubscribed: throw FeedRefreshFailure.subscriptionNotFound
            case .failed: throw FeedRefreshFailure.publisherFailed
            }
        }
        let state = try await db.feedPollState(id)
        if let checkedAt = state.checkedAt, !state.isDue(now: now(), intervalMinutes: try await db.feedRefreshMinutes()) {
            return RefreshSummary(checked: 0, updated: 0, notModified: 0, failed: 0,
                                  skipped: [SkippedFeed(subscriptionId: id, checkedAt: checkedAt)])
        }
        let updated = try await poll(sub, state: state)
        return RefreshSummary(checked: 1, updated: updated ? 1 : 0, notModified: updated ? 0 : 1, failed: 0)
    }

    private static let maxConcurrentFeedPolls = 6

    private enum FeedFetchOutcome: Sendable {
        case fetched(Subscription, FeedPollState, ParsedFeed?, etag: String?, lastModified: String?, unchanged: Bool)
        case failed(Subscription, errorDescription: String)
    }

    private nonisolated static func fetchFeed(
        _ sub: Subscription,
        state: FeedPollState,
        publisher: any PublisherReader
    ) async throws -> FeedFetchOutcome {
        try Task.checkCancellation()
        do {
            guard let url = URL(string: sub.feedUrl) else { throw SyncResponseFailure("Invalid feed address") }
            let result = try await publisher.readFeed(url, etag: state.etag, lastModified: state.lastModified)
            let unchanged = result.status == 304
            let parsed: ParsedFeed?
            if unchanged {
                parsed = nil
            } else {
                guard (200...299).contains(result.status) else { throw SyncResponseFailure("Feed answered HTTP \(result.status)") }
                guard let xml = String(data: result.data, encoding: .utf8) else { throw SyncResponseFailure("Feed is not UTF-8") }
                parsed = try FeedParser.parse(xml)
            }
            try Task.checkCancellation()
            return .fetched(sub, state, parsed, etag: unchanged ? state.etag : result.etag,
                            lastModified: unchanged ? state.lastModified : result.lastModified, unchanged: unchanged)
        } catch {
            try Task.checkCancellation()
            if error is CancellationError { throw error }
            return .failed(sub, errorDescription: String(describing: error))
        }
    }

    /// Checks every active feed that is due under the Library's synced interval; the others are skipped.
    private func pollFeeds(progress: (@Sendable (Int, Int) async -> Void)? = nil) async throws -> RefreshSummary {
        guard !refreshing else { throw FeedRefreshFailure.inProgress }
        refreshing = true
        defer { refreshing = false }
        var updated = 0, notModified = 0, failed = 0
        var skipped: [SkippedFeed] = []
        let subscriptions = try await db.readSubscriptions(activeOnly: true)
        let intervalMinutes = try await db.feedRefreshMinutes()
        await progress?(0, subscriptions.count)

        if db.shared != nil {
            // Rust decides which are due, reads them and saves each on its own.
            try await withThrowingTaskGroup(of: (String, CoreFeedRefresh).self) { group in
                var rest = subscriptions.map(\.id).makeIterator()
                func next() { if let id = rest.next() { group.addTask { [db] in (id, try await db.refreshShared(id)) } } }
                for _ in 0..<Self.maxConcurrentFeedPolls { next() }
                while let (id, result) = try await group.next() {
                    try Task.checkCancellation()
                    switch result {
                    case .updated: updated += 1
                    case .notModified: notModified += 1
                    case let .notDue(checkedAt): skipped.append(SkippedFeed(subscriptionId: id, checkedAt: checkedAt))
                    // Unsubscribed while this ran.
                    case .notSubscribed: break
                    case .failed: failed += 1
                    }
                    await progress?(updated + notModified + failed + skipped.count, subscriptions.count)
                    next()
                }
            }
            return RefreshSummary(checked: updated + notModified + failed, updated: updated, notModified: notModified,
                                  failed: failed, skipped: skipped)
        }

        var due: [(Subscription, FeedPollState)] = []
        due.reserveCapacity(subscriptions.count)
        for sub in subscriptions {
            try Task.checkCancellation()
            let state = try await db.feedPollState(sub.id)
            if let checkedAt = state.checkedAt, !state.isDue(now: now(), intervalMinutes: intervalMinutes) {
                skipped.append(SkippedFeed(subscriptionId: sub.id, checkedAt: checkedAt))
                await progress?(updated + notModified + failed + skipped.count, subscriptions.count)
                continue
            }
            due.append((sub, state))
        }

        if !due.isEmpty {
            let publisher = self.publisher
            let concurrency = min(Self.maxConcurrentFeedPolls, due.count)
            try await withThrowingTaskGroup(of: FeedFetchOutcome.self) { group in
                var nextIndex = 0
                for _ in 0..<concurrency {
                    let (sub, state) = due[nextIndex]
                    nextIndex += 1
                    group.addTask { try await Self.fetchFeed(sub, state: state, publisher: publisher) }
                }
                while let outcome = try await group.next() {
                    try Task.checkCancellation()
                    switch outcome {
                    case let .fetched(sub, _, parsed, etag, lastModified, unchanged):
                        do {
                            try await db.commitFeedPoll(sub, parsed: parsed, etag: etag, lastModified: lastModified, at: now())
                            if unchanged { notModified += 1 } else { updated += 1 }
                        } catch {
                            try Task.checkCancellation()
                            if error is CancellationError { throw error }
                            try await db.failFeedPoll(sub.id, at: now(), error: String(describing: error))
                            failed += 1
                        }
                    case let .failed(sub, errorDescription):
                        try await db.failFeedPoll(sub.id, at: now(), error: errorDescription)
                        failed += 1
                    }
                    await progress?(updated + notModified + failed + skipped.count, subscriptions.count)
                    if nextIndex < due.count {
                        let (sub, state) = due[nextIndex]
                        nextIndex += 1
                        group.addTask { try await Self.fetchFeed(sub, state: state, publisher: publisher) }
                    }
                }
            }
        }

        return RefreshSummary(checked: updated + notModified + failed, updated: updated, notModified: notModified,
                              failed: failed, skipped: skipped)
    }

    /// Fetches one feed; true when it changed, false for 304 Not Modified.
    private func poll(_ sub: Subscription, state: FeedPollState) async throws -> Bool {
        let outcome = try await Self.fetchFeed(sub, state: state, publisher: publisher)
        switch outcome {
        case let .fetched(sub, _, parsed, etag, lastModified, unchanged):
            do {
                try await db.commitFeedPoll(sub, parsed: parsed, etag: etag, lastModified: lastModified, at: now())
                return !unchanged
            } catch {
                try Task.checkCancellation()
                if error is CancellationError { throw error }
                try await db.failFeedPoll(sub.id, at: now(), error: String(describing: error))
                throw error
            }
        case let .failed(sub, errorDescription):
            try await db.failFeedPoll(sub.id, at: now(), error: errorDescription)
            throw FeedRefreshFailure.publisherFailed
        }
    }
}

extension LocalDatabase {
    func cachePublisherLinks(_ feed: String, parsed: ParsedFeed, preserveMissing: Bool = false) throws {
        try storage.transaction {
            let subIDs = try storage.read("SELECT id FROM subscription WHERE feed_url = ?", [.text(feed)]) { $0.text(0)! }
            guard !subIDs.isEmpty else { return }
            if !preserveMissing || parsed.link != nil {
                try storage.execute("UPDATE subscription SET website_url = ?1 WHERE feed_url = ?2 AND website_url IS NOT ?1",
                                    [.optional(parsed.link), .text(feed)])
            }
            for subID in subIDs {
                for episode in parsed.episodes where !preserveMissing || episode.link != nil {
                    try storage.execute("""
                        UPDATE episode SET website_url = ?1
                        WHERE subscription_id = ?2 AND guid = ?3 AND website_url IS NOT ?1
                        """, [.optional(episode.link), .text(subID), .text(episode.guid)])
                }
            }
        }
    }
    /// One actor turn preserves feed/guid identities when Subscribe overlaps a one-Episode import.
    func storePodcast(_ feed: String, parsed: ParsedFeed, subscribe: Bool, guid: String?) throws -> Subscription {
        try storage.transaction {
            let now = Int64(Date().timeIntervalSince1970 * 1000)
            let existing = try readSubscription(feedURL: feed)
            var sub = existing ?? Subscription(id: UUID().uuidString, feedUrl: feed, title: parsed.title, author: parsed.author, description: parsed.description, artwork: parsed.artworkUrl.map(Artwork.init), subscribedAt: now, unsubscribedAt: subscribe ? nil : now, playedThreshold: nil, playbackSettings: .init(), websiteUrl: .some(parsed.link))
            sub.title = parsed.title; sub.author = parsed.author; sub.description = parsed.description; sub.artwork = parsed.artworkUrl.map(Artwork.init)
            sub.websiteUrl = .some(parsed.link)
            if subscribe { sub.unsubscribedAt = nil }
            let stored = try episodeRecords(where: guid == nil ? "e.subscription_id = ?" : "e.subscription_id = ? AND e.guid = ?",
                                            params: [.text(sub.id)] + (guid.map { [.text($0)] } ?? []), includeNotes: false)
            let byGUID = Dictionary(stored.map { ($0.episode.guid, $0) }, uniquingKeysWith: { first, _ in first })
            let byID = Dictionary(uniqueKeysWithValues: stored.map { ($0.episode.id, $0) })
            let guids = Set(parsed.episodes.map(\.guid))
            let previousOnly = stored.filter { !guids.contains($0.episode.guid) }
            let byAudio = Dictionary(grouping: previousOnly, by: { $0.episode.audioUrl })
            struct Release: Hashable { let title: String; let published: Int64 }
            let byRelease = Dictionary(grouping: previousOnly) { Release(title: $0.episode.title, published: $0.episode.published) }
            // ADR 0012: a stored Episode keeps one identity, so only the first incoming GUID claims it.
            var claimedBy: [String: String] = [:]
            let episodes = parsed.episodes.filter { guid == nil || $0.guid == guid }.reduce(into: [String: Episode]()) { result, e in
                let previous = byGUID[e.guid] ?? {
                    guard guid == nil else { return nil }
                    let matches = (byAudio[e.audioUrl] ?? []) + (byRelease[Release(title: e.title, published: e.published)] ?? [])
                    guard let first = matches.first, matches.allSatisfy({ $0.episode.id == first.episode.id }),
                          claimedBy[first.episode.id, default: e.guid] == e.guid else { return nil }
                    claimedBy[first.episode.id] = e.guid
                    return first
                }()
                let old = previous?.episode
                let replaced = old?.duration.flatMap { previous in e.duration.map { abs(previous - $0) > 30 } } == true
                result[e.guid] = Episode(id: old?.id ?? UUID().uuidString, subscriptionId: sub.id, guid: e.guid,
                    title: e.title, description: e.description, published: e.published, duration: e.duration, audioUrl: e.audioUrl,
                    artwork: e.artworkUrl.map(Artwork.init), chapters: replaced || previous?.chaptersURL != e.chaptersUrl ? [] : old?.chapters ?? [],
                    audioUpdatedAt: replaced ? now : old?.audioUpdatedAt, websiteUrl: .some(e.link))
            }
            try upsertLibrary(subscriptions: [sub], episodes: Array(episodes.values))
            for e in parsed.episodes where guid == nil || e.guid == guid {
                if let episode = episodes[e.guid] {
                    let old = byID[episode.id]
                    let reset = old?.chaptersURL != e.chaptersUrl || old?.episode.audioUpdatedAt != episode.audioUpdatedAt
                    guard reset else { continue }
                    try storage.execute("UPDATE episode SET chapters_url = ?, chapters_fetched_at = CASE WHEN ? THEN NULL ELSE chapters_fetched_at END WHERE id = ? AND (chapters_url IS NOT ?1 OR (?2 AND chapters_fetched_at IS NOT NULL))", [.optional(e.chaptersUrl), .integer(reset ? 1 : 0), .text(episode.id)])
                }
            }
            if guid == nil { try setMeta("feedComplete:" + sub.id, "true") }
            return sub
        }
    }
}

public enum OPMLFailure: Error, Equatable {
    case tooLarge, declarations, wrongDocument, missingBody
    case invalidEncoding(String), unsupportedEncoding(String)
    case syntax(line: Int)

    public var message: String {
        switch self {
        case .tooLarge: "Choose an OPML file under 8 MiB."
        case .declarations: "This OPML file contains a DTD or entity declaration. Export it without these declarations."
        case .wrongDocument: "This is not an OPML file. Export an OPML file from your other podcast app."
        case .missingBody: "This OPML file is missing its body. Export it again from your other podcast app."
        case let .invalidEncoding(name): "This OPML file contains characters that are not valid \(name). Save it as UTF-8 and try again."
        case let .unsupportedEncoding(name): "This OPML file uses the \(name) encoding, which PodList cannot read. Save it as UTF-8 and try again."
        case let .syntax(line): "This file is not valid OPML. Check the XML near line \(line)."
        }
    }
}

public enum OPML {
    public static func generate(_ subscriptions: [Subscription]) -> String {
        func escape(_ value: String) -> String {
            value.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;").replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;").replacingOccurrences(of: "'", with: "&apos;")
        }
        return "<?xml version=\"1.0\" encoding=\"UTF-8\"?><opml version=\"2.0\"><head><title>PodList subscriptions</title></head><body>" + subscriptions.filter { $0.unsubscribedAt == nil }.map { "<outline type=\"rss\" text=\"\(escape($0.title))\" xmlUrl=\"\(escape($0.feedUrl))\"/>" }.joined() + "</body></opml>"
    }
    /// The encoding named in an ASCII-compatible XML declaration, as written.
    static func declaredEncoding(_ data: Data) -> String? {
        let declaration = String(String.UnicodeScalarView(data.prefix(256).prefix { $0 != 0x3E }.map { Unicode.Scalar($0) }))
        return declaration.firstMatch(of: #/^<\?xml\s[^?]*?\bencoding\s*=\s*["']([^"']+)["']/#).map { String($0.1) }
    }

    /// The one place OPML bytes become text. A BOM decides first (UTF-8 or UTF-16), then the
    /// encoding named in the XML declaration, then UTF-8. Invalid bytes are rejected, never replaced.
    public static func decode(_ data: Data) throws -> String {
        var name = "UTF-8", encoding = String.Encoding.utf8, body = data
        if data.starts(with: [0xEF, 0xBB, 0xBF]) { body = data.dropFirst(3) }
        else if data.starts(with: [0xFF, 0xFE]) { name = "UTF-16LE"; encoding = .utf16LittleEndian; body = data.dropFirst(2) }
        else if data.starts(with: [0xFE, 0xFF]) { name = "UTF-16BE"; encoding = .utf16BigEndian; body = data.dropFirst(2) }
        else if let declared = declaredEncoding(data) {
            name = declared
            let key = declared.lowercased()
            // A declaration readable as ASCII bytes cannot belong to a UTF-16 document without a BOM.
            if ["utf-16", "utf-16le", "utf-16be"].contains(key) { throw OPMLFailure.invalidEncoding(declared) }
            if windows1252Labels.contains(key) { return windows1252(body) }
            if !["utf-8", "utf8", "us-ascii", "ascii"].contains(key) {
                let named = CFStringConvertIANACharSetNameToEncoding(declared as CFString)
                guard named != kCFStringEncodingInvalidId else { throw OPMLFailure.unsupportedEncoding(declared) }
                encoding = String.Encoding(rawValue: CFStringConvertEncodingToNSStringEncoding(named))
            }
        }
        guard let text = String(data: body, encoding: encoding) else { throw OPMLFailure.invalidEncoding(name) }
        return text
    }

    /// The labels WHATWG TextDecoder reads as Windows-1252, so ISO-8859-1 files with smart quotes
    /// match the web and desktop clients. US-ASCII is read as UTF-8 on every client.
    static let windows1252Labels: Set<String> = ["ansi_x3.4-1968", "cp1252", "cp819", "csisolatin1", "ibm819", "iso-8859-1", "iso-ir-100", "iso8859-1", "iso88591", "iso_8859-1", "iso_8859-1:1987", "l1", "latin1", "windows-1252", "x-cp1252"]

    /// WHATWG windows-1252: never rejects; 0x80-0x9F use its table, other bytes are Latin-1.
    static func windows1252(_ data: Data) -> String {
        let high: [UInt16] = [
            0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x008D, 0x017D, 0x008F,
            0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178
        ]
        var scalars = String.UnicodeScalarView()
        for byte in data {
            scalars.append(Unicode.Scalar(byte >= 0x80 && byte < 0xA0 ? high[Int(byte) - 0x80] : UInt16(byte))!)
        }
        return String(scalars)
    }

    public static func parse(_ xml: String) throws -> [String] {
        guard xml.utf8.count <= 8 * 1024 * 1024 else { throw OPMLFailure.tooLarge }
        guard !xml.uppercased().contains("<!DOCTYPE"), !xml.uppercased().contains("<!ENTITY") else {
            throw OPMLFailure.declarations
        }
        // The text is already decoded and goes to XMLParser as UTF-8, so its declaration must say so.
        let utf8 = xml.replacing(#/^(<\?xml\s[^?]*?\bencoding\s*=\s*)["'][^"']+["']/#, maxReplacements: 1) { "\($0.1)\"UTF-8\"" }
        let reader = OPMLReader(), parser = XMLParser(data: Data(utf8.utf8))
        parser.shouldResolveExternalEntities = false
        parser.delegate = reader
        let finished = parser.parse()
        guard finished, reader.errorLine == nil else {
            throw OPMLFailure.syntax(line: reader.errorLine ?? max(1, parser.lineNumber))
        }
        guard reader.root == "opml" else { throw OPMLFailure.wrongDocument }
        guard reader.hasBody else { throw OPMLFailure.missingBody }
        return reader.feeds
    }
}

private final class OPMLReader: NSObject, XMLParserDelegate {
    var root: String?
    var hasBody = false
    var feeds: [String] = []
    var errorLine: Int?
    private var seen = Set<String>()
    private var depth = 0
    private var inBody = false

    func parser(_ parser: XMLParser, parseErrorOccurred error: any Error) {
        if errorLine == nil { errorLine = max(1, parser.lineNumber) }
    }

    func parser(_ parser: XMLParser, didStartElement name: String, namespaceURI: String?, qualifiedName: String?, attributes: [String: String]) {
        depth += 1
        if depth == 1 { root = name }
        if depth == 2, name == "body" { inBody = true; hasBody = true }
        if inBody, name == "outline", let url = attributes["xmlUrl"]?.trimmingCharacters(in: .whitespacesAndNewlines),
           !url.isEmpty, seen.insert(url).inserted { feeds.append(url) }
    }

    func parser(_ parser: XMLParser, didEndElement name: String, namespaceURI: String?, qualifiedName: String?) {
        if depth == 2 { inBody = false }
        depth -= 1
    }
}
