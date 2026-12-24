import Foundation
import Synchronization
import Testing
import zlib
@testable import PodListData
import ProtocolTestSupport

@Test func pullPageRequiresAndPreservesNullSnapshot() throws {
    let wire = #"{"cursor":12,"snapshot":null,"operations":[]}"#
    let page = try ProtocolJSON.decode(PullPage.self, from: wire)
    #expect(page.cursor == 12)
    #expect(page.snapshot == nil)
    #expect(try JSON.encoded(page) == ProtocolJSON.decode(JSON.self, from: wire))
    #expect(throws: DecodingError.self) { try ProtocolJSON.decode(PullPage.self, from: #"{"cursor":12,"operations":[]}"#) }
}

@Test func serverAddressStoresOnlyOrigins() throws {
    #expect(try ServerAddress(" https://EXAMPLE.test:8443/ ").origin.absoluteString == "https://example.test:8443")
    #expect(try ServerAddress("http://localhost:8080", allowInsecureLocalhost: true).origin.scheme == "http")
    for input in ["https://test/api", "https://user:pass@test", "https://test?secret=x", "https://test#part", "file:///tmp/a", "http://test", "https://test:0", "https://test:65536"] {
        #expect(throws: SyncResponseFailure.self) { try ServerAddress(input) }
    }
    #expect(throws: SyncResponseFailure.self) { try ServerAddress("http://example.test", allowInsecureLocalhost: true) }
}

@Test func legacyHTTPDiskCacheCleanupPreservesArtwork() throws {
    let files = FileManager.default
    let caches = files.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
    let legacyCache = caches.appendingPathComponent("PodList/HTTP", isDirectory: true)
    let artwork = caches.appendingPathComponent("PodList/Artwork", isDirectory: true)
    defer { try? files.removeItem(at: caches) }
    try files.createDirectory(at: legacyCache, withIntermediateDirectories: true)
    try files.createDirectory(at: artwork, withIntermediateDirectories: true)
    try Data("old response".utf8).write(to: legacyCache.appendingPathComponent("response"))
    let cover = artwork.appendingPathComponent("cover")
    let coverData = Data("artwork".utf8)
    try coverData.write(to: cover)

    HttpTransport.removeLegacyDiskCache(in: caches)
    #expect(!files.fileExists(atPath: legacyCache.path))
    #expect(try Data(contentsOf: cover) == coverData)

    HttpTransport.removeLegacyDiskCache(in: caches)
    #expect(!files.fileExists(atPath: legacyCache.path))
    #expect(try Data(contentsOf: cover) == coverData)
}

private func gunzip(_ data: Data) -> Data? {
    var stream = z_stream()
    guard inflateInit2_(&stream, MAX_WBITS + 16, ZLIB_VERSION, Int32(MemoryLayout<z_stream>.size)) == Z_OK else { return nil }
    defer { inflateEnd(&stream) }
    var output = Data(count: max(64, data.count * 4))
    var produced = 0
    let status: Int32 = data.withUnsafeBytes { rawIn in
        stream.next_in = UnsafeMutablePointer(mutating: rawIn.bindMemory(to: Bytef.self).baseAddress)
        stream.avail_in = uInt(data.count)
        var code: Int32 = Z_OK
        repeat {
            if produced >= output.count { output.count *= 2 }
            let remaining = output.count - produced
            code = output.withUnsafeMutableBytes { rawOut in
                let base = rawOut.bindMemory(to: Bytef.self).baseAddress!
                stream.next_out = base.advanced(by: produced)
                stream.avail_out = uInt(remaining)
                return inflate(&stream, Z_NO_FLUSH)
            }
            produced = Int(stream.total_out)
        } while code == Z_OK
        return code
    }
    guard status == Z_STREAM_END else { return nil }
    output.count = produced
    return output
}

