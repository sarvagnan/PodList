import Foundation
import Testing
@testable import PodListData

/// A publisher bound to 127.0.0.1 only: each request's head goes to `respond`, and its answer is sent
/// with the connection closed after it.
private final class LoopbackPublisher: Sendable {
    typealias Answer = (status: Int, headers: [String: String], body: Data)
    private final class Heads: @unchecked Sendable {
        let lock = NSLock(); var all: [String] = []
    }
    private let listening: Int32
    private let heads = Heads()
    let port: UInt16

    init(_ respond: @escaping @Sendable (String) -> Answer) throws {
        let listening = socket(AF_INET, SOCK_STREAM, 0)
        guard listening >= 0 else { throw POSIXError(.EMFILE) }
        var address = sockaddr_in()
        address.sin_len = UInt8(MemoryLayout<sockaddr_in>.size); address.sin_family = sa_family_t(AF_INET)
        address.sin_addr.s_addr = inet_addr("127.0.0.1"); address.sin_port = 0
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let bound = withUnsafeMutablePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                bind(listening, $0, length) == 0 && listen(listening, 8) == 0 && getsockname(listening, $0, &length) == 0
            }
        }
        guard bound else { close(listening); throw POSIXError(.EADDRNOTAVAIL) }
        self.listening = listening
        port = UInt16(bigEndian: address.sin_port)
        let heads = heads
        Thread.detachNewThread {
            while case let client = accept(listening, nil, nil), client >= 0 {
                Thread.detachNewThread { Self.serve(client, heads: heads, respond) }
            }
        }
    }
    deinit { shutdown(listening, SHUT_RDWR); close(listening) }

    func url(_ path: String) -> URL { URL(string: "http://127.0.0.1:\(port)/\(path)")! }
    var requests: [String] { heads.lock.withLock { heads.all } }

    private static func serve(_ client: Int32, heads: Heads, _ respond: @Sendable (String) -> Answer) {
        defer { close(client) }
        var on: Int32 = 1
        setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var request = Data(), buffer = [UInt8](repeating: 0, count: 65_536)
        while request.range(of: Data("\r\n\r\n".utf8)) == nil {
            let count = recv(client, &buffer, buffer.count, 0)
            guard count > 0 else { return }
            request.append(contentsOf: buffer[..<count])
        }
        let head = String(decoding: request[..<request.range(of: Data("\r\n\r\n".utf8))!.lowerBound], as: UTF8.self)
        heads.lock.withLock { heads.all.append(head) }
        let answer = respond(head)
        var text = "HTTP/1.1 \(answer.status) Answer\r\nContent-Length: \(answer.body.count)\r\nConnection: close\r\n"
        for (name, value) in answer.headers { text += "\(name): \(value)\r\n" }
        let response = Data((text + "\r\n").utf8) + answer.body
        response.withUnsafeBytes { raw in
            var sent = 0
            while sent < raw.count {
                let count = send(client, raw.baseAddress! + sent, raw.count - sent, 0)
                guard count > 0 else { return }
                sent += count
            }
        }
    }
}

private func header(_ name: String, in head: String) -> String? {
    head.components(separatedBy: "\r\n").dropFirst().first { $0.lowercased().hasPrefix(name.lowercased() + ":") }
        .map { String($0.dropFirst(name.count + 1)).trimmingCharacters(in: .whitespaces) }
}

private func bytes(_ count: Int) -> Data { Data((0..<count).map { UInt8(truncatingIfNeeded: $0 &* 31 &+ $0 >> 8) }) }

@Test func publisherReadReturnsTheWholeBodyAcrossChunks() async throws {
    let body = bytes(2 * 1024 * 1024 + 7)
    let publisher = try LoopbackPublisher { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    #expect(try await PublisherHTTP().read(publisher.url("art.jpg")) == body)
    let head = try #require(publisher.requests.first)
    #expect(header("User-Agent", in: head) == "PodList/1.0")
    #expect(header("Cookie", in: head) == nil && header("Authorization", in: head) == nil)
}

@Test func publisherReadOverTheSizeLimitThrows() async throws {
    let body = Data(count: FeedParser.sizeLimit + 1)
    let publisher = try LoopbackPublisher { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    await #expect { try await PublisherHTTP().read(publisher.url("feed.xml")) } throws: {
        ($0 as? SyncResponseFailure)?.reason == "Publisher response is too large"
    }
}

@Test func publisherPrefixReadStopsAtItsBytesWhenRangeIsIgnored() async throws {
    let body = bytes(1024 * 1024)
    let publisher = try LoopbackPublisher { _ in (200, [:], body) }
    defer { withExtendedLifetime(publisher) {} }
    #expect(try await PublisherHTTP().readPrefix(publisher.url("episode.mp3"), bytes: 1000) == body.prefix(1000))
    #expect(header("Range", in: try #require(publisher.requests.first)) == "bytes=0-999")
}

@Test func publisherFeedIsNotModifiedForItsValidators() async throws {
    let publisher = try LoopbackPublisher { head in
        header("If-None-Match", in: head) == "\"v1\"" && header("If-Modified-Since", in: head) == "Mon, 07 Dec 2026 10:00:00 GMT"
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
    let publisher = try LoopbackPublisher { _ in (404, [:], Data(count: FeedParser.sizeLimit + 1)) }
    defer { withExtendedLifetime(publisher) {} }
    await #expect { try await PublisherHTTP().read(publisher.url("gone.xml")) } throws: {
        ($0 as? SyncResponseFailure)?.reason == "Could not read the feed. Try again"
    }
}

@Test(.timeLimit(.minutes(1))) func publisherReadCancelledBeforeItStartsThrowsCancelled() async throws {
    let publisher = try LoopbackPublisher { _ in (200, [:], Data("<rss/>".utf8)) }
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
    let publisher = try LoopbackPublisher { head in
        if let range = header("Range", in: head), range.hasPrefix("bytes=") {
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
    #expect(header("Range", in: publisher.requests[0]) == "bytes=0-16383")
    #expect(header("Range", in: publisher.requests[1]) == "bytes=16384-26383")

    // Range-ignoring server returning 200 OK still slices cleanly without reading past end.
    let noRangePublisher = try LoopbackPublisher { _ in (200, [:], body) }
    defer { withExtendedLifetime(noRangePublisher) {} }
    let fallback = try await first.readRange(noRangePublisher.url("ep.mp3"), offset: 16_384, length: 4_000)
    #expect(fallback == Data(body[16_384..<(16_384 + 4_000)]))
}

@Test func publisherHTTPFollowsValidRedirectAndRejectsUnsafeRedirect() async throws {
    let target = try LoopbackPublisher { _ in (200, [:], Data("<rss/>".utf8)) }
    let redirector = try LoopbackPublisher { head in
        if head.contains("GET /good ") {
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
