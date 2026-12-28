import Foundation
import ProtocolTestSupport
import Testing
@testable import PodListData

private extension LoopbackAPI {
    func url(_ path: String) -> URL { address.origin.appendingPathComponent(path) }
}

private func bytes(_ count: Int) -> Data { Data((0..<count).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ $0 >> 8) }) }

@Test func publisherReadReturnsTheWholeBodyAcrossChunks() async throws {
    let body = bytes(2 * 1024 * 1024 + 7)
    let publisher = try LoopbackAPI { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    #expect(try await PublisherHTTP().read(publisher.url("art.jpg")) == body)
    let request = try #require(publisher.requests.first)
    #expect(request.header("User-Agent") == "PodList/1.0")
    #expect(request.header("Cookie") == nil && request.header("Authorization") == nil)
}

@Test func publisherReadOverTheSizeLimitThrows() async throws {
    let body = Data(count: FeedParser.sizeLimit + 1)
    let publisher = try LoopbackAPI { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    await #expect { try await PublisherHTTP().read(publisher.url("feed.xml")) } throws: {
        ($0 as? SyncResponseFailure)?.reason == "Publisher response is too large"
    }
}

@Test func publisherPrefixReadStopsAtItsBytesWhenRangeIsIgnored() async throws {
    let body = bytes(1024 * 1024)
    let publisher = try LoopbackAPI { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    #expect(try await PublisherHTTP().readPrefix(publisher.url("episode.mp3"), bytes: 1000) == body.prefix(1000))
    #expect(try #require(publisher.requests.first).header("Range") == "bytes=0-999")
}

@Test func publisherFeedIsNotModifiedForItsValidators() async throws {
    let publisher = try LoopbackAPI { request in
        request.header("If-None-Match") == "\"v1\"" && request.header("If-Modified-Since") == "Mon, 07 Dec 2026 10:00:00 GMT"
            ? (304, ["ETag": "\"v1\""], Data())
            : (200, ["ETag": "\"v1\"", "Last-Modified": "Mon, 07 Dec 2026 10:00:00 GMT"], Data("<rss/>".utf8))
    }
    defer { withExtendedLifetime(publisher) {} }
    let first = try await PublisherHTTP().readFeed(publisher.url("feed.xml"), etag: nil, lastModified: nil)
    #expect(first.status == 200 && first.data == Data("<rss/>".utf8))
    let second = try await PublisherHTTP().readFeed(publisher.url("feed.xml"), etag: first.etag, lastModified: first.lastModified)
    #expect(second.status == 304 && second.data.isEmpty)
}

@Test func publisherErrorStatusIsNotRead() async throws {
    let publisher = try LoopbackAPI { _ in (404, [:], Data(count: FeedParser.sizeLimit + 1)) }
    defer { withExtendedLifetime(publisher) {} }
    await #expect { try await PublisherHTTP().read(publisher.url("gone.xml")) } throws: {
        ($0 as? SyncResponseFailure)?.reason == "Could not read the feed. Try again"
    }
}

@Test(.timeLimit(.minutes(1))) func publisherReadCancelledBeforeItStartsThrowsCancelled() async throws {
    let publisher = try LoopbackAPI { _ in (200, [:], Data("<rss/>".utf8)) }
    defer { withExtendedLifetime(publisher) {} }
    let url = publisher.url("feed.xml")
    for _ in 0..<50 {
        let read = Task { try await PublisherHTTP().read(url) }
        read.cancel()
        // Either it finished first or it was cancelled; it never hangs.
        do { _ = try await read.value } catch { #expect((error as? URLError)?.code == .cancelled) }
    }
}

@Test func publisherHTTPReusesSingleSharedURLSessionAndSupportsRangeReads() async throws {
    #expect(PublisherHTTP.sharedSession === PublisherHTTP.sharedSession)
    let first = PublisherHTTP(), second = PublisherHTTP()
    let body = bytes(40_000)
    let publisher = try LoopbackAPI { request in
        if let range = request.header("Range"), range.hasPrefix("bytes=") {
            let parts = range.dropFirst("bytes=".count).split(separator: "-").compactMap { Int($0) }
            if parts.count == 2, parts[0] < body.count {
                let slice = Data(body[parts[0]...min(parts[1], body.count - 1)])
                return (206, ["Content-Range": "bytes \(parts[0])-\(parts[0] + slice.count - 1)/\(body.count)"], slice)
            }
            return (416, [:], Data())
        }
        return (200, [:], body)
    }
    defer { withExtendedLifetime(publisher) {} }
    let stage1 = try await first.readPrefix(publisher.url("ep.mp3"), bytes: 16_384)
    let stage2 = try await second.readRange(publisher.url("ep.mp3"), offset: 16_384, length: 10_000)
    #expect(stage1 == Data(body.prefix(16_384)))
    #expect(stage2 == Data(body[16_384..<(16_384 + 10_000)]))
    #expect(publisher.requests[0].header("Range") == "bytes=0-16383")
    #expect(publisher.requests[1].header("Range") == "bytes=16384-26383")

    // Range-ignoring server returning 200 OK still slices cleanly without reading past end.
    let noRangePublisher = try LoopbackAPI { _ in (200, [:], body) }
    defer { withExtendedLifetime(noRangePublisher) {} }
    let fallback = try await first.readRange(noRangePublisher.url("ep.mp3"), offset: 16_384, length: 4_000)
    #expect(fallback == Data(body[16_384..<(16_384 + 4_000)]))
}

@Test func publisherHTTPFollowsValidRedirectAndRejectsUnsafeRedirect() async throws {
    let target = try LoopbackAPI { _ in (200, [:], Data("<rss/>".utf8)) }
    let redirector = try LoopbackAPI { request in
        if request.head.contains("GET /good ") {
            return (302, ["Location": target.url("final.xml").absoluteString], Data())
        }
        return (302, ["Location": "http://user:pass@127.0.0.1:\(target.port)/secret.xml"], Data())
    }
    defer { withExtendedLifetime((target, redirector)) {} }
    #expect(try await PublisherHTTP().read(redirector.url("good")) == Data("<rss/>".utf8))
    await #expect(throws: SyncResponseFailure.self) {
        _ = try await PublisherHTTP().read(redirector.url("bad"))
    }
}