@Test func gzipCodecUsesStandardGzipFramingAndRoundTrips() throws {
    let payload = Data(String(repeating: #"{"_tag":"ReportPosition","playlistId":"default","episodeId":"ep-1","position":120},"#, count: 32).utf8)
    let compressed = try #require(GzipCodec.compress(payload))
    // RFC 1952 gzip magic header: 0x1f 0x8b 0x08 (deflate)
    #expect(compressed.starts(with: [0x1f, 0x8b, 0x08]))
    #expect(compressed.count < payload.count / 4)
    #expect(gunzip(compressed) == payload)
}

@Test func httpTransportAdvertisesGzipParserHandlesRFC9110Values() {
    #expect(HttpTransport.advertisesGzip("gzip"))
    #expect(HttpTransport.advertisesGzip("gzip, deflate"))
    #expect(HttpTransport.advertisesGzip("br, gzip;q=0.8"))
    #expect(!HttpTransport.advertisesGzip("gzip;q=0"))
    #expect(!HttpTransport.advertisesGzip("identity"))
    #expect(!HttpTransport.advertisesGzip(nil))
}

/// Bound to 127.0.0.1 only. Also stands in for a server in RustUpgradeTests.
final class LoopbackAPI: Sendable {
    struct Received: Sendable {
        let head: String
        let body: Data
        func header(_ name: String) -> String? {
            head.components(separatedBy: "\r\n").dropFirst()
                .first { $0.lowercased().hasPrefix(name.lowercased() + ":") }
                .map { String($0.dropFirst(name.count + 1)).trimmingCharacters(in: .whitespaces) }
        }
    }
    typealias Answer = (status: Int, headers: [String: String], body: Data)
    private final class Log: @unchecked Sendable { let lock = NSLock(); var items: [Received] = [] }
    private let listening: Int32
    private let log = Log()
    let port: UInt16

    init(_ respond: @escaping @Sendable (Received) -> Answer) throws {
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
        let log = log
        Thread.detachNewThread {
            while case let client = accept(listening, nil, nil), client >= 0 {
                Thread.detachNewThread { Self.serve(client, log: log, respond) }
            }
        }
    }
    deinit { shutdown(listening, SHUT_RDWR); close(listening) }
    var address: ServerAddress { try! ServerAddress("http://127.0.0.1:\(port)", allowInsecureLocalhost: true) }
    var requests: [Received] { log.lock.withLock { log.items } }

    private static func serve(_ client: Int32, log: Log, _ respond: @Sendable (Received) -> Answer) {
        defer { close(client) }
        var on: Int32 = 1
        setsockopt(client, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
        var raw = Data(), buffer = [UInt8](repeating: 0, count: 65_536)
        let sep = Data("\r\n\r\n".utf8)
        while raw.range(of: sep) == nil {
            let count = recv(client, &buffer, buffer.count, 0)
            guard count > 0 else { return }
            raw.append(contentsOf: buffer[..<count])
        }
        let headerEnd = raw.range(of: sep)!
        let head = String(decoding: raw[..<headerEnd.lowerBound], as: UTF8.self)
        var body = Data(raw[headerEnd.upperBound...])
        let contentLength = head.components(separatedBy: "\r\n").dropFirst()
            .first { $0.lowercased().hasPrefix("content-length:") }
            .flatMap { Int($0.dropFirst("content-length:".count).trimmingCharacters(in: .whitespaces)) } ?? 0
        while body.count < contentLength {
            let count = recv(client, &buffer, buffer.count, 0)
            guard count > 0 else { break }
            body.append(contentsOf: buffer[..<count])
        }
        let received = Received(head: head, body: Data(body.prefix(contentLength)))
        log.lock.withLock { log.items.append(received) }
        let answer = respond(received)
        var text = "HTTP/1.1 \(answer.status) Answer\r\nContent-Length: \(answer.body.count)\r\nConnection: close\r\n"
        for (name, value) in answer.headers { text += "\(name): \(value)\r\n" }
        let response = Data((text + "\r\n").utf8) + answer.body
        response.withUnsafeBytes { ptr in
            var sent = 0
            while sent < ptr.count {
                let count = send(client, ptr.baseAddress! + sent, ptr.count - sent, 0)
                guard count > 0 else { return }
                sent += count
            }
        }
    }
}

@Test func privateSyncResponsesRevalidateWithAMemoryOnlyCache() async throws {
    let revision = Mutex(1)
    let api = try LoopbackAPI { received in
        let cursor = revision.withLock { $0 }
        let etag = "\"state-\(cursor)\""
        if received.header("If-None-Match") == etag {
            return (304, ["ETag": etag, "Cache-Control": "private, no-cache"], Data())
        }
        let body = #"{"cursor":\#(cursor),"snapshot":null,"operations":[]}"#
        return (200, ["ETag": etag, "Cache-Control": "private, no-cache", "Content-Type": "application/json"], Data(body.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let transport = HttpTransport(address: api.address)
    #expect(transport.urlCache.diskCapacity == 0)
    #expect(transport.urlCache.currentDiskUsage == 0)
    let path = "/api/sync/pull?since=0"
    let first = try await transport.request(method: "GET", path: path, body: nil)
    let second = try await transport.request(method: "GET", path: path, body: nil)
    #expect(second == first)
    revision.withLock { $0 = 2 }
    let third = try await transport.request(method: "GET", path: path, body: nil)
    #expect(try ProtocolJSON.decode(PullPage.self, from: third).cursor == 2)
    let requests = api.requests
    #expect(requests.count == 3)
    #expect(requests.dropFirst().map { $0.header("If-None-Match") } == ["\"state-1\"", "\"state-1\""])
    #expect(transport.urlCache.currentDiskUsage == 0)
}

@Test func httpTransportHealthBypassesCachedServerVersions() async throws {
    let version = Mutex(7)
    let api = try LoopbackAPI { _ in
        let body = #"{"status":"ok","protocolVersion":\#(version.withLock { $0 })}"#
        return (200, ["Cache-Control": "private, max-age=3600", "Content-Type": "application/json"], Data(body.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let transport = HttpTransport(address: api.address)
    let first = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(try ProtocolJSON.decode(Health.self, from: first).protocolVersion == 7)
    version.withLock { $0 = 8 }
    let second = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(try ProtocolJSON.decode(Health.self, from: second).protocolVersion == 8)
    #expect(api.requests.count == 2)
}

@Test func httpTransportGzipCompressesLargePostsOnlyAfterServerAdvertisesGzip() async throws {
    let api = try LoopbackAPI { received in
        if received.head.hasPrefix("GET /api/health ") {
            return (200, ["Accept-Encoding": "gzip, deflate", "Content-Type": "application/json"], Data(#"{"status":"ok","protocolVersion":8}"#.utf8))
        }
        return (200, ["Content-Type": "application/json"], Data(#"{"cursor":1,"accepted":1}"#.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let transport = HttpTransport(address: api.address)
    let largeBody = #"{"operations":["# + Array(repeating: #"{"id":"op","text":"repeated-sync-payload-data"}"#, count: 40).joined(separator: ",") + "]}"
    let smallBody = #"{"operations":[]}"#
    #expect(largeBody.utf8.count >= HttpTransport.gzipThresholdBytes)
    #expect(smallBody.utf8.count < HttpTransport.gzipThresholdBytes)

    // 1. Before server advertises Accept-Encoding: gzip -> sent uncompressed (safe for older servers).
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: largeBody)
    #expect(!transport.serverAcceptsGzip)
    #expect(api.requests[0].header("Content-Encoding") == nil)
    #expect(api.requests[0].body == Data(largeBody.utf8))

    // 2. Server responds with Accept-Encoding: gzip, deflate on /api/health.
    _ = try await transport.request(method: "GET", path: "/api/health", body: nil)
    #expect(transport.serverAcceptsGzip)

    // 3. Small POST (< 1024 B) remains uncompressed.
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: smallBody)
    #expect(api.requests[2].header("Content-Encoding") == nil)
    #expect(api.requests[2].body == Data(smallBody.utf8))

    // 4. Large POST (>= 1024 B) is gzip-compressed with standard framing.
    _ = try await transport.request(method: "POST", path: "/api/sync/push", body: largeBody)
    #expect(api.requests[3].header("Content-Encoding") == "gzip")
    #expect(api.requests[3].body.starts(with: [0x1f, 0x8b, 0x08]))
    #expect(api.requests[3].body.count < largeBody.utf8.count / 3)
    #expect(gunzip(api.requests[3].body) == Data(largeBody.utf8))
}

/// Deleting the app keeps its Keychain item, so a new pairing link reaches a server that already knows this Device.
@Test(arguments: [("server-1", true), ("server-1", false), ("server-2", false)])
func pairingAgainKeepsAStoredSessionThatTheServerStillAccepts(answeredBy server: String, known: Bool) async throws {
    let api = try LoopbackAPI { received in
        if String(decoding: received.body, as: UTF8.self).contains(#""action":"status""#) {
            return (200, ["Content-Type": "application/json"], Data(#"{"serverId":"\#(server)","device":\#(known ? #"{"id":"mac"}"# : "null")}"#.utf8))
        }
        return (409, ["Content-Type": "application/json"], Data(#"{"message":"Already paired. Use another device."}"#.utf8))
    }
    defer { withExtendedLifetime(api) {} }
    let origin = api.address.origin.absoluteString
    // Only in memory: this test leaves the Keychain alone.
    ServerAccess.cache.withLock { $0[origin] = .init(token: "stored", serverId: "server-1") }
    defer { ServerAccess.cache.withLock { $0[origin] = nil } }
    var failure: (any Error)?
    do { try await ServerAccess.pair(api.address, input: "ABCD-EFGH", name: "Mac") } catch { failure = error }
    switch (server, known) {
    case ("server-1", true): #expect(failure == nil)
    case ("server-1", false): #expect((failure as? HttpFailure)?.status == 409)
    default: #expect(failure as? ServerAccess.Failure == .server)
    }
    #expect(api.requests.allSatisfy { $0.header("Authorization") == "Bearer stored" })
}
